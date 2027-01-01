//! A hyphenation program as it is on a disc: a file of modules that are bound
//! together, each with its code and what it takes from the others.
use super::processor::Processor;
use super::system::Call;

/// What marks the file.
const VERSION: u16 = 6103;
const PAGE: usize = 512;
/// More words than the variables of any module.
const VARIABLES: usize = 0x1000;
/// More modules than any program has.
const MODULES: usize = 64;
/// How each program's name begins.
const NAME: &[u8] = b"Hyphenation";

/// What a module takes from another or from the system.
#[derive(Clone, Copy)]
pub(super) enum Link {
    Procedure(u32),
    Variable(u32),
}

pub(super) struct Module {
    pub code: Vec<u8>,
    /// How many words its variables take, and where they are.
    pub variables: usize,
    pub at: u32,
    pub links: Vec<Link>,
    /// Where its procedures begin. The first is run once at the start.
    entries: Vec<u16>,
}

pub(super) struct Code {
    pub modules: Vec<Module>,
}

/// The tables of the file that are used here, by their number.
#[derive(Clone, Copy)]
enum Table {
    Text = 0,
    Configurations = 1,
    Modules = 2,
    Imports = 3,
    Entries = 5,
    Segments = 6,
    Links = 13,
}

struct File<'a>(&'a [u8]);

impl<'a> File<'a> {
    fn word(&self, at: usize) -> Option<u16> {
        self.0.get(2 * at..2 * at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn words(&self, at: usize, count: usize) -> Option<Vec<u16>> {
        (at..at + count).map(|at| self.word(at)).collect()
    }

    /// Where a table begins, and its words.
    fn table(&self, table: Table) -> Option<(usize, usize)> {
        let at = 16 + 2 * table as usize;
        Some((self.word(at)?.into(), self.word(at + 1)?.into()))
    }

    /// A list in a table that begins with its length.
    fn list(&self, table: Table, at: u16, each: usize) -> Option<Vec<u16>> {
        let at = self.table(table)?.0 + usize::from(at);
        self.words(at + 1, each * usize::from(self.word(at)?))
    }

    fn name(&self, at: u16) -> Option<&'a [u8]> {
        let at = 2 * self.table(Table::Text)?.0 + 4 + usize::from(at);
        let length = *self.0.get(at.checked_sub(1)?)?;
        self.0.get(at..at + usize::from(length))
    }
}

/// How many bytes the program that begins here has, if one does.
pub(crate) fn length(bytes: &[u8]) -> Option<usize> {
    if bytes.get(..2)? != VERSION.to_be_bytes() {
        return None;
    }
    let file = File(bytes);
    let first = file.word(file.table(Table::Configurations)?.0)?;
    if !file.name(first)?.starts_with(NAME) {
        return None;
    }
    let (at, words) = file.table(Table::Segments)?;
    let segments = (0..words / 3).map(|i| file.words(at + 3 * i, 3)).collect::<Option<Vec<_>>>()?;
    // A segment that is not in this file is only a name.
    let own = segments.iter().filter(|s| s[0] == 0xFFFE);
    let pages = own.map(|s| usize::from(s[1]) - usize::from(s[1] > 0) + usize::from(s[2] >> 8)).max()?;
    (pages * PAGE <= bytes.len()).then_some(pages * PAGE)
}

impl Code {
    /// The address of a procedure, by where it begins in its module.
    pub fn procedure(module: usize, pc: u16) -> u32 {
        u32::from(pc) << 16 | (module as u32) << 2 | 3
    }

    /// The addresses of what runs at the start of each module.
    pub fn starts(&self) -> impl Iterator<Item = u32> + '_ {
        self.modules.iter().enumerate().filter_map(|(i, m)| Some(Code::procedure(i, *m.entries.first()?)))
    }

    /// Reads a program and gives its modules their variables.
    pub fn open(bytes: &[u8]) -> Option<(Code, Processor)> {
        length(bytes)?;
        let file = File(bytes);
        let (at, words) = file.table(Table::Modules)?;
        let records = (0..words / 12).map(|i| file.words(at + 12 * i, 12)).collect::<Option<Vec<_>>>()?;
        if records.len() > MODULES {
            return None;
        }
        let mut modules = records.iter().map(|record| {
            let segment = file.words(file.table(Table::Segments)?.0 + usize::from(record[3]), 3)?;
            let begin = usize::from(segment[1]).checked_sub(1)? * PAGE + 2 * usize::from(record[4]);
            Some(Module {
                code: bytes.get(begin..begin + usize::from(record[5]))?.to_vec(),
                variables: usize::from(record[9]).min(VARIABLES),
                at: 0,
                links: Vec::new(),
                entries: file.list(Table::Entries, record[10], 1)?,
            })
        }).collect::<Option<Vec<_>>>()?;
        let (mut processor, variables) = Processor::new(&modules)?;
        for (module, at) in modules.iter_mut().zip(variables) {
            module.at = at as u32;
        }
        for (i, record) in records.iter().enumerate() {
            let links = file.list(Table::Links, record[7], 2)?;
            // They are counted from the last.
            modules[i].links = links.chunks(2).rev().map(|link| file.link(link[0], link[1], &modules, &mut processor)).collect::<Option<_>>()?;
        }
        Some((Code { modules }, processor))
    }
}

impl File<'_> {
    /// What a link leads to. Modules count from 1, and after them come the
    /// interfaces of the system.
    fn link(&self, word: u16, item: u16, modules: &[Module], processor: &mut Processor) -> Option<Link> {
        let (kind, from) = (word >> 14, usize::from(word & 0x3FFF));
        if let Some(module) = from.checked_sub(1).and_then(|i| modules.get(i)) {
            return match kind {
                0 => Some(Link::Procedure(Code::procedure(from - 1, *module.entries.get(usize::from(item))?))),
                2 => Some(Link::Variable(module.at + u32::from(item))),
                _ => None,
            };
        }
        let (at, words) = self.table(Table::Imports)?;
        let import = (0..words / 4).filter_map(|i| self.words(at + 4 * i, 4)).find(|import| usize::from(import[3]) == from)?;
        match (self.name(import[0])?, item) {
            // The system's own memory, which is only passed on.
            (b"Heap", 0) => Some(Link::Variable(processor.reserve(2)? as u32)),
            (interface, item) => Some(Link::Procedure(Processor::address_of(Call::named(interface, item)?))),
        }
    }
}
