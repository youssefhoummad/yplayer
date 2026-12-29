// SpeedPopup.qml (#168): the playback speed above its button in the control bar - minus and plus (a tenth at a
// time), a slider (0.25…4, step 0.05) and the usual speeds in a five-wide grid. A popup of the reference: it closes
// on Escape and on a press outside, and it opens above the button that asked for it.
use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, Ui};

use crate::controls::t;
use crate::theme::Theme;

/// SpeedPopup.qml `presets`: the ten speeds the grid offers
pub const PRESETS: [f32; 10] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];
pub const W: f32 = 272.0; // width: 272
const PAD: f32 = 14.0; // padding: 14
const GAP: f32 = 10.0; // the content Column's spacing
const ROW_H: f32 = 32.0; // the − / + row
const BTN_W: f32 = 40.0; // Button compact width: 40
const BTN_H: f32 = 30.0; // Button compact implicitHeight: 30
const CELL_W: f32 = 44.0;
const CELL_H: f32 = 28.0;
const CELL_GAP: f32 = 6.0;
/// Slider.qml: 6px top and bottom padding, a 16px label row, 8px spacing, a 24px track box
const SLIDER_H: f32 = 6.0 + 16.0 + 8.0 + 24.0 + 6.0;
const GRID_H: f32 = CELL_H * 2.0 + CELL_GAP;
/// The popup's own height: padding, the row, the slider and the two grid rows with their spacing
pub const H: f32 = PAD * 2.0 + ROW_H + GAP + SLIDER_H + GAP + GRID_H;

/// SpeedPopup.qml: the slider's own range and step (`min: 0.25; max: 4; step: 0.05`)
const MIN: f32 = 0.25;
const MAX: f32 = 4.0;
const STEP: f32 = 0.05;

pub struct Popup {
    pub open: bool,
    /// SpeedPopup's `closedAt`: the click that closed the popup does not open it again (200ms)
    pub closed_at: f64,
    /// when it opened: the press that opened it is not a press outside
    pub opened_at: f64,
}

impl Default for Popup {
    fn default() -> Self {
        Self { open: false, closed_at: 0.0, opened_at: 0.0 }
    }
}

#[derive(Default)]
pub struct Outcome {
    /// `pb.stepSpeed(d)`: the − and + buttons, a tenth at a time
    pub step: Option<f32>,
    /// `pb.setSpeed(v)`: one of the presets
    pub set_speed: Option<f32>,
    /// the slider's `onMoved: v => Settings.set("speed", v)` - the setting alone, no OSD
    pub moved: Option<f32>,
    pub close: bool,
}

/// A compact Button.qml: `Theme.panel2`, `Theme.panel3` while hovered, a 1px `Theme.line`, 6px corners, and 0.4
/// opacity while it cannot be used (the reference's `opacity: enabled ? 1 : 0.4`)
fn button(ui: &Ui, theme: &Theme, rect: Rect, label: &str, enabled: bool, id: &str) -> bool {
    let resp = ui.interact(rect, egui::Id::new(id), Sense::click());
    let bg = if resp.hovered() && enabled { theme.panel3 } else { theme.panel2 };
    let p = ui.painter();
    p.rect_filled(rect, 6.0, bg);
    p.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    let fg = if enabled { theme.text } else { theme.muted };
    t::t(p, rect.center(), Align2::CENTER_CENTER, label, 13.0, fg);
    let clicked = enabled && resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    clicked
}

/// `v.toFixed(2) + "×"` for the header and the slider's value
fn two(v: f32) -> String {
    format!("{v:.2}×")
}

/// `modelData + "×"`: the preset's own number as Qt prints it (1 reads "1", not "1.00")
fn preset(v: f32) -> String {
    format!("{v}×")
}

/// Draws the popup above `at` (the speed cell's rect) and returns what it asks for.
pub fn show(ui: &Ui, theme: &Theme, at: Rect, rate: f32, opened_at: f64, now: f64) -> Outcome {
    let mut out = Outcome::default();
    let screen = ui.ctx().screen_rect();
    // ControlBar.qml choose(): `x = Math.max(6, Math.min(over.width - m.width - 6, p.x + speedB.width / 2 -
    // m.width / 2)); y = Math.max(6, p.y - m.height - 10)`
    let x = (at.center().x - W / 2.0).min(screen.right() - 6.0 - W).max(6.0);
    let y = (at.top() - H - 10.0).max(6.0);
    let rect = Rect::from_min_size(pos2(x, y), vec2(W, H));
    // MenuBackground.qml: `Theme.panel`, a 1px `Theme.line` and 10px corners
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    // `closePolicy: CloseOnEscape | CloseOnPressOutside`
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        out.close = true;
    }
    let pressed = ui.input(|i| i.pointer.any_pressed());
    let pointer = ui.ctx().pointer_interact_pos();
    // the press that opened it is the button's own click, not a press outside (and it is the frame it opened in)
    if pressed && now - opened_at > 0.1 && !pointer.map(|p| rect.contains(p)).unwrap_or(false) {
        out.close = true;
    }
    // the box takes the clicks that land on it, so the bar under it does not also answer them
    let _ = ui.interact(rect, egui::Id::new("speedpopup"), Sense::click());

    let inner = Rect::from_min_max(rect.min + vec2(PAD, PAD), rect.max - vec2(PAD, PAD));
    let rtl = crate::i18n::rtl();

    // ---- the − / + row, the speed in the middle (18px) ----
    let row = Rect::from_min_size(pos2(inner.left(), inner.top()), vec2(inner.width(), ROW_H));
    let mut lead = crate::ui::layout::Dir::leading(inner.left(), inner.right(), 0.0);
    let minus = lead.take(BTN_W, BTN_H, row.center().y);
    if button(ui, theme, minus, "−", rate > 0.25, "speed-minus") {
        out.step = Some(-1.0);
    }
    let mut trail = crate::ui::layout::Dir::trailing(inner.left(), inner.right(), 0.0);
    let plus = trail.take(BTN_W, BTN_H, row.center().y);
    if button(ui, theme, plus, "+", rate < 4.0, "speed-plus") {
        out.step = Some(1.0);
    }
    t::t(ui.painter(), row.center(), Align2::CENTER_CENTER, &two(rate), 18.0, theme.text);

    // ---- the slider: label and value on top, a 20px track with an 8x24 thumb ----
    let sl = Rect::from_min_size(pos2(inner.left(), inner.top() + ROW_H + GAP), vec2(inner.width(), SLIDER_H));
    let label_y = sl.top() + 6.0 + 8.0;
    let (lx, la) = if rtl { (sl.right(), Align2::RIGHT_CENTER) } else { (sl.left(), Align2::LEFT_CENTER) };
    t::t(ui.painter(), pos2(lx, label_y), la, crate::i18n::tr("Speed"), 12.0, theme.text2);
    let (vx, va) = if rtl { (sl.left(), Align2::LEFT_CENTER) } else { (sl.right(), Align2::RIGHT_CENTER) };
    t::t(ui.painter(), pos2(vx, label_y), va, &two(rate), 12.0, theme.muted);
    let box_r = Rect::from_min_size(pos2(sl.left(), sl.top() + 6.0 + 16.0 + 8.0), vec2(sl.width(), 24.0));
    let track = Rect::from_min_size(pos2(box_r.left() + 2.0, box_r.center().y - 10.0), vec2(box_r.width() - 4.0, 20.0));
    let p = ((rate - MIN) / (MAX - MIN)).clamp(0.0, 1.0);
    ui.painter().rect_filled(track, 6.0, theme.track);
    // the filled part, from the slider's own side (the reference's slider fills from the left; yPlayerRTL from the right)
    let fill = crate::ui::layout::fill(track.shrink2(vec2(0.0, 2.0)), p);
    if fill.width() > 0.5 {
        ui.painter().rect_filled(fill, 4.0, theme.accent_dark);
    }
    let thumb_x = if rtl { track.right() - track.width() * p } else { track.left() + track.width() * p };
    ui.painter().rect_filled(Rect::from_center_size(pos2(thumb_x, track.center().y), vec2(8.0, 24.0)), 4.0, theme.accent);
    let hit = ui.interact(box_r, egui::Id::new("speed-slider"), Sense::click_and_drag());
    if hit.dragged() || hit.clicked() {
        if let Some(at) = ui.ctx().pointer_interact_pos() {
            let f = crate::i18n::bar_f(track, at.x).clamp(0.0, 1.0);
            let v = MIN + f * (MAX - MIN);
            // `Slider.setValue`: the step, then six decimals trimmed
            let v = ((v / STEP).round() * STEP).clamp(MIN, MAX);
            out.moved = Some(v);
        }
    }
    let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);

    // ---- the presets: five to a row, 44x28 with 6px between them ----
    let grid_top = sl.bottom() + GAP;
    for (i, v) in PRESETS.iter().enumerate() {
        let (col, line) = (i % 5, i / 5);
        let gx = if rtl {
            inner.right() - CELL_W - col as f32 * (CELL_W + CELL_GAP)
        } else {
            inner.left() + col as f32 * (CELL_W + CELL_GAP)
        };
        let gy = grid_top + line as f32 * (CELL_H + CELL_GAP);
        let cell = Rect::from_min_size(pos2(gx, gy), vec2(CELL_W, CELL_H));
        let on = (rate - v).abs() < 0.001;
        let resp = ui.interact(cell, egui::Id::new(("speed-preset", i)), Sense::click());
        let bg = if on { theme.accent } else if resp.hovered() { theme.panel3 } else { theme.panel2 };
        ui.painter().rect_filled(cell, 6.0, bg);
        let fg = if on { theme.accent_text } else { theme.text2 };
        t::t(ui.painter(), cell.center(), Align2::CENTER_CENTER, &preset(*v), 12.0, fg);
        let hot = resp.hovered();
        let picked = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hot && (*v - 1.0).abs() < 0.001 {
            // SpeedPopup.qml: `Tip { text: qsTr("Normal speed"); show: ma.containsMouse && parent.modelData === 1 }`
            crate::controls::tip::show(ui, theme, cell, crate::i18n::tr("Normal speed"));
        }
        if picked {
            out.set_speed = Some(*v);
        }
    }
    out
}
