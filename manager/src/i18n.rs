//! Every word the manager shows comes from Fluent (FTL) files: English
//! (`locales/en-US`) is the base and always complete; another locale in
//! `locales/<locale>` may translate as much as it likes, and what it
//! leaves out shows in English.  `build.rs` bundles every folder there.
//!
//! In code a message is `t!("id")`, or `t!("id", name = value, …)` with
//! its variables; a table built before the language is known keeps
//! `t_id!("id")` and calls `i18n::text` when it is shown.  The tests
//! check that every id used is in English with the variables its call
//! gives, and that English has no message nothing uses.
//!
//! Values sent to a server are never localised: only what a person reads.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::borrow::Cow;
use std::sync::{LazyLock, RwLock};
use unic_langid::LanguageIdentifier;

mod bundled {
    include!(concat!(env!("OUT_DIR"), "/locales.rs"));
}

/// The bundled files of a program: each locale's name and its files (name,
/// text).
pub type Locales = &'static [(&'static str, &'static [(&'static str, &'static str)])];

/// The words of a program built of the manager's parts, besides these.
static MORE: std::sync::OnceLock<Locales> = std::sync::OnceLock::new();

/// Add a program's own words (its `LOCALES`).  Call once, before any text
/// is shown; the locales there are stay this crate's.
pub fn add(words: Locales) {
    if MORE.set(words).is_ok() {
        if let (Some(b), Ok(mut c)) = (bundle(BASE), CATALOG.write()) {
            c.base = b;
            c.chosen = c.chosen.take().and_then(|(l, _)| bundle_for(&l).map(|b| (l, b)));
        }
    }
}

/// The base locale, complete by rule.
pub const BASE: &str = "en-US";

type Bundle = FluentBundle<FluentResource>;

struct Catalog {
    /// The chosen locale's bundle, unless it is the base.
    chosen: Option<(String, Bundle)>,
    base: Bundle,
}

static CATALOG: LazyLock<RwLock<Catalog>> = LazyLock::new(|| {
    let locale = system_locale();
    RwLock::new(Catalog { chosen: bundle_for(&locale).map(|b| (locale, b)), base: bundle(BASE).unwrap_or_else(empty) })
});

fn empty() -> Bundle {
    FluentBundle::new_concurrent(vec![LanguageIdentifier::default()])
}

/// A locale's bundle; None if it is not bundled. Messages a file
/// repeats keep their first wording.
fn bundle(locale: &str) -> Option<Bundle> {
    let (_, files) = bundled::LOCALES.iter().find(|(name, _)| name.eq_ignore_ascii_case(locale))?;
    let id: LanguageIdentifier = locale.parse().unwrap_or_default();
    let mut b = FluentBundle::new_concurrent(vec![id]);
    // Directional isolation marks would show as boxes in egui's fonts.
    b.set_use_isolating(false);
    let more = MORE.get().and_then(|m| m.iter().find(|(name, _)| name.eq_ignore_ascii_case(locale))).map_or(&[][..], |(_, files)| *files);
    for (_, text) in files.iter().chain(more) {
        let res = match FluentResource::try_new((*text).to_string()) {
            Ok(r) | Err((r, _)) => r,
        };
        b.add_resource_overriding(res);
    }
    Some(b)
}

/// The bundle for a locale other than the base.
fn bundle_for(locale: &str) -> Option<Bundle> {
    if locale.eq_ignore_ascii_case(BASE) {
        return None;
    }
    bundle(locale)
}

/// Every bundled locale's name, the base first.
pub fn locales() -> Vec<&'static str> {
    let mut v: Vec<&str> = bundled::LOCALES.iter().map(|(n, _)| *n).collect();
    v.sort_by_key(|n| (*n != BASE, *n));
    v
}

/// What a choice of language offers, `system` (the system's own) first;
/// None while there is only one language, and so nothing to choose.
pub fn choices(system: String) -> Option<Vec<(Option<String>, String)>> {
    let all = locales();
    (all.len() > 1).then(|| std::iter::once((None, system)).chain(all.into_iter().map(|l| (Some(l.to_string()), language_name(l)))).collect())
}

/// The bundled locale nearest the system's language (`LC_ALL`,
/// `LC_MESSAGES`, `LANG`, as `tr_TR.UTF-8`), else the base.
pub fn system_locale() -> String {
    crate::host::languages().first().and_then(|w| nearest(w)).unwrap_or_else(|| BASE.to_string())
}

/// The bundled locale for `wanted` (`tr_TR.UTF-8`, `tr-TR`, `tr`):
/// exactly, else the first with its language.
pub fn nearest(wanted: &str) -> Option<String> {
    let tag = wanted.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let all = locales();
    if let Some(l) = all.iter().find(|l| l.eq_ignore_ascii_case(&tag)) {
        return Some((*l).to_string());
    }
    let lang = tag.split('-').next().unwrap_or("");
    all.iter().find(|l| !lang.is_empty() && l.split('-').next().is_some_and(|x| x.eq_ignore_ascii_case(lang))).map(|l| (*l).to_string())
}

/// Show the manager in `locale` from now on; None (or one not bundled)
/// follows the system.
pub fn set_locale(locale: Option<&str>) {
    let locale = locale.and_then(nearest).unwrap_or_else(system_locale);
    let chosen = bundle_for(&locale).map(|b| (locale, b));
    if let Ok(mut c) = CATALOG.write() {
        c.chosen = chosen;
    }
}

/// The locale shown now.
pub fn current() -> String {
    CATALOG.read().ok().and_then(|c| c.chosen.as_ref().map(|(l, _)| l.clone())).unwrap_or_else(|| BASE.to_string())
}

/// A locale's own name for itself (its `language-name` message).
pub fn language_name(locale: &str) -> String {
    let b = if locale.eq_ignore_ascii_case(BASE) { bundle(BASE) } else { bundle_for(locale) };
    b.as_ref().and_then(|b| format(b, "language-name", None)).unwrap_or_else(|| locale.to_string())
}

fn format(b: &Bundle, id: &str, args: Option<&FluentArgs>) -> Option<String> {
    let pattern = b.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = b.format_pattern(pattern, args, &mut errors);
    Some(text.into_owned())
}

/// The message `id` in the chosen locale, else in English, else `id`
/// itself (which the tests make sure never shows).
pub fn text(id: &str, args: Option<&FluentArgs>) -> String {
    let Ok(c) = CATALOG.read() else { return id.to_string() };
    c.chosen.as_ref().and_then(|(_, b)| format(b, id, args)).or_else(|| format(&c.base, id, args)).unwrap_or_else(|| id.to_string())
}

/// A value for a message's variable.
pub trait Arg {
    fn arg(&self) -> FluentValue<'static>;
}

impl Arg for str {
    fn arg(&self) -> FluentValue<'static> {
        FluentValue::String(Cow::Owned(self.to_string()))
    }
}

impl Arg for String {
    fn arg(&self) -> FluentValue<'static> {
        self.as_str().arg()
    }
}

impl Arg for Cow<'_, str> {
    fn arg(&self) -> FluentValue<'static> {
        self.as_ref().arg()
    }
}

impl<T: Arg + ?Sized> Arg for &T {
    fn arg(&self) -> FluentValue<'static> {
        (**self).arg()
    }
}

macro_rules! number_arg {
    ($($t:ty),*) => {$(
        impl Arg for $t {
            fn arg(&self) -> FluentValue<'static> {
                FluentValue::from(*self)
            }
        }
    )*};
}
number_arg!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64);

/// Arguments for `text`, from the `t!` macro.
pub fn args() -> FluentArgs<'static> {
    FluentArgs::new()
}

/// A message in the language shown: `t!("id")`, or with variables
/// `t!("id", name = value, count = n)`.
#[macro_export]
macro_rules! t {
    ($id:literal $(,)?) => {
        $crate::i18n::text($id, None)
    };
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut a = $crate::i18n::args();
        $( a.set(stringify!($name), $crate::i18n::Arg::arg(&$value)); )+
        $crate::i18n::text($id, Some(&a))
    }};
}

/// A message's id where a constant is needed; show it with
/// `i18n::text(id, None)`.
#[macro_export]
macro_rules! t_id {
    ($id:literal) => {
        $id
    };
}

#[cfg(test)]
mod tests;
