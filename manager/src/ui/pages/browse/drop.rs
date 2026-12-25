//! Files dropped on the window from another program (Finder, Explorer).
//! They go into the pane under the pointer, anywhere in it.

use super::*;
use crate::ui::pointer;
use std::time::Instant;

/// Files let go of over the window, until it is known where.
pub struct Dropped {
    files: Vec<PathBuf>,
    at: Instant,
}

/// How long to wait for the pointer to be heard of after a drop, before
/// the files go into the active pane.
const WAIT: Duration = Duration::from_millis(500);

/// The pane that takes what is dropped at `pos`.
fn pane_at(st: &State, pos: egui::Pos2) -> Option<Side> {
    Side::BOTH.into_iter().find(|s| st.rect(*s).contains(pos))
}

/// Take in what was dropped, and outline the pane files are dragged over.
pub fn dropped_files(ctx: &egui::Context, st: &mut State) {
    let (files, dragging, moved) = ctx.input(|i| {
        let files: Vec<PathBuf> = i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect();
        let moved = i.events.iter().rev().find_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None });
        (files, !i.raw.hovered_files.is_empty(), moved)
    });
    if dragging {
        if let Some(side) = pointer::during_drag(ctx).and_then(|p| pane_at(st, p)) {
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("browse-drop"))).rect_stroke(st.rect(side), 0., egui::Stroke::new(2.0_f32, style::accent(&ctx.style_of(ctx.theme()).visuals)), egui::StrokeKind::Inside);
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
    if !files.is_empty() && st.new_folder.is_none() {
        st.dropped = Some(Dropped { files, at: Instant::now() });
    }
    let Some(dropped) = st.dropped.take() else { return };
    // Where the pointer was last heard of says nothing: that was before
    // the files were picked up in the other program.
    let side = match pointer::during_drag(ctx).or(moved) {
        Some(pos) => pane_at(st, pos).unwrap_or(st.focus),
        None if dropped.at.elapsed() < WAIT => {
            st.dropped = Some(dropped);
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        None => st.focus,
    };
    st.focus = side;
    st.take_in(side, &dropped.files);
}
