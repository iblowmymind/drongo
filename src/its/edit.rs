//! The field editor (ITS 10.0 `ITSEditParserImpl`): text is typed in at a
//! position, which starts at the field's beginning (Edit) or its end
//! (Append) and moves on over what is there with CTRL-F.

use super::tty::{word_start, Kind, Show, BS, CTRL_C, CTRL_F, CTRL_R, CTRL_W, CTRL_X, DEL, ESC};
use super::{Its, Stop};

/// The longest text a field takes.
pub const MAX_TEXT: usize = 12_000;

/// Where CTRL-F and a key moves to from `at`: in front of the next of
/// `ends`, a RETURN apart, once past something else than them.
fn onward(t: &[char], at: usize, ends: &[char]) -> usize {
    let mut past = false;
    for (i, c) in t.iter().enumerate().skip(at) {
        if ends.contains(c) {
            if past {
                return i;
            }
        } else if *c != '\n' {
            past = true;
        }
    }
    t.len()
}

/// The text before the position as CTRL-R shows it: all of a short one,
/// else the last 30 words, from a line's start if one is among them.
fn context(before: &[char]) -> (bool, &[char]) {
    if before.len() < 30 {
        return (false, before);
    }
    let back = |words: usize| {
        let mut n = before.len();
        for _ in 0..words {
            n = word_start(&before[..n]);
        }
        n
    };
    let (far, near) = (back(30), back(10));
    let line = before[far..near].iter().position(|c| *c == '\n').map(|i| far + i + 1);
    let from = line.unwrap_or(far);
    (from > 0, &before[from..])
}

impl Its<'_> {
    /// Edit `text`, of at most `max` characters: ESC ends, keeping what is
    /// after the position; CTRL-C leaves the text as it was.
    pub fn edit(&mut self, prompt: &str, text: &mut String, append: bool, max: usize) -> Result<(), Stop> {
        self.editing = true;
        let r = self.edit_field(prompt, text, append, max);
        self.editing = false;
        r
    }

    fn edit_field(&mut self, prompt: &str, text: &mut String, append: bool, max: usize) -> Result<(), Stop> {
        let mut rest: Vec<char> = text.chars().collect();
        let mut before: Vec<char> = if append { std::mem::take(&mut rest) } else { Vec::new() };
        // What CTRL-X goes back to.
        let mut kept = before.clone();
        self.put(prompt)?;
        self.fresh()?;
        let mut told = false;
        loop {
            self.waits = 0;
            match self.key()? {
                ESC => break,
                CTRL_C => return Err(Stop::Cancel),
                CTRL_R => {
                    self.fresh()?;
                    let (cut, shown) = context(&before);
                    let shown: String = shown.iter().collect();
                    if cut {
                        self.put("(...)")?;
                    }
                    self.put(&shown)?;
                }
                CTRL_X => {
                    self.put("XXX\n")?;
                    before.clone_from(&kept);
                }
                CTRL_F => {
                    let to = match self.key()? {
                        ESC => continue,
                        CTRL_C => return Err(Stop::Cancel),
                        b'\r' => onward(&rest, 0, &['\n']),
                        b'.' => onward(&rest, 0, &['.', '?', '!']),
                        b' ' => onward(&rest, 0, &['.', '?', '!', ' ']),
                        k => {
                            let mut pattern = String::new();
                            if (32..127).contains(&k) {
                                pattern.push(char::from(k));
                            }
                            self.fresh()?;
                            self.field("pattern (press ESC to terminate): ", &mut pattern, Kind::Text, Show::Again, 125)?;
                            self.fresh()?;
                            let p: Vec<char> = pattern.chars().collect();
                            if p.is_empty() {
                                continue;
                            }
                            match rest.windows(p.len()).position(|w| w == p) {
                                Some(i) => i + p.len(),
                                None => {
                                    self.say(" - pattern not found.")?;
                                    continue;
                                }
                            }
                        }
                    };
                    let passed: Vec<char> = rest.drain(..to).collect();
                    self.put(&passed.iter().collect::<String>())?;
                    before.extend(passed);
                    kept.clone_from(&before);
                }
                BS | DEL => {
                    if let Some(c) = before.pop() {
                        self.put(&format!("\\{c}"))?;
                    }
                }
                CTRL_W => {
                    let gone: String = before.split_off(word_start(&before)).into_iter().collect();
                    if !gone.is_empty() {
                        self.put(&format!("({gone})"))?;
                    }
                }
                k => {
                    let c = if k == b'\r' { '\n' } else { char::from(k) };
                    if before.len() < MAX_TEXT {
                        before.push(c);
                        self.put(c.encode_utf8(&mut [0; 4]))?;
                    } else if !std::mem::replace(&mut told, true) {
                        self.put("\n\nThe maximum length for this field has been reached.  The contents of the field will be truncated.")?;
                        self.fresh()?;
                    }
                }
            }
        }
        self.fresh()?;
        let room = max.saturating_sub(rest.len());
        if before.len() > room {
            self.newline()?;
            self.say("Field has become too large.")?;
            self.say("You may truncate the current edit or abort to retain the previous edit.")?;
            self.say("Enter \"Y\" to truncate, \"N\" or Control-C to abort edit.")?;
            if !self.yes("Truncate field?  (Y/N): ")? {
                return Ok(());
            }
            self.put("Partial save of edit...")?;
            self.say(&format!("{} characters truncated.", before.len() - room))?;
            before.truncate(room);
        }
        before.extend(rest);
        *text = before.into_iter().collect();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn control_f_moves_in_front_of_the_next_word_sentence_or_line_end() {
        let t = chars("See you tomorrow. Bye, Fred");
        let to = |from: usize, ends: &[char]| t[..onward(&t, from, ends)].iter().collect::<String>();
        assert_eq!(to(0, &['.', '?', '!', ' ']), "See");
        assert_eq!(to(3, &['.', '?', '!', ' ']), "See you");
        assert_eq!(to(0, &['.', '?', '!']), "See you tomorrow");
        assert_eq!(to(0, &['\n']), "See you tomorrow. Bye, Fred");
        assert_eq!(onward(&chars("\n\nOne\nTwo"), 0, &['\n']), 5);
    }

    #[test]
    fn a_long_text_is_shown_again_by_its_last_words() {
        let t = chars(&(1..=50).map(|n| format!("w{n} ")).collect::<String>());
        let (cut, shown) = context(&t);
        assert!(cut);
        assert!(shown.iter().collect::<String>().starts_with("w21 "));
        assert_eq!(context(&chars("short")), (false, &chars("short")[..]));
    }
}
