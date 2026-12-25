//! The box for a network number, which writes it the way one writes a
//! serial number: it takes digits, and the dashes come by themselves, from
//! the left (`1-050-324`).  The digits are the number, the dashes only its
//! looks, as in Services; so once the box is left it shows the number as
//! Xerox groups it, from the right (`1-500-0` becomes `15-000`).

use super::{kit, widgets};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{self, Key};

/// The digits of the largest one, 4-294-967-294.
const DIGITS: usize = 10;

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// The number in the box, or why there is none.
pub fn read(text: &str) -> Result<u32, String> {
    digits(text).parse::<u32>().ok().filter(|n| (1..u32::MAX).contains(n)).ok_or_else(|| t!("shared-network-number-range", max = kit::xerox_number(u64::from(u32::MAX - 1))))
}

/// What to say beside the box `r`: nothing yet of a number that begins
/// with zeros.
pub fn problem(text: &str, r: &egui::Response) -> Option<String> {
    let begun = r.has_focus() && digits(text).chars().all(|c| c == '0');
    read(text).err().filter(|_| !begun)
}

/// A number, dashes or not, as the box shows it when nobody types in it.
pub fn settled(text: &str) -> String {
    digits(text).parse().map(kit::xerox_number).unwrap_or_default()
}

/// Digits as they are typed: a dash after each full group but the last.
fn grouped(digits: &str) -> String {
    let mut out = String::new();
    for (n, c) in digits.chars().enumerate() {
        out.push(c);
        if n % 3 == 0 && n + 1 < DIGITS {
            out.push('-');
        }
    }
    out
}

/// The key that changed the box, where that matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Typed,
    Backspace,
    Delete,
}

impl Change {
    fn of(input: &egui::InputState) -> Change {
        if input.key_pressed(Key::Backspace) {
            Change::Backspace
        } else if input.key_pressed(Key::Delete) {
            Change::Delete
        } else {
            Change::Typed
        }
    }
}

/// What the box holds after `was` was edited to `now`, and where its cursor
/// goes from `at`, both in characters.
fn edited(was: &str, now: &str, at: usize, change: Change) -> (String, usize) {
    let mut all = digits(now);
    let mut before = now.chars().take(at).filter(char::is_ascii_digit).count();
    let same = all == digits(was);
    match change {
        // A dash taken out would come back: the digit beyond it goes too.
        Change::Backspace if same && before > 0 => {
            before -= 1;
            all.remove(before);
        }
        Change::Delete if same && before < all.len() => drop(all.remove(before)),
        Change::Typed | Change::Backspace | Change::Delete => {
            if same || all.len() > DIGITS {
                let added = now.chars().count().saturating_sub(was.chars().count());
                return (was.to_string(), at.saturating_sub(added));
            }
        }
    }
    let to = grouped(&all.chars().take(before).collect::<String>()).chars().count();
    (grouped(&all), to)
}

/// The box; `edit` gives it its width and looks.
pub fn field(ui: &mut egui::Ui, value: &mut String, edit: impl FnOnce(egui::TextEdit) -> egui::TextEdit) -> egui::Response {
    let was = value.clone();
    let change = ui.input(Change::of);
    let mut out = edit(widgets::text_edit(value)).show(ui);
    let response = out.response.response;
    if *value != was {
        let at = out.state.cursor.char_range().map_or(value.len(), |r| r.primary.index.into());
        let (text, to) = edited(&was, value, at, change);
        *value = text;
        out.state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(to))));
        out.state.store(ui.ctx(), response.id);
    }
    if !response.has_focus() {
        *value = settled(value);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the box shows after each of `keys`; `<` is Backspace.
    fn typing(keys: &str) -> Vec<String> {
        let (mut text, mut at) = (String::new(), 0);
        keys.chars()
            .map(|k| {
                let mut now = text.clone();
                let change = if k == '<' {
                    at -= 1;
                    now.remove(at);
                    Change::Backspace
                } else {
                    now.insert(at, k);
                    at += 1;
                    Change::Typed
                };
                (text, at) = edited(&text, &now, at, change);
                text.clone()
            })
            .collect()
    }

    #[test]
    fn dashes_come_by_themselves_as_digits_are_typed() {
        assert_eq!(typing("1050324"), ["1-", "1-0", "1-05", "1-050-", "1-050-3", "1-050-32", "1-050-324-"]);
        assert_eq!(typing("42949672945").last().unwrap(), "4-294-967-294", "no more than ten digits");
        assert_eq!(typing("1-x050H").last().unwrap(), "1-050-", "nothing but digits");
    }

    #[test]
    fn a_number_typed_settles_into_xerox_groups_and_is_the_digits_typed() {
        for (keys, shown, n) in [
            ("1", "0-001", 1),
            ("66", "0-066", 66),
            ("0066", "0-066", 66),
            ("150", "0-150", 150),
            ("1050", "1-050", 1050),
            ("15000", "15-000", 15_000),
            ("150000", "150-000", 150_000),
            ("4294967294", "4-294-967-294", 4_294_967_294),
        ] {
            let typed = typing(keys).pop().unwrap();
            assert_eq!((settled(&typed).as_str(), read(&typed)), (shown, Ok(n)), "{keys}");
            assert_eq!(settled(shown), shown, "a number at rest stays as it is");
        }
        assert_eq!(settled(""), "");
        for out in ["", "0-000", "4-294-967-295", "9-999-999-999"] {
            assert_eq!(read(out), Err(t!("shared-network-number-range", max = "4-294-967-294")), "{out}");
        }
    }

    #[test]
    fn backspace_and_delete_go_through_the_dashes() {
        assert_eq!(typing("10503<<<<<")[5..], ["1-050-", "1-05", "1-0", "1-", ""]);
        assert_eq!(edited("15-000", "15000", 2, Change::Backspace), ("1-000-".into(), 2));
        assert_eq!(edited("1-050-324", "1050-324", 1, Change::Delete), ("1-503-24".into(), 2));
    }

    #[test]
    fn an_edit_in_the_middle_keeps_the_cursor_by_its_digit() {
        assert_eq!(edited("1-050-324", "1-9050-324", 3, Change::Typed), ("1-905-032-4".into(), 3));
        assert_eq!(edited("15-000", "15x-000", 3, Change::Typed), ("15-000".into(), 2), "a letter changes nothing");
        assert_eq!(edited("4-294-967-294", "4-2994-967-294", 4, Change::Typed), ("4-294-967-294".into(), 3), "nor does an eleventh digit");
    }

    #[test]
    fn a_number_pasted_is_its_digits() {
        for (pasted, shown) in [("15000", "15-000"), ("15-000", "15-000"), (" 1-050\n", "1-050")] {
            assert_eq!(settled(&edited("", pasted, pasted.len(), Change::Typed).0), shown);
        }
    }
}
