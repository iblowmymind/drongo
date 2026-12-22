//! A filter that matches pathnames, as the Services 11.2 File Service
//! takes it (NSFileNameInternalImpl, ContainedFileDImpl); SDS refuses it.

use super::attributes::{VERSION_HIGHEST, VERSION_LOWEST};
use crate::xns::xchar;

/// A file or a directory on the way down from the directory listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: Vec<u8>,
    pub version: u16,
    /// The lowest and highest versions of its name in its directory.
    pub versions: (u16, u16),
}

/// What one place in a pattern takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Take {
    /// `*`: any run of characters of one name.
    Run,
    /// `**`: any run of characters, on into further names.
    Deep,
    /// `#`: any one character.
    One,
    /// This character, without case.
    Letter(u16),
}

/// One part of a pattern, between the `/`s.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    takes: Vec<Take>,
    /// The version after its `!`; with none, any version passes.
    version: Option<u16>,
}

/// A pathname with `*`, `#` and `**` in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern(Vec<Part>);

/// The most digits a version has.
const VERSION_DIGITS: usize = 6;

/// The longest pattern looked at, so that no filter can keep the server
/// busy.
const MAX_PATTERN: usize = 256;

impl Pattern {
    /// None for a pattern that is no pathname: empty, with an empty part
    /// (one `/` may end it), a quote with nothing after it, or no number
    /// for a version.
    pub fn parse(text: &[u8]) -> Option<Pattern> {
        if text.is_empty() || text.len() > MAX_PATTERN {
            return None;
        }
        let mut parts = Vec::new();
        let text = xchar::letters(text);
        let mut rest = text.as_slice();
        while !rest.is_empty() {
            let (part, after) = Part::parse(rest)?;
            parts.push(part);
            rest = after;
        }
        Some(Pattern(parts))
    }

    /// Whether it names the last of `steps`.
    pub fn matches(&self, steps: &[Step]) -> bool {
        matches(&self.0, steps)
    }
}

impl Part {
    /// The part `text` begins with, and what follows its `/`.
    fn parse(text: &[u16]) -> Option<(Part, &[u16])> {
        let mut takes = Vec::new();
        let mut version = None;
        let mut i = 0;
        while let Some(&c) = text.get(i) {
            i += 1;
            // Only the first character set has letters with a meaning.
            let take = match u8::try_from(c).unwrap_or_default() {
                b'/' => break,
                b'!' => {
                    let digits = text.get(i..)?;
                    let end = digits.iter().position(|c| *c == u16::from(b'/')).unwrap_or(digits.len());
                    let digits: Vec<u8> = digits.get(..end)?.iter().map(|c| u8::try_from(*c).unwrap_or_default()).collect();
                    version = Some(match digits.as_slice() {
                        b"+" => VERSION_HIGHEST,
                        b"-" => VERSION_LOWEST,
                        n if n.len() <= VERSION_DIGITS => std::str::from_utf8(n).ok()?.parse().ok()?,
                        _ => return None,
                    });
                    i += end + 1;
                    break;
                }
                b'*' if takes.last() == Some(&Take::Run) => {
                    takes.pop();
                    Take::Deep
                }
                b'*' if takes.last() == Some(&Take::Deep) => continue,
                b'*' => Take::Run,
                b'#' => Take::One,
                b'\'' => {
                    let quoted = *text.get(i)?;
                    i += 1;
                    Take::Letter(quoted)
                }
                _ => Take::Letter(c),
            };
            takes.push(take);
        }
        (!takes.is_empty()).then(|| (Part { takes, version }, text.get(i..).unwrap_or_default()))
    }

    fn takes_version(&self, step: &Step) -> bool {
        match self.version {
            None => true,
            Some(VERSION_HIGHEST) => step.version == step.versions.1,
            Some(VERSION_LOWEST) => step.version == step.versions.0,
            Some(v) => step.version == v,
        }
    }
}

fn matches(parts: &[Part], steps: &[Step]) -> bool {
    let Some((part, others)) = parts.split_first() else { return steps.is_empty() };
    // `**` alone stands for no directory too.
    if part.takes == [Take::Deep] && !others.is_empty() && matches(others, steps) {
        return true;
    }
    let deepest = if part.takes.contains(&Take::Deep) { steps.len() } else { steps.len().min(1) };
    (1..=deepest).any(|n| {
        let (own, below) = steps.split_at(n);
        own.last().is_some_and(|last| part.takes_version(last)) && names(&part.takes, own) && matches(others, below)
    })
}

/// Whether one part takes all these names, one after the other.
fn names(takes: &[Take], steps: &[Step]) -> bool {
    // The places in the pattern reached so far, all at once, so that no
    // pattern takes longer than its length times the names'.
    let close = |at: &mut Vec<bool>| {
        for (i, t) in takes.iter().enumerate() {
            if at.get(i) == Some(&true) && matches!(t, Take::Run | Take::Deep) {
                if let Some(next) = at.get_mut(i + 1) {
                    *next = true;
                }
            }
        }
    };
    let mut at = vec![false; takes.len() + 1];
    if let Some(first) = at.first_mut() {
        *first = true;
    }
    close(&mut at);
    for (n, step) in steps.iter().enumerate() {
        if n > 0 {
            // Only `**` goes on into the next name.
            for (i, here) in at.iter_mut().enumerate() {
                *here &= takes.get(i) == Some(&Take::Deep);
            }
            close(&mut at);
        }
        for c in xchar::letters(&step.name) {
            let mut next = vec![false; at.len()];
            for (i, t) in takes.iter().enumerate().filter(|(i, _)| at.get(*i) == Some(&true)) {
                let to = match t {
                    Take::Run | Take::Deep => i,
                    Take::One => i + 1,
                    Take::Letter(b) if *b == c => i + 1,
                    Take::Letter(_) => continue,
                };
                if let Some(to) = next.get_mut(to) {
                    *to = true;
                }
            }
            at = next;
            close(&mut at);
        }
    }
    at.last() == Some(&true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(path: &str) -> Vec<Step> {
        path.split('/').map(|name| Step { name: name.into(), version: 2, versions: (1, 2) }).collect()
    }

    fn takes(pattern: &str, path: &str) -> bool {
        Pattern::parse(pattern.as_bytes()).unwrap().matches(&steps(path))
    }

    #[test]
    fn a_star_stays_within_one_name_and_two_go_on_into_further_ones() {
        assert!(takes("memos/*.mesa", "Memos/Tool.mesa"));
        assert!(!takes("memos/*.mesa", "Memos/Old/Tool.mesa"));
        assert!(!takes("*.mesa", "Memos/Tool.mesa"));
        assert!(takes("**/*.mesa", "Tool.mesa"));
        assert!(takes("**/*.mesa", "Memos/Old/Tool.mesa"));
        assert!(takes("Memos/**", "Memos/Old/Tool.mesa"));
        assert!(takes("Me**.mesa", "Memos/Old/Tool.mesa"));
        assert!(!takes("Me**.bcd", "Memos/Old/Tool.mesa"));
        assert!(takes("M#mos/Tool'*", "Memos/Tool*"));
        assert!(!takes("Memos/Tool'*", "Memos/Tools"));
        assert!(!takes("Memos", "Memos/Tool"));
    }

    #[test]
    fn the_letters_of_another_character_set_mean_nothing_of_their_own() {
        let step = |name: &[u8]| Step { name: name.to_vec(), version: 1, versions: (1, 1) };
        let name = step(b"\xff\x30\x2f\x21\x27\x2a");
        let takes = |pattern: &[u8]| Pattern::parse(pattern).unwrap().matches(std::slice::from_ref(&name));
        assert!(takes(&name.name));
        assert!(takes(b"\xff\x30\x2f\xff\x00*!1"));
        assert!(!takes(b"\xff\x30\x2f\x21\x27\x41"));
    }

    #[test]
    fn a_pattern_without_a_version_takes_every_version() {
        assert!(takes("Tool", "Tool"));
        assert!(takes("Tool!2", "Tool"));
        assert!(!takes("Tool!1", "Tool"));
        assert!(takes("Tool!+", "Tool"));
        assert!(!takes("Tool!-", "Tool"));
        assert!(takes("Memos!+/Tool!2", "Memos/Tool"));
    }

    #[test]
    fn a_pattern_that_is_no_pathname_is_refused() {
        for bad in ["", "/a", "a//b", "!1", "a!", "a!x", "a!1234567", "a!65536", "a'"] {
            assert_eq!(Pattern::parse(bad.as_bytes()), None, "{bad}");
        }
        assert_eq!(Pattern::parse(b"a/"), Pattern::parse(b"a"));
        assert_eq!(Pattern::parse(&[b'*'; MAX_PATTERN + 1]), None);
    }
}
