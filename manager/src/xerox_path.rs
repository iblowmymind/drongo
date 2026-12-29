//! File Service paths as Xerox software writes them:
//! `[Volume]<Drawer>Folder>Folder>File`.  A drawer or folder is given by
//! its name and, where it needs one, its version (`model::path_part`),
//! which is not written.

use crate::model::split_version;

/// A Clearinghouse name without its domain and organization.
pub fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// The volume's part: `[Aqua]`.
pub fn volume(name: &str) -> String {
    format!("[{name}]")
}

/// One part below the volume, `depth` folders deep: `<Boot>` for a drawer,
/// `Services>` for a folder in one.
pub fn part(depth: usize, part: &str) -> String {
    let base = split_version(part).0;
    if depth == 0 {
        format!("<{base}>")
    } else {
        let name = drongo::client::letters::file_name(&drongo::xns::filing::tree::name_of_host(base));
        format!("{name}>")
    }
}

/// A folder: `[Aqua]<Boot>Services>`; a volume's top is `[Aqua]`.
pub fn folder(name: &str, path: &[String]) -> String {
    path.iter().enumerate().fold(volume(name), |text, (depth, p)| text + &part(depth, p))
}

/// A path as typed: its volume, when it names one, then its drawer and
/// folders.  They may be parted by slashes instead (`Boot/Services`).
pub fn read(text: &str) -> (Option<&str>, Vec<String>) {
    let text = text.trim();
    let (volume, rest) = match text.strip_prefix('[').and_then(|t| t.split_once(']')) {
        Some((volume, rest)) => (Some(volume.trim()), rest),
        None => (None, text),
    };
    let between = if rest.contains(['<', '>']) { '>' } else { '/' };
    let path = rest.trim_start().trim_start_matches('<').split(between).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
    (volume, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_read_back_from_what_it_is_written_as() {
        for (text, path) in [("[Aqua]", vec![]), ("[Aqua]<Boot>", vec!["Boot"]), ("[Aqua]<Boot Files>Services>12/19 Notes>", vec!["Boot Files", "Services", "12/19 Notes"])] {
            let path: Vec<String> = path.into_iter().map(str::to_string).collect();
            assert_eq!(folder("Aqua", &path), text);
            assert_eq!(read(text), (Some("Aqua"), path));
        }
    }

    #[test]
    fn a_typed_path_may_leave_out_the_volume_and_part_its_folders_with_slashes() {
        let path = vec!["Boot".to_string(), "Services".to_string()];
        assert_eq!(read(" <Boot>Services "), (None, path.clone()));
        assert_eq!(read("Boot/Services/"), (None, path.clone()));
        assert_eq!(read("[Aqua] Boot/Services"), (Some("Aqua"), path));
        assert_eq!(read(""), (None, vec![]));
    }

    #[test]
    fn a_folders_version_is_not_written() {
        assert_eq!(folder("Aqua", &["Boot".into(), "Plans!2".into(), "X!5!1".into()]), "[Aqua]<Boot>Plans>X!5>");
    }
}
