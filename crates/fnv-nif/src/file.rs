//! A whole NIF/KF file: header, raw blocks, footer; schema decoding per block.

use crate::codec::{Codec, CodecError, FileCtx, Path};
use crate::header::{Footer, Header, NifError};
use crate::schema::Schema;
use crate::value::Struct;
use fnv_util::Cursor;
use std::ops::Range;

#[derive(Debug, Clone)]
pub struct RawBlock {
    pub type_name: String,
    /// Byte range of the block within the file.
    pub range: Range<usize>,
}

#[derive(Debug, Clone)]
pub struct NifFile {
    pub header: Header,
    pub blocks: Vec<RawBlock>,
    pub footer: Footer,
    /// Bytes after the footer (none in the FNV corpus [observed]).
    pub trailing: usize,
    /// Offset where the header ends and the first block starts.
    pub header_len: usize,
}

/// How well the schema explains one block.
#[derive(Debug, Clone, PartialEq)]
pub enum BlockStatus {
    /// Decoded and consumed exactly the stored size.
    Ok,
    /// No definition (or only an abstract one) for this block type.
    Unknown,
    /// Decoded but left bytes over.
    Short { consumed: usize, size: usize },
    /// Decoding failed (overrun, bad count, …).
    Error(CodecError),
}

impl BlockStatus {
    pub fn code(&self) -> &'static str {
        match self {
            BlockStatus::Ok => "ok",
            BlockStatus::Unknown => "unknown",
            BlockStatus::Short { .. } => "short",
            BlockStatus::Error(_) => "error",
        }
    }
}

impl NifFile {
    /// Parse the container. Files without a block-size table (before 20.2.0.5) can only
    /// be split by decoding every block, so they need a schema.
    pub fn parse(data: &[u8], schema: Option<&Schema>) -> Result<NifFile, NifError> {
        let mut c = Cursor::new(data);
        let header = Header::parse(&mut c)?;
        let header_len = c.pos;
        let n = header.num_blocks as usize;
        let mut blocks = Vec::with_capacity(n);
        match &header.block_sizes {
            Some(sizes) => {
                for (i, &size) in sizes.iter().enumerate() {
                    let start = c.pos;
                    c.bytes(size as usize)?;
                    blocks.push(RawBlock { type_name: header.block_type_name(i).unwrap_or_default(), range: start..c.pos });
                }
                let footer = Footer::parse(&mut c);
                // The sizes always account for exactly the bytes up to the footer, and
                // nothing follows it (docs/spec-notes/nif.md §2). A short last block size
                // leaves bytes over: they are the block's, and the footer read from the
                // short position lands in them (a count of 0 there is not a footer).
                if footer.as_ref().is_ok_and(|_| c.remaining() == 0) {
                    return Ok(NifFile { header, blocks, footer: footer.unwrap(), trailing: 0, header_len });
                }
                match split_by_decoding(data, &header, schema, header_len) {
                    Some((blocks, footer, end)) => {
                        tracing::warn!("NIF block sizes stop short of its footer; blocks split by decoding");
                        let trailing = data.len() - (end + 4 + 4 * footer.roots.len());
                        return Ok(NifFile { header, blocks, footer, trailing, header_len });
                    }
                    None => return match footer {
                        Ok(footer) => Ok(NifFile { header, blocks, footer, trailing: c.remaining(), header_len }),
                        Err(error) => Err(error),
                    },
                }
            }
            None => {
                let schema = schema.ok_or_else(|| {
                    NifError::Invalid("version without block sizes: a schema is needed to split blocks".into())
                })?;
                for i in 0..n {
                    let type_name = header.block_type_name(i).unwrap_or_default();
                    let start = c.pos;
                    let mut bc = Cursor::new(&data[start..]);
                    decode_with(schema, &header, &type_name, &mut bc).map_err(|e| match e {
                        DecodeFailure::Unknown => {
                            NifError::Invalid(format!("block {i} ({type_name}) has no schema definition; cannot split the file"))
                        }
                        DecodeFailure::Codec(e) => NifError::Invalid(format!("block {i} ({type_name}): {e}")),
                    })?;
                    c.pos = start + bc.pos;
                    blocks.push(RawBlock { type_name, range: start..c.pos });
                }
            }
        }
        let footer = Footer::parse(&mut c)?;
        Ok(NifFile { header, blocks, footer, trailing: c.remaining(), header_len })
    }

    pub fn ctx(&self) -> FileCtx<'_> {
        FileCtx {
            version: self.header.version,
            user_version: self.header.user_version,
            bs_version: self.header.bs_version(),
            strings: self.header.strings.as_deref(),
        }
    }

    /// Decode block `i`.
    pub fn decode_block(&self, schema: &Schema, data: &[u8], i: usize) -> Result<Struct, BlockStatus> {
        let b = &self.blocks[i];
        let bytes = &data[b.range.clone()];
        let mut c = Cursor::new(bytes);
        match decode_with(schema, &self.header, &b.type_name, &mut c) {
            Err(DecodeFailure::Unknown) => Err(BlockStatus::Unknown),
            Err(DecodeFailure::Codec(e)) => Err(BlockStatus::Error(e)),
            Ok(s) if c.pos != bytes.len() => {
                let _ = s;
                Err(BlockStatus::Short { consumed: c.pos, size: bytes.len() })
            }
            Ok(s) => Ok(s),
        }
    }

    /// Decode block `i` and re-encode it; `Ok(true)` when the bytes are identical.
    pub fn reencode_block(&self, schema: &Schema, data: &[u8], i: usize) -> Result<bool, BlockStatus> {
        let st = self.decode_block(schema, data, i)?;
        let b = &self.blocks[i];
        let def = schema.block(&b.type_name).ok_or(BlockStatus::Unknown)?;
        let codec = Codec { schema, file: self.ctx(), lineage: &def.lineage };
        let mut out = Vec::with_capacity(b.range.len());
        codec
            .encode_fields(&def.fields, &st, 0, None, &Path::Root(&b.type_name), &mut out)
            .map_err(BlockStatus::Error)?;
        Ok(out == data[b.range.clone()])
    }

    /// Rebuild the file from the parsed header, raw blocks and footer.
    pub fn rewrite(&self, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        self.header.write(&mut out);
        for b in &self.blocks {
            out.extend_from_slice(&data[b.range.clone()]);
        }
        self.footer.write(&mut out);
        let end = data.len() - self.trailing;
        out.extend_from_slice(&data[end..]);
        out
    }
}

/// Split blocks by decoding each one, and take the footer at the end of the file.
///
/// The fallback for a file whose block-size table is short (see [`NifFile::parse`]): the
/// bytes after the declared last block belong to the blocks, so their real ends are what
/// each type's fields consume. Every observed footer has one to five roots and nothing
/// follows it (docs/spec-notes/nif.md §2); the split must end exactly where the footer
/// starts.
fn split_by_decoding(data: &[u8], header: &Header, schema: Option<&Schema>, header_len: usize) -> Option<(Vec<RawBlock>, Footer, usize)> {
    let schema = schema?;
    let n = header.num_blocks as usize;
    for roots in 1..=5usize {
        let footer_start = data.len().checked_sub(4 + 4 * roots)?;
        if footer_start < header_len {
            continue;
        }
        let mut fc = Cursor::new(&data[footer_start..]);
        let Ok(footer) = Footer::parse(&mut fc) else { continue };
        if footer.roots.len() != roots || !fc.is_empty() || footer.roots.iter().any(|&r| r < 0 || r as usize >= n) {
            continue;
        }
        let mut c = Cursor::new(data);
        c.pos = header_len;
        let mut blocks = Vec::with_capacity(n);
        let mut ok = true;
        for i in 0..n {
            let type_name = header.block_type_name(i).unwrap_or_default();
            let start = c.pos;
            let mut bc = Cursor::new(&data[start..]);
            if decode_with(schema, header, &type_name, &mut bc).is_err() {
                ok = false;
                break;
            }
            c.pos = start + bc.pos;
            blocks.push(RawBlock { type_name, range: start..c.pos });
        }
        if ok && c.pos == footer_start {
            return Some((blocks, footer, footer_start));
        }
    }
    None
}

enum DecodeFailure {
    Unknown,
    Codec(CodecError),
}

fn decode_with(schema: &Schema, header: &Header, type_name: &str, c: &mut Cursor<'_>) -> Result<Struct, DecodeFailure> {
    let def = schema.block(type_name).filter(|d| !d.is_abstract).ok_or(DecodeFailure::Unknown)?;
    let codec = Codec {
        schema,
        file: FileCtx {
            version: header.version,
            user_version: header.user_version,
            bs_version: header.bs_version(),
            strings: header.strings.as_deref(),
        },
        lineage: &def.lineage,
    };
    codec.decode_fields(&def.fields, c, 0, None, &Path::Root(type_name)).map_err(DecodeFailure::Codec)
}
