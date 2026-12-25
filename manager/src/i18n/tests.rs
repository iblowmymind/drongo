//! The Fluent files against the code: every message used exists in
//! English with the variables its call gives, English has nothing
//! unused, every file parses, and no locale has a message English lacks.

use super::*;
use fluent_syntax::ast;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Every `t!(…)` and `t_id!(…)` in the sources: (id, the variable names
/// a `t!` gives, or None for `t_id!`, whose caller gives none), with
/// where it is.
fn uses() -> Vec<(String, Option<BTreeSet<String>>, String)> {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut out = Vec::new();
    for f in files {
        // This file names the macros in its own words.
        if f.ends_with("i18n.rs") || f.ends_with("i18n/tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let b = text.as_bytes();
        let mut i = 0;
        loop {
            let t_at = text.get(i..).and_then(|s| s.find("t!(")).map(|k| k + i);
            let id_at = text.get(i..).and_then(|s| s.find("t_id!(")).map(|k| k + i);
            let (start, is_id) = match (t_at, id_at) {
                (Some(a), Some(c)) if c < a => (c, true),
                (Some(a), _) => (a, false),
                (None, Some(c)) => (c, true),
                (None, None) => break,
            };
            // `t!(` inside another word (`print!(`, `format!(`) is not ours.
            let prev = start.checked_sub(1).and_then(|p| b.get(p)).copied();
            let open = start + if is_id { 6 } else { 3 };
            i = open;
            if prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                continue;
            }
            // The call's text up to its closing parenthesis.
            let (mut depth, mut j, mut in_str, mut esc) = (1usize, open, false, false);
            while j < b.len() && depth > 0 {
                let c = b[j];
                if in_str {
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'"' {
                        in_str = false;
                    }
                } else if c == b'"' {
                    in_str = true;
                } else if c == b'(' || c == b'[' || c == b'{' {
                    depth += 1;
                } else if c == b')' || c == b']' || c == b'}' {
                    depth -= 1;
                }
                j += 1;
            }
            let call = &text[open..j.saturating_sub(1)];
            let line = text[..start].lines().count();
            let place = format!("{}:{line}", f.display());
            // Top-level pieces split at commas.
            let mut parts = Vec::new();
            let (mut d, mut s, mut q, mut e) = (0usize, 0usize, false, false);
            for (k, c) in call.bytes().enumerate() {
                if q {
                    if e {
                        e = false;
                    } else if c == b'\\' {
                        e = true;
                    } else if c == b'"' {
                        q = false;
                    }
                    continue;
                }
                match c {
                    b'"' => q = true,
                    b'(' | b'[' | b'{' => d += 1,
                    b')' | b']' | b'}' => d = d.saturating_sub(1),
                    b',' if d == 0 => {
                        parts.push(&call[s..k]);
                        s = k + 1;
                    }
                    _ => {}
                }
            }
            parts.push(&call[s..]);
            let id = parts.first().map(|p| p.trim()).unwrap_or("");
            let Some(id) = id.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else {
                panic!("{place}: the message id must be a string literal, not {id}");
            };
            let names: BTreeSet<String> = parts.iter().skip(1).filter_map(|p| p.split_once('=').map(|(n, _)| n.trim().to_string())).filter(|n| !n.is_empty()).collect();
            out.push((id.to_string(), (!is_id).then_some(names), place));
        }
    }
    out
}

fn files(locale: &str) -> Vec<(&'static str, &'static str)> {
    bundled::LOCALES.iter().find(|(n, _)| *n == locale).map(|(_, f)| f.to_vec()).unwrap_or_default()
}

/// Variables and message references in a pattern.
fn walk(p: &ast::Pattern<&str>, vars: &mut BTreeSet<String>, refs: &mut BTreeSet<String>) {
    for el in &p.elements {
        if let ast::PatternElement::Placeable { expression } = el {
            expr(expression, vars, refs);
        }
    }
}

fn expr(e: &ast::Expression<&str>, vars: &mut BTreeSet<String>, refs: &mut BTreeSet<String>) {
    match e {
        ast::Expression::Select { selector, variants } => {
            inline(selector, vars, refs);
            for v in variants {
                walk(&v.value, vars, refs);
            }
        }
        ast::Expression::Inline(i) => inline(i, vars, refs),
    }
}

fn inline(i: &ast::InlineExpression<&str>, vars: &mut BTreeSet<String>, refs: &mut BTreeSet<String>) {
    match i {
        ast::InlineExpression::VariableReference { id } => {
            vars.insert(id.name.to_string());
        }
        ast::InlineExpression::MessageReference { id, .. } => {
            refs.insert(id.name.to_string());
        }
        ast::InlineExpression::FunctionReference { arguments, .. } => {
            for a in &arguments.positional {
                inline(a, vars, refs);
            }
        }
        ast::InlineExpression::Placeable { expression } => expr(expression, vars, refs),
        ast::InlineExpression::StringLiteral { .. } | ast::InlineExpression::NumberLiteral { .. } | ast::InlineExpression::TermReference { .. } => {}
    }
}

/// A locale's messages: id -> (variables, messages it refers to, file).
fn messages(locale: &str) -> BTreeMap<String, (BTreeSet<String>, BTreeSet<String>, &'static str)> {
    let mut out = BTreeMap::new();
    for (file, text) in files(locale) {
        let res = match fluent_syntax::parser::parse(text) {
            Ok(r) => r,
            Err((_, errors)) => panic!("{locale}/{file} does not parse: {errors:?}"),
        };
        for entry in res.body {
            if let ast::Entry::Message(m) = entry {
                let (mut vars, mut refs) = (BTreeSet::new(), BTreeSet::new());
                if let Some(v) = &m.value {
                    walk(v, &mut vars, &mut refs);
                }
                assert!(m.value.is_some(), "{locale}/{file}: {} has no value", m.id.name);
                let before = out.insert(m.id.name.to_string(), (vars, refs, file));
                assert!(before.is_none(), "{locale}/{file}: {} is also in {}", m.id.name, before.map_or("", |b| b.2));
            }
        }
    }
    out
}

#[test]
fn english_is_bundled_and_every_locale_names_itself() {
    assert!(locales().first() == Some(&BASE), "English is bundled, and first");
    for l in locales() {
        assert!(messages(l).contains_key("language-name"), "{l} names itself with language-name");
    }
}

#[test]
fn every_message_used_is_in_english_with_the_variables_its_call_gives() {
    let english = messages(BASE);
    let mut bad = Vec::new();
    for (id, given, place) in uses() {
        let Some((vars, _, _)) = english.get(&id) else {
            bad.push(format!("{place}: {id} is not in {BASE}"));
            continue;
        };
        let given = given.unwrap_or_default();
        if &given != vars {
            bad.push(format!("{place}: {id} takes {vars:?}, the call gives {given:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn english_has_no_message_nothing_uses() {
    let english = messages(BASE);
    let mut used: BTreeSet<String> = uses().into_iter().map(|(id, _, _)| id).collect();
    used.insert("language-name".into());
    for (_, refs, _) in english.values() {
        used.extend(refs.iter().cloned());
    }
    let unused: Vec<_> = english.keys().filter(|k| !used.contains(*k)).collect();
    assert!(unused.is_empty(), "unused in {BASE}: {unused:?}");
}

#[test]
fn other_locales_translate_only_what_english_has_with_the_same_variables() {
    let english = messages(BASE);
    for l in locales().into_iter().filter(|l| *l != BASE) {
        for (id, (vars, _, file)) in messages(l) {
            let Some((ev, _, _)) = english.get(&id) else { panic!("{l}/{file}: {id} is not in {BASE}") };
            assert!(vars.is_subset(ev), "{l}/{file}: {id} uses {vars:?}, English gives {ev:?}");
        }
    }
}

#[test]
fn a_message_formats_with_its_variables_and_a_missing_one_shows_its_id() {
    assert_eq!(text("language-name", None), "English");
    assert_eq!(text("no-such-message", None), "no-such-message");
    assert_eq!(nearest("en_US.UTF-8").as_deref(), Some("en-US"));
    assert_eq!(nearest("en_GB.UTF-8").as_deref(), Some("en-US"), "the language alone finds it");
    assert_eq!(nearest("xx_YY"), None);
}

/// Which file a message is in is told by its id, so that a text seen in
/// the code leads to its line and back.
#[test]
fn every_id_begins_with_its_files_name() {
    let astray: Vec<String> = messages(BASE).into_iter().filter(|(id, m)| id != "language-name" && !id.starts_with(&m.2.replace(".ftl", "-"))).map(|(id, m)| format!("{}: {id}", m.2)).collect();
    assert_eq!(astray, Vec::<String>::new());
}

/// The words written into the code of `text` where they would be shown:
/// `.label("Stop")`, `RichText::new("Stop")`, `quiet(ui, "Stop")`.
fn words_in_code(text: &str) -> Vec<&str> {
    const SHOWN: [&str; 24] = [
        ".label(", ".button(", ".small_button(", ".menu_button(", ".heading(", ".link(", ".strong(", ".weak(", ".monospace(", ".on_hover_text(", ".on_disabled_hover_text(", ".hint_text(", ".selected_text(", "RichText::new(", "Button::new(", "Label::new(", "Col::new(", "Col::rest(", "menu_item(ui, ", "caption(ui, ", "quiet(ui, ",
        "strong(ui, ", "warning(ui, ", "subheading(ui, ",
    ];
    // What a test draws is nobody's to read.
    let text = text.split("#[cfg(test)]").next().unwrap_or(text);
    let mut out = Vec::new();
    for call in SHOWN {
        for (at, _) in text.match_indices(call) {
            let given = text[at + call.len()..].trim_start().trim_start_matches('&').trim_start_matches("format!(");
            let Some(literal) = given.strip_prefix('"').and_then(|l| l.split('"').next()) else { continue };
            // What stands in braces is a value.
            let own: String = literal.split('{').enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once('}').map_or("", |x| x.1) }).collect();
            if own.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() > 1) {
                out.push(literal);
            }
        }
    }
    out
}

#[test]
fn no_word_on_screen_is_written_in_the_code() {
    assert_eq!(words_in_code("ui.label(\"Stop it\"); ui.label(format!(\"{a} · {b}\")); quiet(ui, &format!(\"{n} left\"))"), ["Stop it", "{n} left"]);
    // The form of an address, not a word.
    const VALUES: [&str; 1] = ["localhost:3335"];
    let mut files = Vec::new();
    for program in ["src", "../client/src"] {
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join(program), &mut files);
    }
    assert!(files.iter().any(|f| f.ends_with("client/src/ui/mail.rs")), "the client's sources are read too");
    for f in files.iter().filter(|f| !f.ends_with("tests.rs")) {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let found: Vec<&str> = words_in_code(&text).into_iter().filter(|w| !VALUES.contains(w)).collect();
        assert_eq!(found, Vec::<&str>::new(), "{}: words belong in locales/en-US", f.display());
    }
}
