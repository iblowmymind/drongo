//! What the web client keeps in the prefix (`web/`): its appearance, as an
//! administrator chose it for everyone, each person's preferences, and the
//! screen fonts documents are drawn with.

use crate::prefix::{Db, Error, SETTINGS};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use xerox_documents::store::{Added, StoreError};
use xerox_documents::Missing;

/// The largest logo or background picture, in bytes.
pub const MAX_PICTURE: usize = 4 << 20;
/// The largest file screen fonts are taken from: a compact disc.
pub const MAX_FONTS: u64 = 1 << 30;
/// The longest side of one, in pixels.
const MAX_SIDE: u32 = 4096;
/// The longest name shown in place of the server's, in characters.
const MAX_NAME: usize = 60;
/// The longest a person's saved preferences may be, in bytes.
const MAX_PREFERENCES: usize = 32 << 10;

/// The most missing fonts remembered.
const MAX_MISSING: usize = 200;

/// A color: red, green, blue.
pub type Color = [u8; 3];

/// The colors an administrator chooses; the others follow from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub bar: Color,
    pub background: Color,
    pub accent: Color,
    pub icons: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// The Manager's own look.
    #[default]
    Default,
    Gray,
    Teal,
    Green,
    Plum,
    Brick,
    Own { light: Colors, dark: Colors },
}

/// The ready themes and their names in the API.
const READY: [(&str, Theme); 6] = [
    ("default", Theme::Default),
    ("gray", Theme::Gray),
    ("teal", Theme::Teal),
    ("green", Theme::Green),
    ("plum", Theme::Plum),
    ("brick", Theme::Brick),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    /// Shown in place of the server's name, unless empty.
    pub name: String,
    pub theme: Theme,
}

/// Which of the two pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Logo,
    Background,
}

impl Picture {
    pub fn parse(s: &str) -> Option<Picture> {
        match s {
            "logo" => Some(Picture::Logo),
            "background" => Some(Picture::Background),
            _ => None,
        }
    }

    fn file(self) -> &'static str {
        match self {
            Picture::Logo => "logo",
            Picture::Background => "background",
        }
    }
}

/// Why something is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The name is too long or has control characters.
    Name,
    /// Not a color as `#RRGGBB`, or no such theme.
    Theme,
    /// Not a PNG or JPEG picture.
    NotAPicture,
    /// More bytes than [`MAX_PICTURE`] or a side past [`MAX_SIDE`].
    PictureTooLarge,
    Preferences,
    /// A part of a file that does not follow the one before.
    OutOfTurn,
    Failed,
}

impl Colors {
    fn json(&self) -> Value {
        let text = |[r, g, b]: Color| format!("#{r:02X}{g:02X}{b:02X}");
        json!({"bar": text(self.bar), "background": text(self.background), "accent": text(self.accent), "icons": text(self.icons)})
    }

    fn parse(v: &Value) -> Option<Colors> {
        let color = |key: &str| -> Option<Color> {
            let hex = v.get(key)?.as_str()?.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
            let n = u32::from_str_radix(hex, 16).ok()?;
            let [_, r, g, b] = n.to_be_bytes();
            Some([r, g, b])
        };
        Some(Colors { bar: color("bar")?, background: color("background")?, accent: color("accent")?, icons: color("icons")? })
    }
}

impl Appearance {
    pub fn json(&self) -> Value {
        let theme = match self.theme {
            Theme::Own { light, dark } => json!({"light": light.json(), "dark": dark.json()}),
            ready => READY.iter().find(|(_, t)| *t == ready).map_or(Value::Null, |(n, _)| json!(n)),
        };
        json!({"name": self.name, "theme": theme})
    }

    pub fn parse(v: &Value) -> Result<Appearance, Refused> {
        let name = v.get("name").and_then(Value::as_str).unwrap_or("").trim();
        if name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
            return Err(Refused::Name);
        }
        let theme = match v.get("theme") {
            Some(Value::String(s)) => READY.iter().find(|(n, _)| n == s).map(|(_, t)| *t),
            Some(own) => own.get("light").and_then(Colors::parse).zip(own.get("dark").and_then(Colors::parse)).map(|(light, dark)| Theme::Own { light, dark }),
            None => Some(Theme::Default),
        };
        Ok(Appearance { name: name.into(), theme: theme.ok_or(Refused::Theme)? })
    }
}

/// A picture's width and height, if it is a PNG or a JPEG.  Its bytes are
/// never made part of a page: the client decodes them and paints pixels.
fn measure(b: &[u8]) -> Option<(u32, u32)> {
    let be = |at: usize, n: usize| b.get(at..at + n).map(|s| s.iter().fold(0u32, |a, x| a << 8 | u32::from(*x)));
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return (b.get(12..16)? == b"IHDR").then_some((be(16, 4)?, be(20, 4)?));
    }
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        let marker = be(at, 2)?;
        match marker {
            // A frame's header, of any kind but the tables between them.
            0xFFC0..=0xFFC3 | 0xFFC5..=0xFFC7 | 0xFFC9..=0xFFCB | 0xFFCD..=0xFFCF => return Some((be(at + 7, 2)?, be(at + 5, 2)?)),
            0xFFFF => at += 1,
            0xFF01..=0xFFFE => at += 2 + usize::try_from(be(at + 2, 2)?).ok().filter(|n| *n >= 2)?,
            _ => return None,
        }
    }
}

pub struct Store {
    db: Db,
    dir: std::path::PathBuf,
    /// The screen fonts and dictionaries, one set for everyone.
    pub fonts: xerox_documents::store::Store,
    /// Fonts documents asked for since the fonts last changed.
    missing: Mutex<BTreeSet<Missing>>,
    /// Files coming in parts, by who sends them.
    coming: Mutex<std::collections::HashMap<String, Vec<u8>>>,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), SETTINGS)?, dir: dir.into(), fonts: xerox_documents::store::Store::open(&dir.join("fonts"))?, missing: Mutex::default(), coming: Mutex::default() })
    }

    /// Whether the client is served.
    pub fn on(&self) -> bool {
        self.db.setting("off").is_none()
    }

    pub fn set_on(&self, on: bool) -> Result<(), Refused> {
        self.db.set_setting("off", (!on).then_some("off")).map_err(|_| Refused::Failed)
    }

    /// Remember what a document lacked, for the Manager's page.
    pub fn note_missing(&self, fonts: Vec<Missing>) {
        let mut all = self.missing.lock().unwrap_or_else(PoisonError::into_inner);
        let room = MAX_MISSING.saturating_sub(all.len());
        all.extend(fonts.into_iter().take(room));
    }

    pub fn missing(&self) -> Vec<Missing> {
        self.missing.lock().unwrap_or_else(PoisonError::into_inner).iter().cloned().collect()
    }

    pub fn install_fonts(&self, bytes: &[u8]) -> Result<Added, StoreError> {
        let added = self.fonts.install(bytes)?;
        self.missing.lock().unwrap_or_else(PoisonError::into_inner).clear();
        Ok(added)
    }

    /// An installed file's size, and when it was put there.
    pub fn font_file(&self, name: &str) -> (u64, i64) {
        let at = |m: std::fs::Metadata| m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        std::fs::metadata(self.dir.join("fonts").join(name)).map_or((0, 0), |m| (m.len(), at(m)))
    }

    /// The next part of a file of `size` bytes from `who`; the whole once
    /// it is here.  A file begun again starts over.
    pub fn take_part(&self, who: &str, at: u64, size: u64, part: &[u8]) -> Result<Option<Vec<u8>>, Refused> {
        let mut coming = self.coming.lock().unwrap_or_else(PoisonError::into_inner);
        if at == 0 {
            // One at a time, so that nobody fills the memory with halves.
            coming.clear();
        }
        let whole = coming.entry(who.to_string()).or_default();
        let next = at + part.len() as u64;
        if whole.len() as u64 != at || next > size || part.is_empty() {
            coming.remove(who);
            return Err(Refused::OutOfTurn);
        }
        whole.extend_from_slice(part);
        Ok(if next == size { coming.remove(who) } else { None })
    }

    pub fn appearance(&self) -> Appearance {
        self.db.setting("appearance").and_then(|t| serde_json::from_str(&t).ok()).and_then(|v| Appearance::parse(&v).ok()).unwrap_or_default()
    }

    pub fn set_appearance(&self, a: &Appearance) -> Result<(), Refused> {
        self.db.set_setting("appearance", Some(&a.json().to_string())).map_err(|_| Refused::Failed)
    }

    pub fn picture(&self, which: Picture) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(which.file())).ok().filter(|b| b.len() <= MAX_PICTURE)
    }

    /// Whether there is one, without reading it: a stamp that changes with
    /// the picture, so the client fetches it again only then.
    pub fn picture_stamp(&self, which: Picture) -> Option<String> {
        self.db.setting(which.file())
    }

    /// Keep a picture, or go back to none.
    pub fn set_picture(&self, which: Picture, bytes: Option<&[u8]>) -> Result<(), Refused> {
        let path = self.dir.join(which.file());
        let failed = |_| Refused::Failed;
        match bytes {
            Some(b) => {
                if b.len() > MAX_PICTURE {
                    return Err(Refused::PictureTooLarge);
                }
                let (w, h) = measure(b).filter(|(w, h)| *w > 0 && *h > 0).ok_or(Refused::NotAPicture)?;
                if w.max(h) > MAX_SIDE {
                    return Err(Refused::PictureTooLarge);
                }
                crate::fs::write_atomic(&path, b).map_err(|_| Refused::Failed)?;
                let stamp: [u8; 8] = crate::prefix::secret::random().map_err(|_| Refused::Failed)?;
                self.db.set_setting(which.file(), Some(&format!("{:016x}", u64::from_be_bytes(stamp)))).map_err(failed)
            }
            None => {
                self.db.set_setting(which.file(), None).map_err(failed)?;
                match std::fs::remove_file(&path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Refused::Failed),
                    Ok(()) | Err(_) => Ok(()),
                }
            }
        }
    }

    /// What a person chose in Settings, as the client wrote it: the server
    /// does not look inside.
    pub fn preferences(&self, who: &str) -> Value {
        self.db.setting(&key(who)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
    }

    pub fn set_preferences(&self, who: &str, v: &Value) -> Result<(), Refused> {
        let text = v.to_string();
        if !v.is_object() || text.len() > MAX_PREFERENCES {
            return Err(Refused::Preferences);
        }
        self.db.set_setting(&key(who), Some(&text)).map_err(|_| Refused::Failed)
    }
}

fn key(who: &str) -> String {
    format!("preferences of {}", who.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(tag: &str) -> Store {
        let d = std::env::temp_dir().join(format!("drongo-web-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Store::open(&d).unwrap()
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        [b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(), &w.to_be_bytes(), &h.to_be_bytes(), &[8, 2, 0, 0, 0]].concat()
    }

    #[test]
    fn the_appearance_is_the_managers_own_until_one_is_chosen_and_comes_back_as_chosen() {
        let s = store("appearance");
        assert_eq!(s.appearance(), Appearance::default());
        let c = json!({"bar": "#B0430C", "background": "#212E58", "accent": "#B0430C", "icons": "#FFF7EC"});
        for theme in [json!("teal"), json!({"light": c, "dark": c})] {
            let v = json!({"name": "Quillfeather Instruments", "theme": theme});
            let a = Appearance::parse(&v).unwrap();
            s.set_appearance(&a).unwrap();
            assert_eq!((s.appearance(), s.appearance().json()), (a, v));
        }
        for theme in [json!("chrome"), json!({"light": c}), json!({"light": c, "dark": {"bar": "red"}}), json!(3)] {
            assert_eq!(Appearance::parse(&json!({"theme": theme})), Err(Refused::Theme), "{theme}");
        }
        assert_eq!(Appearance::parse(&json!({"name": "a\nb"})), Err(Refused::Name));
        assert_eq!(Appearance::parse(&json!({"name": "é".repeat(61)})), Err(Refused::Name));
    }

    #[test]
    fn a_file_in_parts_is_whole_only_when_every_part_came_in_order() {
        let s = store("parts");
        assert_eq!(s.take_part("Ann", 0, 6, b"abc"), Ok(None));
        assert_eq!(s.take_part("Ann", 3, 6, b"def"), Ok(Some(b"abcdef".to_vec())));
        assert_eq!(s.take_part("Ann", 3, 6, b"def"), Err(Refused::OutOfTurn), "it was taken");
        s.take_part("Ann", 0, 6, b"abc").unwrap();
        assert_eq!(s.take_part("Ann", 3, 6, b"defg"), Err(Refused::OutOfTurn), "more than it said");
        assert_eq!(s.take_part("Ann", 0, 0, b""), Err(Refused::OutOfTurn));
    }

    #[test]
    fn only_png_and_jpeg_pictures_of_a_bounded_size_are_kept() {
        let s = store("pictures");
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 1, 0xFF, 0xC0, 0, 11, 8, 0, 40, 0, 60, 1];
        assert_eq!(measure(&jpeg), Some((60, 40)));
        s.set_picture(Picture::Logo, Some(&jpeg)).unwrap();
        let first = s.picture_stamp(Picture::Logo);
        s.set_picture(Picture::Logo, Some(&png(64, 64))).unwrap();
        assert!(first.is_some() && s.picture_stamp(Picture::Logo) != first);
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
        for bad in [svg.as_slice(), b"", b"GIF89a", &png(0, 5), &jpeg[..12], &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]] {
            assert_eq!(s.set_picture(Picture::Logo, Some(bad)), Err(Refused::NotAPicture), "{bad:?}");
        }
        assert_eq!(s.set_picture(Picture::Logo, Some(&png(5000, 10))), Err(Refused::PictureTooLarge));
        assert_eq!(s.picture(Picture::Logo), Some(png(64, 64)), "what is refused changes nothing");
        assert_eq!(s.picture(Picture::Background), None);
        s.set_picture(Picture::Logo, None).unwrap();
        s.set_picture(Picture::Logo, None).unwrap();
        assert_eq!((s.picture(Picture::Logo), s.picture_stamp(Picture::Logo)), (None, None));
    }
}
