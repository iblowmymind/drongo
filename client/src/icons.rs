//! The icons of files as the workstation shows them, name and all, from
//! the software the administrator installed.  The server draws them, a bit
//! for a pixel; here a pixel is always a whole number of the screen's.

use crate::link::{Ask, Link};
use drongo_manager::base64;
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

/// The side of an icon's field, and of a small one, in its own pixels.
pub const FIELD: usize = 72;
const SMALL: usize = 13;
/// How many are asked for in one call.
const AT_ONCE: usize = 200;

/// What an icon shows: a type of file and the name in it, or the small
/// picture of the type.
type Key = (u32, Option<String>);

#[derive(Deserialize)]
struct Drawn {
    ink: String,
    mask: String,
}

/// White where it is ink, and white where it is paper, to be tinted.
#[derive(Clone)]
struct Real {
    ink: TextureHandle,
    paper: Option<TextureHandle>,
}

/// The icons fetched, and those a page wanted and has not got.
#[derive(Clone, Default)]
struct Held {
    here: HashMap<Key, Option<Real>>,
    wanted: BTreeSet<Key>,
}

fn held<R>(ctx: &egui::Context, f: impl FnOnce(&mut Held) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default(egui::Id::unique("drongo-xerox-icons"))))
}

/// The call for icons that is under way.
#[derive(Default)]
pub struct Fetch {
    /// What an earlier session fetched is gone: the administrator may have
    /// installed other icons since.
    begun: bool,
    asked: Vec<Key>,
    ask: Ask<Vec<Value>>,
}

impl Fetch {
    /// Take the icons that came and ask for those wanted; call at the
    /// start of a frame.
    pub fn collect(&mut self, ctx: &egui::Context, link: &mut Link) {
        if !std::mem::replace(&mut self.begun, true) {
            held(ctx, |h| *h = Held::default());
        }
        if self.ask.poll(link) {
            let asked = std::mem::take(&mut self.asked);
            let answers = self.ask.value.take().and_then(Result::ok).unwrap_or_default();
            let came: Vec<_> = asked.into_iter().zip(answers.into_iter().chain(std::iter::repeat(Value::Null))).map(|(k, v)| (real(ctx, &k, v), k)).collect();
            held(ctx, |h| h.here.extend(came.into_iter().map(|(r, k)| (k, r))));
        }
        if self.ask.waiting() {
            return;
        }
        self.asked = held(ctx, |h| {
            let (now, later) = std::mem::take(&mut h.wanted).into_iter().enumerate().partition::<Vec<_>, _>(|(n, _)| *n < AT_ONCE);
            h.wanted = later.into_iter().map(|(_, k)| k).collect();
            now.into_iter().map(|(_, k)| k).collect()
        });
        if !self.asked.is_empty() {
            let of: Vec<Value> = self.asked.iter().map(|(t, name)| name.as_ref().map_or_else(|| json!({"type": t}), |n| json!({"type": t, "name": n}))).collect();
            self.ask.method(link, "files.icons", json!({ "of": of }));
        }
    }
}

fn real(ctx: &egui::Context, key: &Key, v: Value) -> Option<Real> {
    let texture = |side: usize, on: &dyn Fn(usize) -> bool| {
        let pixels = (0..side * side).map(|n| if on(n) { Color32::WHITE } else { Color32::TRANSPARENT }).collect();
        ctx.load_texture("xerox icon", ColorImage::new([side, side], pixels), TextureOptions::NEAREST)
    };
    if key.1.is_none() {
        let rows: Vec<u16> = serde_json::from_value(v).ok()?;
        return Some(Real { ink: texture(SMALL, &|n| rows.get(n / SMALL).is_some_and(|r| r << (n % SMALL) & 0x8000 != 0)), paper: None });
    }
    let drawn: Drawn = serde_json::from_value(v).ok()?;
    let (ink, mask) = (base64::decode(&drawn.ink)?, base64::decode(&drawn.mask)?);
    let bit = |bits: &[u8], n: usize| bits.get(n / 8).is_some_and(|b| b << (n % 8) & 0x80 != 0);
    Some(Real { ink: texture(FIELD, &|n| bit(&ink, n)), paper: Some(texture(FIELD, &|n| bit(&mask, n))) })
}

/// How far the page is with an icon.
pub enum Stands {
    Drawn,
    /// It is on its way.
    Coming,
    /// The server has no icons.
    NotInstalled,
}

fn find(ctx: &egui::Context, key: Key) -> Result<Real, Stands> {
    held(ctx, |h| match h.here.get(&key) {
        Some(Some(r)) => Ok(r.clone()),
        Some(None) => Err(Stands::NotInstalled),
        None => {
            h.wanted.insert(key);
            Err(Stands::Coming)
        }
    })
    .inspect_err(|s| {
        if matches!(s, Stands::Coming) {
            ctx.request_repaint();
        }
    })
}

/// `dots` pixels a side in the middle of `rect`, each as large as fits.
fn sharp(ui: &egui::Ui, rect: Rect, dots: usize, each: f32) -> Rect {
    let scale = ui.ctx().pixels_per_point();
    let size = Vec2::splat(dots as f32 * each / scale);
    let at = rect.center() - size / 2.;
    let snap = |v: f32| (v * scale).round() / scale;
    Rect::from_min_size(egui::pos2(snap(at.x), snap(at.y)), size)
}

fn paint(ui: &egui::Ui, texture: &TextureHandle, at: Rect, color: Color32) {
    ui.painter().image(texture.id(), at, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), color);
}

/// An icon with a name in it.
pub fn large(ui: &egui::Ui, file_type: u32, name: &str, rect: Rect, ink: Color32, paper: Color32) -> Stands {
    match find(ui.ctx(), (file_type, Some(name.to_string()))) {
        Ok(r) => {
            let each = (rect.width() * ui.ctx().pixels_per_point() / FIELD as f32).round().max(1.);
            let at = sharp(ui, rect, FIELD, each);
            if let Some(mask) = &r.paper {
                paint(ui, mask, at, paper);
            }
            paint(ui, &r.ink, at, ink);
            Stands::Drawn
        }
        Err(s) => s,
    }
}

/// The small picture of a type.
pub fn small(ui: &egui::Ui, file_type: u32, rect: Rect, ink: Color32) -> Stands {
    match find(ui.ctx(), (file_type, None)) {
        Ok(r) => {
            let each = (rect.width() * ui.ctx().pixels_per_point() / SMALL as f32).floor().max(1.);
            paint(ui, &r.ink, sharp(ui, rect, SMALL, each), ink);
            Stands::Drawn
        }
        Err(s) => s,
    }
}

/// The side of an icon's field on this screen, about as large as on the
/// workstation's: a pixel there was a third larger than a point is here.
/// A phone shows a pixel as a point.
pub fn side(ctx: &egui::Context, phone: bool) -> f32 {
    let scale = ctx.pixels_per_point();
    let each = (scale * if phone { 1. } else { 4. / 3. }).round().max(1.);
    FIELD as f32 * each / scale
}
