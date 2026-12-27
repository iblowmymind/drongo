//! The files in a printer's ten folders: Add, Delete and List Data Files
//! (SDS 14 `PSExecEImpl`), and the commands of their own that fonts and
//! test patterns have (Services 11.0 `PSExecBImpl` and `PSExecEImpl`).

use super::{problem, select_printer, Outcome, Session, Stop};
use crate::exec::format::local_date;
use crate::print::spooler::{DataFile, Folder, FontKind, Printer, Status, MAX_DATA_FILE};

fn choose_folder(s: &mut Session) -> Result<Option<Folder>, Stop> {
    let items: Vec<String> = Folder::ALL.iter().map(|f| f.text().to_string()).collect();
    Ok(s.choose("Printer Data Directory", &items)?.map(|i| Folder::ALL[i]))
}

pub fn add(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let Some(folder) = choose_folder(s)? else { return Ok(()) };
    // SDS's desktop is here the host's folders.
    let host = s.choose_default("Source Location", &["Host", "File Service"], Some(1))? == 0;
    let files = if host { from_host(s, "Name")? } else { from_file_service(s, "Name")? };
    if files.is_empty() {
        return s.say("No file found.").map_err(Stop::from);
    }
    for Source { name, data, .. } in files {
        s.term.put(&format!("Adding {name} ... "))?;
        match data.and_then(|d| s.server.spool.add_data_file(&p.name, folder, &name, &d)) {
            Ok(_) => s.say("done")?,
            Err(why) => s.say(&format!("failed.  {why}"))?,
        }
    }
    Ok(())
}

/// A file to add: its name, when it was made (Unix time) and what it holds.
struct Source {
    name: String,
    created: i64,
    data: Result<Vec<u8>, String>,
}

/// The most files added at once.
const MAX_ADDED: usize = 500;

/// A file on the server's host, or the files of a folder there that match
/// a pattern.
fn from_host(s: &mut Session, prompt: &str) -> Result<Vec<Source>, Stop> {
    let path = std::path::PathBuf::from(s.ask_needed("Directory Pathname", "")?);
    let pattern = s.ask_default(prompt, "*")?;
    let Ok(dir) = std::fs::read_dir(&path) else { return Ok(Vec::new()) };
    let mut v: Vec<std::path::PathBuf> = dir.flatten().map(|e| e.path()).filter(|f| f.is_file()).collect();
    v.retain(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| crate::chs::matches(&pattern, n)));
    v.sort();
    Ok(v.into_iter().take(MAX_ADDED).map(|f| Source { name: f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string(), created: DataFile::made(&f), data: host_file(&f) }).collect())
}

fn host_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    match std::fs::metadata(path) {
        Ok(m) if m.len() > MAX_DATA_FILE as u64 => Err("The file is too large.".into()),
        Ok(_) => std::fs::read(path).map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// The files of a File Service directory that match a pattern, as the
/// user logged on.
fn from_file_service(s: &mut Session, prompt: &str) -> Result<Vec<Source>, Stop> {
    let now = s.remote_dir.clone().unwrap_or_default();
    let path = s.ask_needed("Directory Pathname", &now)?;
    let pattern = s.ask_default(prompt, "*")?;
    let mut place = match crate::exec::remote::resolve(s, &path) {
        Ok(p) => p,
        Err(why) => {
            s.say(why.message())?;
            return Ok(Vec::new());
        }
    };
    let files = place.matching(&pattern).unwrap_or_default();
    let v = files.iter().filter(|e| !e.is_dir).take(MAX_ADDED).map(|e| Source { name: e.name.clone(), created: crate::exec::remote::unix(e.created), data: if e.size > MAX_DATA_FILE as u64 { Err("The file is too large.".into()) } else { place.read(e).map_err(String::from) } }).collect();
    place.finish();
    Ok(v)
}

pub fn delete(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let Some(folder) = choose_folder(s)? else { return Ok(()) };
    let pattern = s.ask_default("Name", "*")?;
    let files: Vec<DataFile> = matching(s, &p, folder, &pattern);
    if files.is_empty() {
        return s.say("No file found.").map_err(Stop::from);
    }
    let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
    let picked = s.choose_many(&names)?;
    if picked.is_empty() || !s.confirm("Delete data files selected, are you sure?")? {
        return Ok(());
    }
    for i in picked {
        delete_one(s, &p, folder, &files[i])?;
    }
    Ok(())
}

fn matching(s: &Session, p: &Printer, folder: Folder, pattern: &str) -> Vec<DataFile> {
    s.server.spool.data_files(&p.name, folder).into_iter().filter(|f| crate::chs::matches(pattern, &f.name)).collect()
}

fn delete_one(s: &mut Session, p: &Printer, folder: Folder, f: &DataFile) -> Result<bool, Stop> {
    s.term.put(&format!("Deleting {} ... ", f.name))?;
    let done = s.server.spool.delete_data_file(&p.name, folder, &f.name).unwrap_or(false);
    s.say(if done { "done" } else { "failed" })?;
    Ok(done)
}

pub fn list(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let Some(folder) = choose_folder(s)? else { return Ok(()) };
    let pattern = s.ask_default("Name", "*")?;
    let files = matching(s, &p, folder, &pattern);
    if files.is_empty() {
        return s.say("No file found.").map_err(Stop::from);
    }
    let mut out = format!("Listing of the {} directory.\n", folder.text());
    for f in &files {
        out.push_str(&format!("{} ({} disk pages, created {})\n", f.name, f.disk_pages(), local_date(f.created)));
    }
    out.push_str(&format!("{} files listed, {} disk pages.\n", files.len(), files.iter().map(DataFile::disk_pages).sum::<u64>()));
    s.term.put(&out).map_err(Stop::from)
}

pub fn list_fonts(s: &mut Session) -> Outcome {
    list_all(s, Folder::Fonts)
}

pub fn list_test_patterns(s: &mut Session) -> Outcome {
    list_all(s, Folder::TestPatterns)
}

/// Every file in a folder, its size and when it was made, and how many
/// there are (`PSExecBImpl` entries 2, 5, 9 and 13).
fn list_all(s: &mut Session, folder: Folder) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let files = s.server.spool.data_files(&p.name, folder);
    let mut out: String = files.iter().map(|f| format!("  {} ({} disk pages, created {})\n", f.name, f.disk_pages(), local_date(f.created))).collect();
    out.push_str(&format!("{} files, {} disk pages listed.\n", files.len(), files.iter().map(DataFile::disk_pages).sum::<u64>()));
    s.term.put(&out).map_err(Stop::from)
}

pub fn delete_font(s: &mut Session) -> Outcome {
    delete_each(s, Folder::Fonts)
}

pub fn delete_test_pattern(s: &mut Session) -> Outcome {
    delete_each(s, Folder::TestPatterns)
}

/// Ask of each file in a folder whether to delete it (`PSExecBImpl`
/// entries 4 and 6 to 8).  A font is not deleted while a document that may
/// need it is printed.
fn delete_each(s: &mut Session, folder: Folder) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let (mut files, mut pages) = (0, 0);
    for f in s.server.spool.data_files(&p.name, folder) {
        if !s.confirm_default(&format!("Delete {}?", f.name), false)? {
            continue;
        }
        s.term.put(&format!("        Deleting {} ...", f.name))?;
        if folder == Folder::Fonts && s.server.spool.documents(&p.name, false).is_ok_and(|v| v.iter().any(|d| d.status == Status::InProgress)) {
            s.say("\n    ** Document in progress!")?;
            s.say("Please Stop Printing to Delete Font and Start Printing when done.")?;
            break;
        }
        if let Err(e) = s.server.spool.delete_data_file(&p.name, folder, &f.name) {
            s.say("")?;
            problem(s, e)?;
            break;
        }
        s.say("Done.")?;
        files += 1;
        pages += f.disk_pages();
    }
    s.say(&format!("{files} files, {pages} disk pages deleted.")).map_err(Stop::from)
}

/// How a file to install compares with the one of its name on the printer
/// (`PSExecEImpl` entry 14).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Age {
    New,
    Newer,
    Same,
    Older,
}

impl Age {
    fn of(new: i64, old: Option<&DataFile>) -> Age {
        match old.map(|f| new.cmp(&f.created)) {
            None => Age::New,
            Some(std::cmp::Ordering::Greater) => Age::Newer,
            Some(std::cmp::Ordering::Equal) => Age::Same,
            Some(std::cmp::Ordering::Less) => Age::Older,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Age::New => "new file",
            Age::Newer => "newer file",
            Age::Same => "same file",
            Age::Older => "older file",
        }
    }

    /// Whether it is installed unless the user says otherwise.
    fn wanted(self) -> bool {
        matches!(self, Age::New | Age::Newer)
    }
}

/// Install Fonts And Test Patterns (`PSExecEImpl` entries 10, 13, 18 and
/// 24): the fonts and Interpress masters among the files of a directory,
/// each confirmed, or the new and newer ones without asking.
pub fn install_both(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let remote = format!("Remote directory {}", s.remote_dir.clone().unwrap_or_default());
    // Services' local device is a floppy drive; here the host's folders.
    let host = s.choose_default("Select installation source", &["Local device", remote.trim_end()], Some(1))? == 0;
    let files = if host { from_host(s, "File List")? } else { from_file_service(s, "File List")? };
    let confirm = s.confirm_default("Confirm each file?", true)?;
    let spool = s.server.spool.clone();
    let (none, mut installed, mut pages, mut seen) = (files.is_empty(), 0, 0, false);
    for Source { name, created, data } in files {
        let Some((folder, data)) = data.ok().and_then(|d| Some((folder_for(&d)?, d))) else { continue };
        seen = true;
        let old = spool.data_files(&p.name, folder).into_iter().find(|f| f.name.eq_ignore_ascii_case(stem(&name)));
        let age = Age::of(created, old.as_ref());
        let wanted = if confirm {
            s.say(&match &old {
                Some(f) => format!("{name} ... file of {} found on server disk.", local_date(f.created)),
                None => format!("{name} ... file not found on server disk."),
            })?;
            s.confirm_default(&format!("Install {name} of {}?", local_date(created)), age.wanted())?
        } else {
            s.term.put(&format!("{name} ... "))?;
            if !age.wanted() {
                s.say(&format!("skipped ({}).", age.text()))?;
            }
            age.wanted()
        };
        if !wanted {
            continue;
        }
        match spool.add_data_file(&p.name, folder, &name, &data) {
            Ok(new) => {
                spool.date_data_file(&p.name, folder, &new, created);
                if !confirm {
                    s.say(&format!("installed ({}).", age.text()))?;
                }
                installed += 1;
                pages += (data.len() as u64).div_ceil(512);
            }
            Err(why) => problem(s, why)?,
        }
    }
    if none {
        s.say("No files found.")?;
    } else if !seen {
        s.say("No files found with compatible font file type.")?;
    }
    s.say(&format!("{installed} files, {pages} disk pages installed.")).map_err(Stop::from)
}

/// The folder a file belongs in: a font's, a test pattern's, or none.
fn folder_for(data: &[u8]) -> Option<Folder> {
    match FontKind::of(data) {
        Some(_) => Some(Folder::Fonts),
        None => crate::print::interpress::header(data).map(|_| Folder::TestPatterns),
    }
}

/// A file's name on the printer: without the ending that says what it is.
fn stem(name: &str) -> &str {
    let at = [".interpress", ".ip"].iter().find_map(|end| name.to_ascii_lowercase().ends_with(end).then(|| name.len() - end.len()));
    at.map_or(name, |at| &name[..at])
}

pub fn install_font(s: &mut Session) -> Outcome {
    install(s, Folder::Fonts, "Font file", "Font name (as Xerox.XC1-1-1.Modern)")
}

/// Drongo: install an Interpress master from the host as a test pattern.
pub fn install_test_pattern(s: &mut Session) -> Outcome {
    install(s, Folder::TestPatterns, "Test pattern file", "Test pattern name")
}

/// Put one file of the server's host in a folder.
fn install(s: &mut Session, folder: Folder, file: &str, name: &str) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let path = s.ask(file)?;
    if path.is_empty() {
        return Ok(());
    }
    let path = std::path::Path::new(&path);
    let data = match host_file(path) {
        Ok(d) => d,
        Err(why) => return problem(s, why),
    };
    let default = path.file_name().and_then(|f| f.to_str()).unwrap_or("").to_string();
    let default = if folder == Folder::Fonts { default } else { default.strip_suffix(".ip").unwrap_or(&default).to_string() };
    let name = s.ask_needed(name, &default)?;
    match s.server.spool.add_data_file(&p.name, folder, &name, &data) {
        Ok(installed) => s.say(&format!("Installed {installed}, {} disk pages.", (data.len() as u64).div_ceil(512))).map_err(Stop::from),
        Err(why) => problem(s, why),
    }
}

/// Print Test Pattern (`PSExecBImpl` entry 3); up to 100 copies as SDS 14
/// (`PSExecTestPatternImpl.PrintTestPattern`) has it, not 999.
pub fn print_test_pattern(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let names: Vec<String> = s.server.spool.data_files(&p.name, Folder::TestPatterns).into_iter().map(|f| f.name).collect();
    if names.is_empty() {
        return s.say("**No test patterns found.").map_err(Stop::from);
    }
    let Some(i) = s.choose("", &names)? else { return Ok(()) };
    let copies = s.ask_number("Enter copy count", 1..=100, Some(1))?;
    let spool = s.server.spool.clone();
    s.say(match spool.print_test_pattern(&p.name, &names[i], copies) {
        Ok(_) => "  Test Pattern queued for printing.",
        Err(_) => "**Can't queue Test Pattern.",
    })
    .map_err(Stop::from)
}
