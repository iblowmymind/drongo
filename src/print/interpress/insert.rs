//! Files a master takes from the printer (XNSS 048601 §2.5.3):
//! sequenceInsertFile stands for the tokens of another file inside a body,
//! sequenceInsertMaster for another master's block among the pages.  Both
//! are put in place before the skeleton is read, as SDS 14's decomposer
//! does.

use super::{header, op, seq, tokens, Class, Error, Result, Tok, Warning};

/// How deep inserted files may insert others (SDS 14 stops at the same
/// depth).
const MAX_NESTING: usize = 16;
/// The most tokens a master may come to with its files in place.
const MAX_TOKENS: usize = 20_000_000;

/// Finds a file by the name a master gives it, such as `LIB>ILF`.
pub type Files<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// `toks` with every insertion replaced by what it stands for.  A file the
/// printer lacks leaves its place empty with a warning; a master it lacks
/// is a master error.
pub(super) fn expand(toks: Vec<Tok>, files: Files, warnings: &mut Vec<Warning>) -> Result<Vec<Tok>> {
    if !toks.iter().any(|t| matches!(t, Tok::Seq(seq::INSERT_FILE | seq::INSERT_MASTER, _))) {
        return Ok(toks);
    }
    let mut out = Vec::with_capacity(toks.len());
    let mut e = Expansion { files, warnings, out: &mut out, braces: 0, page: 0 };
    e.put(toks, 0)?;
    Ok(out)
}

struct Expansion<'a> {
    files: Files<'a>,
    warnings: &'a mut Vec<Warning>,
    out: &'a mut Vec<Tok>,
    /// How many bodies are open.
    braces: usize,
    /// The page body being read, counted from 1; 0 for a preamble.
    page: usize,
}

impl Expansion<'_> {
    fn put(&mut self, toks: Vec<Tok>, depth: usize) -> Result<()> {
        for t in toks {
            match t {
                Tok::Seq(seq::INSERT_FILE, name) => self.file(&name_text(&name), depth)?,
                Tok::Seq(seq::INSERT_MASTER, name) => self.master(&name_text(&name), depth)?,
                t => {
                    match &t {
                        Tok::Op(op::LBRACE) => {
                            // The body after a BEGIN is a preamble, any
                            // other outermost body a page.
                            if self.braces == 0 && !matches!(self.out.last(), None | Some(Tok::Op(op::BEGIN | op::CONTENTINSTRUCTIONS))) {
                                self.page += 1;
                            }
                            self.braces += 1;
                        }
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

    fn file(&mut self, name: &str, depth: usize) -> Result<()> {
        if self.braces == 0 {
            return Err(Error::Master(format!("file {name} is inserted outside a page")));
        }
        if depth >= MAX_NESTING {
            return Err(Error::Limit("inserted files nested too deeply"));
        }
        let Some(inner) = self.read(name) else {
            let w = Warning { page: self.page, class: Class::AppearanceError, text: format!("file {name} is not on the printer") };
            if self.warnings.len() < super::MAX_WARNINGS && !self.warnings.contains(&w) {
                self.warnings.push(w);
            }
            return Ok(());
        };
        self.put(fragment(inner).map_err(|e| in_file(name, e))?, depth + 1)
    }

    fn master(&mut self, name: &str, depth: usize) -> Result<()> {
        if self.braces != 0 {
            return Err(Error::Master(format!("master {name} is inserted inside a page")));
        }
        if depth >= MAX_NESTING {
            return Err(Error::Limit("inserted files nested too deeply"));
        }
        let Some(inner) = self.read(name) else {
            return Err(Error::Master(format!("master {name} is not on the printer")));
        };
        // Its instructions body, if it has one, is left out.
        let start = inner.iter().position(|t| matches!(t, Tok::Op(op::BEGIN))).ok_or_else(|| in_file(name, Error::Malformed("no block".into())))?;
        self.put(inner.into_iter().skip(start).collect(), depth + 1)
    }

    fn read(&self, name: &str) -> Option<Vec<Tok>> {
        let bytes = (self.files)(name)?;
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

fn name_text(d: &[u8]) -> String {
    super::decode_string(d).unwrap_or_default().into_iter().map(|c| char::from_u32(c as u32).unwrap_or('?')).collect()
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
