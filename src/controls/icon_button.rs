// IconButton.qml - .ibtn: 30x30, rounded, muted icon; on hover a panel2 background and the text colour;
// .on: accent.
use egui::{Color32, Rect, Sense, Ui};

use crate::icon::{self, IconCache};
use crate::theme::{Theme, RADIUS};

pub struct IconButton<'a> {
    pub name: &'a str, // an icon of Icons.js (html or path name)
    pub on: bool,
    pub tip: &'a str,
    pub icon_size: f32,
    pub icon_color: Option<Color32>,  // set: the icon's colour, e.g. white over a video
    pub hover_bg: Option<Color32>,    // set: the hover background (the close button's red)
    pub hover_icon: Option<Color32>,  // set: the icon's colour while hovered
    pub radius: Option<f32>,          // set: the hover background's corner radius (IconButton.qml's Theme.radius otherwise)
    pub tip_floor: Option<f32>,       // set: the tip must stay above this y (the row the button sits in)
    /// Browser.qml:25-26: `opacity: … ? 1 : 0.35` on a nav button that cannot act - the whole button fades, its
    /// hover background with it
    pub alpha: f32,
}

impl<'a> IconButton<'a> {
    pub fn new(name: &'a str) -> Self {
        Self { name, on: false, tip: "", icon_size: 16.0, icon_color: None, hover_bg: None, hover_icon: None, radius: None, tip_floor: None, alpha: 1.0 }
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn alpha(mut self, a: f32) -> Self {
        self.alpha = a;
        self
    }
    pub fn tip_floor(mut self, y: f32) -> Self {
        self.tip_floor = Some(y);
        self
    }
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
    pub fn icon_size(mut self, px: f32) -> Self {
        self.icon_size = px;
        self
    }
    pub fn icon_color(mut self, c: Color32) -> Self {
        self.icon_color = Some(c);
        self
    }
    pub fn hover_bg(mut self, c: Color32) -> Self {
        self.hover_bg = Some(c);
        self
    }
    /// The hover background's corner radius. IconButton.qml is `.ibtn` and has `radius: Theme.radius`; a caller that
    /// is drawing something else in the same slot - the window's four buttons are plain Rectangles in Main.qml, square -
    /// sets 0 here.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn hover_icon(mut self, c: Color32) -> Self {
        self.hover_icon = Some(c);
        self
    }
}

/// Draws the button into `rect`; returns true when it was clicked.
/// Draws the button into `rect`; returns true when it was clicked.
///
/// One name, and only one: the glyph comes from `b.name` and so does the widget's identity. It used to take a second
/// string, a "salt", that went into the id and nowhere else - so a caller could pass the state as the salt and a fixed
/// name as the button's own, and the picture would never change while the id did. The mini player's play/pause was
/// exactly that (her report, twice, 24 December 2026), and every other caller passed the same string twice. The salt is
/// gone; a caller that wants the picture to follow something passes that something as the name.
pub fn show(ui: &Ui, cache: &mut IconCache, theme: &Theme, rect: Rect, b: &IconButton) -> bool {
    let id = egui::Id::new(("ibtn", b.name, rect.min.x as i32, rect.min.y as i32));
    let resp = ui.interact(rect, id, Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(rect, b.radius.unwrap_or(RADIUS), b.hover_bg.unwrap_or(theme.panel2).gamma_multiply(b.alpha));
    }
    let color = if b.on {
        theme.accent
    } else if hovered {
        b.hover_icon.unwrap_or(theme.text)
    } else if let Some(c) = b.icon_color {
        c
    } else {
        theme.muted
    };
    let color = color.gamma_multiply(b.alpha);
    if let Some(tex) = cache.icon(ui.ctx(), b.name, color, b.icon_size) {
        let r = Rect::from_center_size(rect.center(), egui::vec2(b.icon_size, b.icon_size));
        // Diagnostic (YPLAYER_ICONPOS): the slot, the glyph's rect and the painter's clip, so a glyph that is drawn
        // too small or cut off can be read off a log line instead of guessed at from a screenshot.
        if std::env::var("YPLAYER_ICONPOS").is_ok() {
            println!("icon {} slot {:.1},{:.1} {:.1}x{:.1} glyph {:.1},{:.1} {:.1}x{:.1} clip {:.1},{:.1} {:.1}x{:.1}",
                b.name, rect.min.x, rect.min.y, rect.width(), rect.height(),
                r.min.x, r.min.y, r.width(), r.height(),
                ui.painter().clip_rect().min.x, ui.painter().clip_rect().min.y,
                ui.painter().clip_rect().width(), ui.painter().clip_rect().height());
        }
        icon::draw(ui.painter(), tex, r);
        // Diagnostic (YPLAYER_ICONBIG): the same texture blitted 8x into the window's top-left corner, so what is
        // bound can be looked at directly instead of inferred from a 16 px draw.
        if std::env::var("YPLAYER_ICONBIG").is_ok() && b.name == "eqBtn" {
            let big = egui::Rect::from_min_size(egui::pos2(300.0, 300.0), egui::vec2(16.0, 16.0));
            ui.painter().image(tex, big, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
    }
    let clicked = resp.clicked();
    if !b.tip.is_empty() {
        // IconButton.qml: `tip: qsTr(...)` - the tip is an interface string like any other, so it goes through the
        // table here, once, for every icon button in the program, and is drawn by the program's own Tip
        if hovered {
            super::tip::show_floor(ui, theme, rect, crate::i18n::tr(b.tip), b.tip_floor);
        } else {
            super::tip::clear(ui, rect);
        }
    }
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}
