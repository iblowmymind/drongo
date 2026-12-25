//! The client's own words, from the Fluent files in `locales/`, beside the
//! manager's (`drongo_manager::i18n`).

mod bundled {
    include!(concat!(env!("OUT_DIR"), "/locales.rs"));
}

pub fn install() {
    drongo_manager::i18n::add(bundled::LOCALES);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    fn files(dir: &Path, kind: &str, out: &mut Vec<PathBuf>) {
        for p in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if p.is_dir() {
                files(&p, kind, out);
            } else if p.extension().is_some_and(|x| x == kind) {
                out.push(p);
            }
        }
    }

    fn text(dir: &str, kind: &str) -> String {
        let mut all = Vec::new();
        files(&Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), kind, &mut all);
        all.iter().map(|p| std::fs::read_to_string(p).unwrap()).collect()
    }

    fn ids(dir: &str) -> BTreeSet<String> {
        let parsed = fluent_syntax::parser::parse(text(dir, "ftl")).unwrap();
        parsed.body.into_iter().filter_map(|e| if let fluent_syntax::ast::Entry::Message(m) = e { Some(m.id.name) } else { None }).collect()
    }

    #[test]
    fn every_word_shown_is_the_clients_or_the_managers_and_none_is_there_twice_or_for_nothing() {
        let (mine, managers) = (ids("locales/en-US"), ids("../manager/locales/en-US"));
        let sources = text("src", "rs");
        let call = concat!("t", "!(\"");
        // `format!(` ends as it does.
        let ours = |at: usize| !sources[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let used: BTreeSet<String> = sources.match_indices(call).filter(|(at, _)| ours(*at)).filter_map(|(at, _)| sources[at + call.len()..].split('"').next()).map(str::to_string).collect();
        assert_eq!(used.iter().filter(|u| !mine.contains(*u) && !managers.contains(*u)).collect::<Vec<_>>(), Vec::<&String>::new(), "unknown");
        let named = "language-name".to_string();
        assert_eq!(mine.iter().filter(|m| **m != named && !used.contains(*m)).collect::<Vec<_>>(), Vec::<&String>::new(), "unused");
        assert_eq!(mine.intersection(&managers).filter(|m| **m != named).collect::<Vec<_>>(), Vec::<&String>::new(), "twice");
    }
}
