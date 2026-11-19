//! A flat instruction stream for a decoded block body.
//!
//! The IR of [`crate::ir`] is a tree: running a block walks its `If` arms and their
//! statement lists again every run. For the per-frame blocks that is the same walk every
//! frame over a tree that never changes, so [`FlatBody`] lowers the subset of the tree the
//! per-frame blocks use (`Set`, `Call`, `Let`/`Eval`, `Return` and `If` chains, at any
//! nesting) into one array of instructions with jumps, with the expressions moved into
//! side arrays. [`crate::vm::Vm::run_flat`] runs that array.
//!
//! This is a cache, not a second language: a body with a construct the flattener does not
//! cover (`While`, `ForEach`, `Label`/`GoTo`, a stray branch marker, `break`/`continue` or
//! a statement the decoder could not explain) is not flattened at all, and the tree
//! interpreter runs it exactly as before. The instruction stream keeps the tree's
//! statement boundaries (each one carries its path in the tree) so that `GetSecondsPassed`'s
//! run clock, the step budget, `Host::skipped_in` and JIP's `ScriptWait` resume points are
//! the ones the tree walk gives.

use crate::ir::{Call, Expr, Stmt, VarRef, XExpr};

/// Whether an expression can change what the statement's end-of-statement checks look
/// at: call a function (a stop, a wait, an extender array) or hold a token the VM could
/// not explain (a skip).
fn impure(e: &Expr) -> bool {
    e.0.iter().any(|t| matches!(t, crate::ir::Token::Call { .. } | crate::ir::Token::X { .. } | crate::ir::Token::Raw { .. }))
}

/// The deepest `If` nesting a flattened body may have (the interpreter keeps one skip
/// mark for each open chain on its stack).
pub(crate) const MAX_NEST: usize = 16;

/// One instruction. A flattened body is run from index 0; only [`FlatOp::IfFalse`] and
/// [`FlatOp::Jump`] move the index anywhere else.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FlatOp {
    /// `Set`: evaluate `expr`, then store into `target`; `path` is the statement's place
    /// in the tree (for [`crate::vm::Host::skipped_in`] and a wait). `tail` runs the
    /// end-of-statement checks: an expression with no call, extended expression or raw
    /// token cannot stop the run, make a temporary array, wait or skip, so it has none.
    Set { target: VarRef, expr: u32, path: u32, tail: bool },
    /// An `If` arm's condition: test `expr` and go to `to` when it is false. `first` is
    /// the first arm of its chain, whose run counts as the `If` statement's step; `mark`
    /// opens the chain's skip mark (`check`: a condition that can stop the run);
    /// `check` asks the host whether it asked to return.
    IfFalse { expr: u32, to: u32, first: bool, mark: bool, check: bool },
    /// The end of an arm that ran: go on after the chain.
    Jump { to: u32 },
    /// A `Call` statement.
    Call { call: u32, path: u32 },
    /// A `Let` statement (an extended expression whose assignment runs).
    Let { expr: u32, path: u32 },
    /// An `Eval` statement (another extended expression run for what it does).
    Eval { expr: u32, path: u32 },
    /// `Return`.
    Return,
    /// The start of an `If` with no arms (only its `Else` runs): counts its step and
    /// starts its skip mark.
    Step,
    /// The end of an `If` chain: the tree walk's end-of-statement checks with the `If`'s
    /// own line (a skip in a condition is told there) and a wait taken there.
    Merge { path: u32 },
}

/// A block body lowered to a flat instruction stream; see the module notes.
#[derive(Debug, Clone)]
pub struct FlatBody {
    pub(crate) ops: Vec<FlatOp>,
    pub(crate) exprs: Vec<Expr>,
    pub(crate) calls: Vec<Call>,
    pub(crate) xexprs: Vec<XExpr>,
    /// Each statement instruction's path in the tree, outermost first: `(statement,
    /// arm)` for every enclosing `If`, then the statement's own index and 0.
    pub(crate) paths: Vec<Box<[(u16, u16)]>>,
}

impl FlatBody {
    /// `body` as a flat stream; `None` when it holds a construct the flattener does not
    /// cover (the tree interpreter runs it).
    pub fn compile(body: &[Stmt]) -> Option<FlatBody> {
        let mut b = Builder { ops: Vec::new(), exprs: Vec::new(), calls: Vec::new(), xexprs: Vec::new(), paths: Vec::new() };
        b.list(body, &[], 0)?;
        Some(FlatBody { ops: b.ops, exprs: b.exprs, calls: b.calls, xexprs: b.xexprs, paths: b.paths })
    }

    /// The instruction at `i` (for tests and the VM).
    pub(crate) fn op(&self, i: usize) -> Option<FlatOp> {
        self.ops.get(i).copied()
    }

    /// The tree path of the statement instruction at `path`.
    pub(crate) fn tree_path(&self, path: u32) -> &[(u16, u16)] {
        &self.paths[path as usize]
    }

    /// The wait point of a statement at `path`, in the order [`Vm::wait`] keeps it
    /// (innermost first; [`crate::vm::Vm::take_wait`] reverses it to the outermost-first
    /// form `resume` takes).
    pub(crate) fn wait_point(&self, path: u32) -> Vec<(usize, usize)> {
        self.tree_path(path).iter().rev().map(|&(a, b)| (a as usize, b as usize)).collect()
    }

    /// The statement a path names in `body`, for the diagnostics that name a line.
    pub(crate) fn stmt_at<'a>(&self, body: &'a [Stmt], path: u32) -> Option<&'a Stmt> {
        stmt_at(body, self.tree_path(path))
    }
}

/// The statement `path` names in `body` (see [`FlatBody::paths`]).
pub(crate) fn stmt_at<'a>(body: &'a [Stmt], path: &[(u16, u16)]) -> Option<&'a Stmt> {
    let (last, enclosing) = path.split_last()?;
    let mut list = body;
    for &(i, arm) in enclosing {
        match list.get(i as usize)? {
            Stmt::If { arms, otherwise } => {
                list = match arms.get(arm as usize) {
                    Some(a) => &a.body,
                    None => otherwise.as_deref()?,
                };
            }
            _ => return None,
        }
    }
    list.get(last.0 as usize)
}

struct Builder {
    ops: Vec<FlatOp>,
    exprs: Vec<Expr>,
    calls: Vec<Call>,
    xexprs: Vec<XExpr>,
    paths: Vec<Box<[(u16, u16)]>>,
}

impl Builder {
    fn expr(&mut self, e: &Expr) -> u32 {
        let i = self.exprs.len() as u32;
        self.exprs.push(e.clone());
        i
    }

    fn path(&mut self, prefix: &[(u16, u16)], stmt: usize) -> Option<u32> {
        let mut v = prefix.to_vec();
        v.push((u16::try_from(stmt).ok()?, 0));
        let i = self.paths.len() as u32;
        self.paths.push(v.into_boxed_slice());
        Some(i)
    }

    fn list(&mut self, stmts: &[Stmt], prefix: &[(u16, u16)], depth: usize) -> Option<()> {
        if depth > MAX_NEST {
            return None;
        }
        for (i, st) in stmts.iter().enumerate() {
            let at = u16::try_from(i).ok()?;
            match st {
                Stmt::Set { target, expr } => {
                    let tail = impure(expr);
                    let path = self.path(prefix, i)?;
                    let expr = self.expr(expr);
                    self.ops.push(FlatOp::Set { target: *target, expr, path, tail });
                }
                Stmt::Call { call } => {
                    let path = self.path(prefix, i)?;
                    let index = self.calls.len() as u32;
                    self.calls.push(call.clone());
                    self.ops.push(FlatOp::Call { call: index, path });
                }
                Stmt::Let { expr } => {
                    let path = self.path(prefix, i)?;
                    let expr = self.xexpr(expr);
                    self.ops.push(FlatOp::Let { expr, path });
                }
                Stmt::Eval { expr } => {
                    let path = self.path(prefix, i)?;
                    let expr = self.xexpr(expr);
                    self.ops.push(FlatOp::Eval { expr, path });
                }
                Stmt::Return => self.ops.push(FlatOp::Return),
                Stmt::If { arms, otherwise } => {
                    let mut ends = Vec::new();
                    // A condition that can call, wait, skip or make a temporary array
                    // needs the chain's end-of-statement work; a pure one does not.
                    let dirty = arms.iter().any(|a| impure(&a.cond));
                    if arms.is_empty() {
                        // No arm to test: the tree walk still counts the statement.
                        self.ops.push(FlatOp::Step);
                    }
                    for (k, arm) in arms.iter().enumerate() {
                        let check = impure(&arm.cond);
                        let expr = self.expr(&arm.cond);
                        let cond = self.ops.len();
                        self.ops.push(FlatOp::IfFalse { expr, to: 0, first: k == 0, mark: k == 0 && dirty, check });
                        let mut inner = prefix.to_vec();
                        inner.push((at, u16::try_from(k).ok()?));
                        self.list(&arm.body, &inner, depth + 1)?;
                        ends.push(self.ops.len());
                        self.ops.push(FlatOp::Jump { to: 0 });
                        let next = self.ops.len() as u32;
                        if let FlatOp::IfFalse { to, .. } = &mut self.ops[cond] {
                            *to = next;
                        }
                    }
                    if let Some(otherwise) = otherwise {
                        let mut inner = prefix.to_vec();
                        inner.push((at, u16::try_from(arms.len()).ok()?));
                        self.list(otherwise, &inner, depth + 1)?;
                    }
                    let end = self.ops.len() as u32;
                    for j in ends {
                        if let FlatOp::Jump { to } = &mut self.ops[j] {
                            *to = end;
                        }
                    }
                    if dirty {
                        let path = self.path(prefix, i)?;
                        self.ops.push(FlatOp::Merge { path });
                    }
                }
                // The tree walk's unusual statements: not part of the flat stream, so
                // this body keeps the tree interpreter.
                Stmt::Unmatched { .. }
                | Stmt::While { .. }
                | Stmt::ForEach { .. }
                | Stmt::Label { .. }
                | Stmt::GoTo { .. }
                | Stmt::Break
                | Stmt::Continue
                | Stmt::Raw { .. } => return None,
            }
        }
        Some(())
    }

    fn xexpr(&mut self, e: &XExpr) -> u32 {
        let i = self.xexprs.len() as u32;
        self.xexprs.push(e.clone());
        i
    }
}
