//! The text of the pages in the viewer: what the pointer is on, what is
//! selected and copied, and where a word is found.  Places on a page are in
//! points from its top left corner, as the server gives them.

use super::{narrow_button, Sheets};
use crate::model::{Line, Texts};
use crate::ui::icons::Icon;
use crate::ui::{frame, widgets};
use eframe::egui::{self, pos2, vec2, Color32, Key, Modifiers, Pos2, Rect, Sense, Vec2};

/// A place between two characters: the page, its line, and how many
/// characters of the line are before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub page: usize,
    pub line: usize,
    pub at: usize,
}

/// The text between two places, the first one first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub from: Spot,
    pub to: Spot,
}

impl Span {
    pub fn between(a: Spot, b: Spot) -> Span {
        Span { from: a.min(b), to: a.max(b) }
    }

    pub fn is_empty(self) -> bool {
        self.from == self.to
    }

    /// The least that holds both.
    pub fn with(self, other: Span) -> Span {
        Span { from: self.from.min(other.from), to: self.to.max(other.to) }
    }
}

/// How much of a character's size is above its baseline, and below it.
const ABOVE: f32 = 0.8;
const BELOW: f32 = 0.24;

impl Line {
    fn toward(&self) -> Vec2 {
        self.toward.into()
    }

    /// Where the character `at` begins, along the line.
    fn begins(&self, at: usize) -> f32 {
        at.checked_sub(1).and_then(|i| self.ends.get(i)).copied().unwrap_or(0.)
    }

    fn len(&self) -> usize {
        self.ends.len()
    }

    /// 1, or -1 for Arabic and Hebrew, which go against the line.
    fn way(&self) -> f32 {
        self.ends.last().map_or(1., |end| 1_f32.copysign(*end))
    }

    /// A point of the page: how far along the line it is, and how far above.
    fn place(&self, p: Pos2) -> (f32, f32) {
        let (d, t) = (p - Pos2::from(self.at), self.toward());
        (d.x * t.x + d.y * t.y, d.x * t.y - d.y * t.x)
    }

    /// How far a point is from the line's characters; 0 on them.
    fn distance(&self, p: Pos2) -> f32 {
        let (along, above) = self.place(p);
        let out = |v: f32, least: f32, most: f32| (least - v).max(v - most).max(0.);
        // Beside a line is nearer than above or below it.
        let end = self.begins(self.len());
        out(along, end.min(0.), end.max(0.)) + 4. * out(above, -BELOW * self.size, ABOVE * self.size)
    }

    /// The place between two characters nearest a point.
    fn nearest(&self, p: Pos2) -> usize {
        let (along, _) = self.place(p);
        let way = self.way();
        (0..self.len()).take_while(|i| way * (self.begins(*i) + self.begins(i + 1)) / 2. <= way * along).count()
    }

    /// The corners around the characters from `a` to `b`.
    fn around(&self, a: usize, b: usize) -> [Pos2; 4] {
        let t = self.toward();
        let up = vec2(t.y, -t.x) * self.size;
        let (a, b) = if self.way() < 0. { (b, a) } else { (a, b) };
        let on = |at: usize| Pos2::from(self.at) + t * self.begins(at);
        [on(a) + up * ABOVE, on(b) + up * ABOVE, on(b) - up * BELOW, on(a) - up * BELOW]
    }

    /// What a copy has between this and `next`: a tab if that stands further
    /// along the same baseline, as the next column of a table does.
    fn between(&self, next: &Line) -> Option<char> {
        /// Text that turns is as near to what comes before it.
        const NEAR: f32 = 1.5;
        let (along, above) = self.place(next.at.into());
        if self.toward != next.toward || above.abs() >= 0.3 * self.size {
            return Some('\n');
        }
        let (end, next_end) = (self.begins(self.len()), along + next.begins(next.len()));
        let ahead = along.min(next_end) - end.max(0.);
        let behind = end.min(0.) - along.max(next_end);
        let turns = self.way() < 0. || next.way() < 0.;
        match () {
            () if turns && ahead.max(behind).abs() <= NEAR => None,
            () if ahead >= 0. || turns && behind >= 0. => Some('\t'),
            () => Some('\n'),
        }
    }
}

/// A character as it is compared: small, with plain quotes and hyphens.
fn folded(c: char) -> impl Iterator<Item = char> {
    let c = match c {
        '‘' | '’' | '‚' => '\'',
        '“' | '”' | '„' => '"',
        '‐' | '‑' | '‒' | '–' | '—' | '−' => '-',
        '\t' | '\u{a0}' | '\u{3000}' => ' ',
        c => c,
    };
    c.to_lowercase()
}

/// A page's text as one string to find in: each character, and which one of
/// which line it is.  A line's end is a space, so that words divided
/// between two lines are found.
#[derive(Debug, Default)]
struct Page {
    lines: Vec<Line>,
    chars: Vec<char>,
    places: Vec<(usize, usize)>,
}

impl Page {
    /// `goes_on` says that a line's last word may end on the next.
    fn new(mut lines: Vec<Line>, goes_on: impl Fn(usize) -> bool) -> Page {
        // Each character has its end, whatever a server sent.
        for l in &mut lines {
            let n = l.text.chars().count().min(l.ends.len());
            l.ends.truncate(n);
            if let Some((end, _)) = l.text.char_indices().nth(n) {
                l.text.truncate(end);
            }
        }
        let mut page = Page::default();
        for (n, l) in lines.iter().enumerate() {
            for (at, c) in l.text.chars().enumerate() {
                for c in folded(c) {
                    page.push(c, (n, at));
                }
            }
            let turns = lines.get(n + 1).is_some_and(|next| l.between(next).is_none());
            if !goes_on(n) && !turns {
                page.push(' ', (n, l.len()));
            }
        }
        page.lines = lines;
        page
    }

    fn push(&mut self, c: char, place: (usize, usize)) {
        if c != ' ' || self.chars.last().is_some_and(|c| *c != ' ') {
            self.chars.push(c);
            self.places.push(place);
        }
    }

    fn found(&self, page: usize, what: &[char]) -> Vec<Span> {
        let (Some(first), mut out, mut i) = (what.first(), Vec::new(), 0) else { return Vec::new() };
        while let Some(n) = self.chars.get(i..).and_then(|c| c.iter().position(|c| c == first)) {
            i += n;
            let end = i + what.len();
            if self.chars.get(i..end) != Some(what) {
                i += 1;
                continue;
            }
            if let (Some(a), Some(b)) = (self.places.get(i), self.places.get(end - 1)) {
                out.push(Span { from: Spot { page, line: a.0, at: a.1 }, to: Spot { page, line: b.0, at: b.1 + 1 } });
            }
            i = end;
        }
        out
    }
}

/// The text of a document, as far as it has come.
#[derive(Debug, Default)]
pub struct Words {
    pages: Vec<Page>,
    source: Option<Source>,
}

/// A plain text, which its lines on the screen are parts of.
#[derive(Debug)]
struct Source {
    text: String,
    /// The byte each line of each page begins at.
    begins: Vec<Vec<usize>>,
}

impl Words {
    /// A plain text as it is laid out: each line with the byte of `text`
    /// it begins at.
    pub fn plain(text: String, pages: Vec<Vec<(usize, Line)>>) -> Words {
        let (begins, lines): (Vec<Vec<usize>>, Vec<Vec<Line>>) = pages.into_iter().map(|p| p.into_iter().unzip()).unzip();
        let pages = lines.into_iter().zip(&begins).map(|(lines, begins)| {
            let on: Vec<bool> = lines.iter().enumerate().map(|(n, l)| begins.get(n).map(|b| b + l.text.len()).is_some_and(|end| begins.get(n + 1) == Some(&end))).collect();
            Page::new(lines, |n| on.get(n) == Some(&true))
        });
        Words { pages: pages.collect(), source: Some(Source { text, begins }) }
    }

    /// The byte of a plain text a place is at.
    fn byte(&self, s: Spot) -> Option<usize> {
        let begin = self.source.as_ref()?.begins.get(s.page)?.get(s.line)?;
        Some(begin + self.line(s)?.text.chars().take(s.at).map(char::len_utf8).sum::<usize>())
    }

    /// The place at a byte of a plain text.
    fn spot(&self, byte: usize) -> Option<Spot> {
        let begins = &self.source.as_ref()?.begins;
        let page = begins.partition_point(|p| p.first().is_some_and(|b| *b <= byte)).checked_sub(1)?;
        let lines = begins.get(page)?;
        let line = lines.partition_point(|b| *b <= byte).checked_sub(1)?;
        let into = byte - lines.get(line)?;
        let at = self.pages.get(page)?.lines.get(line)?.text.char_indices().take_while(|(i, _)| *i < into).count();
        Some(Spot { page, line, at })
    }

    /// The pages that follow the ones there are.
    pub fn add(&mut self, texts: Vec<Vec<Line>>) {
        self.pages.extend(texts.into_iter().map(|lines| Page::new(lines, |_| false)));
    }

    /// How many pages have come.
    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    /// Whether no page that has come says anything.
    pub fn is_empty(&self) -> bool {
        self.pages.iter().all(|p| p.lines.is_empty())
    }

    fn line(&self, s: Spot) -> Option<&Line> {
        self.pages.get(s.page)?.lines.get(s.line)
    }

    /// The place in the text nearest a point of a page.
    pub fn nearest(&self, page: usize, p: Pos2) -> Option<Spot> {
        let lines = &self.pages.get(page)?.lines;
        let (n, l) = lines.iter().enumerate().min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))?;
        Some(Spot { page, line: n, at: l.nearest(p) })
    }

    /// Whether a point of a page is on a character.
    pub fn is_on(&self, page: usize, p: Pos2) -> bool {
        self.pages.get(page).is_some_and(|q| q.lines.iter().any(|l| l.distance(p) <= 0.))
    }

    /// The word at a point: what is between spaces and punctuation.
    pub fn word(&self, page: usize, p: Pos2) -> Option<Span> {
        let spot = self.nearest(page, p)?;
        let l = self.line(spot)?;
        let chars: Vec<char> = l.text.chars().collect();
        let (along, _) = l.place(p);
        let on = (0..l.len()).position(|i| l.way() * along < l.way() * l.begins(i + 1)).unwrap_or(l.len().checked_sub(1)?);
        let kind = |i: usize| chars.get(i).map(|c| (c.is_alphanumeric(), *c == ' '));
        let from = (0..on).rev().take_while(|i| kind(*i) == kind(on)).last().unwrap_or(on);
        let to = (on..chars.len()).take_while(|i| kind(*i) == kind(on)).last().unwrap_or(on) + 1;
        Some(Span { from: Spot { at: from, ..spot }, to: Spot { at: to, ..spot } })
    }

    /// The whole line at a place.
    pub fn whole_line(&self, s: Spot) -> Option<Span> {
        Some(Span { from: Spot { at: 0, ..s }, to: Spot { at: self.line(s)?.len(), ..s } })
    }

    pub fn all(&self) -> Option<Span> {
        let last = |(page, p): (usize, &Page)| p.lines.last().map(|l| Spot { page, line: p.lines.len() - 1, at: l.len() });
        let to = self.pages.iter().enumerate().rev().find_map(last)?;
        Some(Span { from: Spot { page: 0, line: 0, at: 0 }, to })
    }

    /// The lines of a span, and from which character to which.
    fn parts(&self, s: Span) -> impl Iterator<Item = (usize, &Line, usize, usize)> {
        let pages = self.pages.iter().enumerate().take(s.to.page + 1).skip(s.from.page);
        let lines = pages.flat_map(|(page, p)| p.lines.iter().enumerate().map(move |(line, l)| (page, line, l)));
        lines.filter_map(move |(page, line, l)| {
            let (begin, end) = (Spot { page, line, at: 0 }.max(s.from), Spot { page, line, at: l.len() }.min(s.to));
            (begin < end).then_some((page, l, begin.at, end.at))
        })
    }

    /// The corners around a span's characters on a page.
    pub fn marks(&self, s: Span, page: usize) -> Vec<[Pos2; 4]> {
        self.parts(s).filter(|p| p.0 == page).map(|(_, l, a, b)| l.around(a, b)).collect()
    }

    /// A span as it is copied: a line each, the columns of a table with
    /// tabs between them; of a plain text what it has there.
    pub fn copied(&self, s: Span) -> String {
        if let Some(source) = &self.source {
            let part = self.byte(s.from).zip(self.byte(s.to)).and_then(|(a, b)| source.text.get(a..b));
            return part.unwrap_or_default().to_string();
        }
        let mut out = String::new();
        let mut before: Option<(usize, &Line)> = None;
        for (page, l, a, b) in self.parts(s) {
            if let Some((p, last)) = before {
                out.extend(if p == page { last.between(l) } else { Some('\n') });
            }
            out.extend(l.text.chars().skip(a).take(b - a));
            before = Some((page, l));
        }
        out
    }
}

/// What is looked for, and where it is in the pages that have come.
#[derive(Debug, Default)]
pub struct Find {
    what: Vec<char>,
    searched: usize,
    found: Vec<Span>,
    now: usize,
    /// The first place was gone to, or there is none.
    gone: bool,
}

impl Find {
    /// Look for `text`, or go on in the pages that came since; `whole` says
    /// that all have.  The place to go to, once: the first from the page
    /// being read on, or else the first of all.
    pub fn look(&mut self, text: &str, words: &Words, whole: bool, reading: usize) -> Option<Span> {
        let mut what: Vec<char> = text.trim().chars().flat_map(folded).collect();
        what.dedup_by(|a, b| *a == ' ' && *b == ' ');
        if what != self.what {
            *self = Find { what, ..Find::default() };
        }
        for (n, page) in words.pages.iter().enumerate().skip(self.searched) {
            self.found.extend(page.found(n, &self.what));
        }
        self.searched = words.pages();
        if self.gone {
            return None;
        }
        let ahead = self.found.iter().position(|s| s.from.page >= reading);
        self.now = ahead.unwrap_or(0);
        self.gone = ahead.is_some() || whole;
        self.shown().filter(|_| self.gone)
    }

    pub fn found(&self) -> &[Span] {
        &self.found
    }

    /// Which one is shown, counted from 0.
    pub fn now(&self) -> usize {
        self.now
    }

    pub fn shown(&self) -> Option<Span> {
        self.found.get(self.now).copied()
    }

    /// The next one, or the one before, round the end.
    pub fn step(&mut self, forward: bool) -> Option<Span> {
        let n = self.found.len().max(1);
        self.now = (self.now + if forward { 1 } else { n - 1 }) % n;
        self.shown()
    }
}

/// The middle of a span's first line on its page, to bring in view.
pub fn middle(words: &Words, s: Span) -> Option<Pos2> {
    let corners = words.marks(s, s.from.page).into_iter().next()?;
    Some(corners.into_iter().fold(pos2(0., 0.), |m, c| m + c.to_vec2() / 4.))
}

/// What a source knows of the text on its pages.
pub enum Said {
    /// Nothing, of any page.
    Never,
    Waiting,
    /// That of the pages asked for, in their order.
    Pages(Vec<Vec<Line>>),
}

impl Said {
    /// What a server answered, if it has; no page more once it failed.
    pub fn from<E>(answer: Option<Result<Texts, E>>) -> Said {
        answer.map_or(Said::Waiting, |a| Said::Pages(a.map(|t| t.texts).unwrap_or_default()))
    }
}

/// How far the text of a document has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Come {
    /// Its source has none to give.
    #[default]
    Never,
    Coming,
    Whole,
}

/// The find field, which is there once it is asked for.
#[derive(Debug, Default)]
struct Bar {
    what: String,
    find: Find,
    /// Type in it from this frame on.
    focus: bool,
}

/// The text of the document in a viewer and what is done with it.
#[derive(Debug, Default)]
pub struct Text {
    words: Words,
    come: Come,
    bar: Option<Bar>,
    selected: Option<Span>,
    /// What a selection begins with while it is made.
    anchor: Option<Span>,
    /// Bring this in view.
    go: Option<Span>,
    /// A finger points, and not a mouse; None until one did.
    finger: Option<bool>,
}

const FOUND: Color32 = Color32::from_rgba_unmultiplied_const(255, 214, 0, 96);
const SHOWN: Color32 = Color32::from_rgba_unmultiplied_const(255, 122, 0, 140);
const SELECTED: Color32 = Color32::from_rgba_unmultiplied_const(26, 110, 220, 84);

impl Text {
    /// Take the text of the pages that has come, and ask for the rest.
    pub fn take(&mut self, ctx: &egui::Context, sheets: &mut dyn Sheets, count: usize) {
        if self.come == Come::Whole {
            return;
        }
        match sheets.text(self.words.pages()) {
            Said::Never => self.come = Come::Never,
            Said::Waiting => self.come = Come::Coming,
            Said::Pages(texts) => {
                let more = !texts.is_empty();
                self.words.add(texts);
                self.come = if more && self.words.pages() < count { Come::Coming } else { Come::Whole };
                ctx.request_repaint();
            }
        }
    }

    /// A plain text, laid out for the first time or anew: what is selected
    /// and found stays.
    pub fn lay(&mut self, words: Words) {
        let before = std::mem::replace(&mut self.words, words);
        let moved = |s: Span| Some(Span { from: self.words.spot(before.byte(s.from)?)?, to: self.words.spot(before.byte(s.to)?)? });
        (self.selected, self.anchor, self.go) = (self.selected.and_then(moved), self.anchor.and_then(moved), None);
        if let Some(bar) = &mut self.bar {
            (bar.find.searched, bar.find.found) = (0, Vec::new());
        }
        self.come = Come::Whole;
    }

    /// Whether the find field is open, which Escape closes first.
    pub fn is_finding(&self) -> bool {
        self.bar.is_some()
    }

    /// The button that opens the find field, for a bar; right to left.
    pub fn button(&mut self, ui: &mut egui::Ui) {
        if self.come == Come::Never {
            return;
        }
        frame::separator(ui);
        let none = self.come == Come::Whole && self.words.is_empty();
        let hint = if none { t!("viewer-no-text") } else { t!("viewer-find") };
        let r = ui.add_enabled_ui(!none, |ui| widgets::icon_button(ui, Icon::Search, self.bar.is_some(), &hint)).inner;
        if r.on_disabled_hover_text(hint).clicked() {
            self.bar = if self.bar.is_some() { None } else { Some(Bar { focus: true, ..Bar::default() }) };
        }
    }

    /// The find field and the ways to the next place and the one before.
    pub fn bar(&mut self, ui: &mut egui::Ui, reading: usize, pages: usize) {
        let Some(bar) = &mut self.bar else { return };
        let whole = self.words.pages() >= pages || self.come == Come::Whole;
        let mut open = !ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut go = None;
        frame::bar(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let field = widgets::text_edit(&mut bar.what).hint_text(t!("viewer-find")).desired_width(200_f32.min(ui.available_width() - 170.)).show(ui);
            let r = &field.response;
            if std::mem::take(&mut bar.focus) {
                r.request_focus();
            }
            // Enter leaves a field of one line; here it goes on.
            let enter = ui.input(|i| {
                i.events.iter().find_map(|e| {
                    let egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } = e else { return None };
                    Some(modifiers.shift)
                })
            });
            let enter = enter.filter(|_| r.lost_focus());
            if enter.is_some() {
                r.request_focus();
            }
            go = bar.find.look(&bar.what, &self.words, whole, reading);
            let many = bar.find.found().len();
            let mut turn = |text: &str, name: String| {
                let r = ui.add_enabled(many > 0, narrow_button(text));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, many > 0, &name));
                r.on_hover_text(name).clicked()
            };
            let before = turn("‹", t!("viewer-find-before"));
            let next = turn("›", t!("viewer-find-next"));
            let step = before.then_some(false).or(next.then_some(true)).or(enter.map(|shift| !shift));
            if let Some(forward) = step.filter(|_| go.is_none() && many > 0) {
                go = bar.find.step(forward);
            }
            if many > 0 {
                ui.label(t!("viewer-found", now = bar.find.now() + 1, count = many));
            } else if whole && !bar.what.trim().is_empty() {
                widgets::quiet(ui, t!("viewer-not-found"));
            } else if !bar.what.trim().is_empty() {
                ui.spinner();
            }
            frame::right(ui, |ui| open &= !widgets::icon_button(ui, Icon::Cross, false, &t!("viewer-close")).clicked());
        });
        self.go = go.or(self.go);
        if !open {
            self.bar = None;
        }
    }

    /// The page something is to be brought in view on.
    pub fn goes(&self) -> Option<usize> {
        self.go.map(|s| s.from.page)
    }

    /// The page and the place on it to bring in view, once.
    pub fn go(&mut self) -> Option<(usize, Pos2)> {
        let s = self.go.take()?;
        Some((s.from.page, middle(&self.words, s)?))
    }

    /// What the pages feel: a mouse selects text, and a finger moves them.
    /// What is pressed feels it as it was the frame before, so this has to
    /// know which it will be.
    pub fn sense(&mut self, ui: &egui::Ui) -> Sense {
        let (touches, moves, tapped) = ui.input(|i| (i.any_touches(), i.pointer.delta() != Vec2::ZERO, i.has_touch_screen() && i.pointer.latest_pos().is_none()));
        let was = self.finger.unwrap_or(tapped);
        let finger = touches || was && !moves;
        self.finger = Some(finger);
        match (self.words.is_empty(), finger) {
            (true, _) => Sense::hover(),
            (false, true) => Sense::click(),
            (false, false) => Sense::click_and_drag(),
        }
    }

    /// Mark what is found and selected on page `n`, which is drawn at `page`.
    pub fn paint(&self, ui: &egui::Ui, n: usize, page: Rect, scale: f32) {
        let mark = |s: Span, color: Color32| {
            for corners in self.words.marks(s, n) {
                let corners = corners.map(|c| page.min + c.to_vec2() * scale).to_vec();
                ui.painter().add(egui::Shape::convex_polygon(corners, color, egui::Stroke::NONE));
            }
        };
        if let Some(bar) = &self.bar {
            let shown = bar.find.shown();
            for s in bar.find.found().iter().filter(|s| (s.from.page..=s.to.page).contains(&n)) {
                mark(*s, if Some(*s) == shown { SHOWN } else { FOUND });
            }
        }
        if let Some(s) = self.selected {
            mark(s, SELECTED);
        }
    }

    /// Select what the pointer goes over; `drawn` are the pages in view.
    pub fn point(&mut self, ui: &mut egui::Ui, over: &egui::Response, drawn: &[(usize, Rect)], scale: f32) {
        if self.words.is_empty() {
            return;
        }
        // The page nearest a place on the screen, and the place on it.
        let on = |p: Pos2| {
            let (n, page) = drawn.iter().min_by(|a, b| a.1.distance_sq_to_pos(p).total_cmp(&b.1.distance_sq_to_pos(p)))?;
            Some((*n, ((p - page.min) / scale).to_pos2()))
        };
        let at = |p: Pos2| on(p).and_then(|(n, p)| self.words.nearest(n, p)).map(|s| Span { from: s, to: s });
        if let Some((n, p)) = over.hover_pos().and_then(on) {
            if self.words.is_on(n, p) || over.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
            }
        }
        let pointer = over.interact_pointer_pos();
        if over.drag_started_by(egui::PointerButton::Primary) {
            self.anchor = ui.input(|i| i.pointer.press_origin()).and_then(at);
        }
        if over.dragged_by(egui::PointerButton::Primary) {
            if let (Some(anchor), Some(now), Some(p)) = (self.anchor, pointer.and_then(at), pointer) {
                self.selected = Some(anchor.with(now)).filter(|s| !s.is_empty());
                // Past an edge the pages go on.
                let view = ui.clip_rect();
                let past = p - view.clamp(p);
                if past != Vec2::ZERO {
                    ui.scroll_with_delta(-past * 8. * ui.input(|i| i.stable_dt).min(0.1));
                    ui.ctx().request_repaint();
                }
            }
        } else if over.triple_clicked() {
            self.selected = pointer.and_then(at).and_then(|s| self.words.whole_line(s.from));
        } else if over.double_clicked() {
            self.selected = pointer.and_then(on).and_then(|(n, p)| self.words.word(n, p));
        } else if over.clicked() {
            let more = ui.input(|i| i.modifiers.shift).then_some(self.anchor).flatten();
            let now = pointer.and_then(at);
            match (more, now) {
                (Some(anchor), Some(now)) => self.selected = Some(anchor.with(now)),
                (None, now) => (self.anchor, self.selected) = (now, None),
                (Some(_), None) => {}
            }
        } else if over.secondary_clicked() {
            // On something else than what is selected: the word there.
            if let Some((n, p)) = pointer.and_then(on).filter(|(n, p)| self.words.is_on(*n, *p)) {
                let word = self.words.word(n, p);
                let within = |s: Span| word.is_some_and(|w| s.with(w) == s);
                self.selected = self.selected.filter(|s| within(*s)).or(word);
            }
        }
        over.context_menu(|ui| {
            if widgets::menu_item(ui, t!("viewer-copy"), self.selected.is_some()).clicked() {
                self.copy(ui.ctx());
            }
            if widgets::menu_item(ui, t!("viewer-select-all"), true).clicked() {
                self.selected = self.words.all();
            }
        });
    }

    fn copy(&self, ctx: &egui::Context) {
        if let Some(s) = self.selected {
            ctx.copy_text(self.words.copied(s));
        }
    }

    /// Copy, select all and find.
    pub fn keys(&mut self, ui: &egui::Ui) {
        if self.words.is_empty() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            self.bar.get_or_insert_default().focus = true;
        }
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A)) {
            self.selected = self.words.all();
        }
        if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
            self.copy(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of characters 10 points wide.
    fn line(text: &str, x: f32, y: f32) -> Line {
        Line { at: [x, y], toward: [1., 0.], size: 12., text: text.into(), ends: (1..=text.chars().count()).map(|n| n as f32 * 10.).collect() }
    }

    fn words() -> Words {
        let mut w = Words::default();
        w.add(vec![vec![line("Sales by", 100., 100.), line("4", 300., 100.), line("Month – “May”", 100., 120.)], vec![], vec![line("sales BY month", 100., 100.)]]);
        w
    }

    fn spot(page: usize, line: usize, at: usize) -> Spot {
        Spot { page, line, at }
    }

    #[test]
    fn a_word_is_found_on_every_page_in_any_case_and_over_the_end_of_a_line() {
        let (w, mut f) = (words(), Find::default());
        assert_eq!(f.look("sales by", &w, true, 0).map(|s| s.from), Some(spot(0, 0, 0)));
        assert_eq!(f.found(), [Span { from: spot(0, 0, 0), to: spot(0, 0, 8) }, Span { from: spot(2, 0, 0), to: spot(2, 0, 8) }]);
        assert_eq!(f.step(true).map(|s| s.from.page), Some(2));
        assert_eq!(f.step(true).map(|s| s.from.page), Some(0));
        assert_eq!(f.step(false).map(|s| s.from.page), Some(2));
        f.look("BY  4 month - \"may\"", &w, true, 0);
        assert_eq!(f.found(), [Span { from: spot(0, 0, 6), to: spot(0, 2, 13) }]);
        f.look("  ", &w, true, 0);
        assert!(f.found().is_empty() && f.step(true).is_none());
    }

    #[test]
    fn hebrew_is_selected_from_right_to_left_and_copied_with_the_text_it_stands_in() {
        // "ab " and then two letters that end where it ends.
        let hebrew = Line { ends: vec![-10., -20.], ..line("\u{5D0}\u{5D1}", 100., 100.) };
        let mut w = Words::default();
        w.add(vec![vec![line("ab ", 50., 100.), hebrew]]);
        assert_eq!(w.nearest(0, pos2(97., 98.)), Some(spot(0, 1, 0)));
        assert_eq!(w.nearest(0, pos2(83., 98.)), Some(spot(0, 1, 2)));
        assert_eq!(w.marks(Span { from: spot(0, 1, 0), to: spot(0, 1, 1) }, 0)[0][0].x, 90.);
        assert_eq!(w.copied(w.all().unwrap()), "ab \u{5D0}\u{5D1}");
    }

    #[test]
    fn finding_begins_at_the_page_read_and_goes_on_as_pages_come() {
        let (mut w, mut f, mut g) = (words(), Find::default(), Find::default());
        let page = |s: Option<Span>| s.map(|s| s.from.page);
        assert_eq!(page(f.look("month", &w, false, 1)), Some(2));
        assert_eq!(page(g.look("4", &w, false, 1)), None, "it may still come further on");
        w.add(vec![vec![line("4 months", 0., 50.)]]);
        assert_eq!(page(g.look("4", &w, true, 1)), Some(3));
        assert_eq!((page(f.look("month", &w, true, 1)), page(f.shown()), f.found().len()), (None, Some(2), 3), "what is shown stays");
        assert_eq!(page(f.look("may", &w, true, 1)), Some(0), "round the end");
    }

    #[test]
    fn dragging_over_text_copies_it_with_its_lines_and_columns() {
        let w = words();
        let (a, b) = (w.nearest(0, pos2(158., 96.)), w.nearest(0, pos2(149., 125.)));
        assert_eq!((a, b), (Some(spot(0, 0, 6)), Some(spot(0, 2, 5))));
        let s = Span::between(b.unwrap(), a.unwrap());
        assert_eq!(w.copied(s), "by\t4\nMonth");
        assert_eq!(w.marks(s, 0).len(), 3);
        assert_eq!(w.marks(s, 0)[0][0], pos2(160., 90.4));
        assert_eq!(w.copied(w.all().unwrap()), "Sales by\t4\nMonth – “May”\nsales BY month");
        assert_eq!(w.nearest(1, pos2(0., 0.)), None);
    }

    #[test]
    fn a_double_click_takes_the_word_under_it() {
        let w = words();
        let word = |x: f32, y: f32| w.word(0, pos2(x, y)).map(|s| w.copied(s));
        assert_eq!([word(101., 98.), word(149., 98.), word(171., 98.), word(195., 118.)].map(Option::unwrap), ["Sales", "Sales", "by", "May"]);
        assert!(w.is_on(0, pos2(101., 98.)) && !w.is_on(0, pos2(101., 60.)));
    }

    #[test]
    fn text_up_the_page_is_reached_too() {
        let mut w = Words::default();
        w.add(vec![vec![Line { toward: [0., -1.], ..line("up", 50., 200.) }]]);
        assert_eq!(w.nearest(0, pos2(48., 188.)), Some(spot(0, 0, 1)));
        assert_eq!(w.marks(w.all().unwrap(), 0)[0][0], pos2(50. - 0.8 * 12., 200.));
    }

    #[test]
    fn a_line_with_too_few_places_or_too_many_is_cut_to_fit() {
        let mut w = Words::default();
        w.add(vec![vec![Line { ends: vec![10.], ..line("éa", 0., 0.) }, Line { text: "b".into(), ..line("bcd", 0., 20.) }]]);
        assert_eq!(w.copied(w.all().unwrap()), "é\nb");
    }
}
