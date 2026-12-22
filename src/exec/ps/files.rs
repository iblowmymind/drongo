//! The files in a printer's ten folders: Add, Delete and List Data Files
//! (SDS 14 `PSExecEImpl`), and the commands of their own that fonts and
//! test patterns have.

use super::{problem, select_printer, Outcome, Session, Stop};
use crate::exec::format::local_date;
use crate::print::spooler::{DataFile, Folder, Printer, MAX_DATA_FILE};

fn choose_folder(s: &mut Session) -> Result<Option<Folder>, Stop> {
    let items: Vec<String> = Folder::ALL.iter().map(|f| f.text().to_string()).collect();
    Ok(s.choose("Printer Data Directory", &items)?.map(|i| Folder::ALL[i]))
}

fn plural(files: usize) -> String {
    format!("{files} file{}", if files == 1 { "" } else { "s" })
}

pub fn add(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let Some(folder) = choose_folder(s)? else { return Ok(()) };
    // SDS's desktop is here the host's folders.
    let host = s.choose_default("Source Location", &["Host", "File Service"], Some(1))? == 0;
    let files = if host { from_host(s)? } else { from_file_service(s)? };
    if files.is_empty() {
        return s.say("No file found.").map_err(Stop::from);
    }
    for (name, data) in files {
        s.term.put(&format!("Adding {name} ... "))?;
        match data.and_then(|d| s.server.spool.add_data_file(&p.name, folder, &name, &d)) {
            Ok(_) => s.say("done")?,
            Err(why) => s.say(&format!("failed.  {why}"))?,
        }
    }
    Ok(())
}

type Sources = Vec<(String, Result<Vec<u8>, String>)>;

/// The most files added at once.
const MAX_ADDED: usize = 500;

/// A file on the server's host, or the files of a folder there that match
/// a pattern.
fn from_host(s: &mut Session) -> Result<Sources, Stop> {
    let path = std::path::PathBuf::from(s.ask_needed("Directory Pathname", "")?);
    let pattern = s.ask_default("Name", "*")?;
    let Ok(dir) = std::fs::read_dir(&path) else { return Ok(Vec::new()) };
    let mut v: Vec<std::path::PathBuf> = dir.flatten().map(|e| e.path()).filter(|f| f.is_file()).collect();
    v.retain(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| crate::chs::matches(&pattern, n)));
    v.sort();
    Ok(v.into_iter().take(MAX_ADDED).map(|f| (f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string(), host_file(&f))).collect())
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
fn from_file_service(s: &mut Session) -> Result<Sources, Stop> {
    let now = s.remote_dir.clone().unwrap_or_default();
    let path = s.ask_needed("Directory Pathname", &now)?;
    let pattern = s.ask_default("Name", "*")?;
    let mut place = match crate::exec::remote::resolve(s, &path) {
        Ok(p) => p,
        Err(why) => {
            s.say(why.message())?;
            return Ok(Vec::new());
        }
    };
    let files = place.matching(&pattern).unwrap_or_default();
    let v = files.iter().filter(|e| !e.is_dir).take(MAX_ADDED).map(|e| (e.name.clone(), if e.size > MAX_DATA_FILE as u64 { Err("The file is too large.".into()) } else { place.read(e) })).collect();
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
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let files = s.server.spool.data_files(&p.name, Folder::Fonts);
    if files.is_empty() {
        return s.say("No fonts installed.").map_err(Stop::from);
    }
    let out: String = files.iter().map(|f| format!("{}\n", f.name)).collect();
    s.term.put(&out).map_err(Stop::from)
}

pub fn delete_font(s: &mut Session) -> Outcome {
    delete_each(s, Folder::Fonts)
}

pub fn delete_test_pattern(s: &mut Session) -> Outcome {
    delete_each(s, Folder::TestPatterns)
}

/// Ask of each file in a folder whether to delete it.
fn delete_each(s: &mut Session, folder: Folder) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let (mut files, mut pages) = (0, 0);
    for f in s.server.spool.data_files(&p.name, folder) {
        if s.confirm(&format!("Delete {}?", f.name))? && delete_one(s, &p, folder, &f)? {
            files += 1;
            pages += f.disk_pages();
        }
    }
    s.say(&format!("{}, {pages} disk pages deleted.", plural(files))).map_err(Stop::from)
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

pub fn list_test_patterns(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let v = s.server.spool.data_files(&p.name, Folder::TestPatterns);
    if v.is_empty() {
        return s.say("No test patterns installed.").map_err(Stop::from);
    }
    let out: String = v.iter().map(|f| format!("{:<32}{:>6} pages  {}\n", f.name, f.disk_pages(), local_date(f.created))).collect();
    s.term.put(&out).map_err(Stop::from)
}

pub fn print_test_pattern(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let names: Vec<String> = s.server.spool.data_files(&p.name, Folder::TestPatterns).into_iter().map(|f| f.name).collect();
    if names.is_empty() {
        return s.say("No test patterns installed.").map_err(Stop::from);
    }
    let Some(i) = s.choose("Select test pattern", &names)? else { return Ok(()) };
    // From 1 to 100 copies (SDS 14 `PSExecTestPatternImpl.PrintTestPattern`).
    let copies = s.ask_number("Number of copies", 1..=100, Some(1))?;
    let spool = s.server.spool.clone();
    match spool.print_test_pattern(&p.name, &names[i], copies) {
        Ok(_) => s.say(&format!("{} sent to the printer.", names[i])).map_err(Stop::from),
        Err(e) => problem(s, e),
    }
}
