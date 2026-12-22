//! Files a master takes from the printer (XNSS 048601 §2.5.3):
//! sequenceInsertFile stands for the tokens of another file inside a body,
//! sequenceInsertMaster for another master's block among the pages.  Both
//! are put in place before the skeleton is read, as SDS 14's decomposer
//! does, by the names the printing instructions map theirs to.

use super::{header, op, seq, tokens, Code, Error, Result, Tok};
use std::iter::Peekable;

/// How deep inserted files may insert others (SDS 14 stops at the same
/// depth).
const MAX_NESTING: usize = 16;
/// How deep contents with instructions of their own may lie in others.
const MAX_CONTENTS: usize = 64;
/// The most tokens a master may come to with its files in place.
const MAX_TOKENS: usize = 20_000_000;

/// Finds a file by the name a master gives it, such as `LIB>ILF`.
pub type Files<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// A name a master gives, and the one to use instead (insertFileMapping).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mapping {
    pub given: Vec<u8>,
    pub actual: Vec<u8>,
}

/// Where the files are, and what their names become.
pub(super) struct Names<'a> {
    pub files: Files<'a>,
    /// The instructions body's.
    pub mapping: &'a [Mapping],
    /// A content instructions body's, told from its tokens.
    pub of_content: &'a dyn Fn(Vec<Tok>) -> Vec<Mapping>,
}

/// `toks` with every insertion replaced by what it stands for.  A file the
/// printer lacks is a master error where it would have been; a master it
/// lacks ends the printing.
pub(super) fn expand(toks: Vec<Tok>, names: &Names) -> Result<Vec<Tok>> {
    if !toks.iter().any(|t| matches!(t, Tok::Seq(seq::INSERT_FILE | seq::INSERT_MASTER, _))) {
        return Ok(toks);
    }
    let mut e = Expansion { names, contents: Vec::new(), out: Vec::with_capacity(toks.len()), braces: 0 };
    e.put(toks, 0)?;
    Ok(e.out)
}

struct Expansion<'a> {
    names: &'a Names<'a>,
    /// The mappings of the contents being read, the innermost last.
    contents: Vec<Vec<Mapping>>,
    out: Vec<Tok>,
    /// How many bodies are open.
    braces: usize,
}

impl Expansion<'_> {
    fn put(&mut self, toks: Vec<Tok>, depth: usize) -> Result<()> {
        let mut toks = toks.into_iter().peekable();
        while let Some(t) = toks.next() {
            match t {
                Tok::Seq(seq::INSERT_FILE, name) => self.file(&self.actual(name), depth)?,
                Tok::Seq(seq::INSERT_MASTER, name) => self.master(&self.actual(name), depth)?,
                Tok::Op(op::CONTENTINSTRUCTIONS) if self.braces == 0 => {
                    if self.contents.len() >= MAX_CONTENTS {
                        return Err(Error::Limit("contents nested too deeply"));
                    }
                    let instructions = node(&mut toks);
                    self.out.push(t);
                    self.out.extend(instructions.iter().cloned());
                    self.contents.push((self.names.of_content)(instructions));
                    self.put(node(&mut toks), depth)?;
                    self.contents.pop();
                }
                t => {
                    match &t {
                        Tok::Op(op::LBRACE) => self.braces += 1,
                        Tok::Op(op::RBRACE) => self.braces = self.braces.saturating_sub(1),
                        _ => {}
                    }
                    if self.out.len() >= MAX_TOKENS {
                        return Err(Error::Limit("inserted files"));
                    }
                    self.out.push(t);
                }
            }
        }
        Ok(())
    }

    /// The name a file goes by, by way of every content it is in, the
    /// innermost first, and then of the whole master.
    fn actual(&self, name: Vec<u8>) -> String {
        let maps = self.contents.iter().rev().map(Vec::as_slice).chain([self.names.mapping]);
        let name = maps.fold(name, |name, map| match map.iter().find(|m| m.given == name) {
            Some(m) => m.actual.clone(),
            None => name,
        });
        super::decode_string(&name).unwrap_or_default().into_iter().map(|c| char::from_u32(c as u32).unwrap_or('?')).collect()
    }

    fn file(&mut self, name: &str, depth: usize) -> Result<()> {
        if self.braces == 0 {
            return Err(Error::Master(Code::File, format!("file {name} is inserted outside a page")));
        }
        if depth >= MAX_NESTING {
            return Err(Error::Limit("inserted files nested too deeply"));
        }
        let Some(inner) = self.read(name) else {
            self.out.push(Tok::Missing(name.into()));
            return Ok(());
        };
        self.put(fragment(inner).map_err(|e| in_file(name, e))?, depth + 1)
    }

    fn master(&mut self, name: &str, depth: usize) -> Result<()> {
        if self.braces != 0 {
            return Err(Error::Master(Code::File, format!("master {name} is inserted inside a page")));
        }
        if depth >= MAX_NESTING {
            return Err(Error::Limit("inserted files nested too deeply"));
        }
        let Some(inner) = self.read(name) else {
            return Err(Error::Master(Code::File, format!("master {name} is not on the printer")));
        };
        // Its instructions body, if it has one, is left out.
        let start = inner.iter().position(|t| matches!(t, Tok::Op(op::BEGIN))).ok_or_else(|| in_file(name, Error::Malformed("no block".into())))?;
        self.put(inner.into_iter().skip(start).collect(), depth + 1)
    }

    fn read(&self, name: &str) -> Option<Vec<Tok>> {
        let bytes = (self.names.files)(name)?;
        header(&bytes)?;
        tokens(&bytes).ok()
    }
}

fn in_file(name: &str, e: Error) -> Error {
    match e {
        Error::Malformed(why) => Error::Malformed(format!("file {name}: {why}")),
        e => e,
    }
}

/// The next body, block or inserted master, whole, or what is left of one
/// that does not end.
pub(super) fn node(toks: &mut Peekable<impl Iterator<Item = Tok>>) -> Vec<Tok> {
    let (open, close) = match toks.peek() {
        Some(Tok::Op(op::LBRACE)) => (op::LBRACE, op::RBRACE),
        Some(Tok::Op(op::BEGIN)) => (op::BEGIN, op::END),
        _ => return toks.next().into_iter().collect(),
    };
    let mut out = Vec::new();
    let mut depth = 0usize;
    for t in toks.by_ref() {
        match t {
            Tok::Op(o) if o == open => depth += 1,
            Tok::Op(o) if o == close => depth -= 1,
            _ => {}
        }
        out.push(t);
        if depth == 0 {
            break;
        }
    }
    out
}

/// What a file stands for inside a body: the tokens from its first BEGIN
/// to its END.  A whole master (its BEGIN followed by a preamble) stands
/// for its preamble and first page, run together as DOSAVESIMPLEBODY.
fn fragment(toks: Vec<Tok>) -> Result<Vec<Tok>> {
    let mut rest = toks.into_iter().skip_while(|t| !matches!(t, Tok::Op(op::BEGIN)));
    if rest.next().is_none() {
        return Err(Error::Malformed("no BEGIN".into()));
    }
    let (mut inner, mut depth, mut ended) = (Vec::new(), 0usize, false);
    for t in rest {
        match t {
            Tok::Op(op::BEGIN) => depth += 1,
            Tok::Op(op::END) if depth == 0 => {
                ended = true;
                break;
            }
            Tok::Op(op::END) => depth -= 1,
            _ => {}
        }
        inner.push(t);
    }
    if !ended {
        return Err(Error::Malformed("BEGIN without its END".into()));
    }
    if !matches!(inner.first(), Some(Tok::Op(op::LBRACE))) {
        return balanced(inner);
    }
    let mut toks = inner.into_iter();
    let (preamble, page) = (body(&mut toks)?, body(&mut toks)?);
    let mut out = vec![Tok::Op(op::DOSAVESIMPLEBODY), Tok::Op(op::LBRACE)];
    out.extend(preamble);
    out.extend(page);
    out.push(Tok::Op(op::RBRACE));
    Ok(out)
}

/// The next body's tokens, less its braces.
fn body(toks: &mut impl Iterator<Item = Tok>) -> Result<Vec<Tok>> {
    let mut toks = toks.skip_while(|t| !matches!(t, Tok::Op(op::LBRACE)));
    toks.next();
    let (mut out, mut depth) = (Vec::new(), 0usize);
    for t in toks {
        match t {
            Tok::Op(op::LBRACE) => depth += 1,
            Tok::Op(op::RBRACE) if depth == 0 => return Ok(out),
            Tok::Op(op::RBRACE) => depth -= 1,
            _ => {}
        }
        out.push(t);
    }
    Err(Error::Malformed("body without its end".into()))
}

/// Tokens that close every body they open and no other: a file may not
/// end the page it is put in.
fn balanced(toks: Vec<Tok>) -> Result<Vec<Tok>> {
    let mut depth = 0usize;
    for t in &toks {
        match t {
            Tok::Op(op::LBRACE) => depth += 1,
            Tok::Op(op::RBRACE) => depth = depth.checked_sub(1).ok_or_else(|| Error::Malformed("a body ends that did not begin".into()))?,
            _ => {}
        }
    }
    if depth == 0 { Ok(toks) } else { Err(Error::Malformed("body without its end".into())) }
}
