//! Printing a master: its skeleton read, its instructions followed, and
//! each page of each copy imaged on the paper it is to have (XNSS 048601
//! §3.1).

use super::insert::{self, Names};
use super::instructions::{self, Contents, Instructions, Placing, Request};
use super::*;
use crate::print::settings::Plex;
use xerox_documents::reading::{self, Line};
use crate::print::Paper;
use std::collections::hash_map::Entry;

/// A frame as a skeleton starts with.
pub(super) fn top_frame() -> Vec<Value> {
    vec![Value::Num(0.0); TOP_FRAME]
}

/// The most copies of one master.
pub const MAX_COPIES: usize = 100;

/// A side of a sheet: the image on it, by its place among those given out,
/// the paper, and whether it shares its sheet with the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub image: usize,
    pub paper: Paper,
    pub plex: Plex,
}

/// What became of a master.
#[derive(Debug)]
pub struct Printed {
    /// The sides of each copy, in order.
    pub copies: Vec<Vec<Side>>,
    pub instructions: Instructions,
    pub warnings: Vec<Warning>,
    /// How many more there were of each class.
    pub unreported: [usize; Class::ALL.len()],
}

/// A page imaged: its dots, its sheet, and the text on it.
pub struct Imaged {
    pub raster: Raster,
    pub medium: Medium,
    pub text: Vec<Line>,
}

/// A master as it is printed: its files in place and its instructions read.
struct Document {
    block: Block,
    instructions: Instructions,
    /// Whether a page may differ from copy to copy.
    copies_differ: bool,
}

/// What is wanted of a master.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Want {
    All,
    /// This page of the first copy, counted from 1 among those it has.
    Page(usize),
    /// Where the first one paints.
    Bounds,
    /// What every page of the first copy says, nothing painted.
    Text,
}

/// Print a master as it and the request ask, giving each image and its sheet
/// to `page` as it is done.
pub fn print(master: &[u8], env: &Environment, request: &Request, page: &mut dyn FnMut(Imaged)) -> Result<Printed> {
    run(master, env, request, Want::All, page)
}

/// One page of the first copy of a master so printed, counted from 1, and
/// how many it has.
pub fn print_page(master: &[u8], env: &Environment, request: &Request, wanted: usize) -> Result<(usize, Option<Raster>, Vec<Warning>)> {
    let mut found = None;
    let printed = run(master, env, request, Want::Page(wanted), &mut |p| found = Some(p.raster))?;
    Ok((printed.copies.first().map_or(0, Vec::len), found, printed.warnings))
}

/// Image each page of a master once on `medium` in `colors`, whatever its
/// instructions say, for a printer without files of its own; `canvas` is how
/// the master holds a color canvas.
pub fn render(master: &[u8], fonts: &FontLibrary, medium: Medium, colors: Colors, canvas: CanvasPixels, page: &mut dyn FnMut(Raster)) -> Result<Vec<Warning>> {
    image(master, &Environment { fonts, medium, colors, canvas, files: &|_| None, values: &|_, _| None }, page)
}

/// Image a master's pages, giving each to `page` as it is done.  What is
/// returned is what the master got wrong and what the printer had to
/// approximate.
pub fn image(master: &[u8], env: &Environment, page: &mut dyn FnMut(Raster)) -> Result<Vec<Warning>> {
    print(master, env, &Request::plain(env.medium.paper()), &mut |p| page(p.raster)).map(|p| p.warnings)
}

/// One page of a master, counted from 1, and how many it has.
pub fn one_page(master: &[u8], env: &Environment, wanted: usize) -> Result<(usize, Option<Raster>, Vec<Warning>)> {
    print_page(master, env, &Request::plain(env.medium.paper()), wanted)
}

/// Where a master's first page paints, in meters from the bottom left
/// corner of its sheet, the sheet's edges cutting nothing off; None if it
/// paints nothing.
pub fn painted(master: &[u8], env: &Environment) -> Result<Option<raster::Bounds>> {
    let mut found = None;
    run(master, env, &Request::plain(env.medium.paper()), Want::Bounds, &mut |p| found = p.raster.bounds())?;
    let k = env.medium.dpi() / METERS_PER_INCH;
    let h = (env.medium.height * k).round();
    Ok(found.map(|b| raster::Bounds { x0: b.x0 / k, y0: (h - b.y1) / k, x1: b.x1 / k, y1: (h - b.y0) / k }))
}

/// Every page of the first copy: its medium and its text.
pub fn texts(master: &[u8], env: &Environment, request: &Request) -> Result<Vec<(Medium, Vec<Line>)>> {
    let mut pages = Vec::new();
    run(master, env, request, Want::Text, &mut |p| pages.push((p.medium, p.text)))?;
    Ok(pages)
}

fn run(master: &[u8], env: &Environment, request: &Request, want: Want, page: &mut dyn FnMut(Imaged)) -> Result<Printed> {
    let mut ip = Interp::new(env.fonts);
    ip.values = Some(env.values);
    ip.colors = env.colors;
    ip.canvas = env.canvas;
    let doc = read(master, env, request, &mut ip)?;
    let copies = doc.instructions.copies.chosen(MAX_COPIES);
    let mut job = Job { ip, instructions: &doc.instructions, want, page, copies: Vec::new(), numbers: &[], from: 0, at: 0, images: 0, done: HashMap::new() };
    if doc.copies_differ {
        for c in copies.chunks(1) {
            job.copies_of(c, &doc.block)?;
        }
    } else {
        job.copies_of(&copies, &doc.block)?;
    }
    let (copies, warnings, unreported) = (job.copies, job.ip.warnings, job.ip.unreported);
    Ok(Printed { copies, instructions: doc.instructions, warnings, unreported })
}

/// Read a master's skeleton: its instructions first, which say what files
/// go by, then the files, then the rest.
fn read(master: &[u8], env: &Environment, request: &Request, ip: &mut Interp) -> Result<Document> {
    let mut toks = tokens(master)?.into_iter().peekable();
    let mut said = Rc::new(Vector { lower: 0, items: Vec::new() });
    if matches!(toks.peek(), Some(Tok::Op(op::LBRACE))) {
        let names = Names { files: env.files, mapping: &[], of_content: &|_| Vec::new() };
        let body = Parser::new(insert::expand(insert::node(&mut toks), &names)?).body(0)?;
        said = instructions::evaluate(ip, &body, &top_frame(), Some(request.vector()))?;
    }
    let mut wrong = Vec::new();
    let instructions = Instructions::of(&said, request, &mut wrong);
    wrong.into_iter().for_each(|why| ip.report(Class::MasterWarning, Code::Value, why));
    let of_content = |toks: Vec<Tok>| {
        // Told again, with the content's frame, when it is printed.
        let lib = FontLibrary::default();
        let body = Parser::new(toks).body(0);
        body.and_then(|b| instructions::evaluate(&mut Interp::new(&lib), &b, &top_frame(), None)).map(|v| instructions::content_mapping(&v)).unwrap_or_default()
    };
    let names = Names { files: env.files, mapping: &instructions.mapping, of_content: &of_content };
    let toks = insert::expand(toks.collect(), &names)?;
    let copies_differ = toks.iter().any(|t| matches!(t, Tok::Op(op::IFCOPY)));
    Ok(Document { block: Parser::new(toks).block(0)?, instructions, copies_differ })
}

/// What tells one image of a master from another: the page, the copy if
/// copies differ, the paper and whether it is moved as a back.
type Image = (usize, usize, (u32, u32), bool);

struct Job<'a, 'e> {
    ip: Interp<'e>,
    instructions: &'a Instructions,
    want: Want,
    page: &'a mut dyn FnMut(Imaged),
    copies: Vec<Vec<Side>>,
    /// The copies being made together, and where they start in `copies`.
    numbers: &'a [usize],
    from: usize,
    /// The page they are at, counted from 1.
    at: usize,
    images: usize,
    done: HashMap<Image, usize>,
}

impl<'a> Job<'a, '_> {
    fn copies_of(&mut self, numbers: &'a [usize], block: &Block) -> Result<()> {
        let Some(&first) = numbers.first() else { return Ok(()) };
        if self.want != Want::All && !self.copies.is_empty() {
            return Ok(());
        }
        let name = self.instructions.copy_names.get(first).cloned().unwrap_or_else(|| "null".into());
        self.ip.copy = (first, Value::Id(name));
        self.numbers = numbers;
        self.from = self.copies.len();
        self.at = 0;
        self.copies.resize(self.from + numbers.len(), Vec::new());
        self.block(block, top_frame(), &Contents::default())
    }

    fn block(&mut self, b: &Block, initial: Vec<Value>, contents: &Contents) -> Result<()> {
        self.ip.at = 0;
        self.ip.part = Part::Preamble;
        let mut frame = initial.clone();
        if !self.ip.guarded(|ip| ip.preamble(&b.preamble, &mut frame))? {
            // What it set in its frame is lost with it.
            frame = initial;
        }
        for n in &b.nodes {
            let own = match &n.instructions {
                Some(body) => {
                    self.ip.at = self.at + 1;
                    let v = instructions::evaluate(&mut self.ip, body, &frame, None)?;
                    let mut wrong = Vec::new();
                    let own = contents.with(&v, &mut wrong);
                    wrong.into_iter().for_each(|why| self.ip.report(Class::MasterWarning, Code::Value, why));
                    Some(own)
                }
                None => None,
            };
            let contents = own.as_ref().unwrap_or(contents);
            match &n.content {
                Content::Block(inner) => self.block(inner, frame.clone(), contents)?,
                Content::Page(body) => self.page(body, &frame, contents)?,
            }
        }
        Ok(())
    }

    fn page(&mut self, body: &Body, frame: &[Value], contents: &Contents) -> Result<()> {
        self.at += 1;
        if self.at > MAX_PAGES {
            return Err(Error::Limit("pages"));
        }
        self.ip.at = self.at;
        for (i, &copy) in self.numbers.iter().enumerate() {
            let mut wrong = Vec::new();
            let placing = self.instructions.placing(contents, copy, self.at, &mut wrong);
            wrong.into_iter().for_each(|(class, code, why)| self.ip.report(class, code, why));
            let Some(p) = placing else { continue };
            let wanted = match self.want {
                Want::All => true,
                Want::Page(n) => i == 0 && self.copies[self.from].len() + 1 == n,
                Want::Text => i == 0,
                Want::Bounds => i == 0 && self.copies[self.from].is_empty(),
            };
            let image = if wanted { self.image(body, frame, p)? } else { 0 };
            self.copies[self.from + i].push(Side { image, paper: p.paper, plex: p.plex });
        }
        Ok(())
    }

    /// Image a page, unless it is done already.
    fn image(&mut self, body: &Body, frame: &[Value], p: Placing) -> Result<usize> {
        let (dx, dy) = self.instructions.shift;
        let back = self.at.is_multiple_of(2);
        // Away from the edge the sheets are bound at: the left, or, turned
        // over at the short edge, the top.
        let shift = match p.plex {
            Plex::Simplex => (dx, -dy),
            Plex::Duplex => (if back { -dx } else { dx }, 0.0),
            Plex::TumbleDuplex => (0.0, if back { dy } else { -dy }),
        };
        let key = (self.at, self.from, (p.paper.width.to_bits(), p.paper.height.to_bits()), p.plex != Plex::Simplex && back);
        let next = self.images;
        let Entry::Vacant(new) = self.done.entry(key) else { return Ok(self.done[&key]) };
        if next >= MAX_PAGES {
            return Err(Error::Limit("pages"));
        }
        new.insert(next);
        self.images += 1;
        let ip = &mut self.ip;
        let medium = Medium::from(p.paper);
        let k = medium.dpi() / METERS_PER_INCH;
        let (w, h) = ((medium.width * k).round() as usize, (medium.height * k).round() as usize);
        let measuring = match self.want {
            Want::Bounds | Want::Text => true,
            Want::All | Want::Page(_) => false,
        };
        ip.page = Some(if measuring { Raster::measuring() } else { Raster::new(w, h, ip.colors) });
        ip.part = Part::Page;
        ip.marks.clear();
        let start = ip.st.clone();
        ip.st.t = Tf::translate(shift.0, shift.1).then(&Tf { a: k, b: 0.0, c: 0.0, d: 0.0, e: -k, f: h as f64 });
        ip.st.medium = (medium.width, medium.height);
        ip.st.field = (0.0, 0.0, medium.width, medium.height);
        ip.st.clip = if self.want == Want::Bounds { Clip::NONE } else { Clip::page(w, h) };
        let r = protected(ip, body, &mut frame.to_vec());
        ip.st = start;
        if let Some(raster) = ip.page.take() {
            let text = reading::lines(&std::mem::take(&mut ip.marks), (w as f64, h as f64), medium.dpi());
            (self.page)(Imaged { raster, medium, text });
        }
        r.map(|_| next)
    }
}

/// Execute a skeleton's body with DOSAVEALL, the stack below it protected:
/// whether it came to its end.
fn protected(ip: &mut Interp, b: &Body, frame: &mut [Value]) -> Result<bool> {
    ip.guarded(|ip| ip.saved(Save::All, |ip| ip.run(b, frame)))
}

#[cfg(test)]
mod tests;
