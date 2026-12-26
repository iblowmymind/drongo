//! Formulas: how they are read, and what they come to.

use std::cell::Cell as Counter;
use std::cmp::Ordering;

use super::decimal::Decimal;
use super::{Cells, Name, Value};

/// A formula, taken apart.
#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Number(Decimal),
    Cell(Name),
    /// Two corners; an end that was deleted is no cell.
    Range(Option<Name>, Option<Name>),
    NotAvailable,
    Error,
    Negative(Box<Expression>),
    Operation(Operator, Box<[Expression; 2]>),
    Function(Function, Vec<Expression>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Plus,
    Minus,
    Times,
    Over,
    Power,
    Less,
    LessOrEqual,
    Equal,
    Greater,
    GreaterOrEqual,
    NotEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    Abs,
    Exp,
    Int,
    Ln,
    Log10,
    Sqrt,
    Count,
    Choose,
    Average,
    Sum,
    Max,
    Min,
    PresentValue,
    Lookup,
    If,
    True,
    False,
    IsNotAvailable,
    IsError,
    And,
    Or,
    Not,
    Sin,
    Cos,
    Tan,
    ArcSine,
    ArcCosine,
    ArcTangent,
    Pi,
}

/// Each function's name and how many values it takes, if not any number.
const FUNCTIONS: [(&[u8], Function, Option<usize>); 29] = [
    (b"ABS", Function::Abs, Some(1)),
    (b"EXP", Function::Exp, Some(1)),
    (b"INT", Function::Int, Some(1)),
    (b"LN", Function::Ln, Some(1)),
    (b"LOG10", Function::Log10, Some(1)),
    (b"SQRT", Function::Sqrt, Some(1)),
    (b"COUNT", Function::Count, None),
    (b"CHOOSE", Function::Choose, None),
    (b"AVERAGE", Function::Average, None),
    (b"SUM", Function::Sum, None),
    (b"MAX", Function::Max, None),
    (b"MIN", Function::Min, None),
    (b"NPV", Function::PresentValue, Some(2)),
    (b"LOOKUP", Function::Lookup, Some(2)),
    (b"IF", Function::If, Some(3)),
    (b"TRUE", Function::True, Some(0)),
    (b"FALSE", Function::False, Some(0)),
    (b"ISNA", Function::IsNotAvailable, Some(1)),
    (b"ISERROR", Function::IsError, Some(1)),
    (b"AND", Function::And, None),
    (b"OR", Function::Or, None),
    (b"NOT", Function::Not, Some(1)),
    (b"SIN", Function::Sin, Some(1)),
    (b"COS", Function::Cos, Some(1)),
    (b"TAN", Function::Tan, Some(1)),
    (b"ASIN", Function::ArcSine, Some(1)),
    (b"ACOS", Function::ArcCosine, Some(1)),
    (b"ATAN", Function::ArcTangent, Some(1)),
    (b"PI", Function::Pi, Some(0)),
];

/// How deep parentheses may stand in each other.
const DEEPEST: usize = 100;

/// A formula's capitals, from the left; `None` anywhere means it is wrong.
struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    depth: usize,
}

impl Expression {
    pub fn read(text: &[u8]) -> Option<Expression> {
        // What stands behind a whole formula is passed over.
        Reader { text, at: 0, depth: 0 }.comparison()
    }
}

impl Reader<'_> {
    fn next(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn blanks(&mut self) {
        while matches!(self.next(), Some(b' ' | b'\t')) {
            self.at += 1;
        }
    }

    fn takes(&mut self, c: u8) -> bool {
        let is = self.next() == Some(c);
        self.at += usize::from(is);
        is
    }

    /// The operator that comes next, if `of` has it.
    fn operator(&mut self, of: fn(u8, Option<u8>) -> Option<(Operator, usize)>) -> Option<Operator> {
        self.blanks();
        let (operator, len) = of(self.next()?, self.text.get(self.at + 1).copied())?;
        self.at += len;
        Some(operator)
    }

    fn comparison(&mut self) -> Option<Expression> {
        let mut left = self.sum()?;
        while let Some(operator) = self.operator(|c, then| match (c, then) {
            (b'<', Some(b'=')) => Some((Operator::LessOrEqual, 2)),
            (b'<', Some(b'>')) => Some((Operator::NotEqual, 2)),
            (b'<', _) => Some((Operator::Less, 1)),
            (b'>', Some(b'=')) => Some((Operator::GreaterOrEqual, 2)),
            (b'>', _) => Some((Operator::Greater, 1)),
            (b'=', _) => Some((Operator::Equal, 1)),
            _ => None,
        }) {
            left = Expression::Operation(operator, Box::new([left, self.sum()?]));
        }
        Some(left)
    }

    fn sum(&mut self) -> Option<Expression> {
        let mut left = self.product()?;
        while let Some(operator) = self.operator(|c, _| match c {
            b'+' => Some((Operator::Plus, 1)),
            b'-' => Some((Operator::Minus, 1)),
            _ => None,
        }) {
            left = Expression::Operation(operator, Box::new([left, self.product()?]));
        }
        Some(left)
    }

    fn product(&mut self) -> Option<Expression> {
        let mut left = self.power()?;
        while let Some(operator) = self.operator(|c, _| match c {
            b'*' => Some((Operator::Times, 1)),
            b'/' => Some((Operator::Over, 1)),
            _ => None,
        }) {
            left = Expression::Operation(operator, Box::new([left, self.power()?]));
        }
        Some(left)
    }

    fn power(&mut self) -> Option<Expression> {
        let base = self.operand()?;
        Some(match self.operator(|c, _| (c == b'^').then_some((Operator::Power, 1))) {
            Some(operator) => Expression::Operation(operator, Box::new([base, self.operand()?])),
            None => base,
        })
    }

    fn operand(&mut self) -> Option<Expression> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return None;
        }
        self.blanks();
        let operand = match self.next()? {
            b'0'..=b'9' | b'.' => {
                let (number, len) = Decimal::read(&self.text[self.at..])?;
                self.at += len;
                self.ends()?;
                Expression::Number(number)
            }
            b'&' | b'A'..=b'Z' => {
                let first = self.name()?;
                self.range(Some(first))?.unwrap_or(Expression::Cell(first))
            }
            b'+' => {
                self.at += 1;
                self.operand()?
            }
            b'-' => {
                self.at += 1;
                Expression::Negative(Box::new(self.operand()?))
            }
            b'(' => {
                self.at += 1;
                let inside = self.comparison()?;
                self.blanks();
                self.takes(b')').then_some(inside)?
            }
            b'@' => self.function()?,
            _ => return None,
        };
        self.depth -= 1;
        Some(operand)
    }

    /// After a name or number only an operator or an end may stand.
    fn ends(&mut self) -> Option<()> {
        self.blanks();
        matches!(self.next(), None | Some(b'&' | b'+' | b'-' | b'*' | b'/' | b'^' | b')' | b'=' | b'>' | b'<' | b',')).then_some(())
    }

    /// The rest of a range that begins at `first`, if it is one.
    fn range(&mut self, first: Option<Name>) -> Option<Option<Expression>> {
        if self.next() != Some(b'.') {
            self.ends()?;
            return Some(None);
        }
        while self.takes(b'.') {}
        let last = if self.takes(b'@') {
            self.text[self.at..].starts_with(b"ERROR").then(|| self.at += 5)?;
            None
        } else {
            Some(self.name()?)
        };
        self.ends()?;
        Some(Some(Expression::Range(first, last)))
    }

    fn name(&mut self) -> Option<Name> {
        // An absolute name differs only when it is copied.
        self.takes(b'&');
        let (name, len) = Name::read(&self.text[self.at..])?;
        self.at += len;
        Some(name)
    }

    fn function(&mut self) -> Option<Expression> {
        self.at += 1;
        let rest = &self.text[self.at..];
        let len = rest.iter().take_while(|c| matches!(c, b'A'..=b'Z' | b'0' | b'1')).count();
        let name = &rest[..len];
        self.at += len;
        self.blanks();
        match name {
            b"NA" => return self.ends().map(|()| Expression::NotAvailable),
            b"ERROR" => return Some(self.range(None)?.unwrap_or(Expression::Error)),
            _ => {}
        }
        let &(_, function, count) = FUNCTIONS.iter().find(|f| f.0 == name)?;
        let mut values = Vec::new();
        if self.takes(b'(') {
            loop {
                values.push(self.comparison()?);
                self.blanks();
                if self.takes(b')') {
                    break;
                }
                self.takes(b',').then_some(())?;
            }
            self.ends()?;
        }
        count.is_none_or(|count| count == values.len()).then_some(Expression::Function(function, values))
    }
}

/// Why a formula comes to no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Error,
    NotAvailable,
}

/// What a formula comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Result {
    Number(Decimal),
    Truth(bool),
}

type Reckoned<T> = std::result::Result<T, Stop>;

/// Which cells of a range count.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Numbers,
    All,
}

/// Whether a walk over a range goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walk {
    On,
    /// The rest of this column (or of a single row) is left out.
    Enough,
}

/// Works formulas out from the values the cells have now.
pub struct Reckoner<'a> {
    pub cells: &'a Cells,
    /// How many cells may still be looked at, over all formulas.
    pub left: &'a Counter<u32>,
}

fn known(number: Option<Decimal>) -> Reckoned<Decimal> {
    number.ok_or(Stop::Error)
}

impl Reckoner<'_> {
    pub fn value(&self, expression: &Expression) -> Value {
        match self.result(expression) {
            Ok(Result::Number(number)) => Value::Number(number),
            Ok(Result::Truth(truth)) => Value::Truth(truth),
            Err(Stop::Error) => Value::Error,
            Err(Stop::NotAvailable) => Value::NotAvailable,
        }
    }

    fn cell(&self, name: Name) -> Reckoned<Result> {
        self.left.set(self.left.get().checked_sub(1).ok_or(Stop::Error)?);
        match self.cells.get(&name).map_or(Value::Number(Decimal::ZERO), |c| c.value) {
            Value::Number(number) => Ok(Result::Number(number)),
            Value::Truth(truth) => Ok(Result::Truth(truth)),
            Value::Error => Err(Stop::Error),
            Value::NotAvailable => Err(Stop::NotAvailable),
        }
    }

    fn number(&self, expression: &Expression) -> Reckoned<Decimal> {
        match self.result(expression)? {
            Result::Number(number) => Ok(number),
            Result::Truth(_) => Err(Stop::Error),
        }
    }

    fn truth(&self, expression: &Expression) -> Reckoned<bool> {
        match self.result(expression)? {
            Result::Truth(truth) => Ok(truth),
            Result::Number(_) => Err(Stop::Error),
        }
    }

    fn result(&self, expression: &Expression) -> Reckoned<Result> {
        Ok(Result::Number(match expression {
            Expression::Number(number) => *number,
            Expression::Cell(name) => return self.cell(*name),
            Expression::Range(..) | Expression::Error => return Err(Stop::Error),
            Expression::NotAvailable => return Err(Stop::NotAvailable),
            Expression::Negative(of) => self.number(of)?.negated(),
            Expression::Operation(operator, sides) => {
                let (left, right) = (self.number(&sides[0])?, self.number(&sides[1])?);
                let is = |test: fn(Ordering) -> bool| Ok(Result::Truth(test(left.against(right))));
                known(match operator {
                    Operator::Plus => left.plus(right),
                    Operator::Minus => left.minus(right),
                    Operator::Times => left.times(right),
                    Operator::Over => left.over(right),
                    Operator::Power => left.power(right),
                    Operator::Less => return is(Ordering::is_lt),
                    Operator::LessOrEqual => return is(Ordering::is_le),
                    Operator::Equal => return is(Ordering::is_eq),
                    Operator::Greater => return is(Ordering::is_gt),
                    Operator::GreaterOrEqual => return is(Ordering::is_ge),
                    Operator::NotEqual => return is(Ordering::is_ne),
                })?
            }
            Expression::Function(function, values) => return self.function(*function, values),
        }))
    }

    fn function(&self, function: Function, values: &[Expression]) -> Reckoned<Result> {
        let one = |of: fn(Decimal) -> Option<Decimal>| known(of(self.number(&values[0])?));
        let truth = |is| Ok(Result::Truth(is));
        Ok(Result::Number(match function {
            Function::Abs => one(|n| Some(n.size()))?,
            Function::Exp => one(Decimal::exp)?,
            Function::Int => one(|n| Some(n.whole()))?,
            Function::Ln => one(Decimal::ln)?,
            Function::Log10 => one(|n| n.ln()?.over(Decimal::whole_number(10).ln()?))?,
            Function::Sqrt => one(Decimal::sqrt)?,
            Function::Sin => one(Decimal::sin)?,
            Function::Cos => one(Decimal::cos)?,
            Function::Tan => one(Decimal::tan)?,
            Function::ArcSine => one(Decimal::arcsine)?,
            Function::ArcCosine => one(Decimal::arccosine)?,
            Function::ArcTangent => one(Decimal::arctangent)?,
            Function::Pi => Decimal::PI,
            Function::True => return truth(true),
            Function::False => return truth(false),
            Function::Not => return truth(!self.truth(&values[0])?),
            Function::IsError => return truth(self.result(&values[0]) == Err(Stop::Error)),
            Function::IsNotAvailable => return truth(self.result(&values[0]) == Err(Stop::NotAvailable)),
            Function::If => return self.result(&values[if self.truth(&values[0])? { 1 } else { 2 }]),
            Function::And => {
                let mut all = true;
                self.each(values, Of::All, |item| {
                    all &= self.truth(item)?;
                    Ok(Walk::On)
                })?;
                return truth(all);
            }
            Function::Or => {
                let mut any = false;
                self.each(values, Of::All, |item| {
                    any |= self.truth(item)?;
                    Ok(Walk::On)
                })?;
                return truth(any);
            }
            Function::Count => {
                let mut count = 0;
                self.each(values, Of::Numbers, |_| {
                    count += 1;
                    Ok(Walk::On)
                })?;
                Decimal::whole_number(count)
            }
            Function::Sum => self.sum(values)?.0,
            Function::Average => match self.sum(values)? {
                (sum, 0) => sum,
                (sum, count) => known(sum.over(Decimal::whole_number(count)))?,
            },
            Function::Max => return self.furthest(values, Ordering::Greater),
            Function::Min => return self.furthest(values, Ordering::Less),
            Function::PresentValue => {
                let growth = known(Decimal::whole_number(1).plus(self.number(&values[0])?))?;
                let Expression::Range(..) = values[1] else { return Err(Stop::Error) };
                let (mut sum, mut by) = (Decimal::ZERO, growth);
                self.each(&values[1..], Of::All, |item| {
                    sum = known(self.number(item)?.over(by).and_then(|part| sum.plus(part)))?;
                    by = known(by.times(growth))?;
                    Ok(Walk::On)
                })?;
                sum
            }
            Function::Lookup => return self.lookup(&values[0], &values[1]),
            Function::Choose => return self.choose(values),
        }))
    }

    fn sum(&self, values: &[Expression]) -> Reckoned<(Decimal, i32)> {
        let (mut sum, mut count) = (Decimal::ZERO, 0);
        self.each(values, Of::Numbers, |item| {
            sum = known(sum.plus(self.number(item)?))?;
            count += 1;
            Ok(Walk::On)
        })?;
        Ok((sum, count))
    }

    fn furthest(&self, values: &[Expression], way: Ordering) -> Reckoned<Result> {
        let mut furthest: Option<Result> = None;
        self.each(values, Of::All, |item| {
            let new = self.result(item)?;
            furthest = Some(match (furthest, new) {
                (None, _) => new,
                (Some(Result::Number(old)), Result::Number(number)) => Result::Number(if number.against(old) == way { number } else { old }),
                _ => return Err(Stop::Error),
            });
            Ok(Walk::On)
        })?;
        Ok(furthest.unwrap_or(Result::Number(Decimal::ZERO)))
    }

    /// The value beside or below the last one that is not above the key.
    fn lookup(&self, key: &Expression, range: &Expression) -> Reckoned<Result> {
        let key = self.number(key)?;
        let Expression::Range(first, last) = range else { return Err(Stop::Error) };
        if first == last {
            return Err(Stop::Error);
        }
        let mut found = None;
        self.each(std::slice::from_ref(range), Of::All, |item| {
            if key.against(self.number(item)?).is_lt() {
                return Ok(Walk::Enough);
            }
            if let Expression::Cell(name) = item {
                found = Some(*name);
            }
            Ok(Walk::On)
        })?;
        let Name { row, column } = found.ok_or(Stop::NotAvailable)?;
        let level = first.map(|n| n.row) == last.map(|n| n.row);
        let beside = if level { Name::new(row + 1, column) } else { Name::new(row, column + 1) };
        self.cell(beside.ok_or(Stop::Error)?)
    }

    /// The value of that number among the rest, each range as long as its
    /// first column, or row if it has only one.
    fn choose(&self, values: &[Expression]) -> Reckoned<Result> {
        let Some((index, values)) = values.split_first() else { return Err(Stop::Error) };
        let index = self.number(index)?.nearest().and_then(|n| u16::try_from(n).ok()).filter(|&n| n > 0);
        let mut left = index.ok_or(Stop::NotAvailable)? - 1;
        for value in values {
            let count = match value {
                Expression::Range(Some(first), Some(last)) => {
                    let level = first.row == last.row;
                    let more = if level { last.column.checked_sub(first.column) } else { last.row.checked_sub(first.row) };
                    let count = more.ok_or(Stop::Error)? + 1;
                    if left < count {
                        return self.cell(if level { Name { column: first.column + left, ..*first } } else { Name { row: first.row + left, ..*first } });
                    }
                    count
                }
                Expression::Range(..) => return Err(Stop::Error),
                _ if left == 0 => return self.result(value),
                _ => 1,
            };
            left -= count;
        }
        Err(Stop::NotAvailable)
    }

    /// Goes over every value, and every cell of a range, column by column.
    fn each(&self, values: &[Expression], of: Of, mut act: impl FnMut(&Expression) -> Reckoned<Walk>) -> Reckoned<()> {
        for value in values {
            match value {
                Expression::Range(first, last) => {
                    let (Some(first), Some(last)) = (first, last) else { return Err(Stop::Error) };
                    let rows = first.row.min(last.row)..=first.row.max(last.row);
                    for column in first.column.min(last.column)..=first.column.max(last.column) {
                        let name = |&row: &u16| Name { row, column };
                        let walk = |name: Name, act: &mut dyn FnMut(&Expression) -> Reckoned<Walk>| {
                            self.left.set(self.left.get().checked_sub(1).ok_or(Stop::Error)?);
                            act(&Expression::Cell(name))
                        };
                        if of == Of::Numbers {
                            for (name, _) in self.cells.range(name(rows.start())..=name(rows.end())).filter(|(_, c)| c.formula().is_some()) {
                                walk(*name, &mut act)?;
                            }
                        } else {
                            for row in rows.clone() {
                                if walk(name(&row), &mut act)? == Walk::Enough {
                                    if first.row == last.row {
                                        return Ok(());
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
                Expression::Cell(name) => {
                    if self.cells.get(name).is_some_and(|c| c.formula().is_some()) {
                        act(value)?;
                    }
                }
                _ => {
                    act(value)?;
                }
            }
        }
        Ok(())
    }
}
