// Theme.qml - colours, sizes and fonts, following the settings: theme (dark, light, black (AMOLED)) and
// the accent colour, with the same derived colours as the reference.
use egui::Color32;

use crate::settings::Settings;

pub const RADIUS: f32 = 6.0; // Theme.radius
/// A colour half-way to the background, with the alpha the settings window's dead rows are drawn at. One function
/// because the dead drawing appears in every widget that has a disabled state.
pub fn faded(theme: &Theme, c: egui::Color32) -> egui::Color32 {
    let bg = theme.bg;
    egui::Color32::from_rgba_unmultiplied(
        ((c.r() as f32 + bg.r() as f32) * 0.5) as u8,
        ((c.g() as f32 + bg.g() as f32) * 0.5) as u8,
        ((c.b() as f32 + bg.b() as f32) * 0.5) as u8,
        210,
    )
}

pub const FONT_SIZE: f32 = 13.0; // Theme.fontSize

#[derive(Clone)]
pub struct Theme {
    pub light: bool,
    pub black: bool,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub accent_dark: Color32,
    pub sail: Color32, // the sail of the logo: dark, or white on a dark accent
    pub bg: Color32,
    pub bg2: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub panel3: Color32,
    pub line: Color32,
    pub track: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub muted: Color32,
    pub dim: Color32,
    pub edge: Color32,
    pub stage: Color32,
    pub floor: Color32,
    pub danger: Color32,
}

impl Theme {
    pub fn new(settings: &Settings, exts: &[crate::extensions::Ext]) -> Self {
        // Theme.qml:3-16: a theme from an extension ("ext:<extension>/<theme>") brings its own base (dark, light,
        // black) and its own colours, and every colour it gives replaces the reference's own
        let setting = settings.get_str("theme", "dark");
        let ext = setting.strip_prefix("ext:").and_then(|key| crate::extensions::themes_of(exts).into_iter().find(|t| t.key == key));
        let mode = match &ext {
            Some(t) if !t.base.is_empty() => t.base.clone(),
            _ => setting.clone(),
        };
        // Automatic (her words, 24 December 2026): the system's own light or dark choice stands in for the setting.
        // Read here, which is only when a theme is built - at the start, when a setting changes and when the system
        // says it changed (src/sys_theme.rs) - so nothing polls for it.
        let mode = if mode == "auto" {
            String::from(if crate::sys_theme::system_is_light() { "light" } else { "dark" })
        } else {
            mode
        };
        let mode = if mode == "light" || mode == "black" { mode } else { String::from("dark") };
        let light = mode == "light";
        let black = mode == "black";
        let accent = parse_hex(&settings.get_str("accent", "#f28c1b")).unwrap_or(Color32::from_rgb(242, 140, 27));
        let luma = 0.299 * accent.r() as f32 / 255.0 + 0.587 * accent.g() as f32 / 255.0 + 0.114 * accent.b() as f32 / 255.0;
        let sail = if luma > 0.45 { Color32::from_rgb(0x14, 0x14, 0x14) } else { Color32::WHITE };
        let pick = |light_hex: u32, black_hex: u32, dark_hex: u32| {
            let hex = if light { light_hex } else if black { black_hex } else { dark_hex };
            Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
        };
        let mut theme = Self {
            light,
            black,
            accent,
            accent_soft: with_alpha(accent, if light { 0.18 } else { 0.22 }),
            accent_text: if luma > 0.6 { Color32::from_rgb(0x11, 0x11, 0x11) } else { Color32::WHITE },
            accent_dark: if light { mix(accent, Color32::WHITE, 0.40) } else { mix(accent, Color32::BLACK, 0.28) },
            sail,
            bg: pick(0xebebeb, 0x000000, 0x141414),
            bg2: pick(0xf4f4f4, 0x000000, 0x0f0f0f),
            panel: pick(0xfafafa, 0x000000, 0x1e1e1e),
            panel2: pick(0xe7e7e7, 0x111111, 0x262626),
            panel3: pick(0xdedede, 0x181818, 0x2c2c2c),
            // The reference's own line. A lighter one was tried at the owner's request (28 December 2026) and she
            // asked for the reference's back: "it spoilt the look" (docs/differences.md, row 43).
            line: pick(0xd8d8d8, 0x1c1c1c, 0x2a2a2a),
            track: pick(0xd9d9d9, 0x161616, 0x0a0a0a),
            text: pick(0x1b1b1b, 0xe6e6e6, 0xe6e6e6),
            text2: pick(0x333333, 0xcfcfcf, 0xcfcfcf),
            muted: pick(0x666666, 0x8a8a8a, 0x8a8a8a),
            dim: pick(0x999999, 0x5d5d5d, 0x5d5d5d),
            // the reference's own separator colour, for the same reason
            edge: pick(0xd0d0d0, 0x141414, 0x0a0a0a),
            stage: pick(0xd9d8d6, 0x000000, 0x2a2928),
            floor: pick(0xcfcecc, 0x070707, 0x252423),
            danger: Color32::from_rgb(0xff, 0x6b, 0x5b),
        };
        // Theme.qml ec(): only the keys the theme gives, in the reference's own list
        if let Some(t) = &ext {
            for (k, v) in &t.colors {
                let Some(c) = parse_hex(v) else { continue };
                match k.as_str() {
                    "bg" => theme.bg = c,
                    "bg2" => theme.bg2 = c,
                    "panel" => theme.panel = c,
                    "panel2" => theme.panel2 = c,
                    "panel3" => theme.panel3 = c,
                    "line" => theme.line = c,
                    "track" => theme.track = c,
                    "text" => theme.text = c,
                    "text2" => theme.text2 = c,
                    "muted" => theme.muted = c,
                    "dim" => theme.dim = c,
                    "edge" => theme.edge = c,
                    "stage" => theme.stage = c,
                    "floor" => theme.floor = c,
                    _ => {}
                }
            }
        }
        theme
    }

    /// Theme.qml accent2: the accent mixed 85% with white (the play button's hover)
    pub fn accent2(&self) -> Color32 {
        mix(self.accent, Color32::WHITE, 0.85)
    }

    /// Theme.qml logoSvg(): the sail-shaped play button, in the accent colour
    pub fn logo_svg(&self) -> String {
        let a = format!("#{:02x}{:02x}{:02x}", self.accent.r(), self.accent.g(), self.accent.b());
        let sail = format!("#{:02x}{:02x}{:02x}", self.sail.r(), self.sail.g(), self.sail.b());
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"20 20 80 80\">\
             <circle cx=\"60\" cy=\"60\" r=\"38\" fill=\"{a}\"/>\
             <path d=\"M50 38 C 62 50, 64 70, 50 82 L 82 60 Z\" fill=\"{sail}\"/></svg>"
        )
    }
}

/// color-mix(in srgb, a t%, b), as Theme.qml mix()
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), 255)
}

pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0).round() as u8)
}

pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// The interface's font: the system's UI font, as the reference uses off Windows (T.qml / Theme.font).
/// The Arabic-capable faces, in the order they are tried: the interface face on this platform may carry no Arabic
/// at all, so one that does goes next in the stack. src/shape.rs shapes with the same bytes, so the codepoints it
/// produces are the ones this face can draw.
/// Her instruction, 2026-12-22: "خلي الخط يتبع النظام" - the interface font follows the system, Arabic included. On
/// Windows that is Segoe UI (the reference's own Windows face is Segoe UI Variable Text), so the Arabic is drawn in
/// Segoe UI and not in a face of the app's choosing. The face is picked by coverage and never by name: src/shape.rs
/// maps the shaper's glyph ids back to Arabic Presentation Forms-B codepoints through the face's own reverse cmap, so
/// a face without U+FE70-FEFF would draw unjoined letters. Both ranges are required, in this order: the system's UI
/// face itself, then the fallbacks each system has, with Tahoma and Traditional Arabic last on Windows.
#[cfg(windows)]
pub const ARABIC_FACES: [&str; 4] = [
    "C:\\Windows\\Fonts\\SegUIVar.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "C:\\Windows\\Fonts\\tahoma.ttf",
    "C:\\Windows\\Fonts\\trado.ttf",
];
#[cfg(target_os = "macos")]
pub const ARABIC_FACES: [&str; 4] = [
    "/System/Library/Fonts/SFNS.ttf",
    "/System/Library/Fonts/GeezaPro.ttc",
    "/Library/Fonts/Arial Unicode.ttf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
];
#[cfg(all(unix, not(target_os = "macos")))]
pub const ARABIC_FACES: [&str; 6] = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
    "/usr/share/fonts/opentype/noto/NotoNaskhArabic-Regular.ttf",
];

/// How many codepoints a face's cmap holds in U+0600-06FF (the letters) and in U+FE70-FEFF (the presentation forms
/// the shaper draws). Zero in either range means the face cannot carry Arabic through src/shape.rs.
fn arabic_coverage(bytes: &[u8]) -> (u32, u32) {
    let Ok(face) = ttf_parser::Face::parse(bytes, 0) else { return (0, 0) };
    let Some(cmap) = face.tables().cmap else { return (0, 0) };
    let (mut base, mut forms) = (0u32, 0u32);
    for sub in cmap.subtables {
        if !sub.is_unicode() {
            continue;
        }
        sub.codepoints(|cp| {
            if (0x0600..=0x06FF).contains(&cp) {
                base += 1;
            } else if (0xFE70..=0xFEFF).contains(&cp) {
                forms += 1;
            }
        });
    }
    (base, forms)
}

/// The face Arabic is drawn and shaped with, picked once: the first of ARABIC_FACES whose cmap covers both ranges.
/// The same bytes go to egui's "arabic" slot and to the shaper, so the codepoints it produces are the ones drawn.
fn pick_arabic_face() -> Option<&'static (String, Vec<u8>)> {
    static PICK: std::sync::OnceLock<Option<(String, Vec<u8>)>> = std::sync::OnceLock::new();
    PICK.get_or_init(|| {
        // a face named in the environment is tried first, so the shaping can be checked on a face this system would
        // not pick (YPLAYER_ARABIC_FACE=/path/to/font.ttf)
        let forced = std::env::var("YPLAYER_ARABIC_FACE").ok();
        let candidates: Vec<String> = match &forced {
            Some(p) => std::iter::once(p.clone()).chain(ARABIC_FACES.iter().map(|p| p.to_string())).collect(),
            None => ARABIC_FACES.iter().map(|p| p.to_string()).collect(),
        };
        for path in candidates.iter().map(|p| p.as_str()) {
            let Ok(bytes) = std::fs::read(path) else { continue };
            if !font_bytes_ok(&bytes) {
                continue;
            }
            let (base, forms) = arabic_coverage(&bytes);
            crate::log::line(&format!("font: {path} covers {base} in U+0600-06FF and {forms} in U+FE70-FEFF"));
            if base > 0 && forms > 0 {
                crate::log::line(&format!("font: arabic face is {path}"));
                return Some((path.to_string(), bytes));
            }
        }
        crate::log::line("font: no face on this system covers Arabic and its presentation forms");
        None
    })
    .as_ref()
}

/// The face the shaper uses: the same bytes install_fonts() puts in the "arabic" slot.
pub fn arabic_face_bytes() -> Option<Vec<u8>> {
    pick_arabic_face().map(|(_, b)| b.clone())
}

/// The interface's own faces, in the order they are tried. Windows: "Segoe UI Variable Text", which T.qml picks
/// there, then the static Segoe UI.
const UI_FACES: [&str; 7] = [
    "C:\\Windows\\Fonts\\SegUIVar.ttf",
    "C:\\Windows\\Fonts\\segoeui.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/opentype/noto/NotoSans-Regular.ttf",
    "/System/Library/Fonts/SFNS.ttf",
];

/// The interface face's own bytes, the same file install_fonts() loads: the Latin inside an Arabic line is drawn
/// from it (src/glyph_mesh.rs), not from the Arabic face, which carries no Latin at all.
pub fn ui_face_bytes() -> Option<Vec<u8>> {
    UI_FACES.iter().find_map(|p| std::fs::read(p).ok())
}

/// A face named in the environment goes in front of the interface's own list, so a frame drawn with it is drawn with
/// it everywhere (the glyph-mesh spike compares the two drawing paths on one face). Test only: YPLAYER_ARABIC_FACE.
fn push_forced_face(fonts: &mut egui::FontDefinitions) {
    let Ok(path) = std::env::var("YPLAYER_ARABIC_FACE") else { return };
    let Ok(bytes) = std::fs::read(&path) else { return };
    if !font_bytes_ok(&bytes) {
        return;
    }
    fonts.font_data.insert("forced".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        list.insert(0, "forced".to_owned());
    }
}

/// The bytes of the face that actually draws Arabic in the interface: the one named in the environment when it is,
/// otherwise the interface face when its cmap has the Arabic letters, otherwise the Arabic face. It is the order
/// install_fonts() builds, read back, so the glyph-mesh path draws with the face the ordinary path draws with.
pub fn arabic_draw_face_bytes() -> Option<Vec<u8>> {
    if let Ok(path) = std::env::var("YPLAYER_ARABIC_FACE") {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    if let Some(bytes) = ui_face_bytes() {
        if covers_arabic(&bytes) {
            return Some(bytes);
        }
    }
    pick_arabic_face().map(|(_, b)| b.clone())
}

/// True when the face's cmap has the Arabic letters a line is built from.
fn covers_arabic(bytes: &[u8]) -> bool {
    let Ok(face) = ttf_parser::Face::parse(bytes, 0) else { return false };
    ['\u{0644}', '\u{0627}', '\u{064A}', '\u{0645}', '\u{0628}'].iter().all(|c| face.glyph_index(*c).is_some())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut found = false;
    for path in UI_FACES {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("ui".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                list.insert(0, "ui".to_owned());
            }
            crate::log::line(&format!("font: interface face is {path}"));
            found = true;
            break;
        }
    }
    let _ = found;
    // WhatsNew.qml:26 draws the changelog as Markdown, so its **bold** and *italic* need a face of their own: the
    // same family's bold and italic files when the system has them, and the regular face's list behind them so the
    // family always exists (epaint panics on a family the atlas does not hold)
    const BOLD: [&str; 4] = ["C:\\Windows\\Fonts\\segoeuib.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf"];
    const ITALIC: [&str; 4] = ["C:\\Windows\\Fonts\\segoeuii.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Italic.ttf", "/System/Library/Fonts/Supplemental/Arial Italic.ttf"];
    for (name, cands) in [("bold", BOLD), ("italic", ITALIC)] {
        let mut list: Vec<String> = Vec::new();
        for path in cands {
            if let Ok(bytes) = std::fs::read(path) {
                if font_bytes_ok(&bytes) {
                    fonts.font_data.insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                    list.push(name.to_owned());
                    break;
                }
            }
        }
        if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
            list.extend(prop);
        }
        fonts.families.insert(egui::FontFamily::Name(name.into()), list);
    }
    // the emoji the changelog carries are the platform's own glyphs: the system emoji face goes last in the stack, so
    // every character the UI font has is still drawn by it and only the emoji come from there
    const EMOJI: [&str; 5] = [
        "C:\\Windows\\Fonts\\seguiemj.ttf",
        "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
        "/usr/share/fonts/truetype/noto/NotoEmoji-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoColorEmoji.ttf",
        "/System/Library/Fonts/Apple Color Emoji.ttc",
    ];
    // Arabic: the interface face on this platform may not carry U+0600-06FF at all, so a face that does goes next in
    // the stack (Segoe UI has Arabic on Windows; Noto Naskh/Sans Arabic on Linux; Geeza Pro on macOS)
    // her instruction (2026-12-22): the interface follows the system, Arabic included. The face is the first one whose
    // cmap covers both Arabic ranges (pick_arabic_face), and it is the same face the shaper draws with.
    if let Some((_, bytes)) = pick_arabic_face() {
        fonts.font_data.insert("arabic".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes.clone())));
        if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            // A face named in the environment goes in front, so the frame drawn with it is drawn with it everywhere:
            // that is what makes the glyph-mesh spike comparable (src/glyph_mesh.rs). Otherwise it goes behind the
            // interface face, which is the shipped order.
            if std::env::var("YPLAYER_ARABIC_FACE").is_ok() {
                list.insert(0, "arabic".to_owned());
            } else {
                list.push("arabic".to_owned());
            }
        }
    }
    for path in EMOJI {
        if let Ok(bytes) = std::fs::read(path) {
            if font_bytes_ok(&bytes) {
                fonts.font_data.insert("emoji".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    list.push("emoji".to_owned());
                }
                break;
            }
        }
    }
    push_forced_face(&mut fonts);
    ctx.set_fonts(fonts);
}

/// epaint panics when the bytes are not a font it can read (TrueType, CFF or a collection)
fn font_bytes_ok(bytes: &[u8]) -> bool {
    bytes.len() > 4 && (bytes[0..4] == [0x00, 0x01, 0x00, 0x00] || &bytes[0..4] == b"OTTO" || &bytes[0..4] == b"true" || &bytes[0..4] == b"ttcf")
}

/// SubtitleView.qml:41 `font.family: Settings.values.subFont || "Segoe UI"` - the subtitle face, which is not the
/// interface's. The chosen family is loaded into egui under the family name "sub"; the interface keeps its own font.
pub fn install_subtitle_font(ctx: &egui::Context, family: &str) -> bool {
    LAST_SUB_FAMILY.with(|c| *c.borrow_mut() = Some(family.to_string()));
    let Some(path) = crate::fonts::file_for(family) else { return false };
    let Ok(bytes) = std::fs::read(path) else { return false };
    // only a real font file: epaint panics when the bytes are not one (TrueType, CFF or a collection)
    let sig_ok = bytes.len() > 4 && (bytes[0..4] == [0x00, 0x01, 0x00, 0x00] || &bytes[0..4] == b"OTTO" || &bytes[0..4] == b"true" || &bytes[0..4] == b"ttcf");
    if !sig_ok {
        return false;
    }
    let mut fonts = egui::FontDefinitions::default();
    // the interface's own font, exactly as install_fonts() set it, so nothing else changes face
    const CANDIDATES: [&str; 7] = [
        "C:\\Windows\\Fonts\\SegUIVar.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoSans-Regular.ttf",
        "/System/Library/Fonts/SFNS.ttf",
    ];
    for ui_path in CANDIDATES {
        if let Ok(ui_bytes) = std::fs::read(ui_path) {
            fonts.font_data.insert("ui".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(ui_bytes)));
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                list.insert(0, "ui".to_owned());
            }
            break;
        }
    }
    fonts.font_data.insert("sub".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    // the subtitle face first, then the interface's own list behind it: a glyph the subtitle font lacks (Arabic,
    // CJK, an emoji) is drawn by the next face that has it instead of coming out as a box
    let mut sub_list: Vec<String> = vec!["sub".to_owned()];
    if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
        sub_list.extend(prop);
    }
    fonts.families.insert(egui::FontFamily::Name("sub".into()), sub_list);
    push_forced_face(&mut fonts);
    ctx.set_fonts(fonts);
    true
}

/// Whether egui has the "sub" family - the check that keeps a frame from asking for a family the atlas does not hold
/// yet (epaint panics on that).
pub fn subtitle_family_ready(ctx: &egui::Context) -> bool {
    let want = egui::FontFamily::Name("sub".into());
    ctx.fonts(|f| f.families().iter().any(|fam| *fam == want))
}

thread_local! {
    static LAST_SUB_FAMILY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// SubtitleView.qml:41: the face the subtitles are drawn in. Loading a font rebuilds egui's atlas, so it is done only
/// when the family the settings name is not the one already asked for.
pub fn ensure_subtitle_font(ctx: &egui::Context, family: &str) {
    let same = LAST_SUB_FAMILY.with(|c| c.borrow().as_deref() == Some(family));
    if same {
        return;
    }
    // only a family that was really loaded counts: the font scan runs on its own thread, so the first frames can
    // arrive before the machine's fonts are known, and those frames must be free to try again later
    if install_subtitle_font(ctx, family) {
        LAST_SUB_FAMILY.with(|c| *c.borrow_mut() = Some(family.to_string()));
    }
}

thread_local! {
    /// the names of the added fonts whose faces the atlas holds, in the order they were asked for
    static PREVIEW_FAMILIES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// SubtitlesPage.qml:123 `font.family: modelData.name` - the name of an added font, drawn in its own face.
///
/// One family per font (`preview:<name>`), all of them built in one atlas. The first shape of this asked for a single
/// "preview" family and re-installed it for each row; with two fonts on the page both rows came out in the second
/// font's face (measured: a Quicksand row drawn in DejaVu Serif). Building them together is also the only way it can
/// work: a font loaded while the frame is being drawn changes the atlas under the glyphs already laid out.
pub fn ensure_preview_fonts(ctx: &egui::Context, names: &[String]) -> bool {
    let have = PREVIEW_FAMILIES.with(|c| c.borrow().clone());
    if have == names {
        return preview_family_ready(ctx, names);
    }
    if !install_preview_fonts(ctx, names) {
        return false;
    }
    PREVIEW_FAMILIES.with(|c| *c.borrow_mut() = names.to_vec());
    preview_family_ready(ctx, names)
}

/// the family an added font's name is drawn in
pub fn preview_family(name: &str) -> egui::FontFamily {
    egui::FontFamily::Name(format!("preview:{name}").into())
}

fn preview_family_ready(ctx: &egui::Context, names: &[String]) -> bool {
    ctx.fonts(|f| names.iter().all(|n| f.families().iter().any(|fam| *fam == preview_family(n))))
}

fn install_preview_fonts(ctx: &egui::Context, names: &[String]) -> bool {
    let mut fonts = egui::FontDefinitions::default();
    const CANDIDATES: [&str; 7] = [
        "C:\\Windows\\Fonts\\SegUIVar.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoSans-Regular.ttf",
        "/System/Library/Fonts/SFNS.ttf",
    ];
    for ui_path in CANDIDATES {
        if let Ok(ui_bytes) = std::fs::read(ui_path) {
            fonts.font_data.insert("ui".to_owned(), std::sync::Arc::new(egui::FontData::from_owned(ui_bytes)));
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                list.insert(0, "ui".to_owned());
            }
            break;
        }
    }
    let mut any = false;
    for name in names {
        let Some(path) = crate::fonts::file_for(name) else { continue };
        let Ok(bytes) = std::fs::read(path) else { continue };
        let sig_ok = bytes.len() > 4
            && (bytes[0..4] == [0x00, 0x01, 0x00, 0x00] || &bytes[0..4] == b"OTTO" || &bytes[0..4] == b"true" || &bytes[0..4] == b"ttcf");
        if !sig_ok {
            continue;
        }
        let key = format!("preview:{name}");
        fonts.font_data.insert(key.clone(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        let mut list: Vec<String> = vec![key];
        if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
            list.extend(prop);
        }
        fonts.families.insert(preview_family(name), list);
        any = true;
    }
    if !any {
        return false;
    }
    push_forced_face(&mut fonts);
    ctx.set_fonts(fonts);
    true
}
