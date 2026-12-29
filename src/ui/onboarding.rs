// Onboarding.qml (v2.x onboarding.js): the first-run wizard — language, welcome and media folder, theme and accent,
// default player, keyboard shortcuts — over the window below the title bar, with the progress dots at the bottom.
// `finish()` does two things in the reference and two things here: `onboarded = true`, and the chosen folder is added.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::i18n::tr;
use crate::theme::{Theme, RADIUS};

pub const STEPS: usize = 5;

pub struct Onboarding {
    pub open: bool,
    pub step: usize,
    /// the folder the welcome step has chosen (`""` is "skip for now")
    pub folder: String,
    /// what "Set as default player" answered, shown under the button
    pub default_result: String,
    logo: Option<egui::TextureHandle>,
}

impl Default for Onboarding {
    fn default() -> Self {
        Self { open: false, step: 0, folder: String::new(), default_result: String::new(), logo: None }
    }
}

pub enum Act {
    None,
    Next,
    Back,
    Finish,
    Language(&'static str),
    /// a language card double-clicked: the language, then the next step (Onboarding.qml `onDoubleClicked`)
    LanguageNext(&'static str),
    Theme(&'static str),
    Accent(&'static str),
    Browse,
    SetDefault,
    SkipFolder,
}

/// Onboarding.qml `hello`: "Choose your language" in each language the app carries, so everyone finds their own
fn hello(lang: &str) -> &'static str {
    match lang {
        "ar" => "اختر لغتك",
        _ => "Choose your language",
    }
}

const LANGUAGES: &[(&str, &str)] = &[("ar", "العربية"), ("en", "English")];
const THEMES: &[(&str, &str)] = &[("light", "Light"), ("dark", "Dark"), ("system", "System")];
/// defaults.json:190 "accents" — the reference's own ten
const ACCENTS: &[&str] = &["#f28c1b", "#ff0033", "#d4472f", "#b08f27", "#24a148", "#1f9bb5", "#2f62d6", "#8b3cf0", "#e0479e", "#b8b8b8"];
/// Onboarding.qml keysC: the twelve shortcuts and their keys
const KEYS: &[(&str, &[&str])] = &[
    ("Play / pause", &["Space"]),
    ("Fullscreen", &["F"]),
    ("Seek backward / forward", &["←", "→"]),
    ("Volume up / down", &["↑", "↓"]),
    ("Previous / next", &["<", ">"]),
    ("Show / hide queue", &["Q"]),
    ("Previous / next frame", &[",", "."]),
    ("Show / hide library", &["L"]),
    ("Cycle subtitle track", &["V"]),
    ("Snapshot", &["SHIFT", "S"]),
    ("Cycle audio track", &["B"]),
    ("Record", &["SHIFT", "R"]),
];

fn color(hex: &str) -> Color32 {
    let h = hex.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// A button as the reference's `Button` draws it: primary in the accent, ghost on the panel
fn button(ui: &mut Ui, theme: &Theme, rect: Rect, label: &str, primary: bool, id: &str) -> bool {
    let r = ui.interact(rect, egui::Id::new(id), Sense::click());
    let hot = r.hovered();
    let (bg, fg) = if primary {
        (if hot { theme.accent2() } else { theme.accent }, theme.accent_text)
    } else {
        (if hot { theme.panel2 } else { theme.panel }, theme.text2)
    };
    ui.painter().rect_filled(rect, RADIUS, bg);
    if !primary {
        ui.painter().rect_stroke(rect, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    }
    t::t(ui.painter(), rect.center(), Align2::CENTER_CENTER, label, 13.0, fg);
    let clicked = r.clicked();
    let _ = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}

/// The two buttons at the bottom trailing corner, and the dots that say which step this is.
///
/// `y` is the buttons' own top edge and `right` their distance from the window's right edge: Onboarding.qml anchors
/// every Nav to the physical right (`anchors.right`), which does not mirror, but the theme step takes its height from
/// the accent bar's middle (`verticalCenter`, offset -5) and the keys step keeps 60 from the edge instead of 38.
fn nav(ui: &mut Ui, theme: &Theme, screen: Rect, step: usize, last: bool, y: f32, right: f32) -> Act {
    let mut act = Act::None;
    let next_label = tr(if last { "Finish" } else { "Continue" });
    let nw = 96.0_f32.max(width_of(ui, next_label, 13.0) + 32.0);
    let next = Rect::from_min_size(pos2(screen.right() - right - nw, y), vec2(nw, 32.0));
    if button(ui, theme, next, next_label, true, "ob-next") {
        act = if last { Act::Finish } else { Act::Next };
    }
    if step > 0 {
        let bw = 96.0_f32.max(width_of(ui, tr("Back"), 13.0) + 32.0);
        let back = Rect::from_min_size(pos2(next.left() - 10.0 - bw, y), vec2(bw, 32.0));
        if button(ui, theme, back, tr("Back"), false, "ob-back") {
            act = Act::Back;
        }
    }
    // .ob-progress: one dot per step, the current one a wider pill in the accent, the row 6 apart and centred
    let widths: Vec<f32> = (0..STEPS).map(|i| if i == step { 18.0 } else { 6.0 }).collect();
    let total: f32 = widths.iter().sum::<f32>() + 6.0 * (STEPS as f32 - 1.0);
    let mut x = screen.center().x - total / 2.0;
    for (i, w) in widths.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, screen.bottom() - 16.0 - 6.0), vec2(*w, 6.0));
        ui.painter().rect_filled(r, 3.0, if i == step { theme.accent } else { theme.line });
        x += w + 6.0;
    }
    act
}

/// The app's mark, `size` square, its top edge at `top`
fn logo(ui: &mut Ui, ob: &mut Onboarding, cx: f32, top: f32, size: f32) {
    let tex = ob.logo.get_or_insert_with(|| {
        let bytes = include_bytes!("../../assets/icon/icon-256.png");
        let img = image::load_from_memory(bytes).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
        let (w, h) = img.dimensions();
        let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
        ui.ctx().load_texture("ob-logo", color, egui::TextureOptions::LINEAR)
    });
    let r = Rect::from_min_size(pos2(cx - size / 2.0, top), vec2(size, size));
    ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// How a paragraph lines up: the reference's T carries no horizontalAlignment, and Qt mirrors AlignLeft to AlignRight
/// in a right-to-left item (qquicktext.cpp, effectiveHorizontalAlignment), so `Start` is the right edge in Arabic.
#[derive(Clone, Copy, PartialEq)]
enum Para {
    Start,
    Center,
}

/// A paragraph at lineHeight 1.7, shaped and broken at `w` - laid out before it is drawn, because the step centres
/// itself on the height it takes.
fn galley(ui: &Ui, text: &str, px: f32, color: Color32, w: f32, align: Para) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = w;
    job.halign = match align {
        Para::Center => egui::Align::Center,
        Para::Start => {
            if crate::i18n::rtl() {
                egui::Align::RIGHT
            } else {
                egui::Align::LEFT
            }
        }
    };
    job.append(
        &crate::shape::shape(text),
        0.0,
        egui::TextFormat { font_id: t::font(px), color, line_height: Some(t::draw_px(px) * 1.7), ..Default::default() },
    );
    ui.painter().layout_job(job)
}

/// A galley drawn in a box `w` wide at `at`: a job with halign set ends each row at the galley's own origin, so the
/// origin sits on the edge the paragraph reads from (the box's right edge in Arabic), or at the box's middle.
fn para(ui: &Ui, at: egui::Pos2, w: f32, g: std::sync::Arc<egui::Galley>, align: Para, color: Color32, text: &str, px: f32) {
    let x = match align {
        Para::Center => at.x + w / 2.0,
        Para::Start => {
            if crate::i18n::rtl() {
                at.x + w
            } else {
                at.x
            }
        }
    };
    ui.painter().galley(pos2(x, at.y), g.clone(), color);
    // the harakat of an Arabic paragraph, each over its own letter
    t::galley_marks(ui.painter(), pos2(x, at.y), &g, text, px, color);
}

/// The height of one line of `px` text, the way the label will be drawn
fn line_h(ui: &Ui, px: f32) -> f32 {
    ui.painter().layout_no_wrap("M".to_owned(), t::font(px), Color32::WHITE).size().y
}

/// Onboarding.qml `done()` is `Act::Finish`; everything else is a choice this step makes
pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, ob: &mut Onboarding, accent_now: &str, theme_now: &str, lang_now: &str) -> Act {
    ui.painter().rect_filled(screen, 0.0, theme.bg2);
    let mut act = Act::None;
    let side = 38.0;
    let nav_y = screen.bottom() - 30.0 - 32.0;
    match ob.step {
        0 => {
            // langC: a Column centred in the Flickable above the Nav, one card per language
            let flick = Rect::from_min_max(screen.min, pos2(screen.right(), nav_y - 16.0));
            let title_h = line_h(ui, 30.0);
            let sub_h = line_h(ui, 13.0);
            let cw = 255.0;
            let ch = 50.0;
            let gap = 10.0;
            let rows = (LANGUAGES.len() + 1) / 2;
            let grid_h = rows as f32 * ch + (rows as f32 - 1.0) * gap;
            let col_h = 84.0 + 26.0 + title_h + 10.0 + sub_h + 26.0 + grid_h;
            let mut y = (flick.center().y - col_h / 2.0).max(flick.top() + 12.0);
            logo(ui, ob, screen.center().x, y, 84.0);
            y += 84.0 + 26.0;
            t::t(ui.painter(), pos2(screen.center().x, y), Align2::CENTER_TOP, hello(lang_now), 30.0, theme.text);
            y += title_h + 10.0;
            t::t(ui.painter(), pos2(screen.center().x, y), Align2::CENTER_TOP, tr("You can change this later in Settings."), 13.0, theme.muted);
            y += sub_h + 26.0;
            // .ob-langs: two columns, each language written in itself with its code on the trailing side. A Grid
            // fills from the edge the interface reads from, so the first language takes the right column in Arabic.
            for (i, (code, name)) in LANGUAGES.iter().enumerate() {
                let col = i % 2;
                let row = i / 2;
                let col_x = if crate::i18n::rtl() { (1 - col) as f32 } else { col as f32 };
                let x = screen.center().x - cw - gap / 2.0 + col_x * (cw + gap);
                let r = Rect::from_min_size(pos2(x, y + row as f32 * (ch + gap)), vec2(cw, ch));
                let on = *code == lang_now;
                let resp = ui.interact(r, egui::Id::new(("ob-lang", code)), Sense::click());
                ui.painter().rect_filled(r, 10.0, if on { theme.accent_soft } else { theme.panel });
                ui.painter().rect_stroke(r, 10.0, egui::Stroke::new(1.0_f32, if on { theme.accent } else if resp.hovered() { theme.dim } else { theme.line }), egui::StrokeKind::Inside);
                t::t(ui.painter(), pos2(r.left() + 18.0, r.center().y), Align2::LEFT_CENTER, name, 15.0, if on { theme.text } else { theme.text2 });
                t::t(ui.painter(), pos2(r.right() - 18.0, r.center().y), Align2::RIGHT_CENTER, &code.to_uppercase(), 11.0, if on { theme.accent } else { theme.muted });
                if resp.double_clicked() {
                    act = Act::LanguageNext(code);
                } else if resp.clicked() {
                    act = Act::Language(code);
                }
            }
        }
        1 => {
            // welcomeC: a Column centred in the parent, 560 wide
            let w = 560.0_f32.min(screen.width() - 2.0 * side);
            let title_h = line_h(ui, 30.0);
            let label_h = line_h(ui, 12.0);
            let lead = galley(ui, &tr("Vela Player is a free and open source media player that plays most video and audio files, as well as network streams and subtitles."), 13.0, theme.muted, w, Para::Start);
            let lead_h = lead.size().y;
            let browse_w = 96.0_f32.max(width_of(ui, tr("Browse"), 13.0) + 32.0);
            let col_h = 84.0 + 26.0 + title_h + 22.0 + lead_h + 34.0 + label_h + 8.0 + 32.0 + 8.0 + label_h;
            let mut y = screen.center().y - col_h / 2.0;
            logo(ui, ob, screen.center().x, y, 84.0);
            y += 84.0 + 26.0;
            t::t(ui.painter(), pos2(screen.center().x, y), Align2::CENTER_TOP, tr("Welcome to Vela Player!"), 30.0, theme.text);
            y += title_h + 22.0;
            para(ui, pos2(screen.center().x - w / 2.0, y), w, lead, Para::Start, theme.muted, &tr("yPlayer is a free and open source media player that plays most video and audio files, as well as network streams and subtitles."), 13.0);
            y += lead_h + 34.0;
            let x0 = screen.center().x - w / 2.0;
            let label = tr("Choose a media folder to get started with");
            let (lx, la) = if crate::i18n::rtl() { (x0 + w, Align2::RIGHT_TOP) } else { (x0, Align2::LEFT_TOP) };
            t::t(ui.painter(), pos2(lx, y), la, label, 12.0, theme.muted);
            y += label_h + 8.0;
            // the Row: the field then Browse. A Row mirrors, so in Arabic the field keeps the right edge.
            let field = if crate::i18n::rtl() {
                Rect::from_min_size(pos2(x0 + browse_w + 8.0, y), vec2(w - browse_w - 8.0, 32.0))
            } else {
                Rect::from_min_size(pos2(x0, y), vec2(w - browse_w - 8.0, 32.0))
            };
            ui.painter().rect_filled(field, RADIUS, theme.panel);
            ui.painter().rect_stroke(field, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
            let shown = if ob.folder.is_empty() { tr("No folder – add one later in Settings").to_string() } else { ob.folder.clone() };
            t::t_field(ui.painter(), field.shrink2(vec2(10.0, 0.0)), &shown, 13.0, if ob.folder.is_empty() { theme.dim } else { theme.text2 });
            let browse = if crate::i18n::rtl() {
                Rect::from_min_size(pos2(x0, y), vec2(browse_w, 32.0))
            } else {
                Rect::from_min_size(pos2(field.right() + 8.0, y), vec2(browse_w, 32.0))
            };
            if button(ui, theme, browse, tr("Browse"), false, "ob-browse") {
                act = Act::Browse;
            }
            y += 32.0 + 8.0;
            let skip = Rect::from_min_size(pos2(x0, y), vec2(w, label_h));
            let s = ui.interact(skip, egui::Id::new("ob-skip"), Sense::click());
            let (sx, sa) = if crate::i18n::rtl() { (x0 + w, Align2::RIGHT_TOP) } else { (x0, Align2::LEFT_TOP) };
            t::t(ui.painter(), pos2(sx, y), sa, tr("Skip for now"), 12.0, if s.hovered() { theme.text2 } else { theme.dim });
            if s.clicked() {
                act = Act::SkipFolder;
            }
        }
        2 => {
            // themeC: .ob-preview, a miniature player in the chosen theme and accent, with the accent dots below it
            let bar = 110.0;
            let pv = Rect::from_min_max(pos2(screen.left() + 14.0, screen.top() + 14.0), pos2(screen.right() - 14.0, screen.bottom() - bar));
            ui.painter().rect_filled(pv, 8.0, theme.panel);
            ui.painter().rect_stroke(pv, 8.0, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
            // pvTitle: the app's mark at its left, three window dots at its right
            let title = Rect::from_min_size(pv.min, vec2(pv.width(), 22.0));
            ui.painter().rect_filled(title, 8.0, theme.bg);
            let mark = Rect::from_min_size(pos2(title.left() + 8.0, title.center().y - 7.0), vec2(14.0, 14.0));
            let tex = cache.app_icon(ui.ctx(), 14.0);
            crate::icon::draw(ui.painter(), tex, mark);
            let mut dx = title.right() - 8.0;
            for _ in 0..3 {
                dx -= 8.0;
                let r = Rect::from_min_size(pos2(dx, title.center().y - 4.0), vec2(8.0, 8.0));
                ui.painter().rect_stroke(r, 2.0, egui::Stroke::new(1.0_f32, theme.dim), egui::StrokeKind::Inside);
                dx -= 6.0;
            }
            // .ob-pv-stage: a Column centred in it, the sentence then the three themes 36 apart
            let stage = Rect::from_min_max(pos2(pv.left(), title.bottom()), pos2(pv.right(), pv.bottom() - 30.0));
            ui.painter().rect_filled(stage, 0.0, theme.panel.gamma_multiply(0.6));
            let tw = (screen.width() - 2.0 * side).min(stage.width() - 80.0);
            let head = galley(ui, &tr("Select your preferred theme and color."), 20.0, theme.text, tw, Para::Center);
            let card = 84.0;
            let label_h = line_h(ui, 12.0);
            let col_h = head.size().y + 30.0 + card + 10.0 + label_h;
            let mut y = stage.center().y - col_h / 2.0;
            para(ui, pos2(stage.center().x - tw / 2.0, y), tw, head.clone(), Para::Center, theme.text, &tr("Select your preferred theme and color."), 20.0);
            y += head.size().y + 30.0;
            for (i, (key, name)) in THEMES.iter().enumerate() {
                let col = if crate::i18n::rtl() { 2 - i } else { i };
                let cx = stage.center().x + (col as f32 - 1.0) * 120.0;
                let r = Rect::from_min_size(pos2(cx - card / 2.0, y), vec2(card, card));
                if *key == "light" {
                    ui.painter().rect_filled(r, 12.0, color("#c8c8c8"));
                } else if *key == "system" {
                    // the system card is the two themes side by side: dark, with the light part drawn over its right
                    // 38% (themeC's Canvas: from x 0.62 to the edge)
                    ui.painter().rect_filled(r, 12.0, color("#262626"));
                    let light_part = Rect::from_min_max(pos2(r.left() + r.width() * 0.62, r.top()), r.max);
                    ui.painter().rect_filled(light_part, 0.0, color("#c8c8c8"));
                } else {
                    ui.painter().rect_filled(r, 12.0, color("#262626"));
                }
                let chosen = if *key == "system" { theme_now == "auto" } else { *key == theme_now };
                if chosen {
                    ui.painter().rect_stroke(r.expand(7.0), 16.0, egui::Stroke::new(3.0_f32, theme.accent), egui::StrokeKind::Outside);
                }
                t::t(ui.painter(), pos2(cx, r.bottom() + 10.0), Align2::CENTER_TOP, tr(name), 12.0, theme.muted);
                if ui.interact(r, egui::Id::new(("ob-theme", key)), Sense::click()).clicked() {
                    act = Act::Theme(key);
                }
            }
            // .ob-pv-bar: the miniature player's own bar - prev, play, next, the elapsed time, the track, then the
            // remaining time, the volume and the three menus
            let pb = Rect::from_min_size(pos2(pv.left(), pv.bottom() - 30.0), vec2(pv.width(), 30.0));
            ui.painter().rect_filled(pb, 8.0, theme.bg);
            let mut bx = pb.left() + 8.0;
            for name in ["prev", "next"] {
                if name == "next" {
                    bx += 26.0 + 6.0;
                }
                if let Some(tx) = cache.icon(ui.ctx(), name, theme.muted, 11.0) {
                    crate::icon::draw(ui.painter(), tx, Rect::from_min_size(pos2(bx, pb.center().y - 5.5), vec2(11.0, 11.0)));
                }
                bx += 11.0 + 6.0;
            }
            let play = Rect::from_min_size(pos2(pb.left() + 8.0 + 11.0 + 6.0, pb.center().y - 7.5), vec2(26.0, 15.0));
            ui.painter().rect_filled(play, 3.0, theme.accent);
            if let Some(tx) = cache.icon_filled(ui.ctx(), "play_fill", theme.accent_text, 9.0) {
                crate::icon::draw(ui.painter(), tx, Rect::from_center_size(play.center(), vec2(9.0, 9.0)));
            }
            t::t(ui.painter(), pos2(bx + 6.0, pb.center().y), Align2::LEFT_CENTER, "00:02:10", 9.0, theme.muted);
            let track = Rect::from_min_max(pos2(pb.left() + 160.0, pb.center().y - 4.5), pos2(pb.right() - 200.0, pb.center().y + 4.5));
            ui.painter().rect_filled(track, 2.0, theme.track);
            let filled = Rect::from_min_size(track.min, vec2(track.width() * 0.08, track.height()));
            ui.painter().rect_filled(filled, 2.0, theme.accent_dark);
            ui.painter().rect_filled(Rect::from_min_size(pos2(filled.right() - 3.0, filled.top()), vec2(3.0, filled.height())), 0.0, theme.accent);
            // the right-hand group, laid out from the bar's right edge inwards
            let mut rx = pb.right() - 8.0;
            for name in ["settings", "subtitle", "audio"] {
                rx -= 11.0;
                if let Some(tx) = cache.icon(ui.ctx(), name, theme.muted, 11.0) {
                    crate::icon::draw(ui.painter(), tx, Rect::from_min_size(pos2(rx, pb.center().y - 5.5), vec2(11.0, 11.0)));
                }
                rx -= 6.0;
            }
            rx -= 40.0;
            let vol = Rect::from_min_size(pos2(rx, pb.center().y - 4.0), vec2(40.0, 8.0));
            ui.painter().rect_filled(vol, 2.0, theme.track);
            ui.painter().rect_filled(Rect::from_min_size(vol.min, vec2(22.0, 8.0)), 2.0, Color32::from_rgb(0x9c, 0xc1, 0x2b));
            rx -= 6.0 + 11.0;
            if let Some(tx) = cache.icon(ui.ctx(), "volume", theme.muted, 11.0) {
                crate::icon::draw(ui.painter(), tx, Rect::from_min_size(pos2(rx, pb.center().y - 5.5), vec2(11.0, 11.0)));
            }
            rx -= 6.0;
            let time = "00:25:40";
            let tw2 = width_of(ui, time, 9.0);
            rx -= tw2;
            t::t(ui.painter(), pos2(rx, pb.center().y), Align2::LEFT_CENTER, time, 9.0, theme.muted);
            // .ob-bottom: the accent dots, a Flow `parent.width - 260` wide, 18 apart, centred in the 110 bar
            let mut x = screen.left() + side;
            for hex in ACCENTS {
                let r = Rect::from_center_size(pos2(x + 15.0, screen.bottom() - 60.0), vec2(30.0, 30.0));
                let on = hex.eq_ignore_ascii_case(accent_now);
                let resp = ui.interact(r, egui::Id::new(("ob-accent", hex)), Sense::click());
                if on {
                    ui.painter().circle_stroke(r.center(), 22.0, egui::Stroke::new(3.0_f32, color(hex).gamma_multiply(0.45)));
                }
                ui.painter().circle_filled(r.center(), 15.0, color(hex).gamma_multiply(if on { 1.0 } else if resp.hovered() { 0.9 } else { 0.6 }));
                if resp.clicked() {
                    act = Act::Accent(hex);
                }
                x += 48.0;
            }
        }
        3 => {
            // defaultC: a Column centred in the parent, 560 wide, its lead 460 and centred
            let title_h = line_h(ui, 30.0);
            let lead_w = 460.0_f32.min(screen.width() - 2.0 * side);
            let lead = galley(ui, &tr("Then videos and music open in yPlayer when you double-click them. You can also do this later in Settings → General."), 13.0, theme.muted, lead_w, Para::Center);
            let lead_h = lead.size().y;
            let note = if ob.default_result.is_empty() { None } else { Some(galley(ui, &ob.default_result, 13.0, theme.muted, 560.0_f32.min(screen.width() - 2.0 * side), Para::Center)) };
            let note_h = note.as_ref().map(|g| 14.0 + g.size().y).unwrap_or(0.0);
            let col_h = 84.0 + 26.0 + title_h + 22.0 + lead_h + 24.0 + 34.0 + note_h;
            let mut y = screen.center().y - col_h / 2.0;
            logo(ui, ob, screen.center().x, y, 84.0);
            y += 84.0 + 26.0;
            t::t(ui.painter(), pos2(screen.center().x, y), Align2::CENTER_TOP, tr("Make yPlayer your default player"), 30.0, theme.text);
            y += title_h + 22.0;
            para(ui, pos2(screen.center().x - lead_w / 2.0, y), lead_w, lead, Para::Center, theme.muted, &tr("Then videos and music open in yPlayer when you double-click them. You can also do this later in Settings → General."), 13.0);
            y += lead_h + 24.0;
            let b = Rect::from_center_size(pos2(screen.center().x, y + 17.0), vec2(220.0, 34.0));
            if button(ui, theme, b, tr("Set as default player"), true, "ob-default") {
                act = Act::SetDefault;
            }
            y += 34.0;
            if let Some(g) = note {
                let nw = 560.0_f32.min(screen.width() - 2.0 * side);
                para(ui, pos2(screen.center().x - nw / 2.0, y + 14.0), nw, g, Para::Center, theme.muted, &ob.default_result, 13.0);
            }
        }
        _ => {
            // keysC: a Column filling the window, 60 in from each side and 40 from the top
            let left = screen.left() + 60.0;
            let right = screen.right() - 60.0;
            let title_h = line_h(ui, 20.0);
            t::t(ui.painter(), pos2(screen.center().x, screen.top() + 40.0), Align2::CENTER_TOP, tr("Learn the basic keyboard shortcuts."), 20.0, theme.text);
            let top = screen.top() + 40.0 + title_h + 24.0;
            let colw = (right - left - 40.0) / 2.0;
            for (i, (name, caps)) in KEYS.iter().enumerate() {
                let col = i % 2;
                let row = i / 2;
                // a Grid fills from the edge the interface reads from: the first shortcut takes the right column
                let col_x = if crate::i18n::rtl() { (1 - col) as f32 } else { col as f32 };
                let x = left + col_x * (colw + 40.0);
                let y = top + row as f32 * 46.0;
                t::t(ui.painter(), pos2(x, y + 23.0), Align2::LEFT_CENTER, tr(name), 13.0, theme.text2);
                // KeyCaps: the caps of an action are a Row at the item's right, 6 apart, the first one leftmost
                let caps_v: Vec<(bool, String)> = caps.iter().map(|c| (false, (*c).to_string())).collect();
                let caps_w = crate::controls::key_caps::caps_w(ui, &caps_v);
                crate::controls::key_caps::draw(ui, cache, theme, x + colw - caps_w, y + 23.0, &caps_v);
            }
            t::t(ui.painter(), pos2(screen.left() + 60.0, screen.bottom() - 40.0 - line_h(ui, 12.0)), Align2::LEFT_TOP, tr("Find the full list in the menu (F1)."), 12.0, theme.muted);
        }
    }
    let last = ob.step + 1 >= STEPS;
    // the theme step takes its Nav's height from the accent bar's middle, the keys step keeps 60 from the edge
    let (ny, nr) = match ob.step {
        2 => (screen.bottom() - 60.0 - 16.0, side),
        4 => (nav_y, 60.0),
        _ => (nav_y, side),
    };
    match nav(ui, theme, screen, ob.step, last, ny, nr) {
        Act::None => act,
        other => other,
    }
}

/// The width a line takes, measured the way it will be drawn
fn width_of(ui: &Ui, text: &str, px: f32) -> f32 {
    ui.painter().layout_no_wrap(crate::shape::shape(text).into_owned(), t::font(px), Color32::WHITE).size().x
}
