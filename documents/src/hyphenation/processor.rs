//! The part of the Mesa processor that the hyphenation programs use. Anything
//! else, an address that is not there or too many instructions end the run.
use super::program::{Code, Link, Module};
use super::system::Call;

/// The words that can be addressed: first those with short addresses, where
/// every module has its variables and every procedure its own, then the rest.
const SHORT: usize = 0x1_0000;
const MEMORY: usize = SHORT + 0x4000;
/// Where the procedures have their variables, and how many words each.
const LOCALS: usize = 0x8000;
const LOCAL: usize = 0x200;
/// The words of the stack.
const STACK: usize = 16;
/// More than any word takes.
const INSTRUCTIONS: u32 = 2_000_000;

/// A procedure's address is a long word. Its low word ends with this if the
/// module's number is before it and the high word has the place in its code.
const IN_MODULE: u16 = 3;
/// And with this if the high word is the number of a call to the system.
const IN_SYSTEM: u16 = 1;

/// Where a program is in its code.
#[derive(Clone, Copy)]
struct Place {
    module: usize,
    pc: usize,
    locals: usize,
}

#[derive(Clone)]
pub(super) struct Processor {
    pub memory: Vec<u16>,
    /// What of the memory is in use, short and long.
    used: [usize; 2],
    stack: [u16; STACK],
    /// How many words of the stack are in use. Those above stay for `REC`.
    depth: usize,
    callers: Vec<Place>,
    now: Place,
}

fn long(low: u16, high: u16) -> u32 {
    u32::from(high) << 16 | u32::from(low)
}

fn halves(long: u32) -> [u16; 2] {
    [long as u16, (long >> 16) as u16]
}

/// Moves bits left, or right by a negative number.
fn shifted(value: u32, by: u16) -> u32 {
    let by = by as i16;
    let distance = u32::from(by.unsigned_abs());
    if by >= 0 { value.checked_shl(distance) } else { value.checked_shr(distance) }.unwrap_or(0)
}

/// A part of a word: its first bit, counted from the highest, and its last.
#[derive(Clone, Copy)]
struct Field {
    shift: u32,
    mask: u16,
}

impl Field {
    fn new(spec: u8) -> Option<Field> {
        let (first, more) = (u32::from(spec >> 4), u32::from(spec & 0xF));
        Some(Field { shift: 15u32.checked_sub(first + more)?, mask: u16::MAX >> (15 - more) })
    }

    fn of(self, word: u16) -> u16 {
        word >> self.shift & self.mask
    }

    fn with(self, word: u16, value: u16) -> u16 {
        word & !(self.mask << self.shift) | (value & self.mask) << self.shift
    }
}

/// The word of a byte's address and if it is the second byte in it. The
/// highest bit marks an address as a byte's.
fn byte_place(address: u32) -> (u32, bool) {
    ((address & 0x7FFF_FFFF) >> 1, address & 1 == 1)
}

impl Processor {
    /// A processor with the modules' variables, and where each has its own.
    pub fn new(modules: &[Module]) -> Option<(Processor, Vec<usize>)> {
        let start = Place { module: 0, pc: 0, locals: LOCALS };
        let mut processor = Processor { memory: vec![0; MEMORY], used: [0x10, SHORT], stack: [0; STACK], depth: 0, callers: Vec::new(), now: start };
        let variables = modules.iter().map(|m| processor.reserve_short(m.variables)).collect::<Option<_>>()?;
        Some((processor, variables))
    }

    fn take(used: &mut usize, words: usize, end: usize) -> Option<usize> {
        let at = *used;
        *used = at.checked_add(words.next_multiple_of(4)).filter(|&next| next <= end)?;
        Some(at)
    }

    /// Words with a short address.
    pub fn reserve_short(&mut self, words: usize) -> Option<usize> {
        Processor::take(&mut self.used[0], words, LOCALS)
    }

    /// Words with a long address.
    pub fn reserve(&mut self, words: usize) -> Option<usize> {
        Processor::take(&mut self.used[1], words, MEMORY)
    }

    pub fn read(&self, at: u32) -> Option<u16> {
        self.memory.get(at as usize).copied()
    }

    pub fn write(&mut self, at: u32, value: u16) -> Option<()> {
        *self.memory.get_mut(at as usize)? = value;
        Some(())
    }

    pub fn read_long(&self, at: u32) -> Option<u32> {
        Some(long(self.read(at)?, self.read(at.checked_add(1)?)?))
    }

    pub fn write_long(&mut self, at: u32, value: u32) -> Option<()> {
        let [low, high] = halves(value);
        self.write(at, low)?;
        self.write(at.checked_add(1)?, high)
    }

    fn read_byte(&self, (at, second): (u32, bool)) -> Option<u16> {
        let [first, other] = self.read(at)?.to_be_bytes();
        Some(if second { other } else { first }.into())
    }

    fn write_byte(&mut self, (at, second): (u32, bool), value: u16) -> Option<()> {
        let word = self.read(at)?;
        self.write(at, if second { word & 0xFF00 | value & 0xFF } else { word & 0xFF | value << 8 })
    }

    pub fn push(&mut self, value: u16) -> Option<()> {
        *self.stack.get_mut(self.depth)? = value;
        self.depth += 1;
        Some(())
    }

    pub fn push_long(&mut self, value: u32) -> Option<()> {
        let [low, high] = halves(value);
        self.push(low)?;
        self.push(high)
    }

    fn pop(&mut self) -> Option<u16> {
        self.depth = self.depth.checked_sub(1)?;
        Some(self.stack[self.depth])
    }

    fn pop_long(&mut self) -> Option<u32> {
        let high = self.pop()?;
        Some(long(self.pop()?, high))
    }

    /// All of the stack, which a call leaves with its arguments or results.
    pub fn passed(&mut self) -> Vec<u16> {
        self.stack[..std::mem::take(&mut self.depth)].to_vec()
    }

    fn one(&mut self, change: impl Fn(u16) -> u16) -> Option<()> {
        let a = self.pop()?;
        self.push(change(a))
    }

    fn two(&mut self, join: impl Fn(u16, u16) -> u16) -> Option<()> {
        let (b, a) = (self.pop()?, self.pop()?);
        self.push(join(a, b))
    }

    fn two_long(&mut self, join: impl Fn(u32, u32) -> u32) -> Option<()> {
        let (b, a) = (self.pop_long()?, self.pop_long()?);
        self.push_long(join(a, b))
    }

    fn local(&self, number: u32) -> u32 {
        self.now.locals as u32 + number
    }

    /// The address that a pair of half bytes names: of a local variable that
    /// has an address, and how far from there.
    fn through(&self, pair: u8) -> Option<u32> {
        self.read_long(self.local((pair >> 4).into()))?.checked_add((pair & 0xF).into())
    }

    fn copy(&mut self, from: &[u16], to: u32) -> Option<()> {
        self.memory.get_mut(to as usize..)?.get_mut(..from.len())?.copy_from_slice(from);
        Some(())
    }

    /// Copies word by word, so that a word copied onto the next fills all.
    fn fill(&mut self, from: u32, count: u16, to: u32) -> Option<()> {
        (0..u32::from(count)).try_for_each(|i| {
            let word = self.read(from.checked_add(i)?)?;
            self.write(to.checked_add(i)?, word)
        })
    }

    fn enter(&mut self, module: usize, pc: usize) -> Option<()> {
        let locals = self.now.locals + LOCAL;
        if locals + LOCAL > SHORT {
            return None;
        }
        self.memory[locals..locals + LOCAL].fill(0);
        self.callers.push(self.now);
        // The byte before a procedure's code is the size of its variables.
        self.now = Place { module, pc: pc + 1, locals };
        Some(())
    }

    /// Goes on in a procedure, or has the system do a call.
    fn call(&mut self, procedure: u32, system: &mut impl FnMut(&mut Processor, Call) -> Option<()>) -> Option<()> {
        let [low, high] = halves(procedure);
        match low & 3 {
            IN_MODULE => self.enter((low >> 2).into(), high.into()),
            IN_SYSTEM => system(self, Call::numbered(high)?),
            _ => None,
        }
    }

    pub fn address_of(call: Call) -> u32 {
        long(IN_SYSTEM, call as u16)
    }

    /// Runs a procedure with the arguments on the stack until it returns.
    pub fn run(&mut self, code: &Code, procedure: u32, mut system: impl FnMut(&mut Processor, Call) -> Option<()>) -> Option<()> {
        self.callers.clear();
        self.now.locals = LOCALS;
        self.call(procedure, &mut system)?;
        for _ in 0..INSTRUCTIONS {
            if self.callers.is_empty() {
                return Some(());
            }
            self.step(code, &mut system)?;
        }
        None
    }

    fn step(&mut self, code: &Code, system: &mut impl FnMut(&mut Processor, Call) -> Option<()>) -> Option<()> {
        let Place { module, pc, .. } = self.now;
        let own = code.modules.get(module)?;
        let instruction = own.code.get(pc..)?;
        let &operation = instruction.first()?;
        let byte = |at: usize| instruction.get(at).copied();
        let word = |at: usize| Some(u16::from_be_bytes([byte(at)?, byte(at + 1)?]));
        let number = || byte(1).map(u32::from);
        let global = |number: u32| own.at + number;
        let link = |number: u8| own.links.get(usize::from(number)).copied();
        let variable = |number: u8| match link(number)? {
            Link::Variable(at) => Some(at),
            Link::Procedure(_) => None,
        };
        let length = match operation {
            0x0D | 0x18 | 0x24 | 0x31 | 0x33 | 0x37 | 0x3A | 0x3B | 0x44 | 0x48 | 0x4B..=0x64 | 0x6F..=0x71 | 0x75..=0x79 | 0x7C | 0x7E | 0x7F => 2,
            0x88 | 0x8A | 0x8B | 0x8D | 0x8E | 0x90..=0x97 | 0x9A | 0x9D | 0xB4 | 0xBB | 0xCD | 0xCF | 0xD0 | 0xD8 | 0xEC | 0xF8 | 0xFB => 2,
            0x68 | 0x6B | 0x72 | 0x73 | 0x89 | 0x8C | 0x8F | 0xCE | 0xED | 0xF9 | 0xFD => 3,
            _ => 1,
        };
        self.now.pc = pc + length;
        let jump = |by: i32| pc.checked_add_signed(by as isize);
        let near = |at: usize| byte(at).and_then(|by| jump((by as i8).into()));
        match operation {
            // Local variables: load, store, and store but keep on the stack.
            0x01..=0x0C => self.push(self.read(self.local(u32::from(operation) - 0x01))?),
            0x0D => self.push(self.read(self.local(number()?))?),
            0x0E..=0x16 => self.push_long(self.read_long(self.local(u32::from(operation) - 0x0E))?),
            0x17 => self.push_long(self.read_long(self.local(10))?),
            0x18 => self.push_long(self.read_long(self.local(number()?))?),
            0x19..=0x24 | 0x2D..=0x31 => {
                let at = self.local(match operation {
                    0x24 | 0x31 => number()?,
                    0x19..=0x23 => u32::from(operation) - 0x19,
                    _ => u32::from(operation) - 0x2D,
                });
                let value = self.pop()?;
                self.depth += usize::from(operation >= 0x2D);
                self.write(at, value)
            }
            0x25..=0x2C | 0x32 | 0x33 | 0x75 => {
                let at = self.local(match operation {
                    0x33 | 0x75 => number()?,
                    0x2C => 8,
                    0x32 => 0,
                    _ => u32::from(operation) - 0x25,
                });
                let value = self.pop_long()?;
                self.depth += if matches!(operation, 0x32 | 0x33) { 2 } else { 0 };
                self.write_long(at, value)
            }
            // The module's variables.
            0x34..=0x36 => self.push(self.read(global(u32::from(operation) - 0x34))?),
            0x37 => self.push(self.read(global(number()?))?),
            0x38 => self.push_long(self.read_long(global(0))?),
            0x39 => self.push_long(self.read_long(global(2))?),
            0x3A => self.push_long(self.read_long(global(number()?))?),
            0x3B => {
                let value = self.pop()?;
                self.write(global(number()?), value)
            }
            0x76 => {
                let value = self.pop_long()?;
                self.write_long(global(number()?), value)
            }
            // A number that has to be less than another.
            0x3C => {
                let (limit, value) = (self.pop()?, self.pop()?);
                (value < limit).then(|| self.push(value))?
            }
            // Through an address on the stack.
            0x43 | 0x44 => {
                let by = if operation == 0x44 { number()? } else { 0 };
                let at = self.pop_long()?.checked_add(by)?;
                self.push(self.read(at)?)
            }
            0x47 | 0x48 => {
                let by = if operation == 0x48 { number()? } else { 0 };
                let at = self.pop_long()?.checked_add(by)?;
                self.push_long(self.read_long(at)?)
            }
            0x4B => {
                let (value, at) = (self.pop()?, self.pop()?);
                self.push(at)?;
                self.write(u32::from(at) + number()?, value)
            }
            0x4C => {
                let (at, value) = (self.pop_long()?, self.pop()?);
                self.write(at.checked_add(number()?)?, value)
            }
            0x4D => {
                let (value, at) = (self.pop()?, self.pop_long()?);
                self.push_long(at)?;
                self.write(at.checked_add(number()?)?, value)
            }
            0x50 => {
                let (value, at) = (self.pop_long()?, self.pop()?);
                self.push(at)?;
                self.write_long(u32::from(at) + number()?, value)
            }
            0x51 => {
                let (at, value) = (self.pop_long()?, self.pop_long()?);
                self.write_long(at.checked_add(number()?)?, value)
            }
            0x52 => {
                let (value, at) = (self.pop_long()?, self.pop_long()?);
                self.push_long(at)?;
                self.write_long(at.checked_add(number()?)?, value)
            }
            // Through an address in a local variable.
            0x58 => self.push(self.read(self.through(byte(1)?)?)?),
            0x5B => self.push_long(self.read_long(self.through(byte(1)?)?)?),
            0x5F => {
                let value = self.pop()?;
                self.write(self.through(byte(1)?)?, value)
            }
            0x60 => {
                let value = self.pop_long()?;
                self.write_long(self.through(byte(1)?)?, value)
            }
            // A byte of text, by an address and its number.
            0x61..=0x64 => {
                let index = u32::from(self.pop()?) + number()?;
                let at = if matches!(operation, 0x61 | 0x63) { self.pop()?.into() } else { self.pop_long()? };
                let place = (at.checked_add(index / 2)?, index % 2 == 1);
                if operation <= 0x62 {
                    self.push(self.read_byte(place)?)
                } else {
                    let value = self.pop()?;
                    self.write_byte(place, value)
                }
            }
            // A part of a word.
            0x68 => {
                let at = self.pop_long()?.checked_add(number()?)?;
                self.push(Field::new(byte(2)?)?.of(self.read(at)?))
            }
            0x69 => {
                let [by, spec] = self.pop()?.to_be_bytes();
                let at = self.pop_long()?.checked_add(by.into())?;
                self.push(Field::new(spec)?.of(self.read(at)?))
            }
            0x6B => self.push(Field::new(byte(2)?)?.of(self.read(self.through(byte(1)?)?)?)),
            0x6F | 0x70 => {
                let (value, at) = (self.pop()?, self.pop()?);
                self.depth += usize::from(operation == 0x6F);
                self.write(at.into(), Field::new(byte(1)?)?.with(self.read(at.into())?, value))
            }
            0x71 | 0x72 => {
                let (by, spec) = if operation == 0x71 { (0, byte(1)?) } else { (number()?, byte(2)?) };
                let (at, value) = (self.pop_long()?.checked_add(by)?, self.pop()?);
                self.write(at, Field::new(spec)?.with(self.read(at)?, value))
            }
            0x73 => {
                let (value, start) = (self.pop()?, self.pop_long()?);
                let at = start.checked_add(number()?)?;
                self.push_long(start)?;
                self.write(at, Field::new(byte(2)?)?.with(self.read(at)?, value))
            }
            // What other modules have.
            0x77 => self.push_long(match link(byte(1)?)? {
                Link::Variable(at) => at,
                Link::Procedure(procedure) => procedure,
            }),
            0x78 => self.push(self.read(variable(byte(1)?)?)?),
            0x79 => self.push_long(self.read_long(variable(byte(1)?)?)?),
            0x7B => self.two(|value, by| shifted(value.into(), by) as u16),
            0x7C => {
                let by = byte(1)? as i8 as u16;
                self.one(|value| shifted(value.into(), by) as u16)
            }
            // Addresses of bytes, as the language C has them.
            0x7D => self.pop_long().and_then(|at| self.push_long(if at == 0 { 0 } else { at << 1 | 1 << 31 })),
            0x7E => {
                let at = self.pop_long()?.checked_add(number()?)?;
                self.push(self.read_byte(byte_place(at))?)
            }
            0x7F => {
                let (at, value) = (self.pop_long()?.checked_add(number()?)?, self.pop()?);
                self.write_byte(byte_place(at), value)
            }
            // Jumps, counted from where the instruction begins.
            0x81..=0x87 => self.go(true, jump(i32::from(operation) - 0x7F)),
            0x88 => self.go(true, near(1)),
            0x89 => self.go(true, jump((word(1)? as i16).into())),
            0x8A | 0x8D => {
                let (value, pair) = (self.pop()?, byte(1)?);
                self.go((value == u16::from(pair >> 4)) == (operation == 0x8A), jump(i32::from(pair & 0xF) + 4))
            }
            0x8C | 0x8F => {
                let value = self.pop()?;
                self.go((value == u16::from(byte(1)?)) == (operation == 0x8C), near(2))
            }
            0x8B | 0x8E | 0x90..=0x97 => {
                let (b, a) = (self.pop()?, self.pop()?);
                let (c, d) = (a as i16, b as i16);
                let holds = match operation {
                    0x8B => a == b,
                    0x8E => a != b,
                    0x90 => c < d,
                    0x91 => c >= d,
                    0x92 => c > d,
                    0x93 => c <= d,
                    0x94 => a < b,
                    0x95 => a >= b,
                    0x96 => a > b,
                    _ => a <= b,
                };
                self.go(holds, near(1))
            }
            0x98 | 0x99 => self.pop().and_then(|value| self.go(value == 0, jump(i32::from(operation) - 0x95))),
            0x9A => self.pop().and_then(|value| self.go(value == 0, near(1))),
            0x9B | 0x9C => self.pop().and_then(|value| self.go(value != 0, jump(i32::from(operation) - 0x98))),
            0x9D => self.pop().and_then(|value| self.go(value != 0, near(1))),
            // The stack itself.
            0xA2 | 0xA3 => {
                self.depth += usize::from(operation - 0xA1);
                (self.depth <= STACK).then_some(())
            }
            0xA4 => self.pop().map(drop),
            0xA5 => self.pop_long().map(drop),
            0xA6 => {
                let (b, a) = (self.pop()?, self.pop()?);
                self.push(b)?;
                self.push(a)
            }
            0xA8 => {
                let value = self.pop()?;
                self.push(value)?;
                self.push(value)
            }
            0xA9 => {
                let value = self.pop_long()?;
                self.push_long(value)?;
                self.push_long(value)
            }
            0xAA => self.two(|_, b| b),
            // Arithmetic.
            0xAB => self.one(u16::wrapping_neg),
            0xAC => self.one(|a| a.wrapping_add(1)),
            0xAD => self.one(|a| a.wrapping_sub(1)),
            0xAE => self.pop_long().and_then(|a| self.push_long(a.wrapping_add(1))),
            0xAF => self.one(|a| a << 1),
            0xB2 => self.two(|a, b| a & b),
            0xB3 => self.two(|a, b| a | b),
            0xB4 => {
                let by = byte(1)? as i8 as u16;
                self.one(|a| a.wrapping_add(by))
            }
            0xB5 => self.two(u16::wrapping_add),
            0xB6 => self.two(u16::wrapping_sub),
            0xB7 => self.two_long(u32::wrapping_add),
            0xB8 => self.two_long(u32::wrapping_sub),
            0xB9 => {
                let (b, a) = (self.pop()?, self.pop_long()?);
                self.push_long(a.wrapping_add(b.into()))
            }
            0xBA => {
                let (b, a) = (self.pop_long()?, self.pop()?);
                self.push_long(b.wrapping_add(a.into()))
            }
            0xBB => self.push(self.read(self.local(0))?.wrapping_add(number()? as u16)),
            0xBC => {
                let product = u32::from(self.pop()?) * u32::from(self.pop()?);
                self.push_long(product)?;
                self.pop().map(drop)
            }
            0xBD | 0xBE => {
                let (b, a) = (self.pop_long()?, self.pop_long()?);
                let order = if operation == 0xBD { (a as i32).cmp(&(b as i32)) } else { a.cmp(&b) };
                self.push(order as i16 as u16)
            }
            // Constants.
            0xC0..=0xCA => self.push(u16::from(operation) - 0xC0),
            0xCB => self.push(u16::MAX),
            0xCC => self.push(1 << 15),
            0xCD => self.push(byte(1)?.into()),
            0xCE => self.push(word(1)?),
            0xCF => self.push(u16::from_be_bytes([0xFF, byte(1)?])),
            0xD0 => self.push(u16::from_be_bytes([byte(1)?, 0])),
            0xD1 => self.push_long(0),
            // Addresses of variables, and a short address as a long one.
            0xD2..=0xD5 => self.push(self.local(u32::from(operation) - 0xD2) as u16),
            0xD6 => self.push(self.local(6) as u16),
            0xD7 => self.push(self.local(8) as u16),
            0xD8 => self.push(self.local(number()?) as u16),
            0xF7 => self.push(0),
            0xFA => self.push_long(global(0)),
            0xFB => self.push_long(global(number()?)),
            // Calls.
            0xDF..=0xEC => {
                let called = if operation == 0xEC { byte(1)? } else { operation - 0xDF };
                match link(called)? {
                    Link::Procedure(procedure) => self.call(procedure, system),
                    Link::Variable(_) => None,
                }
            }
            0xED => self.enter(module, word(1)?.into()),
            0xEE => {
                let procedure = self.pop_long()?;
                self.call(procedure, system)
            }
            0xEF => {
                self.now = self.callers.pop()?;
                Some(())
            }
            0xFD => self.push_long(Code::procedure(module, word(1)?)),
            // Copies.
            0xF3 => {
                let (to, count, from) = (self.pop()?, self.pop()?, self.pop()?);
                self.fill(from.into(), count, to.into())
            }
            0xF4 => {
                let (to, count, from) = (self.pop_long()?, self.pop()?, self.pop_long()?);
                self.fill(from, count, to)
            }
            0xF5 | 0xF6 => {
                let to = if operation == 0xF5 { self.pop()?.into() } else { self.pop_long()? };
                let (count, from) = (usize::from(self.pop()?), usize::from(self.pop()?));
                let constants: Vec<u16> = own.code.get(2 * from..)?.get(..2 * count)?.chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
                self.copy(&constants, to)
            }
            0xF8 => match byte(1)? {
                // Variables for the arguments of a call.
                0x0A => {
                    self.pop()?;
                    let at = self.reserve_short(LOCAL)?;
                    self.push(at as u16)
                }
                0x13 => self.two_long(|a, b| a & b),
                0x17 => {
                    let (by, value) = (self.pop()?, self.pop_long()?);
                    self.push_long(shifted(value, by))
                }
                0x18 => {
                    let value = self.pop()?;
                    self.push_long(value as i16 as u32)
                }
                0x31 => {
                    let (b, a) = (self.pop()? as i16, self.pop()? as i16);
                    self.push(a.checked_div(b)? as u16)?;
                    self.push(a.checked_rem(b)? as u16)?;
                    self.pop().map(drop)
                }
                _ => None,
            },
            // A constant in the code.
            0xF9 if byte(1)? == 0x1B => {
                let at = usize::from(self.pop()?) + usize::from(byte(2)?);
                let constant = own.code.get(2 * at..2 * at + 2)?;
                self.push(u16::from_be_bytes([constant[0], constant[1]]))
            }
            _ => None,
        }
    }

    fn go(&mut self, now: bool, to: Option<usize>) -> Option<()> {
        if now {
            self.now.pc = to?;
        }
        Some(())
    }
}
