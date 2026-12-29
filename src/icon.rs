// Icon.qml - an icon of the reference drawn in any colour.
//
// Icon.qml builds an SVG out of Icons.js (24x24, stroke 1.6, round ends) and lets Qt draw it. Here the same
// SVG is rasterised with resvg and kept as a texture, so what the interface shows is the reference's path data.
use std::collections::HashMap;

use egui::{Color32, Context, TextureHandle, TextureId, TextureOptions};

use crate::icons;
use crate::theme::Theme;

pub struct IconCache {
    textures: HashMap<Key, TextureHandle>,
    /// her icon, one texture per frame in use
    app_icons: HashMap<String, TextureHandle>,
}

#[derive(PartialEq, Eq, Hash, Clone)]
struct Key {
    name: String,
    rgba: [u8; 4],
    px: u32,
    stroke: u32,
    /// whether the glyph was flipped: part of the key because it is part of the picture. Without it a texture made
    /// before the interface's direction was known stayed in the cache and every later draw of that colour reused it,
    /// while a colour first drawn after the switch was rasterised the other way - the side panel's back arrow pointed
    /// left at rest and right on hover (her report, 24 December 2026)
    mirror: bool,
}

impl IconCache {
    pub fn new() -> Self {
        Self { textures: HashMap::new(), app_icons: HashMap::new() }
    }

    /// An icon of Icons.js (an element icon by `html` name, or a ui.js icon by `path` name), in `color`.
    pub fn icon(&mut self, ctx: &Context, name: &str, color: Color32, px: f32) -> Option<TextureId> {
        let inner = icons::html(name).or_else(|| icons::path(name))?;
        self.svg(ctx, name, &icon_svg(inner, color, 1.6), color, px, 1.6)
    }

    /// An icon drawn the way Icon.qml draws it with `filled: true`: the paths are filled with the colour and not
    /// stroked. The control bar's play and pause are drawn this way in the reference (ControlBar.qml:35).
    pub fn icon_filled(&mut self, ctx: &Context, name: &str, color: Color32, px: f32) -> Option<TextureId> {
        let inner = icons::html(name).or_else(|| icons::path(name))?;
        self.svg(ctx, name, &icon_svg_filled(inner, color), color, px, 0.0)
    }

    /// Her icon, the program's own mark (the artwork the user gave, generated at 16, 32, 64, 128 and 256 by
    /// `assets/icon/`). The frame used is the smallest one at least as big as the space asked for, so a mark is
    /// never blown up from a smaller bitmap; a request bigger than 256 uses the 256 frame.
    pub fn app_icon(&mut self, ctx: &Context, px: f32) -> TextureId {
        // her nine frames, the sizes she drew (16, 20, 24, 32, 40, 48, 64, 128, 256)
        const FRAMES: [(u32, &[u8]); 9] = [
            (16, include_bytes!("../assets/icon/icon-16.png")),
            (20, include_bytes!("../assets/icon/icon-20.png")),
            (24, include_bytes!("../assets/icon/icon-24.png")),
            (32, include_bytes!("../assets/icon/icon-32.png")),
            (40, include_bytes!("../assets/icon/icon-40.png")),
            (48, include_bytes!("../assets/icon/icon-48.png")),
            (64, include_bytes!("../assets/icon/icon-64.png")),
            (128, include_bytes!("../assets/icon/icon-128.png")),
            (256, include_bytes!("../assets/icon/icon-256.png")),
        ];
        let want = (px * ctx.pixels_per_point().max(1.0)).round().max(1.0) as u32;
        let (size, bytes) = FRAMES
            .iter()
            .find(|(s, _)| *s >= want)
            .copied()
            .unwrap_or(FRAMES[FRAMES.len() - 1]);
        let key = format!("appicon:{size}");
        if let Some(tex) = self.app_icons.get(&key) {
            return tex.id();
        }
        let image = match image::load_from_memory(bytes) {
            Ok(i) => i.to_rgba8(),
            Err(e) => {
                // the frames are compiled in, so this cannot happen - but a picture that will not decode is no
                // reason for the program not to open: a 1x1 transparent texture is drawn instead
                crate::log::line(&format!("icon: the app icon frame will not decode: {e}"));
                image::RgbaImage::new(1, 1)
            }
        };
        let (w, h) = image.dimensions();
        let pixels: Vec<Color32> = image.pixels().map(|p| Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3])).collect();
        let tex = ctx.load_texture(key.clone(), egui::ColorImage::new([w as usize, h as usize], pixels), TextureOptions::LINEAR);
        let id = tex.id();
        self.app_icons.insert(key, tex);
        id
    }

    /// The reference's logo (Theme.qml logoSvg()), rasterised like an icon.
    pub fn logo(&mut self, ctx: &Context, theme: &Theme, px: f32) -> TextureId {
        let svg = theme.logo_svg();
        let key = format!("logo:{}", svg);
        self.svg(ctx, &key, &svg, Color32::WHITE, px, 0.0)
            .expect("the logo always rasterises")
    }

    fn svg(&mut self, ctx: &Context, name: &str, svg: &str, color: Color32, px: f32, stroke: f32) -> Option<TextureId> {
        let ppp = ctx.pixels_per_point().max(1.0);
        // Rasterised at exactly the size it is drawn at (times the device scale) and filtered linearly. Rasterising
        // larger and letting the GPU shrink it diluted the alpha of every thin stroke: the Audio button's five bars
        // came out as a single faint sliver on the light theme, which is what she reported as the icon being hidden
        // behind the volume bar (24 December 2026).
        let key = Key {
            name: name.to_owned(),
            rgba: color.to_array(),
            // one pixel wider than asked, because `draw()` rounds the rect up by half a pixel on each side before it
            // paints (her "icons read a pixel small" instruction): a texture rasterised at the asked-for size and then
            // painted into that one-pixel-larger rect is resampled, and a glyph whose strokes are a pixel wide loses
            // them - the Audio button's five bars came out as one faint sliver on the light theme (24 December 2026)
            px: ((px + 1.0) * ppp).round().max(1.0) as u32,
            stroke: (stroke * 100.0) as u32,
            mirror: mirrored(name),
        };
        if let Some(tex) = self.textures.get(&key) {
            return Some(tex.id());
        }
        let image = rasterise_dir(svg, key.px, key.mirror)?;
        // Diagnostic (YPLAYER_ICONDUMP): every texture the interface rasterises, saved as it is, so a glyph that
        // comes out wrong on screen can be compared with the texture that produced it.
        if std::env::var("YPLAYER_ICONDUMP").is_ok() {
            let n = key.px.max(1);
            let mut rgb = Vec::with_capacity((n * n * 3) as usize);
            for p in &image.pixels {
                rgb.extend_from_slice(&[p.r(), p.g(), p.b()]);
            }
            let path = format!("/tmp/icon_{}_{}_{}.png", key.name.replace('/', "_"), key.px, key.mirror as u8);
            if let Some(buf) = image::RgbImage::from_raw(n, n, rgb) {
                let _ = buf.save(&path);
            }
        }
        // the texture's own name carries everything the picture depends on, so two rasterisations never share one
        let tex = ctx.load_texture(format!("icon:{}:{}:{}:{}", key.name, key.px, key.rgba[0] as u32 * 65536 + key.rgba[1] as u32 * 256 + key.rgba[2] as u32, key.mirror as u8), image, TextureOptions::LINEAR);
        let id = tex.id();
        self.textures.insert(key, tex);
        Some(id)
    }
}

/// The SVG Icon.qml composes: 24x24, no fill, the colour as the stroke, currentColor replaced.
fn icon_svg(inner: &str, color: Color32, stroke: f32) -> String {
    let rgb = format!("rgb({},{},{})", color.r(), color.g(), color.b());
    let opacity = if color.a() < 255 { format!(" opacity=\"{}\"", color.a() as f32 / 255.0) } else { String::new() };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"{rgb}\" \
         stroke-width=\"{stroke}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{opacity}>{}</svg>",
        inner.replace("currentColor", &rgb)
    )
}

/// Icon.qml's filled form: `fill="<colour>" stroke="none"`, so a closed path is a solid shape.
fn icon_svg_filled(inner: &str, color: Color32) -> String {
    let rgb = format!("rgb({},{},{})", color.r(), color.g(), color.b());
    let opacity = if color.a() < 255 { format!(" opacity=\"{}\"", color.a() as f32 / 255.0) } else { String::new() };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"{rgb}\" stroke=\"none\"{opacity}>{}</svg>",
        inner.replace("currentColor", &rgb)
    )
}

/// The three names that keep the orientation their SVG was authored in, in every build and at every call site.
/// Her list, 25 December 2026 (numbers 6, 41 and 74 on her sheet): a tick and a note are objects, not directions,
/// and a reversed tick reads as broken. Do not "fix" this list away - it is hers, and it is the whole of it.
const NEVER_MIRRORED: [&str; 3] = ["check", "ph_audio", "view_music"];

fn mirrored(name: &str) -> bool {
    // Her rule, 24 December 2026: every glyph in the Arabic build is mirrored, nothing is left out. Her exemption,
    // 25 December 2026: `check`, `ph_audio` and `view_music` never are. The two rules are one line of code on
    // purpose, so a reader cannot apply the first without seeing the second.
    crate::i18n::rtl() && !NEVER_MIRRORED.contains(&name)
}

/// An SVG drawn into a square pixmap of `px` pixels on a transparent background, flipped left to right when the
/// glyph's meaning has a side (an arrow in a right-to-left interface points the other way).
fn rasterise_dir(svg: &str, px: u32, mirror: bool) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height()).max(1.0);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    let transform = if mirror {
        // flip about the middle of the square: translate by the width, then scale x by -1
        resvg::tiny_skia::Transform::from_scale(-scale, scale).post_translate(px as f32, 0.0)
    } else {
        resvg::tiny_skia::Transform::from_scale(scale, scale)
    };
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

/// Paint a texture into a rect (Icon.qml's Image).
pub fn draw(painter: &egui::Painter, id: TextureId, rect: egui::Rect) {
    // the texture is rasterised at the icon's own size in pixels (see svg()), so it is drawn on whole pixels:
    // a fractional origin makes the GPU resample it and every stroke comes out soft
    // the user's instruction (20 Dec): the icons read a pixel small, so each is drawn a pixel wider and a pixel
    // taller, still centred where it was placed
    let rect = rect.expand(0.5);
    let rect = egui::Rect::from_min_size(
        egui::pos2(rect.min.x.round(), rect.min.y.round()),
        egui::vec2(rect.width().round(), rect.height().round()),
    );
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(id, rect, uv, Color32::WHITE);
}

#[cfg(test)]
mod sheet {
    use super::*;

    /// Diagnostic: every glyph that matters to the volume row and the transport, rasterised the way the Arabic
    /// build rasterises it (mirrored) and the way the English build does, side by side, so the two can be compared
    /// pixel for pixel instead of by eye. Writes /tmp/iconsheet.png.
    #[test]
    fn write_sheet() {
        let names = ["volume", "mute", "eqBtn", "prevBtn", "nextBtn", "play_fill", "pause_fill", "queueBtn"];
        let px = 64u32;
        let w = names.len() as u32 * (px + 8) + 8;
        let h = 2 * (px + 8) + 8;
        let mut img = egui::ColorImage::filled([w as usize, h as usize], Color32::from_rgb(0, 0, 0));
        for (row, mirror) in [(0u32, false), (1u32, true)] {
            for (i, name) in names.iter().enumerate() {
                let inner = icons::html(name).or_else(|| icons::path(name)).expect("glyph exists");
                let svg = icon_svg(inner, Color32::WHITE, 1.6);
                let tile = rasterise_dir(&svg, px, mirror).expect("rasterises");
                let ox = 8 + i as u32 * (px + 8);
                let oy = 8 + row * (px + 8);
                for y in 0..px as usize {
                    for x in 0..px as usize {
                        let p = tile.pixels[y * px as usize + x];
                        if p.a() > 0 {
                            let d = &mut img.pixels[(oy as usize + y) * w as usize + ox as usize + x];
                            *d = Color32::from_rgb(p.r(), p.g(), p.b());
                        }
                    }
                }
            }
        }
        // a PNG by hand: no encoder in the crate, so write a PPM and convert with the image crate
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for p in &img.pixels {
            rgb.extend_from_slice(&[p.r(), p.g(), p.b()]);
        }
        let buf = image::RgbImage::from_raw(w, h, rgb).expect("buffer");
        buf.save("/tmp/iconsheet.png").expect("writes the sheet");
        println!("wrote /tmp/iconsheet.png {w}x{h}, rows: unmirrored, mirrored; columns: {:?}", names);
    }
}

#[cfg(test)]
mod eqprobe {
    use super::*;

    /// Diagnostic: the Audio glyph rasterised exactly as the bar asks for it (16 px, doubled), so what the button
    /// draws can be looked at instead of inferred.
    #[test]
    fn write_eq() {
        let inner = icons::html("eqBtn").or_else(|| icons::path("eqBtn")).expect("eqBtn exists");
        for (px, name) in [(16u32, "/tmp/eq16.png"), (32, "/tmp/eq32.png"), (64, "/tmp/eq64.png")] {
            let svg = icon_svg(inner, Color32::from_rgb(0x60, 0x60, 0x60), 1.6);
            let img = rasterise_dir(&svg, px, false).expect("rasterises");
            let mut rgb = Vec::new();
            for p in &img.pixels {
                rgb.extend_from_slice(&[p.r(), p.g(), p.b()]);
            }
            image::RgbImage::from_raw(px, px, rgb).unwrap().save(name).unwrap();
            println!("wrote {name}");
        }
    }

    /// Diagnostic: every glyph of Icons.js, rasterised the way this build draws it - through the same `mirrored`
    /// answer the interface asks, so the three her exemption names come out as authored and the rest flipped - at
    /// 192 px, one PNG per name in /tmp/glyphs, so a sheet of all of them can be made from the pixels the interface uses.
    #[test]
    fn write_glyphs() {
        // the Arabic build, so `mirrored` answers the way the interface asks it: every glyph flipped but her three
        crate::i18n::set_lang("ar");
        let names = ["menuBtn", "sideToggle", "crumbs", "minBtn", "maxBtn", "fsBtn2", "fsExit", "closeBtn", "view_home", "view_videos", "view_music", "view_network", "view_tv", "view_playlists", "view_recent", "addBtn", "backBtn", "sideMore", "sortBtn", "navBack", "navFwd", "viewToggle", "moreBtn", "prevBtn", "playBtn", "nextBtn", "replay", "forward", "muteBtn", "eqBtn", "subBtn", "setBtn", "listBtn", "miniPlay", "miniClose", "ph_video", "ph_audio", "row_video", "restore", "play", "play_fill", "pause_fill", "pause", "prev", "next", "volume", "mute", "fullscreen", "x", "chevron", "plus", "search", "settings", "info", "folder", "file", "library", "hide", "network", "check", "download", "trash", "queueBtn", "rotate", "grab", "keyboard", "pointer", "shield", "puzzle", "general", "video", "audio", "subtitle", "record", "stop", "playlist", "quit", "bookmark", "camera", "pip", "star", "queue", "eye", "playback", "repeat", "shuffle", "link", "open", "grip"];
        std::fs::create_dir_all("/tmp/glyphs").expect("dir");
        for name in names {
            let inner = icons::html(name).or_else(|| icons::path(name)).expect("glyph exists");
            let svg = icon_svg(inner, Color32::WHITE, 1.6);
            let img = rasterise_dir(&svg, 192, mirrored(name)).expect("rasterises");
            let n = 192u32;
            let mut rgba = Vec::with_capacity((n * n * 4) as usize);
            for p in &img.pixels {
                // the texture is premultiplied; a white glyph un-premultiplies to white with that alpha
                rgba.extend_from_slice(&[255, 255, 255, p.a()]);
            }
            let buf = image::RgbaImage::from_raw(n, n, rgba).expect("buffer");
            buf.save(format!("/tmp/glyphs/{}.png", name)).expect("saved");
        }
    }
}
