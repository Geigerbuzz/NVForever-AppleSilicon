//! Compiled script bytes (`SCDA`) → [`Program`]. The byte layout is in
//! docs/spec-notes/scripts.md §2. Everything the bytes contain ends up in the tree; what
//! the decoder cannot explain is kept as `Raw` and counted in the [`Report`].

use crate::ir::*;
use crate::table::{FunctionTable, ParamEnc, TrailerEnc};
use serde::Serialize;
use std::collections::HashSet;

/// Statement opcodes below 0x1000 (docs/spec-notes/scripts.md §2.2).
pub mod op {
    pub const BEGIN: u16 = 0x10;
    pub const END: u16 = 0x11;
    pub const SET: u16 = 0x15;
    pub const IF: u16 = 0x16;
    pub const ELSE: u16 = 0x17;
    pub const ELSEIF: u16 = 0x18;
    pub const ENDIF: u16 = 0x19;
    pub const REF_PREFIX: u16 = 0x1C;
    pub const SCRIPT_NAME: u16 = 0x1D;
    pub const RETURN: u16 = 0x1E;
    /// Opcodes from here on are function calls.
    pub const FIRST_FUNCTION: u16 = 0x1000;
    /// xNVSE's own `let` statement, as the GECK with xNVSE writes it
    /// (docs/spec-notes/ext-bytecode.md §1): `01`, u16 length (counts itself), extender
    /// expression (§3).
    pub const LET: u16 = 0x1539;
    /// xNVSE's `eval`: the same body as [`LET`] when it is a statement (§1); also a
    /// function inside a base-game expression (§2).
    pub const EVAL: u16 = 0x153A;
    /// xNVSE's `while <expression>`: u32 jump, then the body [`LET`] uses (§1).
    pub const WHILE: u16 = 0x153B;
    /// xNVSE's `loop`: empty (§1).
    pub const LOOP: u16 = 0x153C;
    /// xNVSE's `foreach <var> <- <expression>`: u32 jump, then the body [`LET`] uses;
    /// the expression ends in the `<-` operator (§1, §3).
    pub const FOREACH: u16 = 0x153D;
    /// xNVSE's `continue`: empty (§1).
    pub const CONTINUE: u16 = 0x153E;
    /// xNVSE's `break`: empty (§1).
    pub const BREAK: u16 = 0x153F;
    /// xNVSE's `Print <expression>`: the body [`LET`] uses (§1).
    pub const PRINT: u16 = 0x1541;
    /// xNVSE's `SetFunctionValue <expr>` statement: `01`, u16 length, expression (§1).
    pub const SET_FUNCTION_VALUE: u16 = 0x1546;
    /// NVForever's own statement for `let` (docs/spec-notes/script-compiler.md §8): the
    /// body is the extended expression as JSON. Only our compiler writes it, never into a
    /// plugin.
    pub const X_LET: u16 = 0x00F0;
    /// NVForever's own expression token: u16 length + an extended expression as JSON.
    pub const X_TOKEN: u8 = 0xF0;
    /// NVForever's own loop statements (script-compiler.md §8): `while` (body: the
    /// condition as JSON), `foreach` (body: `XForEach` as JSON), `loop`, `break`,
    /// `continue` (empty bodies).
    pub const X_WHILE: u16 = 0x00F1;
    pub const X_FOREACH: u16 = 0x00F2;
    pub const X_LOOP: u16 = 0x00F3;
    pub const X_BREAK: u16 = 0x00F4;
    pub const X_CONTINUE: u16 = 0x00F5;
    /// NVForever's own expression statement (body: the expression as JSON).
    pub const X_EVAL: u16 = 0x00F6;
    /// NVForever's own `Label n` / `GoTo n` (body: n as i32).
    pub const X_LABEL: u16 = 0x00F7;
    pub const X_GOTO: u16 = 0x00F8;
}

/// Something the decoder noticed that is not an unknown encoding: a skip count or block
/// length that does not match the structure, a stray marker, an unknown opcode.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Issue {
    pub kind: &'static str,
    /// Statement index (0-based, a `0x001C`-prefixed call counts as one statement).
    pub statement: usize,
    pub detail: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
    /// Statements, as the compiler counts them for skip counts.
    pub statements: usize,
    /// Function calls (statements and calls inside expressions).
    pub calls: usize,
    /// `Arg::Raw` parameters.
    pub raw_args: usize,
    /// `Token::Raw` expression tokens.
    pub raw_tokens: usize,
    /// `Stmt::Raw` statements.
    pub raw_statements: usize,
    pub issues: Vec<Issue>,
}

impl Report {
    /// Undecoded pieces of any kind.
    pub fn raw_total(&self) -> usize {
        self.raw_args + self.raw_tokens + self.raw_statements
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Decoded {
    pub program: Program,
    pub report: Report,
}

/// Little-endian reader over a byte slice that never panics.
struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Rd { b, i: 0 }
    }
    fn left(&self) -> usize {
        self.b.len() - self.i
    }
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn peek_at(&self, k: usize) -> Option<u8> {
        self.b.get(self.i + k).copied()
    }
    fn u8(&mut self) -> Option<u8> {
        let v = self.peek()?;
        self.i += 1;
        Some(v)
    }
    fn u16(&mut self) -> Option<u16> {
        let s = self.b.get(self.i..self.i + 2)?;
        self.i += 2;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        let s = self.b.get(self.i..self.i + 4)?;
        self.i += 4;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    fn f64(&mut self) -> Option<f64> {
        let s = self.b.get(self.i..self.i + 8)?;
        self.i += 8;
        Some(f64::from_le_bytes(s.try_into().ok()?))
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i + n)?;
        self.i += n;
        Some(s)
    }
    fn rest(&mut self) -> &'a [u8] {
        let s = &self.b[self.i..];
        self.i = self.b.len();
        s
    }
}

/// One statement of the flat stream.
struct Flat<'a> {
    /// Byte offset just past the statement.
    end: usize,
    opcode: u16,
    on: Option<RefIndex>,
    body: &'a [u8],
}

/// Split the bytes into statements: opcode u16, length u16, body; `0x001C` + u16
/// reference index prefixes the statement that follows it. A truncated tail becomes one
/// statement with opcode 0xFFFF holding the remaining bytes.
fn split(bytes: &[u8]) -> Vec<Flat<'_>> {
    let mut out = Vec::new();
    let mut r = Rd::new(bytes);
    while r.left() > 0 {
        let start = r.i;
        let mut on = None;
        let header = |r: &mut Rd<'_>| -> Option<(u16, u16)> { Some((r.u16()?, r.u16()?)) };
        let Some((mut opcode, mut len)) = header(&mut r) else {
            r.i = start;
            out.push(Flat { end: bytes.len(), opcode: 0xFFFF, on: None, body: r.rest() });
            break;
        };
        if opcode == op::REF_PREFIX {
            on = Some(RefIndex(len));
            match header(&mut r) {
                Some((o, l)) => {
                    opcode = o;
                    len = l;
                }
                None => {
                    r.i = start;
                    out.push(Flat { end: bytes.len(), opcode: 0xFFFF, on: None, body: r.rest() });
                    break;
                }
            }
        }
        match r.take(len as usize) {
            Some(body) => out.push(Flat { end: r.i, opcode, on, body }),
            None => {
                r.i = start;
                out.push(Flat { end: bytes.len(), opcode: 0xFFFF, on: None, body: r.rest() });
                break;
            }
        }
    }
    out
}

/// A statement decoded on its own, before nesting is rebuilt.
enum Piece {
    Begin { event: u16, len: u32, params: Option<Vec<Arg>> },
    End,
    ScriptName,
    If { skip: u16, cond: Expr },
    ElseIf { skip: u16, cond: Expr },
    Else { skip: u16 },
    EndIf,
    While { cond: XExpr, jump: Option<usize> },
    ForEach { head: XForEach, jump: Option<usize> },
    Loop,
    Stmt(Stmt),
}

/// An open loop while nesting is rebuilt: its head, the `If` frames open outside it, and
/// its body so far.
struct LoopFrame {
    head: Piece,
    ifs: Vec<Frame>,
    body: Vec<Stmt>,
}

impl LoopFrame {
    fn jump(&self) -> Option<usize> {
        match &self.head {
            Piece::While { jump, .. } | Piece::ForEach { jump, .. } => *jump,
            _ => None,
        }
    }
    fn finish(self) -> Stmt {
        match self.head {
            Piece::While { cond, .. } => Stmt::While { cond, body: self.body },
            Piece::ForEach { head, .. } => Stmt::ForEach { head, body: self.body },
            _ => Stmt::Raw { opcode: op::X_LOOP, body: vec![] },
        }
    }
}

struct Ctx<'t> {
    table: &'t FunctionTable,
    report: Report,
    stmt: usize,
}

impl Ctx<'_> {
    fn issue(&mut self, kind: &'static str, detail: String) {
        let statement = self.stmt;
        self.report.issues.push(Issue { kind, statement, detail });
    }
}

/// A tagged value (`ParamEnc::Value`). With `allow_refvar`, `r` + u16 followed by `s`/`f`
/// is read as one remote variable; otherwise `r` + u16 alone is a reference.
fn tagged_value(r: &mut Rd<'_>, allow_refvar: bool) -> Option<Arg> {
    let t = r.peek()?;
    let save = r.i;
    let v = (|| {
        Some(match r.u8()? {
            b'n' => Arg::Int(r.i32()?),
            b'z' => Arg::Float(r.f64()?),
            b's' | b'f' => Arg::Var(VarRef {
                on: None,
                var: VarSlot::Local { index: r.u16()?, letter: VarLetter::from_byte(t)? },
            }),
            b'G' => Arg::Var(VarRef { on: None, var: VarSlot::Global { global: RefIndex(r.u16()?) } }),
            b'r' => {
                let idx = RefIndex(r.u16()?);
                if allow_refvar {
                    let letter = VarLetter::from_byte(r.u8()?)?;
                    Arg::Var(VarRef { on: Some(idx), var: VarSlot::Local { index: r.u16()?, letter } })
                } else {
                    Arg::Ref(idx)
                }
            }
            _ => return None,
        })
    })();
    if v.is_none() {
        r.i = save;
    }
    v
}

fn one_param(r: &mut Rd<'_>, enc: &ParamEnc, refvar: bool) -> Option<Arg> {
    let save = r.i;
    let v = match enc {
        ParamEnc::Value => tagged_value(r, refvar),
        ParamEnc::Enum(_) => r.u16().map(Arg::Enum),
        ParamEnc::Axis => match r.u8() {
            Some(c @ (b'X' | b'Y' | b'Z')) => Some(Arg::Axis(c as char)),
            _ => None,
        },
        ParamEnc::String => {
            let n = r.u16()?;
            r.take(n as usize).map(|s| Arg::String(fnv_util::text::decode(s)))
        }
    };
    if v.is_none() {
        r.i = save;
    }
    v
}

fn trailer_items(r: &mut Rd<'_>, trailer: &[TrailerEnc], out: &mut Vec<Arg>) -> bool {
    for t in trailer {
        match t {
            TrailerEnc::Int32 => match r.i32() {
                Some(v) => out.push(Arg::Int32(v)),
                None => return false,
            },
            TrailerEnc::FormatVars => {
                let Some(n) = r.u16() else { return false };
                let mut vars = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    // A format variable is a value; `r` + u16 + `s`/`f` is a remote
                    // variable, `r` + u16 alone a reference.
                    let v = tagged_value(r, true).or_else(|| tagged_value(r, false));
                    match v {
                        Some(v) => vars.push(v),
                        None => return false,
                    }
                }
                out.push(Arg::FormatVars(vars));
            }
        }
    }
    true
}

/// Parameters `k..count` from `r`, then the trailer; true when every byte is used.
/// `r` + u16 + `s`/`f` in a value position is either one remote variable or a reference
/// followed by a local variable; both readings are tried (remote variable first) and the
/// one that uses the bytes exactly with the stored parameter count wins.
///
/// Whether parameters `k..count` can use exactly the bytes from `r.i` to the end depends
/// only on `(r.i, k)`, so `failed` remembers the states that cannot: without it a block
/// with many ambiguous spots that never comes out exact would try every combination
/// (2^spots); with it the work is bounded by block length × count.
fn params_from(
    r: &mut Rd<'_>,
    table: &FunctionTable,
    opcode: Option<u16>,
    k: usize,
    count: usize,
    out: &mut Vec<Arg>,
    failed: &mut HashSet<(usize, usize)>,
) -> bool {
    if failed.contains(&(r.i, k)) {
        return false;
    }
    if k == count {
        let save = (r.i, out.len());
        let trailer = opcode.map(|o| table.trailer(o)).unwrap_or(&[]);
        if trailer_items(r, trailer, out) && r.left() == 0 {
            return true;
        }
        r.i = save.0;
        out.truncate(save.1);
        return false;
    }
    let enc = opcode.map(|o| table.param_enc(o, k)).unwrap_or(ParamEnc::Value);
    let tries: &[bool] = if enc == ParamEnc::Value && r.peek() == Some(b'r') && matches!(r.peek_at(3), Some(b's' | b'f'))
    {
        &[true, false]
    } else {
        &[false]
    };
    let at = r.i;
    for &refvar in tries {
        let save = (r.i, out.len());
        if let Some(a) = one_param(r, &enc, refvar) {
            out.push(a);
            if params_from(r, table, opcode, k + 1, count, out, failed) {
                return true;
            }
        }
        r.i = save.0;
        out.truncate(save.1);
    }
    failed.insert((at, k));
    false
}

/// A parameter block: empty (no parameters at all) or u16 count + parameters (+ trailer).
/// `opcode` None = event parameters of a Begin block (every one a tagged value).
fn params(c: &mut Ctx<'_>, blob: &[u8], opcode: Option<u16>) -> Option<Vec<Arg>> {
    if blob.is_empty() {
        return None;
    }
    let mut r = Rd::new(blob);
    let Some(count) = r.u16() else {
        c.report.raw_args += 1;
        c.issue("raw_params", format!("parameter block of {} byte(s) too short for a count", blob.len()));
        return Some(vec![Arg::Raw(blob.to_vec())]);
    };
    let mut out = Vec::new();
    if params_from(&mut r, c.table, opcode, 0, count as usize, &mut out, &mut HashSet::new()) {
        return Some(out);
    }
    // No reading uses the bytes exactly: keep what reads greedily, then the rest raw.
    let mut r = Rd::new(blob);
    r.i = 2;
    let mut out = Vec::new();
    for k in 0..count as usize {
        let enc = opcode.map(|o| c.table.param_enc(o, k)).unwrap_or(ParamEnc::Value);
        match one_param(&mut r, &enc, false) {
            Some(a) => out.push(a),
            None => break,
        }
    }
    let rest = r.rest();
    let name = opcode.map(|o| format!("0x{o:04X}")).unwrap_or_else(|| "event".into());
    c.issue("raw_params", format!("{name}: {count} parameter(s), undecoded tail {}", fnv_util::sha256::to_hex(rest)));
    c.report.raw_args += 1;
    out.push(Arg::Raw(rest.to_vec()));
    Some(out)
}

fn call(c: &mut Ctx<'_>, on: Option<RefIndex>, opcode: u16, blob: &[u8]) -> Call {
    c.report.calls += 1;
    if c.table.get(opcode).is_none() {
        c.issue("unknown_opcode", format!("0x{opcode:04X}"));
    }
    let args = params(c, blob, Some(opcode));
    Call { on, opcode, has_params: args.is_some(), args: args.unwrap_or_default() }
}

/// Postfix expression: each token is preceded by a space (0x20).
fn expr(c: &mut Ctx<'_>, bytes: &[u8]) -> Expr {
    let mut out = Vec::new();
    let mut r = Rd::new(bytes);
    while r.left() > 0 {
        let start = r.i;
        let tok = (|| -> Option<Token> {
            if r.u8()? != b' ' {
                return None;
            }
            let mut on = None;
            if r.peek()? == b'r' {
                r.u8();
                on = Some(RefIndex(r.u16()?));
            }
            let t = r.peek()?;
            Some(match t {
                b's' | b'f' => {
                    r.u8();
                    let index = r.u16()?;
                    Token::Var { var: VarRef { on, var: VarSlot::Local { index, letter: VarLetter::from_byte(t)? } } }
                }
                b'G' if on.is_none() => {
                    r.u8();
                    Token::Var { var: VarRef { on: None, var: VarSlot::Global { global: RefIndex(r.u16()?) } } }
                }
                b'Z' if on.is_none() => {
                    r.u8();
                    Token::Ref { r: RefIndex(r.u16()?) }
                }
                op::X_TOKEN if on.is_none() => {
                    r.u8();
                    let n = r.u16()? as usize;
                    let e = serde_json::from_slice(r.take(n)?).ok()?;
                    Token::X { e }
                }
                b'X' => {
                    r.u8();
                    let opcode = r.u16()?;
                    let len = r.u16()?;
                    let blob = r.take(len as usize)?;
                    // `if eval <expression>` is a call of 0x153A whose one argument is the
                    // extender expression; keep it as an extended token so it runs and
                    // prints as `eval <expression>` (ext-bytecode.md §1, §2).
                    if opcode == op::EVAL && on.is_none() {
                        if let Ok(args) = native_call_args(c, opcode, blob, 0) {
                            if let [e] = &args[..] {
                                return Some(Token::X { e: e.clone() });
                            }
                        }
                    }
                    Token::Call { call: call(c, on, opcode, blob) }
                }
                _ if on.is_none() => {
                    let s = r.i;
                    while r.peek().is_some_and(|b| b != b' ') {
                        r.i += 1;
                    }
                    let text = std::str::from_utf8(&r.b[s..r.i]).ok()?;
                    if let Some(op) = Op::parse(text) {
                        Token::Op { op }
                    } else if is_number(text) {
                        Token::Num { value: text.parse().ok()?, text: text.to_string() }
                    } else {
                        return None;
                    }
                }
                _ => return None,
            })
        })();
        match tok {
            Some(t) => out.push(t),
            None => {
                r.i = start;
                let rest = r.rest();
                c.report.raw_tokens += 1;
                c.issue("raw_token", fnv_util::sha256::to_hex(rest));
                out.push(Token::Raw { bytes: rest.to_vec() });
            }
        }
    }
    Expr(out)
}

/// ASCII number literal as the compiler stores it: digits with at most one '.'.
fn is_number(s: &str) -> bool {
    let mut dot = false;
    let mut digit = false;
    for ch in s.chars() {
        match ch {
            '0'..='9' => digit = true,
            '.' if !dot => dot = true,
            _ => return false,
        }
    }
    digit
}

fn xu8(r: &mut Rd<'_>) -> Result<u8, String> {
    r.u8().ok_or_else(|| format!("expression ends early at byte {}", r.i))
}
fn xu16(r: &mut Rd<'_>) -> Result<u16, String> {
    r.u16().ok_or_else(|| format!("expression ends early at byte {}", r.i))
}
fn xu32(r: &mut Rd<'_>) -> Result<u32, String> {
    r.u32().ok_or_else(|| format!("expression ends early at byte {}", r.i))
}

/// A number literal token (`B`/`I`/`L`/`Z`, upper or lower case).
fn native_num(tok: u8, r: &mut Rd<'_>) -> Result<XExpr, String> {
    let value = match tok {
        b'B' | b'b' => xu8(r)? as f64,
        b'I' | b'i' => xu16(r)? as f64,
        b'L' | b'l' => xu32(r)? as f64,
        _ => r.f64().ok_or_else(|| format!("expression ends early at byte {}", r.i))?,
    };
    Ok(XExpr::Num { value, text: if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value}") } })
}

/// Operator tables of xNVSE's `OperatorType` (docs/spec-notes/ext-bytecode.md §3).
fn native_binary(tok: u8) -> Option<XOp> {
    Some(match tok {
        0x01 => XOp::Or,
        0x02 => XOp::And,
        0x03 => XOp::Slice,
        0x04 => XOp::Eq,
        0x05 => XOp::Ne,
        0x06 => XOp::Gt,
        0x07 => XOp::Lt,
        0x08 => XOp::Ge,
        0x09 => XOp::Le,
        0x0A => XOp::BitOr,
        0x0B => XOp::BitAnd,
        0x0C => XOp::Shl,
        0x0D => XOp::Shr,
        0x0E => XOp::Add,
        0x0F => XOp::Sub,
        0x10 => XOp::Mul,
        0x11 => XOp::Div,
        0x12 => XOp::Mod,
        0x13 => XOp::Pow,
        0x18 => XOp::Subscript,
        0x24 => XOp::Pair,
        _ => return None,
    })
}

fn native_assign(tok: u8) -> Option<XAssign> {
    Some(match tok {
        0x00 => XAssign::Set,
        0x1C => XAssign::Add,
        0x1D => XAssign::Mul,
        0x1E => XAssign::Div,
        0x1F => XAssign::Pow,
        0x20 => XAssign::Sub,
        0x29 => XAssign::BitOr,
        0x2A => XAssign::BitAnd,
        0x2B => XAssign::Mod,
        _ => return None,
    })
}

fn native_unary(tok: u8) -> Option<XUnary> {
    Some(match tok {
        0x14 => XUnary::Neg,
        0x15 => XUnary::Not,
        0x1B => XUnary::Stringize,
        0x21 => XUnary::Numericize,
        0x22 => XUnary::Unbox,
        0x25 => XUnary::Box,
        _ => return None,
    })
}

fn xpop(stack: &mut Vec<XExpr>, what: &str) -> Result<XExpr, String> {
    stack.pop().ok_or_else(|| format!("{what} has no operand on the stack"))
}

/// The value a `V` token names: type byte, u16 reference (0 none), u16 variable index.
fn native_var(typ: u8, on: u16, index: u16) -> Result<XExpr, String> {
    let letter = match typ {
        // 0 is float or ref in SLSD; 2 string and 3 array also live in the float slot.
        0 | 2 | 3 | 4 => VarLetter::Float,
        1 => VarLetter::Short,
        _ => return Err(format!("variable type 0x{typ:02X}")),
    };
    Ok(XExpr::Var {
        var: VarRef {
            on: (on != 0).then_some(RefIndex(on)),
            var: VarSlot::Local { index, letter },
        },
        form: typ == 4,
    })
}

/// One argument of a native extender call, as the GECK/engine writes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum XArg {
    /// `FF FF`, u16 length, extender expression: an inline expression.
    Inline,
    /// `r` + u16 + `s`/`f` + u16: a variable of another script.
    RemoteVar,
    /// `r` + u16.
    Ref,
    /// `n` + i32.
    Int,
    /// `z` + f64.
    Float,
    /// `s`/`f` + u16.
    Var,
    /// `G` + u16.
    Global,
    /// u16 length + bytes.
    Str,
    /// A bare u16 code.
    Enum,
    /// One ASCII byte `X`/`Y`/`Z`.
    Axis,
}

fn native_arg(c: &Ctx<'_>, kind: XArg, r: &mut Rd<'_>, depth: usize) -> Result<XExpr, String> {
    Ok(match kind {
        XArg::Inline => {
            if xu16(r)? != 0xFFFF {
                return Err("inline expression without its FF FF marker".into());
            }
            let len = xu16(r)? as usize;
            if len < 2 {
                return Err(format!("inline expression length {len}"));
            }
            let b = r.take(len - 2).ok_or_else(|| format!("inline expression of {len} byte(s) overruns the call"))?;
            xexpr_native(c, b, depth + 1)?
        }
        XArg::RemoteVar => {
            let _ = xu8(r)?;
            let on = RefIndex(xu16(r)?);
            let letter = VarLetter::from_byte(xu8(r)?).ok_or("remote variable's type letter")?;
            let index = xu16(r)?;
            XExpr::Var { var: VarRef { on: Some(on), var: VarSlot::Local { index, letter } }, form: false }
        }
        XArg::Ref => {
            if xu8(r)? != b'r' {
                return Err("reference without its r tag".into());
            }
            XExpr::Ref { r: RefIndex(xu16(r)?) }
        }
        XArg::Int => {
            if xu8(r)? != b'n' {
                return Err("integer without its n tag".into());
            }
            let v = r.i32().ok_or_else(|| format!("expression ends early at byte {}", r.i))?;
            XExpr::Num { value: v as f64, text: v.to_string() }
        }
        XArg::Float => {
            if xu8(r)? != b'z' {
                return Err("float without its z tag".into());
            }
            let v = r.f64().ok_or_else(|| format!("expression ends early at byte {}", r.i))?;
            XExpr::Num { value: v, text: format!("{v}") }
        }
        XArg::Var => {
            let letter = VarLetter::from_byte(xu8(r)?).ok_or("variable's type letter")?;
            let index = xu16(r)?;
            XExpr::Var { var: VarRef { on: None, var: VarSlot::Local { index, letter } }, form: false }
        }
        XArg::Global => {
            if xu8(r)? != b'G' {
                return Err("global without its G tag".into());
            }
            let global = RefIndex(xu16(r)?);
            XExpr::Var { var: VarRef { on: None, var: VarSlot::Global { global } }, form: false }
        }
        XArg::Str => {
            let n = xu16(r)? as usize;
            let s = r.take(n).ok_or_else(|| format!("string of {n} byte(s) overruns the call"))?;
            XExpr::Str { s: fnv_util::text::decode(s) }
        }
        XArg::Enum => XExpr::Enum { code: xu16(r)? },
        XArg::Axis => match xu8(r)? {
            c @ (b'X' | b'Y' | b'Z') => XExpr::Axis { c: c as char },
            b => return Err(format!("axis byte 0x{b:02X}")),
        },
    })
}

/// Parameters of a call whose parse is the engine's (u16 count, then tagged values and
/// inline expressions).
fn native_default_args(c: &Ctx<'_>, opcode: u16, blob: &[u8], depth: usize) -> Option<Vec<XExpr>> {
    let mut r = Rd::new(blob);
    let count = r.u16()? as usize;
    let mut out = Vec::new();
    let mut failed = HashSet::new();
    native_default_args_from(c, opcode, &mut r, 0, count, &mut out, &mut failed, depth).then_some(out)
}

fn native_default_args_from(
    c: &Ctx<'_>,
    opcode: u16,
    r: &mut Rd<'_>,
    k: usize,
    count: usize,
    out: &mut Vec<XExpr>,
    failed: &mut HashSet<(usize, usize)>,
    depth: usize,
) -> bool {
    if failed.contains(&(r.i, k)) {
        return false;
    }
    if k == count {
        return r.left() == 0;
    }
    let enc = c.table.param_enc(opcode, k);
    let mut kinds = vec![XArg::Inline];
    match enc {
        ParamEnc::String => kinds.push(XArg::Str),
        ParamEnc::Axis => kinds.push(XArg::Axis),
        ParamEnc::Enum(_) => kinds.push(XArg::Enum),
        ParamEnc::Value => kinds.extend([
            XArg::RemoteVar,
            XArg::Ref,
            XArg::Int,
            XArg::Float,
            XArg::Var,
            XArg::Global,
            XArg::Str,
            XArg::Enum,
            XArg::Axis,
        ]),
    }
    let at = r.i;
    for kind in kinds {
        let save = (r.i, out.len());
        if kind == XArg::RemoteVar
            && !(r.peek() == Some(b'r') && matches!(r.peek_at(3), Some(b's' | b'f')))
        {
            continue;
        }
        if let Ok(a) = native_arg(c, kind, r, depth) {
            out.push(a);
            if native_default_args_from(c, opcode, r, k + 1, count, out, failed, depth) {
                return true;
            }
        }
        r.i = save.0;
        out.truncate(save.1);
    }
    failed.insert((at, k));
    false
}

/// Parameters of a call whose parse is xNVSE's (`Cmd_Expression_Parse`): u8 count, then
/// each argument is u16 length (counts itself) + extender expression.
fn native_expr_args(c: &Ctx<'_>, blob: &[u8], depth: usize) -> Option<Vec<XExpr>> {
    let mut r = Rd::new(blob);
    let count = r.u8()? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let n = r.u16()? as usize;
        if n < 2 {
            return None;
        }
        let b = r.take(n - 2)?;
        out.push(xexpr_native(c, b, depth + 1).ok()?);
    }
    (r.left() == 0).then_some(out)
}

/// `Call <udf> args…` in an extender expression: `01`, u16 name-expression length, the
/// name, u8 argument count, then each argument as u16 length + expression.
fn native_udf_args(c: &Ctx<'_>, blob: &[u8], depth: usize) -> Option<Vec<XExpr>> {
    let mut r = Rd::new(blob);
    if r.u8()? != 1 {
        return None;
    }
    let n = r.u16()? as usize;
    if n < 2 {
        return None;
    }
    let name = xexpr_native(c, r.take(n - 2)?, depth + 1).ok()?;
    let count = r.u8()? as usize;
    let mut out = Vec::with_capacity(count + 1);
    out.push(name);
    for _ in 0..count {
        let n = r.u16()? as usize;
        if n < 2 {
            return None;
        }
        out.push(xexpr_native(c, r.take(n - 2)?, depth + 1).ok()?);
    }
    (r.left() == 0).then_some(out)
}

fn native_call_args(c: &Ctx<'_>, opcode: u16, blob: &[u8], depth: usize) -> Result<Vec<XExpr>, String> {
    if blob.is_empty() {
        return Ok(Vec::new());
    }
    if opcode == 0x1545 {
        if let Some(a) = native_udf_args(c, blob, depth) {
            return Ok(a);
        }
    }
    // A command the engine parses, but that was compiled as an NVSE expression: the
    // negative count marks it, then xNVSE's own u8 count and argument list follow.
    if blob.len() >= 2 && blob[0] == 0xFF && blob[1] == 0xFF {
        if let Some(a) = native_expr_args(c, &blob[2..], depth) {
            return Ok(a);
        }
    }
    if let Some(a) = native_default_args(c, opcode, blob, depth) {
        return Ok(a);
    }
    if let Some(a) = native_expr_args(c, blob, depth) {
        return Ok(a);
    }
    Err(format!("call 0x{opcode:04X}: parameter block of {} byte(s) does not read ({})", blob.len(), fnv_util::sha256::to_hex(blob)))
}

/// The name of an xNVSE statement function whose opcode our catalogue does not carry,
/// so the VM dispatches it by name as our own compiler does.
fn native_func(opcode: u16) -> FuncId {
    match opcode {
        0x153A => FuncId::Name("Eval".into()),
        0x1541 => FuncId::Name("Print".into()),
        0x1545 => FuncId::Name("Call".into()),
        0x1546 => FuncId::Name("SetFunctionValue".into()),
        _ => FuncId::Opcode(opcode),
    }
}

/// The parameters of a native lambda's embedded `Begin Function` block: `01` version,
/// `01` argument count, then per argument u16 variable index and a type byte (§4).
fn native_lambda_params(bytes: &[u8]) -> Vec<VarRef> {
    for f in split(bytes) {
        if f.opcode != op::BEGIN {
            continue;
        }
        let mut r = Rd::new(f.body);
        let (Some(_event), Some(_len)) = (r.u16(), r.u32()) else { return Vec::new() };
        if r.u8() != Some(1) {
            return Vec::new();
        }
        let Some(count) = r.u8() else { return Vec::new() };
        let mut out = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let (Some(index), Some(typ)) = (r.u16(), r.u8()) else { return Vec::new() };
            let letter = if typ == 1 { VarLetter::Short } else { VarLetter::Float };
            out.push(VarRef { on: None, var: VarSlot::Local { index, letter } });
        }
        return out;
    }
    Vec::new()
}

/// A lambda token: u32 length, then a complete compiled script (§4). Its statements are
/// decoded like any script; `{params} => expr` bodies are the one `SetFunctionValue` call
/// our own [`XExpr::Lambda::value`] stands for.
fn native_lambda(c: &Ctx<'_>, bytes: &[u8]) -> Result<XExpr, String> {
    let d = decode(bytes, c.table);
    let block = d
        .program
        .blocks
        .iter()
        .find(|b| b.event == 0x0D || b.event == FUNCTION_BLOCK)
        .ok_or("lambda has no Begin Function block")?;
    let (body, value) = match &block.body[..] {
        [Stmt::Eval { expr: XExpr::Call { call } }]
            if matches!(&call.func, FuncId::Name(n) if n.eq_ignore_ascii_case("setfunctionvalue"))
                && call.args.len() == 1
                && call.on.is_none() =>
        {
            (Vec::new(), Some(Box::new(call.args[0].clone())))
        }
        _ => (block.body.clone(), None),
    };
    let hash = fnv_util::sha256::hex(bytes);
    let index = u32::from_str_radix(&hash[..8], 16).unwrap_or(0);
    Ok(XExpr::Lambda { params: native_lambda_params(bytes), body, value, index })
}

/// A native extender expression (§3): a postfix (RPN) stream of tokens and one-byte
/// operators, evaluated here into the same [`XExpr`] tree our compiler writes.
fn xexpr_native(c: &Ctx<'_>, bytes: &[u8], depth: usize) -> Result<XExpr, String> {
    let mut stack = xexpr_native_stack(c, bytes, depth, false)?;
    if stack.len() != 1 {
        return Err(format!("expression leaves {} value(s)", stack.len()));
    }
    stack.pop().ok_or_else(|| "empty expression".into())
}

/// [`xexpr_native`] without the one-value rule: with `foreach_head`, the closing `<-`
/// returns the loop variable and source that are on the stack.
fn xexpr_native_stack(c: &Ctx<'_>, bytes: &[u8], depth: usize, foreach_head: bool) -> Result<Vec<XExpr>, String> {
    if depth > 64 {
        return Err("expressions nest too deeply".into());
    }
    let mut r = Rd::new(bytes);
    let mut stack: Vec<XExpr> = Vec::new();
    while r.left() > 0 {
        let at = r.i;
        let tok = xu8(&mut r)?;
        match tok {
            b'B' | b'b' | b'I' | b'i' | b'L' | b'l' | b'Z' | b'z' => {
                stack.push(native_num(tok, &mut r)?);
            }
            b'S' => {
                let n = xu16(&mut r)? as usize;
                let s = r.take(n).ok_or_else(|| format!("string of {n} byte(s) overruns the expression"))?;
                stack.push(XExpr::Str { s: fnv_util::text::decode(s) });
            }
            b'R' => stack.push(XExpr::Ref { r: RefIndex(xu16(&mut r)?) }),
            b'G' => {
                let global = RefIndex(xu16(&mut r)?);
                stack.push(XExpr::Var { var: VarRef { on: None, var: VarSlot::Global { global } }, form: false });
            }
            b'V' => {
                let typ = xu8(&mut r)?;
                let on = xu16(&mut r)?;
                let index = xu16(&mut r)?;
                stack.push(native_var(typ, on, index)?);
            }
            b'X' | b'x' => {
                let on_idx = xu16(&mut r)?;
                let opcode = xu16(&mut r)?;
                let len = xu16(&mut r)? as usize;
                if len < 2 {
                    return Err(format!("call 0x{opcode:04X} has argument length {len}"));
                }
                let blob = r.take(len - 2).ok_or_else(|| format!("call 0x{opcode:04X} overruns the expression"))?;
                let args = native_call_args(c, opcode, blob, depth)?;
                let on = if tok == b'x' {
                    Some(Box::new(xpop(&mut stack, "a call on a stack reference")?))
                } else if on_idx != 0 {
                    Some(Box::new(XExpr::Ref { r: RefIndex(on_idx) }))
                } else {
                    None
                };
                stack.push(XExpr::Call { call: XCall { on, func: native_func(opcode), args } });
            }
            b'F' => {
                let n = xu32(&mut r)? as usize;
                let b = r.take(n).ok_or_else(|| format!("lambda of {n} byte(s) overruns the expression"))?;
                stack.push(native_lambda(c, b)?);
            }
            b'K' => return Err(format!("optional empty token at byte {at}")),
            // The dot after a call on a stack reference is a marker, not a value: the
            // call already took that reference as `on`.
            0x28 => {
                if stack.is_empty() {
                    return Err(format!("dot at byte {at} has no value before it"));
                }
            }
            // `-> key`: the right operand is the key's text.
            0x23 => {
                let rhs = xpop(&mut stack, "->")?;
                let lhs = xpop(&mut stack, "->")?;
                match rhs {
                    XExpr::Str { s } => stack.push(XExpr::Member { l: Box::new(lhs), key: s }),
                    other => return Err(format!("-> with a non-string key ({other:?})")),
                }
            }
            0x1A => {
                if foreach_head && r.left() == 0 {
                    return Ok(stack);
                }
                return Err(format!("`<-` at byte {at} outside a foreach head"));
            }
            0x16 | 0x17 | 0x19 | 0x26 | 0x27 => {
                return Err(format!("bracket token 0x{tok:02X} at byte {at}"))
            }
            0x2C => return Err(format!("bitwise not at byte {at}")),
            _ => {
                if let Some(op) = native_assign(tok) {
                    let value = xpop(&mut stack, "an assignment")?;
                    let target = xpop(&mut stack, "an assignment")?;
                    stack.push(XExpr::Assign { op, target: Box::new(target), value: Box::new(value) });
                } else if let Some(op) = native_binary(tok) {
                    let right = xpop(&mut stack, "a binary operator")?;
                    let left = xpop(&mut stack, "a binary operator")?;
                    stack.push(XExpr::Binary { op, l: Box::new(left), r: Box::new(right) });
                } else if let Some(op) = native_unary(tok) {
                    let e = xpop(&mut stack, "a unary operator")?;
                    stack.push(XExpr::Unary { op, e: Box::new(e) });
                } else {
                    return Err(format!("unknown token 0x{tok:02X} at byte {at}"));
                }
            }
        }
    }
    Ok(stack)
}

/// The `foreach` head is one expression stack ending in `<-`: the variable it binds is
/// below the source.
fn native_foreach(c: &Ctx<'_>, bytes: &[u8], depth: usize) -> Result<XForEach, String> {
    let mut stack = xexpr_native_stack(c, bytes, depth, true)?;
    if stack.len() != 2 {
        return Err(format!("foreach head leaves {} value(s), not a variable and a source", stack.len()));
    }
    let source = stack.pop().ok_or("foreach head has no source")?;
    let var = stack.pop().ok_or("foreach head has no variable")?;
    Ok(XForEach { var, source })
}

/// The expression bytes of a native statement body (`01`, u16 length counting itself).
fn native_framed<'a>(body: &'a [u8]) -> Result<&'a [u8], String> {
    let mut r = Rd::new(body);
    if xu8(&mut r)? != 1 {
        return Err("body does not start with 01".into());
    }
    let len = xu16(&mut r)? as usize;
    if len < 2 || body.len() != len + 1 {
        return Err(format!("framing length {len} does not match a {} byte body", body.len()));
    }
    r.take(len - 2).ok_or_else(|| format!("expression of {len} byte(s) overruns the body"))
}

/// A native statement body that starts with a u32 jump: its expression bytes and the
/// jump. The GECK writes the jump little-endian as the script offset just past the
/// `loop` that closes the statement [observed: every native while/foreach in the
/// owner's load order].
fn native_jump_framed<'a>(body: &'a [u8]) -> Result<(u32, &'a [u8]), String> {
    let mut r = Rd::new(body);
    let jump = xu32(&mut r)?;
    Ok((jump, native_framed(&body[r.i..])?))
}

/// A native statement body: `01`, u16 length (counts itself), extender expression.
fn native_statement(c: &Ctx<'_>, body: &[u8]) -> Result<XExpr, String> {
    xexpr_native(c, native_framed(body)?, 0)
}

/// `Set` target: `s`/`f` + u16, `G` + u16, or `r` + u16 + `s`/`f` + u16.
fn set_target(r: &mut Rd<'_>) -> Option<VarRef> {
    let mut on = None;
    if r.peek()? == b'r' {
        r.u8();
        on = Some(RefIndex(r.u16()?));
    }
    let t = r.u8()?;
    Some(match t {
        b's' | b'f' => VarRef { on, var: VarSlot::Local { index: r.u16()?, letter: VarLetter::from_byte(t)? } },
        b'G' if on.is_none() => VarRef { on: None, var: VarSlot::Global { global: RefIndex(r.u16()?) } },
        _ => return None,
    })
}

fn piece(c: &mut Ctx<'_>, f: &Flat<'_>) -> Piece {
    let raw = |c: &mut Ctx<'_>, why: &str| {
        c.report.raw_statements += 1;
        c.issue("raw_statement", format!("0x{:04X}: {why}", f.opcode));
        Piece::Stmt(Stmt::Raw { opcode: f.opcode, body: f.body.to_vec() })
    };
    // xNVSE's own `let` and `eval` statements share a body (ext-bytecode.md §1) and lie
    // above FIRST_FUNCTION, so they are not calls.
    if f.opcode == op::LET {
        if f.on.is_some() {
            return raw(c, "reference prefix before let");
        }
        return match native_statement(c, f.body) {
            Ok(expr) => Piece::Stmt(Stmt::Let { expr }),
            Err(why) => raw(c, &format!("native let: {why}")),
        };
    }
    if f.opcode == op::EVAL && f.on.is_none() {
        if let Ok(expr) = native_statement(c, f.body) {
            return Piece::Stmt(Stmt::Eval { expr });
        }
        // Not the framed statement form: keep reading it as the `eval` function call.
    }
    if f.opcode == op::SET_FUNCTION_VALUE && f.on.is_none() {
        if let Ok(arg) = native_statement(c, f.body) {
            let call = XCall { on: None, func: FuncId::Name("SetFunctionValue".into()), args: vec![arg] };
            return Piece::Stmt(Stmt::Eval { expr: XExpr::Call { call } });
        }
    }
    if f.opcode == op::WHILE {
        if f.on.is_some() {
            return raw(c, "reference prefix before while");
        }
        return match native_jump_framed(f.body) {
            Ok((jump, e)) => match xexpr_native(c, e, 0) {
                Ok(cond) => Piece::While { cond, jump: Some(jump as usize) },
                Err(why) => raw(c, &format!("native while: {why}")),
            },
            Err(why) => raw(c, &format!("native while: {why}")),
        };
    }
    if f.opcode == op::FOREACH {
        if f.on.is_some() {
            return raw(c, "reference prefix before foreach");
        }
        return match native_jump_framed(f.body) {
            Ok((jump, e)) => match native_foreach(c, e, 0) {
                Ok(head) => Piece::ForEach { head, jump: Some(jump as usize) },
                Err(why) => raw(c, &format!("native foreach: {why}")),
            },
            Err(why) => raw(c, &format!("native foreach: {why}")),
        };
    }
    if f.opcode == op::PRINT {
        if f.on.is_some() {
            return raw(c, "reference prefix before print");
        }
        return match native_statement(c, f.body) {
            Ok(arg) => {
                let call = XCall { on: None, func: FuncId::Name("Print".into()), args: vec![arg] };
                Piece::Stmt(Stmt::Eval { expr: XExpr::Call { call } })
            }
            Err(why) => raw(c, &format!("native print: {why}")),
        };
    }
    if f.opcode == op::LOOP || f.opcode == op::CONTINUE || f.opcode == op::BREAK {
        if f.on.is_some() {
            return raw(c, "reference prefix before a loop statement");
        }
        if !f.body.is_empty() {
            return raw(c, "native loop statement with a body");
        }
        return match f.opcode {
            op::LOOP => Piece::Loop,
            op::CONTINUE => Piece::Stmt(Stmt::Continue),
            _ => Piece::Stmt(Stmt::Break),
        };
    }
    if f.opcode >= op::FIRST_FUNCTION && f.opcode != 0xFFFF {
        return Piece::Stmt(Stmt::Call { call: call(c, f.on, f.opcode, f.body) });
    }
    // A set with a calling-reference prefix (`Ref.Set x to v` in the source, #2335) is a
    // set of its target [observed: the target names the script's own variable list;
    // hypothesis: the original writes that variable and the reference does nothing].
    if f.on.is_some() && f.opcode != op::SET {
        return raw(c, "reference prefix before a statement that is not a call");
    }
    let mut r = Rd::new(f.body);
    let empty = f.body.is_empty();
    match f.opcode {
        op::BEGIN => {
            let (Some(event), Some(len)) = (r.u16(), r.u32()) else { return raw(c, "short Begin") };
            let rest = r.rest();
            let params = params(c, rest, None);
            Piece::Begin { event, len, params }
        }
        op::END if empty => Piece::End,
        op::SCRIPT_NAME if empty => Piece::ScriptName,
        op::RETURN if empty => Piece::Stmt(Stmt::Return),
        op::X_LET => match serde_json::from_slice(f.body) {
            Ok(expr) => Piece::Stmt(Stmt::Let { expr }),
            Err(_) => raw(c, "unreadable extended statement"),
        },
        op::X_WHILE => match serde_json::from_slice(f.body) {
            Ok(cond) => Piece::While { cond, jump: None },
            Err(_) => raw(c, "unreadable extended statement"),
        },
        op::X_FOREACH => match serde_json::from_slice(f.body) {
            Ok(head) => Piece::ForEach { head, jump: None },
            Err(_) => raw(c, "unreadable extended statement"),
        },
        op::X_EVAL => match serde_json::from_slice(f.body) {
            Ok(expr) => Piece::Stmt(Stmt::Eval { expr }),
            Err(_) => raw(c, "unreadable extended statement"),
        },
        op::X_LABEL | op::X_GOTO if f.body.len() == 4 => {
            let n = i32::from_le_bytes([f.body[0], f.body[1], f.body[2], f.body[3]]);
            Piece::Stmt(if f.opcode == op::X_LABEL { Stmt::Label { n } } else { Stmt::GoTo { n } })
        }
        op::X_LOOP if empty => Piece::Loop,
        op::X_BREAK if empty => Piece::Stmt(Stmt::Break),
        op::X_CONTINUE if empty => Piece::Stmt(Stmt::Continue),
        op::ENDIF if empty => Piece::EndIf,
        op::ELSE if f.body.len() == 2 => Piece::Else { skip: r.u16().unwrap_or_default() },
        op::IF | op::ELSEIF => {
            let (Some(skip), Some(len)) = (r.u16(), r.u16()) else { return raw(c, "short If") };
            if r.left() != len as usize {
                return raw(c, "expression length does not match the body");
            }
            let cond = expr(c, r.rest());
            if f.opcode == op::IF {
                Piece::If { skip, cond }
            } else {
                Piece::ElseIf { skip, cond }
            }
        }
        op::SET => {
            let Some(target) = set_target(&mut r) else { return raw(c, "unknown Set target") };
            let Some(len) = r.u16() else { return raw(c, "short Set") };
            if r.left() != len as usize {
                return raw(c, "expression length does not match the body");
            }
            let e = expr(c, r.rest());
            Piece::Stmt(Stmt::Set { target, expr: e })
        }
        0xFFFF => raw(c, "truncated statement"),
        _ => raw(c, "unknown statement opcode or body"),
    }
}

/// An open `If` while nesting is rebuilt.
struct Frame {
    arms: Vec<Arm>,
    otherwise: Option<Vec<Stmt>>,
    /// Statement index and stored skip count of the last marker (If/ElseIf/Else).
    marker: (usize, u16),
}

impl Frame {
    fn current(&mut self) -> &mut Vec<Stmt> {
        match &mut self.otherwise {
            Some(o) => o,
            None => &mut self.arms.last_mut().expect("frame has an arm").body,
        }
    }
    fn finish(self) -> Stmt {
        Stmt::If { arms: self.arms, otherwise: self.otherwise }
    }
}

/// Decode compiled script bytes.
pub fn decode(bytes: &[u8], table: &FunctionTable) -> Decoded {
    let flats = split(bytes);
    let mut c = Ctx { table, report: Report::default(), stmt: 0 };
    let mut prog = Program::default();
    let mut block: Option<(Block, usize, u32, usize)> = None; // block, start stmt, stored len, byte offset after Begin
    let mut stack: Vec<Frame> = Vec::new();
    let mut loops: Vec<LoopFrame> = Vec::new();

    // Close every open If into the current sink (end of a block or of the unit).
    fn close_ifs(stack: &mut Vec<Frame>, sink: &mut Vec<Stmt>) {
        while let Some(f) = stack.pop() {
            let s = f.finish();
            match stack.last_mut() {
                Some(p) => p.current().push(s),
                None => sink.push(s),
            }
        }
    }
    fn push(stack: &mut [Frame], loops: &mut [LoopFrame], block: &mut Option<(Block, usize, u32, usize)>, top: &mut Vec<Stmt>, s: Stmt) {
        match (stack.last_mut(), loops.last_mut()) {
            (Some(f), _) => f.current().push(s),
            (None, Some(l)) => l.body.push(s),
            (None, None) => match block {
                Some(b) => b.0.body.push(s),
                None => top.push(s),
            },
        }
    }
    // Close every open loop (a block or the unit ends inside one) into where it stands.
    fn close_loops(stack: &mut Vec<Frame>, loops: &mut Vec<LoopFrame>, sink: &mut Vec<Stmt>) {
        while let Some(mut l) = loops.pop() {
            close_ifs(stack, &mut l.body);
            *stack = std::mem::take(&mut l.ifs);
            let s = l.finish();
            match (stack.last_mut(), loops.last_mut()) {
                (Some(f), _) => f.current().push(s),
                (None, Some(o)) => o.body.push(s),
                (None, None) => sink.push(s),
            }
        }
    }
    let check_skip = |c: &mut Ctx<'_>, marker: (usize, u16), at: usize| {
        let expected = at - marker.0 - 1;
        if marker.1 as usize != expected {
            c.report.issues.push(Issue {
                kind: "skip_mismatch",
                statement: marker.0,
                detail: format!("stored {} statement(s), the next marker is {} statement(s) on", marker.1, expected),
            });
        }
    };

    for (i, f) in flats.iter().enumerate() {
        c.stmt = i;
        let p = piece(&mut c, f);
        match p {
            Piece::ScriptName => {
                if i != 0 || prog.script_name {
                    c.issue("misplaced_scriptname", String::new());
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, Stmt::Raw { opcode: op::SCRIPT_NAME, body: vec![] });
                    c.report.raw_statements += 1;
                } else {
                    prog.script_name = true;
                }
            }
            Piece::Begin { event, len, params } => {
                if let Some((b, ..)) = block.take() {
                    c.issue("begin_inside_block", String::new());
                    let mut b = b;
                    close_loops(&mut stack, &mut loops, &mut b.body);
                    close_ifs(&mut stack, &mut b.body);
                    prog.blocks.push(b);
                } else if !stack.is_empty() {
                    c.issue("if_open_at_begin", String::new());
                    close_ifs(&mut stack, &mut prog.top);
                }
                if !prog.top.is_empty() {
                    c.issue("statements_outside_blocks", format!("{} statement(s) before this block", prog.top.len()));
                }
                block = Some((Block { event, params, body: Vec::new() }, i, len, f.end));
            }
            Piece::End => match block.take() {
                Some((mut b, _start, len, after_begin)) => {
                    if !loops.is_empty() {
                        c.issue("unterminated_loop", String::new());
                        close_loops(&mut stack, &mut loops, &mut b.body);
                    }
                    if !stack.is_empty() {
                        c.issue("if_open_at_end", String::new());
                        close_ifs(&mut stack, &mut b.body);
                    }
                    let actual = f.end - after_begin;
                    if actual != len as usize {
                        c.issue("block_length_mismatch", format!("stored {len}, actual {actual}"));
                    }
                    prog.blocks.push(b);
                }
                None => {
                    c.issue("end_without_begin", String::new());
                    c.report.raw_statements += 1;
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, Stmt::Raw { opcode: op::END, body: vec![] });
                }
            },
            Piece::If { skip, cond } => {
                stack.push(Frame { arms: vec![Arm { cond, body: Vec::new() }], otherwise: None, marker: (i, skip) });
            }
            Piece::ElseIf { skip, cond } => match stack.last_mut() {
                Some(fr) if fr.otherwise.is_none() => {
                    let m = fr.marker;
                    fr.arms.push(Arm { cond, body: Vec::new() });
                    fr.marker = (i, skip);
                    check_skip(&mut c, m, i);
                }
                // After the chain's Else: the compiler still chains skip counts through
                // it; it stays in the Else body as a continuation marker.
                Some(fr) => {
                    let m = fr.marker;
                    fr.marker = (i, skip);
                    fr.current().push(Stmt::Unmatched { marker: Marker::ElseIf, skip: Some(skip), cond: Some(cond) });
                    check_skip(&mut c, m, i);
                    c.issue("chain_after_else", "ElseIf".into());
                }
                None => {
                    c.issue("unmatched_elseif", String::new());
                    let s = Stmt::Unmatched { marker: Marker::ElseIf, skip: Some(skip), cond: Some(cond) };
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, s);
                }
            },
            Piece::Else { skip } => match stack.last_mut() {
                Some(fr) if fr.otherwise.is_none() => {
                    let m = fr.marker;
                    fr.otherwise = Some(Vec::new());
                    fr.marker = (i, skip);
                    check_skip(&mut c, m, i);
                }
                Some(fr) => {
                    let m = fr.marker;
                    fr.marker = (i, skip);
                    fr.current().push(Stmt::Unmatched { marker: Marker::Else, skip: Some(skip), cond: None });
                    check_skip(&mut c, m, i);
                    c.issue("chain_after_else", "Else".into());
                }
                None => {
                    c.issue("unmatched_else", String::new());
                    let s = Stmt::Unmatched { marker: Marker::Else, skip: Some(skip), cond: None };
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, s);
                }
            },
            Piece::EndIf => match stack.pop() {
                Some(fr) => {
                    check_skip(&mut c, fr.marker, i);
                    let s = fr.finish();
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, s);
                }
                None => {
                    c.issue("unmatched_endif", String::new());
                    let s = Stmt::Unmatched { marker: Marker::EndIf, skip: None, cond: None };
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, s);
                }
            },
            Piece::While { .. } | Piece::ForEach { .. } => {
                loops.push(LoopFrame { head: p, ifs: std::mem::take(&mut stack), body: Vec::new() });
            }
            Piece::Loop => match loops.pop() {
                Some(mut l) => {
                    if let Some(jump) = l.jump() {
                        if jump != f.end {
                            c.issue("loop_jump_mismatch", format!("jump {jump} does not land after the loop at {}", f.end));
                        }
                    }
                    if !stack.is_empty() {
                        c.issue("if_open_at_loop", String::new());
                        close_ifs(&mut stack, &mut l.body);
                    }
                    stack = std::mem::take(&mut l.ifs);
                    let s = l.finish();
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, s);
                }
                None => {
                    c.issue("loop_without_while", String::new());
                    c.report.raw_statements += 1;
                    push(&mut stack, &mut loops, &mut block, &mut prog.top, Stmt::Raw { opcode: op::X_LOOP, body: vec![] });
                }
            },
            Piece::Stmt(s) => push(&mut stack, &mut loops, &mut block, &mut prog.top, s),
        }
    }
    c.stmt = flats.len();
    match block.take() {
        Some((mut b, ..)) => {
            c.issue("unterminated_block", String::new());
            close_loops(&mut stack, &mut loops, &mut b.body);
            close_ifs(&mut stack, &mut b.body);
            prog.blocks.push(b);
        }
        None => {
            if !loops.is_empty() {
                c.issue("unterminated_loop", String::new());
            }
            close_loops(&mut stack, &mut loops, &mut prog.top);
            if !stack.is_empty() {
                c.issue("unterminated_if", String::new());
            }
            close_ifs(&mut stack, &mut prog.top);
        }
    }
    c.report.statements = flats.len();
    Decoded { program: prog, report: c.report }
}
