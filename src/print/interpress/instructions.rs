//! Printing instructions (XNSS 048601 §3.3 and Appendix E): what a master's
//! instructions body asks of its printing, what the request asks, and which
//! of the two holds.
//!
//! The standard's master error for an instruction of the wrong type is a
//! master warning here and the default is taken, as SDS 14's decomposer
//! has it.  Instructions a printer does not know are passed over.

use super::insert::Mapping;
use super::{kind, prop, vector, Body, Class, Code, Interp, Item, Part, Result, Save, Value, Vector};
use crate::print::settings::{Detail, Plex};
use crate::print::Paper;
use crate::xns::xchar;
use std::rc::Rc;

/// "Every copy", "every page", as the standard writes it.
const EVERY: u64 = 10_000_000;
/// How far a sheet may be from the size a master gives it, in millimeters.
const NEAR: f32 = 3.0;

/// What the request asks of the printing (the external instructions), and
/// what the printer has.
#[derive(Clone, Debug)]
pub struct Request {
    pub copies: Option<u32>,
    /// The first and last page, counted from 1.
    pub pages: Option<(u16, u16)>,
    pub plex: Option<Plex>,
    pub paper: Option<Paper>,
    /// The sides the printer prints on when nothing else says.
    pub own_plex: Plex,
    /// The papers it holds, the one it prints on by default first.
    pub papers: Vec<Paper>,
}

impl Request {
    /// A request that asks nothing, of a printer with one paper.
    pub fn plain(paper: Paper) -> Request {
        Request { copies: None, pages: None, plex: None, paper: None, own_plex: Plex::Simplex, papers: vec![paper] }
    }

    /// The external instructions, as SDS 14's `NSPrintImpl.Print` puts them
    /// on a job.
    pub(super) fn vector(&self) -> Rc<Vector> {
        let mut items = Vec::new();
        let mut put = |name: &str, v: Value| items.extend([id(name), v]);
        if let Some(n) = self.copies {
            put("copyselect", numbers(&[u64::from(n), 1]));
        }
        if let Some((first, last)) = self.pages {
            let first = u64::from(first.max(1));
            let some = (u64::from(last) + 1).saturating_sub(first);
            put("pageselect", vector(vec![number(EVERY), numbers(&[first - 1, 0, some, 1, EVERY, 0])]));
        }
        if let Some(p) = self.plex {
            put("plex", id(plex_name(p)));
        }
        if let Some(p) = self.paper {
            let meters = |points: f32| Value::Num(f64::from(points) / 72.0 * 0.0254);
            let name = vector(vec![id("xerox"), id(&spelled(&p.code()))]);
            put("media", vector(vec![vector(vec![id("mediumname"), name, id("mediumxsize"), meters(p.width), id("mediumysize"), meters(p.height)])]));
        }
        Rc::new(Vector { lower: 0, items })
    }
}

fn id(s: &str) -> Value {
    Value::Id(s.into())
}

fn number(n: u64) -> Value {
    Value::Num(n as f64)
}

fn numbers(n: &[u64]) -> Value {
    vector(n.iter().copied().map(number).collect())
}

fn plex_name(p: Plex) -> &'static str {
    match p {
        Plex::Simplex => "simplex",
        Plex::Duplex => "duplex",
        Plex::TumbleDuplex => "tumbleduplex",
    }
}

/// A vector of values, each with how many times it comes (§3.3.2).
#[derive(Clone, Debug, PartialEq)]
pub struct Run<T>(Vec<(u64, T)>);

impl<T> Run<T> {
    fn every(v: T) -> Run<T> {
        Run(vec![(EVERY, v)])
    }

    /// The `i`th value, counted from 1.
    pub fn get(&self, i: usize) -> Option<&T> {
        let mut left = i as u64;
        self.0.iter().find_map(|(n, v)| {
            if left <= *n && left > 0 {
                return Some(v);
            }
            left = left.checked_sub(*n)?;
            None
        })
    }

    fn of(v: &Value, each: impl Fn(&Value) -> Option<T>) -> Option<Run<T>> {
        let Value::Vec(v) = v else { return None };
        if v.lower != 0 || !v.items.len().is_multiple_of(2) {
            return None;
        }
        v.items.chunks(2).map(|p| Some((cardinal(&p[0])?, each(&p[1])?))).collect::<Option<Vec<_>>>().map(Run)
    }
}

impl Run<bool> {
    /// The places that are set, counted from 1, the first `most` of them.
    pub fn chosen(&self, most: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut before = 0u64;
        for (n, set) in &self.0 {
            let here = (*n).min((most - out.len()) as u64);
            if *set {
                out.extend((1..=here).map(|i| (before + i) as usize));
            }
            before = before.saturating_add(*n);
        }
        out
    }
}

fn cardinal(v: &Value) -> Option<u64> {
    match v {
        Value::Num(n) if *n >= 0.0 && n.fract() == 0.0 && *n <= f64::from(u32::MAX) => Some(*n as u64),
        _ => None,
    }
}

fn flag(v: &Value) -> Option<bool> {
    cardinal(v).map(|n| n != 0)
}

fn index(v: &Value) -> Option<usize> {
    cardinal(v).map(|n| n as usize)
}

fn real(v: &Value) -> Option<f64> {
    if let Value::Num(n) = v { Some(*n) } else { None }
}

/// How far an image is moved: from the binding, never towards it.
fn shift(v: &Value) -> Option<f64> {
    real(v).filter(|s| *s >= 0.0)
}

/// A name of one identifier, or a universal one's parts.
fn names(v: &Value) -> Option<Vec<String>> {
    let one = |v: &Value| if let Value::Id(s) = v { Some(s.to_string()) } else { None };
    match v {
        Value::Vec(v) if !v.items.is_empty() => v.items.iter().map(one).collect(),
        v => one(v).map(|s| vec![s]),
    }
}

fn plex(v: &Value) -> Option<Plex> {
    let Value::Id(name) = v else { return None };
    Plex::ALL.into_iter().find(|p| plex_name(*p) == &**name)
}

/// A vector of character codes, as Drongo keeps strings.
fn text(v: &Value) -> Option<String> {
    let Value::Vec(v) = v else { return None };
    v.items.iter().map(|c| u16::try_from(cardinal(c)?).ok()).collect::<Option<Vec<u16>>>().map(xchar::text)
}

fn bytes(v: &Value) -> Option<Vec<u8>> {
    let Value::Vec(v) = v else { return None };
    v.items.iter().map(|b| cardinal(b).map(|b| b as u8)).collect()
}

/// insertFileMapping, and 2.1's insertFileUses, whose vectors of numbers
/// only name the files used.
fn mappings(v: &Value) -> Option<Vec<Mapping>> {
    let Value::Vec(v) = v else { return None };
    v.items
        .iter()
        .filter(|m| bytes(m).is_none_or(|b| b.is_empty()))
        .map(|m| match m {
            Value::Vec(pair) if pair.items.len() == 2 => Some(Mapping { given: bytes(&pair.items[0])?, actual: bytes(&pair.items[1])? }),
            _ => None,
        })
        .collect()
}

/// A medium as a master describes it.
#[derive(Clone, Debug, PartialEq)]
struct Medium {
    name: Vec<String>,
    /// Its width and height, in millimeters.
    size: Option<(f32, f32)>,
}

/// A medium's description: a property vector, or 2.1's name, width and
/// height in turn.
fn medium(v: &Value) -> Option<Medium> {
    let Value::Vec(v) = v else { return None };
    let (name, x, y) = match v.items.as_slice() {
        [name, x, y] => (Some(name.clone()), Some(x.clone()), Some(y.clone())),
        items if items.len().is_multiple_of(2) => (prop(v, &id("mediumname")).or_else(|| prop(v, &id("name"))), prop(v, &id("mediumxsize")), prop(v, &id("mediumysize"))),
        _ => return None,
    };
    let millimeters = |v: Option<Value>| v.as_ref().and_then(real).map(|m| (m * 1000.0) as f32);
    let name = match name {
        Some(n) => names(&n)?,
        None => vec!["defaultmedium".into()],
    };
    Some(Medium { name, size: millimeters(x).zip(millimeters(y)) })
}

/// A paper's name as an identifier can spell it: "usletter", "isob4".  The
/// names other Xerox printers give Letter and Legal are the same paper to
/// SDS 14's.
fn spelled(name: &str) -> String {
    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect();
    match plain.as_str() {
        "letter" | "officeletter" | "4020letterwhite" => "usletter".into(),
        "legal" | "officelegal" | "4020legalwhite" => "uslegal".into(),
        _ => plain,
    }
}

impl Medium {
    fn is_default(&self) -> bool {
        matches!(self.name.as_slice(), [n] if n == "defaultmedium" || n == "default")
    }

    /// The one of `held` it is, the first being the default.
    fn paper(&self, held: &[Paper]) -> Option<Paper> {
        if self.is_default() {
            return held.first().copied();
        }
        let near = |p: &Paper, (w, h): (f32, f32)| {
            let (pw, ph) = p.millimeters();
            (pw - w).abs() <= NEAR && (ph - h).abs() <= NEAR
        };
        let last = self.name.last().map_or(String::new(), |n| spelled(n));
        let known = Paper::KNOWN.iter().find(|p| spelled(p.name) == last).map(Paper::millimeters);
        let size = self.size.or(known)?;
        held.iter().find(|p| near(p, size)).copied()
    }
}

/// What a break page is to look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakPage {
    None,
    Said(Detail),
}

/// What a master says of itself, for its break page and the operator.
/// What it does not say is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub name: String,
    pub creator: String,
    pub comment: String,
    pub created: String,
    pub start_message: String,
    pub end_message: String,
}

/// The instructions a whole master is printed by.
#[derive(Clone, Debug)]
pub struct Instructions {
    pub about: About,
    pub break_page: Option<BreakPage>,
    pub(super) mapping: Vec<Mapping>,
    pub(super) copies: Run<bool>,
    pub(super) copy_names: Run<Rc<str>>,
    /// How far each image is moved, in meters.
    pub(super) shift: (f64, f64),
    media: Vec<Medium>,
    media_lower: i64,
    plex: Plex,
    media_select: Run<Run<usize>>,
    on_simplex: Run<bool>,
    pages: Run<Run<bool>>,
    /// What the request selects itself, whatever the master says.
    asked_pages: Option<Run<Run<bool>>>,
    /// Whether the request says which sides: a content does not change it.
    plex_asked: bool,
    papers: Vec<Paper>,
}

/// The instructions given with a content, which hold for it and what is in
/// it (§3.3.4).
#[derive(Clone, Debug, Default)]
pub(super) struct Contents {
    pages: Option<Run<bool>>,
    plex: Option<Plex>,
    medium: Option<usize>,
    on_simplex: Option<bool>,
}

/// How one page of one copy is printed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placing {
    pub paper: Paper,
    pub plex: Plex,
}

/// Reads instructions, keeping what is wrong with them.
struct Reader<'a> {
    wrong: &'a mut Vec<String>,
}

impl Reader<'_> {
    fn read<T>(&mut self, name: &str, v: Option<Value>, of: impl Fn(&Value) -> Option<T>) -> Option<T> {
        let v = v?;
        let read = of(&v);
        if read.is_none() {
            self.wrong.push(format!("the printing instruction {name} is not what it should be: {}", kind(&v)));
        }
        read
    }

    /// What `get` has under `name`, `default` if it is of the wrong kind.
    fn given<T>(&mut self, name: &str, get: impl Fn(&str) -> Option<Value>, of: impl Fn(&Value) -> Option<T>, default: T) -> Option<T> {
        let v = get(name)?;
        self.read(name, Some(v), of).or(Some(default))
    }
}

impl Instructions {
    /// What holds of what the `master` says and the request asks
    /// (*ADDINSTRUCTIONDEFAULTS).
    pub(super) fn of(master: &Vector, request: &Request, wrong: &mut Vec<String>) -> Instructions {
        let asked = request.vector();
        let mut r = Reader { wrong };
        let theirs = |name: &str| prop(master, &id(name));
        // The request's comes first, except where the standard says so.
        let first = |name: &str| prop(&asked, &id(name)).or_else(|| theirs(name));
        let selection = |v: &Value| Run::of(v, |v| Run::of(v, flag));
        let mapping = r.read("insertFileMapping", theirs("insertfilemapping"), mappings).or_else(|| r.read("insertFileUses", theirs("insertfileuses"), mappings));
        let media = r.read("media", first("media"), |v| match v {
            Value::Vec(v) if !v.items.is_empty() => Some((v.lower, v.items.iter().map(medium).collect::<Option<Vec<_>>>()?)),
            _ => None,
        });
        let (media_lower, media) = media.unwrap_or_else(|| (0, vec![Medium { name: vec!["default".into()], size: None }]));
        let break_page = r.read("breakPageType", theirs("breakpagetype"), names).and_then(|n| match n.last()?.as_str() {
            "none" => Some(BreakPage::None),
            s => Detail::parse(s).map(BreakPage::Said),
        });
        if r.read("finishing", theirs("finishing"), names).is_some_and(|n| n.last().is_some_and(|n| n == "cornerstaple")) {
            r.wrong.push("the document asks to be stapled, which the printer does not do".into());
        }
        let mut said = |name: &str| r.read(name, theirs(&name.to_ascii_lowercase()), text).unwrap_or_default();
        let about = About {
            name: said("docName"),
            creator: said("docCreator"),
            comment: said("docComment"),
            created: said("docCreationDate"),
            start_message: said("docStartMessage"),
            end_message: said("docEndMessage"),
        };
        Instructions {
            about,
            break_page,
            mapping: mapping.unwrap_or_default(),
            copies: r.read("copySelect", first("copyselect"), |v| Run::of(v, flag)).unwrap_or(Run(vec![(1, true)])),
            copy_names: r.read("copyName", theirs("copyname"), |v| Run::of(v, |v| if let Value::Id(s) = v { Some(s.clone()) } else { None })).unwrap_or(Run::every("null".into())),
            shift: (
                r.read("xImageShift", theirs("ximageshift"), shift).unwrap_or(0.0),
                r.read("yImageShift", theirs("yimageshift"), shift).unwrap_or(0.0),
            ),
            media,
            media_lower,
            plex: r.read("plex", first("plex"), plex).unwrap_or(request.own_plex),
            // 3.0 names the second medium here and gives one: 2.1's first is
            // meant, as SDS 14 has it.
            media_select: r.read("mediaSelect", theirs("mediaselect"), |v| Run::of(v, |v| Run::of(v, index))).unwrap_or(Run::every(Run::every(0))),
            on_simplex: r.read("onSimplex", theirs("onsimplex"), |v| Run::of(v, flag)).unwrap_or(Run::every(true)),
            pages: r.read("pageSelect", theirs("pageselect"), selection).unwrap_or(Run::every(Run::every(true))),
            asked_pages: prop(&asked, &id("pageselect")).as_ref().and_then(selection),
            plex_asked: request.plex.is_some(),
            papers: request.papers.clone(),
        }
    }

    /// How page `page` of copy `copy` is printed, both counted from 1, if
    /// it is.
    pub(super) fn placing(&self, contents: &Contents, copy: usize, page: usize, wrong: &mut Vec<(Class, Code, String)>) -> Option<Placing> {
        let mut short = |name: &str| wrong.push((Class::MasterError, Code::Value, format!("the printing instruction {name} says nothing of copy {copy}, page {page}")));
        let plex = contents.plex.filter(|_| !self.plex_asked).unwrap_or(self.plex);
        if plex == Plex::Simplex {
            let on = contents.on_simplex.or_else(|| self.on_simplex.get(page).copied());
            if !on.unwrap_or_else(|| { short("onSimplex"); false }) {
                return None;
            }
        }
        let selected = match &contents.pages {
            Some(r) => r.get(copy).copied(),
            None => self.pages.get(copy).and_then(|r| r.get(page)).copied(),
        };
        if !selected.unwrap_or_else(|| { short("pageSelect"); false }) {
            return None;
        }
        if self.asked_pages.as_ref().is_some_and(|r| !r.get(copy).and_then(|r| r.get(page)).copied().unwrap_or(false)) {
            return None;
        }
        let Some(i) = contents.medium.or_else(|| self.media_select.get(copy)?.get(page).copied()) else {
            short("mediaSelect");
            return None;
        };
        let medium = usize::try_from(i as i64 - self.media_lower).ok().and_then(|i| self.media.get(i)).unwrap_or_else(|| {
            wrong.push((Class::AppearanceError, Code::Value, format!("there is no medium {i}: printed on the first")));
            &self.media[0]
        });
        let paper = medium.paper(&self.papers).unwrap_or_else(|| {
            wrong.push((Class::AppearanceWarning, Code::Image, format!("the printer has no {}: printed on its own paper", medium.name.join("/"))));
            self.papers.first().copied().unwrap_or(Paper::LETTER)
        });
        Some(Placing { paper, plex })
    }
}

impl Contents {
    /// These with those of a content inside (*MERGECONTENTINSTRUCTIONS).
    /// The inner pages and sides come first, but the outer medium and
    /// onSimplex, as SDS 14 has it against the standard's text.  One of the
    /// wrong kind is its default, not what is outside.
    pub(super) fn with(&self, v: &Vector, wrong: &mut Vec<String>) -> Contents {
        let mut r = Reader { wrong };
        let get = |name: &str| prop(v, &id(&name.to_ascii_lowercase()));
        Contents {
            pages: r.given("contentPageSelect", get, |v| Run::of(v, flag), Run::every(true)).or_else(|| self.pages.clone()),
            plex: r.given("contentPlex", get, plex, Plex::Simplex).or(self.plex),
            medium: self.medium.or_else(|| r.given("pageMediaSelect", get, index, 0)),
            on_simplex: self.on_simplex.or_else(|| r.given("pageOnSimplex", get, flag, true)),
        }
    }
}

/// The names a content's instructions map files to.
pub(super) fn content_mapping(v: &Vector) -> Vec<Mapping> {
    prop(v, &id("contentinsertfilemapping")).as_ref().and_then(mappings).unwrap_or_default()
}

/// Execute an instructions body over the instructions given from outside
/// and merge what it leaves; nothing if it goes wrong.
pub(super) fn evaluate(ip: &mut Interp, body: &Body, frame: &[Value], outside: Option<Rc<Vector>>) -> Result<Rc<Vector>> {
    let part = std::mem::replace(&mut ip.part, Part::Instructions);
    let mut left = None;
    let r = ip.guarded(|ip| {
        if let Some(v) = outside {
            ip.push(Value::Vec(v))?;
        }
        ip.saved(Save::All, |ip| ip.run(body, &mut frame.to_vec()))?;
        let mut merged: Vec<Value> = Vec::new();
        // The topmost holds over those under it.
        while matches!(ip.stack.last(), Some(Item::V(_))) {
            merged.extend(ip.properties()?.items.iter().cloned());
        }
        left = Some(merged);
        Ok(())
    });
    ip.part = part;
    r?;
    Ok(Rc::new(Vector { lower: 0, items: left.unwrap_or_default() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held() -> [Paper; 3] {
        [Paper::LETTER, Paper::LEGAL, Paper::A4]
    }

    #[test]
    fn a_run_gives_each_value_as_often_as_it_says() {
        let run = Run::of(&numbers(&[2, 1, 3, 0, 1, 1]), flag).unwrap();
        assert_eq!((0..8).map(|i| run.get(i).copied()).collect::<Vec<_>>(), [None, Some(true), Some(true), Some(false), Some(false), Some(false), Some(true), None]);
        assert_eq!((run.chosen(100), run.chosen(2)), (vec![1, 2, 6], vec![1, 2]));
        assert_eq!(Run::of(&numbers(&[4_000_000_000, 1]), flag).unwrap().chosen(3), [1, 2, 3]);
        assert!(Run::of(&numbers(&[1, 1, 1]), flag).is_none(), "an odd one");
    }

    #[test]
    fn a_medium_is_found_by_any_of_its_names_or_its_size_and_2_1_describes_it_in_turn() {
        let paper = |v| medium(&v).unwrap().paper(&held()).map(|p| p.name);
        let named = |name: Value| vector(vec![id("mediumname"), name]);
        assert_eq!(paper(named(id("defaultmedium"))), Some("Letter"));
        assert_eq!(paper(named(vector(vec![id("xerox"), id("uslegal")]))), Some("Legal"));
        assert_eq!(paper(named(id("a3"))), None);
        for (other, held) in [("officeLetter", "Letter"), ("4020letterwhite", "Letter"), ("officeLegal", "Legal"), ("4020legalwhite", "Legal")] {
            assert_eq!(paper(named(vector(vec![id("xerox"), id(other)]))), Some(held), "{other}");
        }
        let old = |name: &str, x, y| vector(vec![vector(vec![id("xerox"), id(name)]), Value::Num(x), Value::Num(y)]);
        assert_eq!(paper(old("invoice", 0.21, 0.297)), Some("A4"));
        assert_eq!(paper(vector(vec![id("default"), Value::Num(0.2159), Value::Num(0.2794)])), Some("Letter"));
    }

    #[test]
    fn pages_to_print_choose_a_range_counted_from_one_and_clipped_to_the_master() {
        let of = |pages| {
            let i = Instructions::of(&Vector { lower: 0, items: Vec::new() }, &Request { pages: Some(pages), ..Request::plain(Paper::LETTER) }, &mut Vec::new());
            (1..=5).filter(|&p| i.placing(&Contents::default(), 1, p, &mut Vec::new()).is_some()).collect::<Vec<_>>()
        };
        assert_eq!([of((2, 3)), of((0, 1)), of((4, 9)), of((7, 9)), of((3, 2))], [vec![2, 3], vec![1], vec![4, 5], vec![], vec![]]);
    }

    #[test]
    fn every_paper_a_request_asks_for_is_found_again_by_the_name_it_is_given() {
        for p in Paper::KNOWN {
            let request = Request { paper: Some(p), papers: vec![Paper::LETTER, p], ..Request::plain(p) };
            let i = Instructions::of(&Vector { lower: 0, items: Vec::new() }, &request, &mut Vec::new());
            assert_eq!(i.placing(&Contents::default(), 1, 1, &mut Vec::new()).unwrap().paper.millimeters(), p.millimeters(), "{}", p.name);
        }
    }
}
