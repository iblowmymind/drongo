//! What a user keeps between ITS sessions (ITS 10.0
//! `ITSUserProfileImpl`): the terminal's settings, the current directory,
//! the printer and its options.  As on Services it is a file named for
//! the user (their full name) in the "ITS User Profiles" drawer of their
//! home File Service, lines of `key:value`; where that drawer can't be
//! had, it is kept in the ITS's own `its/config.db`.

use super::Its;
use crate::chs::{property, Name};
use crate::exec::remote::{resolve_for, Place};
use crate::exec::User;
use crate::server::Server;

/// The drawer the booklet names.
pub const DRAWER: &str = "ITS User Profiles";

/// The type of a file that is the ITS's own.
const T_PROFILE: u32 = 4310;

/// The most a profile file may hold.
const MAX_PROFILE: u64 = 64 << 10;

/// The fonts Set Formatting Options offers: its name there, the
/// Interpress font, its points, and what its entry in a profile ends
/// with.
pub const FONTS: [(&str, &str, u32, u32); 5] = [
    ("Terminal15", "Xerox XC1-1-1 Terminal", 8, 2),
    ("Elite12", "Xerox XC1-1-1 Elite-Printwheel", 10, 1),
    ("LetterGothic12", "Xerox XC1-1-1 LetterGothic-Printwheel", 10, 1),
    ("Pica10", "Xerox XC1-1-1 Pica-Printwheel", 12, 0),
    ("BoldfacePS", "Xerox XC1-1-1 BoldPS-Printwheel", 10, 3),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// CTRL-S and CTRL-Q stop and start what is written.
    pub flow: bool,
    /// With flow control, after so many characters a pause of so many
    /// twentieths of a second.
    pub delay: (usize, usize),
    /// Lines on a page and characters on a line; 0 for no end.
    pub height: usize,
    pub width: usize,
    /// The filler sent after a RETURN.
    pub padding: usize,
    pub directory: Option<String>,
    pub crc: bool,
    pub keep_incomplete: bool,
    pub printer: Option<String>,
    pub banner: String,
    /// The first page and the last to print; None for all.
    pub pages: Option<(u16, u16)>,
    /// The paper, as Printing numbers the known sizes.
    pub paper: Option<u16>,
    pub vertical: bool,
    pub justify: bool,
    pub auto_return: bool,
    /// Which of `FONTS`.
    pub font: usize,
    /// These last only for the session.
    pub copies: u16,
    pub staple: bool,
    pub two_sided: bool,
}

impl Default for Profile {
    fn default() -> Profile {
        Profile {
            flow: false,
            delay: (128, 0),
            height: 24,
            width: 79,
            padding: 0,
            directory: None,
            crc: false,
            keep_incomplete: false,
            printer: None,
            banner: String::new(),
            pages: None,
            paper: None,
            vertical: true,
            justify: false,
            auto_return: false,
            font: 1,
            copies: 1,
            staple: false,
            two_sided: false,
        }
    }
}

impl Profile {
    pub fn text(&self) -> String {
        let is = |b: bool| if b { "True" } else { "False" };
        let mut out = String::new();
        let mut line = |key: &str, value: &str| {
            out.push_str(key);
            out.push(':');
            out.extend(value.chars().map(|c| if c.is_control() { ' ' } else { c }));
            out.push('\r');
        };
        line("flowcontrol", is(self.flow));
        if self.flow {
            line("outputPrams", &format!("{},{}", self.delay.0, self.delay.1));
        }
        line("height", &self.height.to_string());
        line("width", &self.width.to_string());
        line("padding", &self.padding.to_string());
        if let Some(d) = &self.directory {
            line("defaultDirectory", d);
        }
        line("xmodemErrorChk", if self.crc { "0" } else { "1" });
        line("xmodemSaveFile", is(self.keep_incomplete));
        if let Some(p) = &self.printer {
            line("printerName", p);
        }
        if !self.banner.is_empty() {
            line("printerMessage", &self.banner);
        }
        line("pagesPrinted", &self.pages.map_or("All".into(), |(a, b)| format!("Specified:{a},{b}")));
        if let Some(p) = self.paper {
            line("paperSize", &p.to_string());
        }
        line("paperOrientation", if self.vertical { "1" } else { "0" });
        line("justify", is(self.justify));
        line("autoCR", is(self.auto_return));
        let (_, name, points, end) = FONTS[self.font.min(FONTS.len() - 1)];
        line("font", &format!("{name}:{points},{end}"));
        out
    }

    /// Read a profile file; what can't be made out stays as it is without
    /// one.
    pub fn parse(t: &str) -> Profile {
        let mut p = Profile::default();
        for l in t.split(['\r', '\n']).take(200).filter(|l| !l.starts_with("--")) {
            let Some((key, value)) = l.split_once(':') else { continue };
            let is = value.eq_ignore_ascii_case("True");
            let number = |high: usize| value.trim().parse::<usize>().ok().filter(|n| *n <= high);
            let pair = |v: &str| v.split_once(',').and_then(|(a, b)| Some((a.trim().parse::<u16>().ok()?, b.trim().parse::<u16>().ok()?)));
            match key.to_ascii_lowercase().as_str() {
                "flowcontrol" => p.flow = is,
                "outputprams" => p.delay = pair(value).map_or(p.delay, |(a, b)| (usize::from(a.max(1)), usize::from(b.min(20)))),
                "height" => p.height = number(200).unwrap_or(p.height),
                "width" => p.width = number(200).unwrap_or(p.width),
                "padding" => p.padding = number(100).unwrap_or(p.padding),
                "defaultdirectory" if !value.is_empty() => p.directory = Some(value.to_string()),
                "xmodemerrorchk" => p.crc = value.trim() == "0",
                "xmodemsavefile" => p.keep_incomplete = is,
                "printername" if !value.is_empty() => p.printer = Some(value.to_string()),
                "printermessage" => p.banner = value.to_string(),
                // A range follows "Specified:", or the key itself.
                "pagesprinted" => p.pages = pair(value.rsplit(':').next().unwrap_or(value)).filter(|(a, b)| *a > 0 && a <= b),
                "papersize" => p.paper = number(usize::from(u16::MAX)).and_then(|n| u16::try_from(n).ok()),
                "paperorientation" => p.vertical = value.trim() != "0",
                "justify" => p.justify = is,
                "autocr" => p.auto_return = is,
                "font" => {
                    let name = value.split(':').next().unwrap_or("");
                    p.font = FONTS.iter().position(|f| f.1.eq_ignore_ascii_case(name)).unwrap_or(p.font);
                }
                _ => {}
            }
        }
        p
    }
}

/// The user's home File Service, if they have one.
fn home(server: &Server, user: &User) -> Option<Name> {
    let n = Name::parse(&user.name, &Name::default());
    let (_, data) = server.chs.retrieve_item(&n, property::USER_DATA).ok()?;
    crate::exec::chs::home_of(&data).filter(|h| !h.object.is_empty())
}

fn drawer(server: &Server, user: &User) -> Option<Place> {
    let home = home(server, user)?;
    resolve_for(server, Some(user), &format!("({home}){DRAWER}")).ok()
}

/// At logon: get the user's profile and take up what it names.
pub fn load(its: &mut Its, user: &User) -> super::Outcome {
    let mut found = None;
    let mut asked = false;
    if home(&its.server, user).is_some() {
        asked = true;
        its.put(&format!("Retrieving user information for ({}) ... ", user.name))?;
        if let Some(mut place) = drawer(&its.server, user) {
            let entry = place.highest(&user.name).filter(|e| e.size <= MAX_PROFILE);
            found = entry.and_then(|e| place.read(&e).ok());
            place.finish();
        }
    }
    let own = its.server.its.profile(&user.name);
    if asked {
        its.say(if found.is_some() || own.is_some() { "done." } else { "failed" })?;
    }
    let p = match found {
        Some(d) => Profile::parse(&d.iter().map(|&b| char::from(b)).collect::<String>()),
        // What was set before the logon stays.
        None => match own {
            Some(p) => p,
            None => return Ok(()),
        },
    };
    let (directory, printer) = (p.directory.clone(), p.printer.clone());
    its.profile = Profile { directory: None, printer: None, ..p };
    if let Some(d) = directory.and_then(|d| super::files::set_directory(its, &d).ok()) {
        its.say(&format!("Current filing directory set to: {d}"))?;
    }
    if let Some(p) = printer.filter(|p| super::print::find(its, p).is_ok()) {
        its.say(&format!("Current printer set to: {p}"))?;
        its.profile.printer = Some(p);
    }
    Ok(())
}

/// At logoff, where something changed: keep the profile.
pub fn store(its: &mut Its, user: &User) -> super::Outcome {
    if !std::mem::take(&mut its.changed) {
        return Ok(());
    }
    its.put("Storing user information...")?;
    let kept = keep(&its.server, user, &its.profile);
    its.say(if kept { "done." } else { "failed" })
}

/// Keep a profile; whether it was.
pub fn keep(server: &Server, user: &User, p: &Profile) -> bool {
    let data: Vec<u8> = p.text().chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect();
    if let Some(mut place) = drawer(server, user) {
        let who = Name::parse(&user.name, &Name::default());
        // The guide gives users read, write and add on the drawer, not
        // remove: a profile there is written over, not made again.
        let r = match place.highest(&user.name) {
            Some(old) => place.replace(&old, &data),
            None => place.store_typed(&user.name, &data, server.file_time(), Some([who.organization, who.domain, who.object]), Some(T_PROFILE)),
        };
        place.finish();
        if r.is_ok() {
            return true;
        }
    }
    server.its.save_profile(&user.name, p).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_is_the_lines_its_10_0_writes() {
        let p = Profile { directory: Some("(Lark)Mine".into()), printer: Some("Quill:PARC:Xerox".into()), paper: Some(1), ..Profile::default() };
        assert_eq!(
            p.text().split('\r').collect::<Vec<_>>(),
            [
                "flowcontrol:False",
                "height:24",
                "width:79",
                "padding:0",
                "defaultDirectory:(Lark)Mine",
                "xmodemErrorChk:1",
                "xmodemSaveFile:False",
                "printerName:Quill:PARC:Xerox",
                "pagesPrinted:All",
                "paperSize:1",
                "paperOrientation:1",
                "justify:False",
                "autoCR:False",
                "font:Xerox XC1-1-1 Elite-Printwheel:10,1",
                "",
            ]
        );
    }

    #[test]
    fn a_profile_comes_back_from_its_file() {
        let p = Profile {
            flow: true,
            delay: (24, 1),
            height: 0,
            width: 132,
            padding: 7,
            crc: true,
            keep_incomplete: true,
            banner: "For Ann: urgent".into(),
            pages: Some((2, 5)),
            vertical: false,
            justify: true,
            font: 4,
            ..Profile::default()
        };
        assert_eq!(Profile::parse(&p.text()), p);
        assert_eq!(Profile::parse("-- height:3\rheight:9999\rnonsense\rwidth:x\r"), Profile::default());
    }
}
