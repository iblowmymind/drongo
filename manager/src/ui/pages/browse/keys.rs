//! The keyboard, for the pane last used: the arrows, Home, End, Page Up
//! and Page Down move the selection, and extend it with Shift; Enter opens
//! the folder or floppy selected; Backspace, or Command (Control elsewhere) with Up,
//! goes to the folder around; and Select All, Copy, Cut and Paste.

use super::*;

/// How a key moves through a pane's items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
    RowUp,
    RowDown,
    First,
    Last,
    PageUp,
    PageDown,
}

/// A pane's items as they are laid out: how many, how many side by side,
/// and how many rows show at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub count: usize,
    pub columns: usize,
    pub rows: usize,
}

impl Layout {
    /// The item `step` leads to from `at`; with none to start from, the
    /// first one or, going up, the last.
    pub fn step(self, at: Option<usize>, step: Step) -> Option<usize> {
        let last = self.count.checked_sub(1)?;
        let Some(at) = at else {
            return Some(match step {
                Step::Previous | Step::RowUp | Step::PageUp | Step::Last => last,
                Step::Next | Step::RowDown | Step::PageDown | Step::First => 0,
            });
        };
        let columns = self.columns.max(1);
        let page = columns * self.rows.saturating_sub(1).max(1);
        Some(match step {
            Step::Previous => at.saturating_sub(1),
            Step::Next => (at + 1).min(last),
            Step::RowUp => at.checked_sub(columns).unwrap_or(at),
            Step::RowDown if at + columns <= last => at + columns,
            // A shorter last row: its end, unless already on it.
            Step::RowDown => if at / columns < last / columns { last } else { at },
            Step::First => 0,
            Step::Last => last,
            Step::PageUp => at.checked_sub(page).unwrap_or(at % columns),
            Step::PageDown => (at + page).min(last),
        })
    }
}

/// The scroll offset nearest to `offset` that shows a row from `top` to
/// `bottom` in a view `height` tall.
pub fn reveal(offset: f32, height: f32, top: f32, bottom: f32) -> f32 {
    offset.min(top).max(bottom - height).max(0.)
}

/// What was pressed, in a frame.
#[derive(Default)]
struct Pressed {
    steps: Vec<(Step, bool)>,
    all: bool,
    copy: bool,
    cut: bool,
    pasted: Option<String>,
    open: bool,
    up: bool,
}

impl Pressed {
    fn read(events: &[egui::Event], view: View) -> Pressed {
        use egui::Key;
        let mut p = Pressed::default();
        for ev in events {
            // The window turns Ctrl or Cmd with C, X and V into these.
            p.copy |= matches!(ev, egui::Event::Copy);
            p.cut |= matches!(ev, egui::Event::Cut);
            if let egui::Event::Paste(text) = ev {
                p.pasted = Some(text.clone());
            }
            // The key's own modifiers: they may be up again by the frame's
            // end.
            let egui::Event::Key { key, pressed: true, modifiers, .. } = ev else { continue };
            let step = match (key, view) {
                (Key::A, _) if modifiers.command => {
                    p.all = true;
                    None
                }
                (Key::ArrowUp, _) if modifiers.command => {
                    p.up = true;
                    None
                }
                (Key::Backspace, _) => {
                    p.up = true;
                    None
                }
                (Key::Enter, _) => {
                    p.open = true;
                    None
                }
                (Key::ArrowUp, _) => Some(Step::RowUp),
                (Key::ArrowDown, _) => Some(Step::RowDown),
                (Key::ArrowLeft, View::Icons) => Some(Step::Previous),
                (Key::ArrowRight, View::Icons) => Some(Step::Next),
                (Key::Home, _) => Some(Step::First),
                (Key::End, _) => Some(Step::Last),
                (Key::PageUp, _) => Some(Step::PageUp),
                (Key::PageDown, _) => Some(Step::PageDown),
                (_, View::List | View::Icons) => None,
            };
            p.steps.extend(step.map(|s| (s, modifiers.shift)));
        }
        p
    }
}

/// Take the keys pressed, unless a field, a menu or a dialog has them.
pub fn handle(ctx: &egui::Context, st: &mut State) {
    if ctx.egui_wants_keyboard_input() || st.new_folder.is_some() || st.deleting.is_some() || egui::Popup::is_any_open(ctx) {
        return;
    }
    let side = st.focus;
    let view = st.pane(side).view;
    let p = ctx.input(|i| Pressed::read(&i.events, view));
    if p.all {
        let keys: BTreeSet<String> = st.visible(side).into_iter().map(|i| i.key).collect();
        let pane = st.pane_mut(side);
        pane.selected = keys;
        pane.anchor = None;
    }
    if !p.steps.is_empty() {
        let order: Vec<String> = st.visible(side).into_iter().map(|i| i.key).collect();
        for (step, extend) in p.steps {
            st.pane_mut(side).step(&order, step, extend);
        }
    }
    if p.copy || p.cut {
        copy_selected(ctx, st, side, p.cut);
    }
    if p.pasted.is_some_and(|text| st.clipboard.as_ref().is_some_and(|cb| cb.is(&text))) {
        paste_clipboard(st, side);
    }
    if p.up {
        st.pane_mut(side).go_up();
    } else if p.open {
        if let [one] = st.selected_items(side).as_slice() {
            if let Some(place) = st.pane(side).place.opened(one) {
                st.pane_mut(side).go(place);
            }
        }
    }
}

impl Pane {
    /// Move the selection, or its end with `extend`, among the items shown.
    fn step(&mut self, order: &[String], step: Step, extend: bool) {
        let at = self.lead.as_ref().filter(|k| self.selected.contains(*k)).or_else(|| self.selected.first()).and_then(|k| order.iter().position(|o| o == k));
        let layout = Layout { count: order.len(), columns: self.columns, rows: self.rows };
        let Some(key) = layout.step(at, step).and_then(|n| order.get(n)) else { return };
        click_select(&mut self.selected, &mut self.anchor, order, key, false, extend);
        self.lead = Some(key.clone());
        self.scroll = Scroll::Lead;
    }

    /// Go to the folder around this one, with this one selected there.
    pub fn go_up(&mut self) {
        let Some(parent) = self.place.parent() else { return };
        let left = match &self.place {
            Place::Host(dir) => dir.file_name().map(|n| n.to_string_lossy().into_owned()),
            Place::Server { path, .. } => path.last().cloned(),
            Place::Floppy { image, path } => Some(path.last().cloned().unwrap_or_else(|| image.key())),
        };
        self.go(parent);
        self.selected.extend(left.clone());
        self.anchor.clone_from(&left);
        self.lead = left;
        self.scroll = Scroll::Lead;
    }
}
