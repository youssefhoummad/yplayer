// The pictures on the cards (library.cpp:196-220 makes them with ffmpeg, Card.qml shows them): read once from the
// disk, kept as a texture, and looked up by the path of the file the picture belongs to.
use std::collections::HashMap;

use egui::{pos2, ColorImage, Rect, TextureHandle, TextureOptions, Ui};

#[derive(Default)]
pub struct Thumbs {
    map: HashMap<String, Option<TextureHandle>>,
}

impl Thumbs {
    /// The cover as the reference's MultiEffect draws it: a 320 wide copy (PlayerView.qml:213's `sourceSize.width`),
    /// blurred at `radius` screen pixels (`blurMax` x `blur`), its saturation taken to `sat` (`saturation: 0.3`).
    /// The blur is a three pass box blur, whose standard deviation is the radius the reference names.
    /// Covers and their blurred copies live in textures, so the map has to end somewhere: past this many entries it
    /// is emptied and the pictures are made again when they are next asked for (nothing is lost but a little work).
    const CEILING: usize = 200;

    fn make_room(&mut self) {
        if self.map.len() >= Self::CEILING {
            self.map.clear();
        }
    }

    pub fn blurred(&mut self, ui: &Ui, path: &str, target: egui::Vec2, radius: f32, sat: f32) -> Option<TextureHandle> {
        let key = format!("blur\u{1}{path}\u{1}{radius:.1}\u{1}{sat:.2}\u{1}{:.0}x{:.0}", target.x, target.y);
        if let Some(found) = self.map.get(&key) {
            return found.clone();
        }
        let loaded = load_blurred(ui, path, target, radius, sat);
        self.make_room();
        self.map.insert(key, loaded.clone());
        loaded
    }

    /// The picture at `path`, loaded the first time it is asked for; None when it cannot be read.
    pub fn texture(&mut self, ui: &Ui, path: &str) -> Option<TextureHandle> {
        if let Some(found) = self.map.get(path) {
            return found.clone();
        }
        let loaded = load(ui, path);
        self.make_room();
        self.map.insert(path.to_string(), loaded.clone());
        loaded
    }
}

fn load(ui: &Ui, path: &str) -> Option<TextureHandle> {
    // a data: URI (a playlist cover, as library.cpp:686 readImage() stores it) or a file on disk
    let bytes = crate::library::image_bytes(path)?;
    let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let pixels = image.pixels().map(|p| egui::Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
    Some(ui.ctx().load_texture(path.to_owned(), ColorImage::new(size, pixels), TextureOptions::LINEAR))
}

fn load_blurred(ui: &Ui, path: &str, target: egui::Vec2, radius: f32, sat: f32) -> Option<TextureHandle> {
    let bytes = crate::library::image_bytes(path)?;
    let src = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (sw, sh) = (src.width().max(1), src.height().max(1));
    let tw = 320u32.min(sw);
    let th = (((sh as f32) * (tw as f32) / (sw as f32)).round() as u32).max(1);
    let small = image::imageops::resize(&src, tw, th, image::imageops::FilterType::Triangle);
    let (w, h) = (tw as usize, th as usize);
    // the picture is drawn cut to fill the target, so one of its pixels covers `scale` of the screen's
    let scale = (target.x / tw as f32).max(target.y / th as f32).max(0.0001);
    let r = radius / scale;
    let mut px: Vec<[f32; 3]> = small.pixels().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    for _ in 0..3 {
        box_blur(&mut px, w, h, r);
    }
    let colors: Vec<egui::Color32> = px
        .iter()
        .map(|c| {
            let gray = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let f = |v: f32| (gray + (v - gray) * sat).clamp(0.0, 255.0) as u8;
            egui::Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
        })
        .collect();
    Some(ui.ctx().load_texture(format!("blur:{path}"), ColorImage::new([w, h], colors), TextureOptions::LINEAR))
}

/// one separable box pass, edges held: three of them make a smooth blur whose spread is the radius
fn box_blur(px: &mut [[f32; 3]], w: usize, h: usize, r: f32) {
    let ri = r.round().max(1.0) as i32;
    let n = (2 * ri + 1) as f32;
    let mut tmp = vec![[0.0f32; 3]; w * h];
    for y in 0..h {
        let row = &px[y * w..y * w + w];
        let mut sum = [0.0f32; 3];
        for i in -ri..=ri {
            let x = i.clamp(0, w as i32 - 1) as usize;
            for c in 0..3 {
                sum[c] += row[x][c];
            }
        }
        for x in 0..w {
            for c in 0..3 {
                tmp[y * w + x][c] = sum[c] / n;
            }
            let add = ((x as i32 + ri + 1).clamp(0, w as i32 - 1)) as usize;
            let sub = ((x as i32 - ri).clamp(0, w as i32 - 1)) as usize;
            for c in 0..3 {
                sum[c] += row[add][c] - row[sub][c];
            }
        }
    }
    for x in 0..w {
        let mut sum = [0.0f32; 3];
        for i in -ri..=ri {
            let y = i.clamp(0, h as i32 - 1) as usize;
            for c in 0..3 {
                sum[c] += tmp[y * w + x][c];
            }
        }
        for y in 0..h {
            for c in 0..3 {
                px[y * w + x][c] = sum[c] / n;
            }
            let add = ((y as i32 + ri + 1).clamp(0, h as i32 - 1)) as usize;
            let sub = ((y as i32 - ri).clamp(0, h as i32 - 1)) as usize;
            for c in 0..3 {
                sum[c] += tmp[add * w + x][c] - tmp[sub * w + x][c];
            }
        }
    }
}

/// library.cpp:691-702 coverColors(): the picture scaled to 8x8 (IgnoreAspectRatio, smooth), then the average of the
/// top-left 4x4 and of the bottom-right 4x4. Averaging those blocks is the same as averaging each quarter of the
/// picture, which is what this does: two colours, the top-left one and the bottom-right one.
pub fn cover_colors(path: &str) -> Option<(egui::Color32, egui::Color32)> {
    let bytes = std::fs::read(path).ok()?;
    let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (w, h) = (image.width() as u64, image.height() as u64);
    if w == 0 || h == 0 {
        return None;
    }
    let avg = |x0: u64, y0: u64, x1: u64, y1: u64| {
        let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
        for y in y0..y1 {
            for x in x0..x1 {
                let p = image.get_pixel(x as u32, y as u32);
                r += p[0] as u64;
                g += p[1] as u64;
                b += p[2] as u64;
                n += 1;
            }
        }
        let n = n.max(1);
        egui::Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8)
    };
    let (mx, my) = (w / 2, h / 2);
    Some((avg(0, 0, mx, my), avg(mx, my, w, h)))
}

/// Draws a picture into `rect`, cut to fill it (Card.qml's Image, fillMode PreserveAspectCrop).
pub fn draw(ui: &Ui, tex: &TextureHandle, rect: Rect) {
    draw_in(&ui.painter().clone(), tex, rect);
}

/// The same, at `tint` (the mini player's blurred cover is drawn at 55%)
pub fn draw_tint(ui: &Ui, tex: &TextureHandle, rect: Rect, tint: egui::Color32) {
    let size = tex.size_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let (w, h) = (size.x * scale, size.y * scale);
    let source = Rect::from_min_max(
        pos2((w - rect.width()) / 2.0 / w, (h - rect.height()) / 2.0 / h),
        pos2(1.0 - (w - rect.width()) / 2.0 / w, 1.0 - (h - rect.height()) / 2.0 / h),
    );
    ui.painter().with_clip_rect(rect).image(tex.id(), rect, source, tint);
}

/// The same, into a painter that already carries its own clip (the grid's body, so a card half under the
/// toolbar or the control bar is cut at the edge instead of drawn over it - Browser.qml's ListView clips).
pub fn draw_in(painter: &egui::Painter, tex: &TextureHandle, rect: Rect) {
    let size = tex.size_vec2();
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let (w, h) = (size.x * scale, size.y * scale);
    let source = Rect::from_min_max(
        pos2((w - rect.width()) / 2.0 / w, (h - rect.height()) / 2.0 / h),
        pos2(1.0 - (w - rect.width()) / 2.0 / w, 1.0 - (h - rect.height()) / 2.0 / h),
    );
    painter.with_clip_rect(rect).image(tex.id(), rect, source, egui::Color32::WHITE);
}
