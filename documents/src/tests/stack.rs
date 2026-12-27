//! Stacks of ViewCards 3, as its database stores them.
use std::collections::BTreeMap;

const WORDS: usize = 256;
const WHITE: [u16; 3] = [10_000, 0, 0];
const TABLES: u16 = 1;
const ITEMS: u16 = 2;
const STRINGS: u16 = 3;
/// The boxes and the first card behind them.
pub const ROOT: u16 = 33;
pub const PENDING: u16 = 34;
pub const TRASH: u16 = 35;
pub const FIRST: u16 = 36;
/// The kinds of cards, as their first word has them.
pub const SPATIAL: u16 = 0;
pub const LINEAR: u16 = 1;
pub const BROWSER: u16 = 3;
pub const DOCUMENT: u16 = 4;
pub const TABLE: u16 = 5;
/// What a frame's content is.
const RASTER: u16 = 0x4000;
const TEXT: u16 = 0x4001;
const GRAPHICS: u16 = 0x4003;
const LINK: u16 = 1;

pub type Place = [u16; 2];

/// Units of words, by their areas.
#[derive(Default)]
pub struct Stack {
    areas: BTreeMap<u16, Vec<Vec<u16>>>,
    names: Vec<(Place, Place)>,
    items: Vec<u16>,
}

fn put(words: &mut [u16], at: usize, values: &[u16]) {
    words[at..at + values.len()].copy_from_slice(values);
}

impl Stack {
    pub fn new() -> Stack {
        let mut stack = Stack::default();
        for (area, name) in [(ROOT, "Root Box"), (PENDING, "Pending Box"), (TRASH, "Trash Box")] {
            stack.card(area, LINEAR, name, &[]);
        }
        stack
    }

    pub fn unit(&mut self, area: u16, words: Vec<u16>) -> Place {
        let units = self.areas.entry(area).or_insert_with(|| vec![Vec::new()]);
        units.push(words);
        [area, units.len() as u16 - 1]
    }

    pub fn string(&mut self, text: &str) -> Place {
        let bytes: Vec<u8> = text.bytes().chain(text.len().is_multiple_of(2).then_some(0)).collect();
        let words = [0, text.len() as u16].into_iter().chain(bytes.chunks(2).map(|pair| u16::from_be_bytes([pair[0], *pair.get(1).unwrap_or(&0)]))).collect();
        self.unit(STRINGS, words)
    }

    /// The card's own unit comes first, and then its frames.
    pub fn card(&mut self, area: u16, kind: u16, name: &str, bodies: &[Frame]) {
        let mut node = vec![0; 52];
        node[0] = kind;
        put(&mut node, 22, &[612, 792]);
        put(&mut node, 48, &[72; 4]);
        let own = self.unit(area, node);
        let bodies: Vec<Place> = bodies.iter().map(|body| self.frame(area, body)).collect();
        let list = [bodies.len() as u16, 0].into_iter().chain(bodies.into_iter().flatten()).collect();
        let list = self.unit(area, list);
        put(&mut self.areas.get_mut(&area).unwrap()[1], 24, &list);
        let name = self.string(name);
        self.names.push((name, own));
    }

    fn frame(&mut self, area: u16, frame: &Frame) -> Place {
        let mut body = vec![0; 30];
        put(&mut body, 2, &frame.area);
        put(&mut body, 16, &WHITE);
        body[22] = frame.border << 8;
        let (kind, content) = match &frame.content {
            Content::Text(text) => {
                let text = self.string(text);
                (TEXT, vec![text[0], text[1], 1 << 4, 12 << 8, 0, 0, 0, 0, 0])
            }
            Content::Graphics(shapes) => {
                let mut list = vec![0; 18];
                let mut data = vec![0; 4];
                for (at, (kind, words)) in shapes.iter().enumerate() {
                    let next = if at + 1 < shapes.len() { at as u16 + 1 } else { 0xFFFF };
                    list.extend([*kind, 0, data.len() as u16 - 4, 0, 0, 0, 0, 0, 0, next]);
                    data.extend(words);
                }
                list[16] = if shapes.is_empty() { 0xFFFF } else { 0 };
                let data = self.unit(area, data);
                put(&mut list, 9, &data);
                (GRAPHICS, list)
            }
            Content::Link { to, kind } => {
                const NAMED: u16 = 0x2000;
                const ICON: u16 = 0x1000;
                let target = self.unit(area, vec![*kind, 0, *to, 1]);
                put(&mut body, 10, &target);
                (LINK, vec![NAMED | ICON, 1 << 4, 12 << 8, 0, 0, 0, 0, 0])
            }
            Content::Raster { rows, colors } => {
                let (height, width) = (rows.len(), rows[0].len());
                let bits = if colors.is_empty() { 1 } else { 8 };
                let line = width.next_multiple_of(16);
                let mut words = vec![2000, 0, 5000, 0, 0, 0, height as u16, width as u16, line as u16, bits];
                for part in 0..3 {
                    words.extend((0..if colors.is_empty() { 0 } else { 256 }).map(|n| colors.get(n).map_or(0, |color| color[part])));
                }
                for row in rows {
                    let mut numbers = row.bytes().map(|b| u16::from(b - b'0')).chain(std::iter::repeat(0)).take(line);
                    let in_a_word = 16 / usize::from(bits);
                    words.extend((0..line / in_a_word).map(|_| numbers.by_ref().take(in_a_word).fold(0, |word, n| word << bits | n)));
                }
                (RASTER, words)
            }
        };
        body[20] = kind;
        let content = self.unit(area, content);
        put(&mut body, 8, &content);
        self.unit(area, body)
    }

    /// Adds an item that cards can have, and says its number.
    pub fn item(&mut self, name: &str) -> u16 {
        let [_, name] = self.string(name);
        self.items.push(name);
        self.items.len() as u16 - 1
    }

    /// Gives a card what its kind has besides, by the numbers of the parts.
    pub fn own(&mut self, area: u16, parts: &[(usize, Vec<u16>)]) {
        let mut own = vec![0; 8];
        for (at, words) in parts {
            let part = self.unit(area, words.clone());
            put(&mut own, *at, &part);
        }
        let own = self.unit(area, own);
        self.own_at(area, own);
    }

    /// The same with a unit that has its parts already.
    pub fn own_at(&mut self, area: u16, own: Place) {
        put(&mut self.areas.get_mut(&area).unwrap()[1], 28, &own);
    }

    /// The type of the file and what is in it.
    pub fn stored(mut self) -> (u32, Vec<u8>) {
        const CARDS: u32 = 100_000;
        let entries: Vec<u16> = self.names.iter().flat_map(|(name, card)| [*name, *card].concat()).collect();
        self.unit(TABLES, vec![1, 0, 1, 2]);
        self.unit(TABLES, vec![0, 0, TABLES, 3]);
        self.unit(TABLES, vec![0, 4]);
        self.unit(TABLES, [self.names.len() as u16, 0].into_iter().chain(entries).collect());
        let items = [0; 8].into_iter().chain(self.items.iter().flat_map(|&name| [0, name].into_iter().chain([0; 14]))).collect::<Vec<u16>>();
        let last = self.areas.keys().next_back().copied().unwrap_or_default();
        let mut out: Vec<u16> = Vec::new();
        let mut table = vec![0x226F, 1, 0, 0, last + 1, 0];
        for area in 0..=last {
            let words: Vec<u16> = match self.areas.get(&area) {
                Some(units) => in_area(units),
                None if area == ITEMS => items.clone(),
                None => {
                    table.extend([0, 0, 0, 0, 0x4000, 0]);
                    continue;
                }
            };
            table.extend([(out.len() / WORDS) as u16, 0, 1, 0, 0, 0]);
            out.extend(words);
            out.resize(out.len().next_multiple_of(WORDS), 0);
        }
        table.resize(table.len().next_multiple_of(WORDS), 0);
        let pages = (table.len() / WORDS) as u32;
        (CARDS + pages, out.into_iter().chain(table).flat_map(u16::to_be_bytes).collect())
    }
}

fn in_area(units: &[Vec<u16>]) -> Vec<u16> {
    const HEAD: usize = 12;
    let mut words = vec![0; HEAD];
    let mut directory = Vec::new();
    for unit in units {
        directory.extend([if unit.is_empty() { 0 } else { words.len() as u16 }, 0, unit.len() as u16, 0, 0, 0]);
        words.extend(unit);
    }
    put(&mut words, 0, &[0x226C]);
    words[5] = units.len() as u16;
    words[8] = words.len() as u16;
    words.extend(directory);
    words
}

/// A frame with a border one pixel wide, by where it is, how wide and how
/// high, and the number of the border's style.
pub struct Frame {
    pub area: [u16; 4],
    pub border: u16,
    pub content: Content,
}

pub enum Content {
    Text(&'static str),
    Graphics(Vec<(u16, Vec<u16>)>),
    Link { to: u16, kind: u16 },
    /// Rows of digits, and the Y, E and S of their colors.
    Raster { rows: Vec<&'static str>, colors: Vec<[u16; 3]> },
}
