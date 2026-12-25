//! What to mirror, as it is typed: paths separated by commas.
//!
//! `*` is everything, `[IO]` a volume, `[IO]<Murray>` a file drawer with all
//! that is in it, `[IO]<Murray>Sub>` a folder, and `[IO]<Murray>DMT.boot` a
//! file in all its versions, or one with `!3`.  `*` stands for any run of
//! characters of a name; at the end (`<Murray>*.boot`) it takes files of
//! that folder alone.  Case does not matter.

use crate::xns::filing::tree::split_version;

/// The most paths one mirror takes.
const MAX_PATHS: usize = 1000;

/// A name, perhaps with `*` in it, in lower case.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pattern(String);

impl Pattern {
    fn new(text: &str) -> Pattern {
        Pattern(text.to_ascii_lowercase())
    }

    fn any(&self) -> bool {
        self.0.contains('*')
    }

    /// Whether it takes `name`, which is in lower case.
    fn takes(&self, name: &str) -> bool {
        let Some((start, rest)) = self.0.split_once('*') else { return self.0 == name };
        let (middle, end) = rest.rsplit_once('*').unwrap_or(("", rest));
        let Some(mut left) = name.strip_prefix(start).and_then(|n| n.strip_suffix(end)) else { return false };
        middle.split('*').all(|part| left.find(part).map(|at| left = &left[at + part.len()..]).is_some())
    }
}

/// What a path ends in.
#[derive(Clone, Debug, PartialEq, Eq)]
enum End {
    /// A volume, a drawer or a folder: everything in it.
    Folder,
    /// A name with a `*`: files.
    Files(Pattern),
    /// A name that may be a file's or a folder's.
    Name(Pattern),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Path {
    typed: String,
    volume: Pattern,
    folders: Vec<Pattern>,
    end: End,
}

impl Path {
    fn parse(typed: &str) -> Option<Path> {
        let path = |volume: &str, folders, end| Path { typed: typed.into(), volume: Pattern::new(volume), folders, end };
        if typed == "*" {
            return Some(path("*", Vec::new(), End::Folder));
        }
        let (volume, below) = typed.strip_prefix('[')?.split_once(']')?;
        if volume.is_empty() || volume.contains(['[', '<', '>']) {
            return None;
        }
        if matches!(below, "" | "*" | "<>") {
            return Some(path(volume, Vec::new(), End::Folder));
        }
        let mut names: Vec<&str> = below.strip_prefix('<')?.split('>').collect();
        let last = names.pop()?;
        if names.iter().any(|n| n.is_empty()) || below[1..].contains(['[', ']', '<']) {
            return None;
        }
        let end = match Pattern::new(last) {
            _ if last.is_empty() => End::Folder,
            // A drawer's own files are in the drawer: `<Mur*` is drawers.
            p if p.any() && names.is_empty() => return Some(path(volume, vec![p], End::Folder)),
            p if p.any() => End::Files(p),
            p => End::Name(p),
        };
        Some(path(volume, names.into_iter().map(Pattern::new).collect(), end))
    }

    /// Whether it may take files of `folders` on `volume`.
    fn reaches(&self, volume: &str, folders: &[String]) -> bool {
        self.volume.takes(volume) && folders.len() >= self.folders.len() && self.folders.iter().zip(folders).all(|(p, f)| p.takes(f))
    }

    /// Whether it takes the file `name` of `folders` on `volume`.
    fn takes(&self, volume: &str, folders: &[String], name: &str) -> bool {
        if !self.reaches(volume, folders) {
            return false;
        }
        let below = folders.get(self.folders.len());
        let file = |p: &Pattern| below.is_none() && (p.takes(name) || p.takes(split_version(name).0));
        match &self.end {
            End::Folder => true,
            End::Files(p) => file(p),
            End::Name(p) => file(p) || below.is_some_and(|f| p.takes(f)),
        }
    }
}

/// The paths of one mirror.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted(Vec<Path>);

impl Wanted {
    /// Err says what is wrong with the paths.
    pub fn parse(text: &str) -> Result<Wanted, String> {
        let typed: Vec<&str> = text.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
        if typed.is_empty() {
            return Err("Type at least one path.".into());
        }
        if typed.len() > MAX_PATHS {
            return Err(format!("There are more than {MAX_PATHS} paths."));
        }
        let read = |p: &&str| Path::parse(p).ok_or_else(|| format!("{p} is not a path such as [IO]<Murray>."));
        typed.iter().map(read).collect::<Result<_, _>>().map(Wanted)
    }

    /// Whether a path takes a file, whose names are all in lower case.
    pub fn takes(&self, volume: &str, folders: &[String], name: &str) -> bool {
        self.0.iter().any(|p| p.takes(volume, folders, name))
    }

    /// Whether a path may take files of a folder.
    pub fn reaches(&self, volume: &str, folders: &[String]) -> bool {
        self.0.iter().any(|p| p.reaches(volume, folders))
    }

    /// Both these paths and `other`'s.
    pub fn and(&self, other: &Wanted) -> Wanted {
        Wanted(self.0.iter().chain(&other.0).cloned().collect())
    }

    /// The paths that take none of `files`, as they were typed.
    pub fn without<'a>(&self, files: impl Iterator<Item = (&'a str, &'a [String], &'a str)> + Clone) -> Vec<&str> {
        self.0.iter().filter(|p| !files.clone().any(|(v, f, n)| p.takes(v, f, n))).map(|p| p.typed.as_str()).collect()
    }

    /// Whether a path names the file drawer `drawer` of `volume` itself,
    /// not by a `*` or with the rest of its volume.
    pub fn names(&self, volume: &str, drawer: &str) -> bool {
        self.0.iter().any(|p| {
            let own = match &p.end {
                End::Name(n) => p.folders.first().unwrap_or(n),
                End::Folder | End::Files(_) => match p.folders.first() {
                    Some(f) => f,
                    None => return false,
                },
            };
            p.volume.0 == volume && own.0 == drawer
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn takes(paths: &str, volume: &str, folders: &str, name: &str) -> bool {
        let folders: Vec<String> = folders.to_lowercase().split('>').map(String::from).collect();
        Wanted::parse(paths).unwrap().takes(&volume.to_lowercase(), &folders, &name.to_lowercase())
    }

    #[test]
    fn a_path_takes_everything_a_volume_a_drawer_a_folder_a_file_or_files_by_a_pattern() {
        let file = |paths: &str| takes(paths, "Cyan", "Cedar6.1>Top", "DLion.germ!9");
        for path in [
            "*", "[Cyan]", "[cyan]*", "[Cy*]", "[Cyan]<Cedar6.1>", "[Cyan]<Cedar6.1", "[Cyan]<Cedar*>", "[Cyan]<Cedar6.1>Top>", "[Cyan]<Cedar6.1>Top",
            "[Cyan]<Cedar6.1>Top>DLion.germ", "[Cyan]<Cedar6.1>Top>dlion.germ!9", "[Cyan]<Cedar6.1>Top>*.germ", "[Cyan]<Cedar6.1>Top>*", "[Cyan]<Cedar6.1>*>D*n.*!9",
            "[IO], [Cyan]<Cedar6.1>Top>,",
        ] {
            assert!(file(path), "{path}");
        }
        for path in ["[IO]", "[Cyan]<Cedar6>", "[Cyan]<Cedar6.1>*", "[Cyan]<Cedar6.1>*.germ", "[Cyan]<Cedar6.1>Top>DLion.germ!8", "[Cyan]<Cedar6.1>Top>*.boot", "[Cyan]<Cedar6.1>Top>DLion.germ>", "[Cyan]<Cedar6.1>Top>a*a"] {
            assert!(!file(path), "{path}");
        }
    }

    #[test]
    fn a_pattern_does_not_take_the_same_characters_twice() {
        let takes = |p: &str, name: &str| Pattern::new(p).takes(name);
        assert!(!takes("ab*ba", "aba") && takes("ab*ba", "abba") && takes("a*b*c", "a.b.b.c") && !takes("a*b*c", "acb") && takes("**", ""));
    }

    #[test]
    fn a_path_that_cannot_be_read_is_named() {
        for bad in ["Murray", "[IO", "[]<Murray>", "[IO]Murray", "[IO]<Murray>>x", "[IO]<<Murray>", "<Murray>", "https://example.com/"] {
            assert_eq!(Wanted::parse(&format!("[IO]<Fonts>, {bad}")), Err(format!("{bad} is not a path such as [IO]<Murray>.")));
        }
        assert!(Wanted::parse(" , ").is_err() && Wanted::parse(&"*,".repeat(MAX_PATHS + 1)).is_err());
    }

    #[test]
    fn a_drawer_is_named_only_by_its_own_name() {
        let names = |p: &str| Wanted::parse(p).unwrap().names("cyan", "fonts");
        assert!(names("[Cyan]<Fonts>") && names("[Cyan]<Fonts") && names("[Cyan]<Fonts>Top>*.df"));
        assert!(!names("[Cyan]") && !names("*") && !names("[Cyan]<F*>") && !names("[Indigo]<Fonts>"));
    }
}
