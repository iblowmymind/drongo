//! Where the pointer is while files are dragged onto the window from
//! another program.  The window system hands over the files without a
//! place, and egui hears nothing of the pointer until the drag is over.

use eframe::egui;

/// The pointer's place in the window, asked of the system; None where it
/// can't be asked, which leaves it to the pointer's next move.
pub fn during_drag(ctx: &egui::Context) -> Option<egui::Pos2> {
    let on_screen = on_screen()?;
    let window = ctx.input(|i| i.viewport().inner_rect)?;
    // Both count from the main screen's top left, but the window's place
    // is also divided by the zoom.
    Some(egui::Pos2::ZERO + (on_screen / ctx.zoom_factor() - window.min.to_vec2()))
}

#[cfg(target_os = "macos")]
fn on_screen() -> Option<egui::Vec2> {
    use core_graphics::event::CGEvent;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let at = CGEvent::new(source).ok()?.location();
    Some(egui::vec2(at.x as f32, at.y as f32))
}

#[cfg(not(target_os = "macos"))]
fn on_screen() -> Option<egui::Vec2> {
    None
}
