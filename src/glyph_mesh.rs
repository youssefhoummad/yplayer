//! Text drawn from shaped glyphs, as quads, instead of from characters.
//!
//! src/shape.rs works out the joining with rustybuzz and then throws the glyphs away: it maps each one back to a
//! codepoint epaint can draw. A face whose GSUB output has no codepoint cannot survive that round trip - Noto Naskh's
//! lam-alef is one glyph and no character, so the mapping draws a lam and an alef side by side and the ligature is
//! lost. Marks go the same way: a haraka is a glyph with an offset, and once it is a character it has no advance and
//! has to be placed by hand.
//!
//! This module keeps the glyphs. The line is split into visual runs by unicode-bidi, each run is shaped by rustybuzz
//! with the face that can draw it (the Arabic face for Arabic, the interface face for everything else), every glyph id
//! is rasterised into an atlas of its own, and the painter gets a mesh of textured quads placed by the advances and
//! offsets the shaper gave. Ligatures, positional forms and marks are then right by construction, because nothing is
//! turned back into characters.
//!
//! It is a spike: one line, no wrapping, no eliding, and one size per line. A string with no right-to-left character
//! is left to the ordinary path, which already draws it correctly.

use std::cell::RefCell;
use std::sync::OnceLock;

use ab_glyph::{Font as _, FontVec, Glyph, GlyphId, PxScale, ScaleFont};
use egui::epaint::Vertex;
use egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, TextureOptions, Vec2};

/// The spike draws only when it is asked for: the ordinary path is what ships until this one replaces it everywhere.
pub fn spike_on() -> bool {
    std::env::var("YPLAYER_GLYPHMESH").map(|v| v != "0").unwrap_or(false)
}

/// The height the spike block takes under the note it compares with, so the row and the plan agree on it.
pub fn spike_extra() -> f32 {
    if spike_on() {
        132.0
    } else {
        0.0
    }
}

/// True when the character is written in Arabic script, so the Arabic face is the one that draws it.
fn is_arabic(c: char) -> bool {
    let u = c as u32;
    (0x0600..=0x06FF).contains(&u)
        || (0x0750..=0x077F).contains(&u)
        || (0x08A0..=0x08FF).contains(&u)
        || (0xFB50..=0xFDFF).contains(&u)
        || (0xFE70..=0xFEFF).contains(&u)
}

/// One face, with the shaper and the rasteriser reading the same bytes.
struct Face {
    rb: rustybuzz::Face<'static>,
    font: FontVec,
    upem: f32,
    /// height_unscaled / units_per_em: ab_glyph's PxScale is the pixel height of the font, not the em, so a raster at
    /// em `dev` needs PxScale `dev * height_ratio` (epaint makes the same conversion before it rasterises)
    height_ratio: f32,
}

impl Face {
    fn new(bytes: &'static [u8]) -> Option<Self> {
        let rb = rustybuzz::Face::from_slice(bytes, 0)?;
        let font = FontVec::try_from_vec(bytes.to_vec()).ok()?;
        let upem = rb.units_per_em() as f32;
        let height_ratio = font.height_unscaled() / font.units_per_em().unwrap_or(upem);
        Some(Face { rb, font, upem, height_ratio })
    }
}

struct Faces {
    /// the face Arabic is shaped and drawn with: the same bytes src/shape.rs uses
    ar: Face,
    /// the interface's own face, for the Latin inside an Arabic line
    ui: Option<Face>,
}

fn faces() -> Option<&'static Faces> {
    static F: OnceLock<Option<Faces>> = OnceLock::new();
    F.get_or_init(|| {
        // the face the interface itself draws Arabic with, so the two paths are compared on one face
        let ar_bytes: &'static [u8] = Box::leak(crate::theme::arabic_draw_face_bytes()?.into_boxed_slice());
        let ar = Face::new(ar_bytes)?;
        let ui = crate::theme::ui_face_bytes().and_then(|b| {
            let bytes: &'static [u8] = Box::leak(b.into_boxed_slice());
            Face::new(bytes)
        });
        Some(Faces { ar, ui })
    })
    .as_ref()
}

const ATLAS_W: usize = 1024;
const ATLAS_H: usize = 1024;

#[derive(Clone, Copy)]
struct Slot {
    /// where the glyph sits in the atlas, 0..1
    uv: Rect,
    /// the rasterised size in pixels
    size: Vec2,
    /// px_bounds.min: where the raster starts, from the glyph's own origin
    off: Vec2,
}

struct Atlas {
    tex: egui::TextureHandle,
    img: egui::ColorImage,
    pen: usize,
    y: usize,
    row_h: usize,
    slots: std::collections::HashMap<(u8, u16, u32), Slot>,
    dirty: bool,
}

thread_local! {
    static ATLAS: RefCell<Option<Atlas>> = const { RefCell::new(None) };
}

impl Atlas {
    /// One glyph, rasterised once per (face, glyph id, size). A face draws a letter in several forms as several glyph
    /// ids, so the id alone identifies the shape: no form has to be worked out again here.
    fn slot(&mut self, which: u8, face: &Face, gid: u16, px: f32) -> Option<Slot> {
        let key = (which, gid, (px * 4.0).round() as u32);
        if let Some(hit) = self.slots.get(&key) {
            return Some(*hit);
        }
        let glyph = Glyph { id: GlyphId(gid), scale: PxScale::from(px), position: ab_glyph::point(0.0, 0.0) };
        let outlined = face.font.outline_glyph(glyph)?;
        let b = outlined.px_bounds();
        let (w, h) = (b.width() as usize, b.height() as usize);
        if w == 0 || h == 0 {
            return None;
        }
        if self.pen + w > ATLAS_W {
            self.pen = 0;
            self.y += self.row_h + 1;
            self.row_h = 0;
        }
        if self.y + h > ATLAS_H {
            // full: start again. The slots go with the image, so a caller drawing after this re-rasterises its glyphs
            // once; with one 1024x1024 sheet that only happens after thousands of distinct glyphs at a size.
            self.img = egui::ColorImage::filled([ATLAS_W, ATLAS_H], Color32::TRANSPARENT);
            self.slots.clear();
            self.pen = 0;
            self.y = 0;
            self.row_h = 0;
        }
        let (x0, y0) = (self.pen, self.y);
        let img = &mut self.img;
        outlined.draw(|x, y, c| {
            let a = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            if a > 0 {
                img.pixels[(y0 + y as usize) * ATLAS_W + (x0 + x as usize)] = Color32::from_white_alpha(a);
            }
        });
        self.pen += w + 1;
        self.row_h = self.row_h.max(h);
        let slot = Slot {
            uv: Rect::from_min_max(
                egui::pos2(x0 as f32 / ATLAS_W as f32, y0 as f32 / ATLAS_H as f32),
                egui::pos2((x0 + w) as f32 / ATLAS_W as f32, (y0 + h) as f32 / ATLAS_H as f32),
            ),
            size: Vec2::new(w as f32, h as f32),
            off: Vec2::new(b.min.x, b.min.y),
        };
        self.slots.insert(key, slot);
        self.dirty = true;
        Some(slot)
    }
}

/// One glyph of the line: which face draws it, its id, its advance, and the offset the shaper gives it from the pen.
/// Advances and offsets stay in the face's own font units until the line is placed.
struct Shaped {
    ui: bool,
    gid: u16,
    advance: i32,
    x_off: i32,
    y_off: i32,
}

/// The whole line, in the order it is drawn left to right: unicode-bidi splits it into visual runs and each run is
/// shaped in its own direction and with its own face, so the Latin word inside an Arabic line stays a Latin word.
fn shape_line(faces: &Faces, text: &str) -> Vec<Shaped> {
    let bidi = unicode_bidi::BidiInfo::new(text, None);
    let mut out: Vec<Shaped> = Vec::new();
    for para in &bidi.paragraphs {
        let range = para.range.clone();
        let (levels, runs) = bidi.visual_runs(para, range.clone());
        for r in runs {
            let run = &text[r.clone()];
            if run.is_empty() {
                continue;
            }
            let level = levels.get(r.start.saturating_sub(range.start)).copied().unwrap_or(para.level);
            let arabic = run.chars().any(is_arabic);
            let Some(face) = (if arabic { Some(&faces.ar) } else { faces.ui.as_ref() }) else { continue };
            let mut buf = rustybuzz::UnicodeBuffer::new();
            buf.push_str(run);
            buf.set_direction(if level.is_rtl() { rustybuzz::Direction::RightToLeft } else { rustybuzz::Direction::LeftToRight });
            let shaped = rustybuzz::shape(&face.rb, &[], buf);
            for (info, p) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                out.push(Shaped { ui: !arabic, gid: info.glyph_id as u16, advance: p.x_advance, x_off: p.x_offset, y_off: p.y_offset });
            }
        }
    }
    out
}

/// A line of text drawn as glyph quads. The anchor means what it means for T.qml's text: `pos` is the edge the anchor
/// names, and the line is placed against it.
pub fn line(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, px: f32, color: Color32) -> Rect {
    let Some(faces) = faces() else {
        // no Arabic face on this system: nothing to shape with, so the ordinary path draws it
        return crate::controls::t::t(painter, pos, anchor, text, px, color);
    };
    // the same size the ordinary path draws at (T.qml's px + 1), and the display's own scale, so the raster is one
    // atlas pixel per screen pixel
    let ppp = painter.ctx().pixels_per_point();
    let dev = (px + 1.0) * ppp;
    let glyphs = shape_line(faces, text);
    // each face has its own units per em, so every advance is scaled by the face that produced it
    let ar_scale = dev / faces.ar.upem.max(1.0);
    let ui_scale = dev / faces.ui.as_ref().map(|f| f.upem).unwrap_or(1000.0).max(1.0);
    let mut width = 0.0f32;
    for g in &glyphs {
        width += g.advance as f32 * if g.ui { ui_scale } else { ar_scale };
    }
    let scaled = faces.ar.font.as_scaled(PxScale::from(dev * faces.ar.height_ratio));
    let ascent = scaled.ascent();
    let descent = scaled.descent();
    let size = Vec2::new(width / ppp, (ascent - descent) / ppp);
    let rect = anchor.anchor_size(pos, size);
    let baseline = rect.top() + ascent / ppp;
    let mut mesh = Mesh::default();
    ATLAS.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            let img = egui::ColorImage::filled([ATLAS_W, ATLAS_H], Color32::TRANSPARENT);
            let tex = painter.ctx().load_texture("glyph-atlas", img.clone(), TextureOptions::NEAREST);
            *cell = Some(Atlas { tex, img, pen: 0, y: 0, row_h: 0, slots: Default::default(), dirty: false });
        }
        let atlas = cell.as_mut().unwrap();
        mesh.texture_id = atlas.tex.id();
        let mut pen = 0.0f32; // device pixels, from the left edge of the line
        for g in &glyphs {
            let face = if g.ui { faces.ui.as_ref() } else { Some(&faces.ar) };
            let scale = if g.ui { ui_scale } else { ar_scale };
            if let Some(face) = face {
                if let Some(slot) = atlas.slot(g.ui as u8, face, g.gid, dev * face.height_ratio) {
                    // On the pixel grid, as the reference's own renderer (T.qml renderType: Text.NativeRendering) does:
                    // a quad that starts between two pixels is resampled and the stroke comes out thin and grey.
                    let gx = pen + g.x_off as f32 * scale;
                    let gy = -(g.y_off as f32) * scale;
                    let left = ((rect.left() * ppp + gx + slot.off.x).round()) / ppp;
                    let top = ((baseline * ppp + gy + slot.off.y).round()) / ppp;
                    let min = egui::pos2(left, top);
                    let max = egui::pos2(left + slot.size.x / ppp, top + slot.size.y / ppp);
                    let i = mesh.vertices.len() as u32;
                    mesh.vertices.push(Vertex { pos: egui::pos2(min.x, min.y), uv: egui::pos2(slot.uv.min.x, slot.uv.min.y), color });
                    mesh.vertices.push(Vertex { pos: egui::pos2(max.x, min.y), uv: egui::pos2(slot.uv.max.x, slot.uv.min.y), color });
                    mesh.vertices.push(Vertex { pos: egui::pos2(min.x, max.y), uv: egui::pos2(slot.uv.min.x, slot.uv.max.y), color });
                    mesh.vertices.push(Vertex { pos: egui::pos2(max.x, max.y), uv: egui::pos2(slot.uv.max.x, slot.uv.max.y), color });
                    mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i + 2, i + 1, i + 3]);
                }
            }
            pen += g.advance as f32 * scale;
        }
        if atlas.dirty {
            atlas.tex.set(atlas.img.clone(), TextureOptions::NEAREST);
            atlas.dirty = false;
        }
    });
    if std::env::var("YPLAYER_GLYPHLOG").is_ok() {
        // the numbers the frame is judged against: the mesh line and the ordinary path's own layout, side by side
        // the ordinary path's own layout, shaped as it shapes it: the numbers are only comparable this way
        let plain = painter.layout_no_wrap(crate::shape::shape(text).into_owned(), crate::controls::t::font(px), color).size();
        crate::log::line(&format!(
            "glyphmesh: ppp={ppp} dev={dev} upem_ar={} upem_ui={:?} glyphs={} mesh={:?} plain={:?}",
            faces.ar.upem,
            faces.ui.as_ref().map(|f| f.upem),
            glyphs.len(),
            (rect.width(), rect.height()),
            (plain.x, plain.y)
        ));
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
    rect
}
