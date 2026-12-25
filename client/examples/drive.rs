//! Drives the client, or the manager, with no screen, by commands on standard input, and
//! takes pictures of it: to look at a page after changing it.
//!
//! `cargo run --example drive -- [manager] <host:port>`, then one command a line:
//! `size W H [SCALE]`, `light`, `dark`, `click LABEL`, `double LABEL`,
//! `right LABEL`, `at X Y` (click there), `rightat X Y`, `drag X Y X Y`,
//! `scroll X Y DY`, `type TEXT`, `key NAME`, `chord NAME` (with Ctrl or
//! Command), `sleep SECONDS`, `labels`, `shot FILE`.
//! A label is what a screen reader says; `LABEL#2` is the second such.

#![expect(clippy::indexing_slicing, reason = "a tool for the developer, whose pictures are of the sizes it made itself")]

use drongo_client::app::{App, Launch, Server};
use drongo_client::http::Http;
use eframe::egui::{self, epaint, Color32, Event, Modifiers, PointerButton, Pos2, Rect};
use std::collections::HashMap;
use std::io::BufRead;
use std::time::Duration;

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
    /// It again at half the size, down to nothing, for those that have it.
    smaller: Option<Box<Texture>>,
}

fn halved(size: [usize; 2], pixels: &[Color32]) -> Option<Box<Texture>> {
    let [w, h] = size.map(|n| n / 2);
    if w == 0 || h == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(w * h);
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (2 * x, 2 * y))) {
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| pixels[(y + dy) * size[0] + x + dx].to_array());
        let mean = |k: usize| (four.iter().map(|p| u32::from(p[k])).sum::<u32>() / 4) as u8;
        out.push(Color32::from_rgba_premultiplied(mean(0), mean(1), mean(2), mean(3)));
    }
    let smaller = halved([w, h], &out);
    Some(Box::new(Texture { size: [w, h], pixels: out, smaller }))
}

/// What is driven.
trait Driven {
    fn show(&mut self, ui: &mut egui::Ui);
    fn settled(&self) -> bool;
}

impl Driven for App {
    fn show(&mut self, ui: &mut egui::Ui) {
        App::show(self, ui);
    }

    fn settled(&self) -> bool {
        App::settled(self)
    }
}

/// The manager asks on its own all the time: it is given a moment.
impl Driven for drongo_manager::ui::App {
    fn show(&mut self, ui: &mut egui::Ui) {
        drongo_manager::ui::App::show(self, ui);
    }

    fn settled(&self) -> bool {
        true
    }
}

struct Window {
    ctx: egui::Context,
    app: Box<dyn Driven>,
    size: egui::Vec2,
    scale: f32,
    time: f64,
    textures: HashMap<egui::TextureId, Texture>,
    labels: Vec<(String, Rect)>,
    shapes: Vec<epaint::ClippedShape>,
    theme: egui::Theme,
}

impl Window {
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events, system_theme: Some(self.theme), focused: true, ..Default::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.scale);
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
        for (id, delta) in out.textures_delta.set.iter().flat_map(|(id, all)| all.iter().map(move |d| (id, d))) {
            let egui::ImageData::Color(image) = &delta.image;
            match (delta.pos, self.textures.get_mut(id)) {
                (Some([x, y]), Some(t)) => {
                    for (n, row) in image.pixels.chunks(image.size[0]).enumerate() {
                        let at = (y + n) * t.size[0] + x;
                        t.pixels[at..at + row.len()].copy_from_slice(row);
                    }
                }
                _ => {
                    let smaller = delta.options.mipmap_mode.and_then(|_| halved(image.size, &image.pixels));
                    self.textures.insert(*id, Texture { size: image.size, pixels: image.pixels.clone(), smaller });
                }
            }
        }
        for id in &out.textures_delta.free {
            self.textures.remove(id);
        }
        out.textures_delta.clear();
        self.shapes = std::mem::take(&mut out.shapes);
        if let Some(update) = out.platform_output.accesskit_update.take() {
            let corner = |x: f64, y: f64| egui::pos2(x as f32, y as f32);
            self.labels = update.nodes.iter().filter_map(|(_, n)| {
                let b = n.bounds()?;
                let text = n.label().or(n.value()).filter(|t| !t.is_empty())?;
                Some((text.to_string(), Rect::from_min_max(corner(b.x0, b.y0), corner(b.x1, b.y1))))
            }).collect();
            // As they are read; the nodes come in no order.
            self.labels.sort_by(|(_, a), (_, b)| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
        }
    }

    /// Frames until the answers are in and drawn.
    fn settle(&mut self) {
        let mut calm = 0;
        for _ in 0..600 {
            self.frame(Vec::new());
            calm = if self.app.settled() { calm + 1 } else { 0 };
            if calm > 30 {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        println!("still waiting");
    }

    fn find(&self, label: &str) -> Option<Pos2> {
        let (text, nth) = label.rsplit_once('#').and_then(|(t, n)| Some((t, n.parse::<usize>().ok()?))).unwrap_or((label, 1));
        let found = self.labels.iter().filter(|(l, _)| l == text).nth(nth - 1).map(|(_, r)| r.center());
        if found.is_none() {
            println!("no {label}");
        }
        found
    }

    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }]);
    }

    fn press(&mut self, at: Pos2, button: PointerButton, times: usize) {
        self.frame(vec![Event::PointerMoved(at)]);
        for _ in 0..times {
            self.button(at, button, true);
            self.button(at, button, false);
        }
        self.settle();
    }

    fn drag(&mut self, a: Pos2, b: Pos2) {
        self.frame(vec![Event::PointerMoved(a)]);
        self.button(a, PointerButton::Primary, true);
        for k in 1..=5 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (k as f32 / 5.))]);
        }
        self.button(b, PointerButton::Primary, false);
        self.settle();
    }

    fn key(&mut self, name: &str, modifiers: Modifiers) {
        let Some(key) = egui::Key::from_name(name) else { return println!("no key {name}") };
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.settle();
    }

    fn save(&self, file: &str) -> Result<(), String> {
        let (w, h) = ((self.size.x * self.scale) as usize, (self.size.y * self.scale) as usize);
        let mut to = vec![[0f32; 3]; w * h];
        for c in self.ctx.tessellate(self.shapes.clone(), self.scale) {
            let epaint::Primitive::Mesh(m) = &c.primitive else { continue };
            let Some(t) = self.textures.get(&m.texture_id) else { continue };
            let edge = |v: f32, most: usize| ((v * self.scale).round().max(0.) as usize).min(most);
            let clip = [edge(c.clip_rect.left(), w), edge(c.clip_rect.top(), h), edge(c.clip_rect.right(), w), edge(c.clip_rect.bottom(), h)];
            for tri in m.indices.as_chunks::<3>().0 {
                triangle(&mut to, w, clip, t, self.scale, [0, 1, 2].map(|k| m.vertices[tri[k] as usize]));
            }
        }
        let rgb: Vec<u8> = to.iter().flat_map(|p| p.map(|v| v.round().clamp(0., 255.) as u8)).collect();
        let f = std::fs::File::create(file).map_err(|e| e.to_string())?;
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().and_then(|mut out| out.write_image_data(&rgb)).map_err(|e| e.to_string())
    }
}

/// One triangle: each pixel whose middle is in it, blended as a graphics
/// card would.
fn triangle(to: &mut [[f32; 3]], w: usize, clip: [usize; 4], t: &Texture, scale: f32, v: [epaint::Vertex; 3]) {
    let p = v.map(|v| v.pos * scale);
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let area = cross(p[0], p[1], p[2]);
    if area == 0. {
        return;
    }
    let least = |f: fn(&Pos2) -> f32| p.iter().map(f).fold(f32::INFINITY, f32::min).floor().max(0.) as usize;
    let most = |f: fn(&Pos2) -> f32| p.iter().map(f).fold(0., f32::max).ceil() as usize;
    // An edge two triangles share is drawn by one of them.
    let owns = |a: Pos2, b: Pos2| {
        let d = (b - a) * area.signum();
        d.y < 0. || d.y == 0. && d.x > 0.
    };
    let edges = [(p[1], p[2]), (p[2], p[0]), (p[0], p[1])];
    // How many of its pixels go into one of the window's.
    let [a, b, c] = v.map(|v| egui::pos2(v.uv.x * t.size[0] as f32, v.uv.y * t.size[1] as f32));
    let level = (cross(a, b, c) / area).abs().sqrt().log2().max(0.);
    for y in least(|p| p.y).max(clip[1])..most(|p| p.y).min(clip[3]) {
        for x in least(|p| p.x).max(clip[0])..most(|p| p.x).min(clip[2]) {
            let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let e = edges.map(|(a, b)| cross(a, b, at) / area);
            if (0..3).any(|k| e[k] < 0. || e[k] == 0. && !owns(edges[k].0, edges[k].1)) {
                continue;
            }
            let (mut uv, mut color) = (egui::Vec2::ZERO, [0f32; 4]);
            for k in 0..3 {
                uv += v[k].uv.to_vec2() * e[k];
                for (c, from) in color.iter_mut().zip(v[k].color.to_array()) {
                    *c += f32::from(from) * e[k];
                }
            }
            let texel = shrunk(t, uv, level);
            let clear = 1. - color[3] * texel[3] / 65025.;
            let pixel = &mut to[y * w + x];
            for c in 0..3 {
                pixel[c] = color[c] * texel[c] / 255. + pixel[c] * clear;
            }
        }
    }
}

/// Between the two sizes nearest to what is drawn.
fn shrunk(t: &Texture, uv: egui::Vec2, level: f32) -> [f32; 4] {
    match &t.smaller {
        Some(s) if level >= 1. => shrunk(s, uv, level - 1.),
        Some(s) if level > 0. => {
            let (a, b) = (sample(t, uv), sample(s, uv));
            [0, 1, 2, 3].map(|k| a[k] + (b[k] - a[k]) * level)
        }
        _ => sample(t, uv),
    }
}

fn sample(t: &Texture, uv: egui::Vec2) -> [f32; 4] {
    let (x, y) = (uv.x * t.size[0] as f32 - 0.5, uv.y * t.size[1] as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let get = |dx: f32, dy: f32| {
        let x = (x.floor() + dx).clamp(0., t.size[0] as f32 - 1.) as usize;
        let y = (y.floor() + dy).clamp(0., t.size[1] as f32 - 1.) as usize;
        t.pixels[y * t.size[0] + x].to_array().map(f32::from)
    };
    let (a, b, c, d) = (get(0., 0.), get(1., 0.), get(0., 1.), get(1., 1.));
    [0, 1, 2, 3].map(|k| (a[k] * (1. - fx) + b[k] * fx) * (1. - fy) + (c[k] * (1. - fx) + d[k] * fx) * fy)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let app: Box<dyn Driven> = match args.as_slice() {
        [address] => Box::new(App::new(&ctx, Launch { connect: Box::new(|ctx, to| Box::new(Http::new(ctx, to))), address: address.clone(), server: Server::Fixed })),
        [_, address] => Box::new(drongo_manager::ui::App::new(&ctx, drongo_manager::ui::Launch { connect: Some((address.clone(), drongo_manager::client::Endpoint::new(address.clone()))), settings: None })),
        _ => return println!("usage: drive [manager] <host:port>"),
    };
    let mut w = Window { ctx, app, size: egui::vec2(1280., 800.), scale: 1., time: 0., textures: HashMap::new(), labels: Vec::new(), shapes: Vec::new(), theme: egui::Theme::Light };
    w.settle();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let (command, rest) = line.split_once(' ').unwrap_or((&line, ""));
        let n: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
        match (command, n.as_slice()) {
            ("" | "#", _) => {}
            ("size", [x, y, scale @ ..]) => {
                w.size = egui::vec2(*x, *y);
                w.scale = scale.first().copied().unwrap_or(1.);
                w.settle();
            }
            ("light" | "dark", _) => {
                w.theme = if command == "dark" { egui::Theme::Dark } else { egui::Theme::Light };
                w.settle();
            }
            ("click" | "double" | "right", _) => {
                let (button, times) = match command {
                    "click" => (PointerButton::Primary, 1),
                    "double" => (PointerButton::Primary, 2),
                    _ => (PointerButton::Secondary, 1),
                };
                if let Some(at) = w.find(rest) {
                    w.press(at, button, times);
                }
            }
            ("at", [x, y]) => w.press(egui::pos2(*x, *y), PointerButton::Primary, 1),
            ("rightat", [x, y]) => w.press(egui::pos2(*x, *y), PointerButton::Secondary, 1),
            ("doubleat", [x, y]) => w.press(egui::pos2(*x, *y), PointerButton::Primary, 2),
            ("drag", [x, y, x2, y2]) => w.drag(egui::pos2(*x, *y), egui::pos2(*x2, *y2)),
            ("scroll", [x, y, by]) => {
                w.frame(vec![Event::PointerMoved(egui::pos2(*x, *y))]);
                w.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0., -by), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }]);
                w.settle();
                w.settle();
            }
            ("type", _) => {
                w.frame(vec![Event::Text(rest.to_string())]);
                w.settle();
            }
            ("key", _) => w.key(rest, Modifiers::NONE),
            ("chord", _) => w.key(rest, Modifiers::COMMAND),
            ("sleep", [secs]) => {
                std::thread::sleep(Duration::from_secs_f32(*secs));
                w.time += f64::from(*secs);
                w.settle();
            }
            ("labels", _) => w.labels.iter().for_each(|(l, r)| println!("{l:?} {r:?}")),
            ("shot", _) => println!("{rest}: {}", w.save(rest).map_or_else(|e| e, |()| "saved".into())),
            _ => println!("? {line}"),
        }
    }
}
