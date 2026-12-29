// dialogs/Shortcuts.qml in DialogBox.qml's frame (F1): the keys each action has, then the fixed shortcuts, in two
// columns of key caps. The rows are the reference's: `pb.actions` (Playback.qml) with `keysFor`, then its `fixed`.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;

#[derive(Default)]
pub struct Shortcuts {
    pub open: bool,
    /// rows of (label, caps), built when the dialog opens: the actions' own keys first, then Shortcuts.qml's fixed list
    pub rows: Vec<(String, Vec<String>)>,
    pub scroll: f32,
}

/// Shortcuts.qml's `fixed`: keys written as caps, not as KeyFilter names
const FIXED: &[(&str, &[&str])] = &[
    ("Hide interface", &["Ctrl", "\\"]),
    ("Jump to 0–90%", &["0 – 9"]),
    ("Open files", &["Ctrl", "O"]),
    ("Open folder", &["Ctrl", "F"]),
    ("Open network stream", &["Ctrl", "N"]),
    ("Media information", &["Ctrl", "I"]),
    ("Settings", &["Ctrl", "P"]),
    ("Library: home / videos / music / network / playlists / recent", &["Ctrl", "1 – 6"]),
    ("Keyboard shortcuts", &["F1"]),
    ("Quit", &["Ctrl", "Q"]),
];

/// KeyCaps.qml `names`: the keys Qt would spell out, written as a cap
fn cap_name(last: &str) -> String {
    let last = crate::keys::arrow_swap(last);
    let last: &str = &last;
    let name = match last {
        "Space" => "Space",
        "ArrowRight" => "→",
        "ArrowLeft" => "←",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "MediaPlayPause" => "⏯",
        "MediaTrackNext" => "⏭",
        "MediaTrackPrevious" => "⏮",
        "MediaStop" => "⏹",
        "Enter" => "Enter",
        "Backspace" => "⌫",
        "Tab" => "Tab",
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "Home" => "Home",
        "End" => "End",
        "Insert" => "Ins",
        "Delete" => "Del",
        "Escape" => "Esc",
        other => {
            if other.chars().count() == 1 {
                return other.to_uppercase();
            }
            return other.to_string();
        }
    };
    name.to_string()
}

/// KeyCaps.qml `parts()`: "Shift+ArrowLeft" → ["Shift", "←"], "S" → ["SHIFT", "S"], "Ctrl+b" → ["Ctrl", "B"]
fn parts(key: &str) -> Vec<String> {
    let mut p: Vec<String> = key.split('+').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
    if p.is_empty() {
        return vec!["+".to_string()];
    }
    let last = p.pop().unwrap_or_default();
    let upper_single = last.chars().count() == 1 && last.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false);
    if upper_single {
        let mut out = p;
        out.push("SHIFT".to_string());
        out.push(last);
        return out;
    }
    p.push(cap_name(&last));
    p
}

impl Shortcuts {
    /// Shortcuts.qml `rows`: the actions that have keys, in Playback.qml's order, then the fixed list
    pub fn build(&mut self, settings: &crate::settings::Settings) {
        let mut rows: Vec<(String, Vec<String>)> = Vec::new();
        for a in crate::keys::ACTIONS {
            let keys = crate::keys::keys_for(settings, a.id);
            if keys.is_empty() {
                continue;
            }
            // one entry per key: its caps, a "/" before the caps of every key after the first
            let mut caps: Vec<String> = Vec::new();
            for (i, k) in keys.iter().enumerate() {
                for (j, c) in parts(k).into_iter().enumerate() {
                    if i > 0 && j == 0 {
                        caps.push("/".to_string());
                    }
                    caps.push(c);
                }
            }
            rows.push((a.label.to_string(), caps));
        }
        for (label, caps) in FIXED {
            rows.push((label.to_string(), caps.iter().map(|c| c.to_string()).collect()));
        }
        self.rows = rows;
        self.scroll = 0.0;
    }
}

/// one key cap: 34 wide at least, 32 tall, panel2 with a 1px line and the 2px edge under it (KeyCaps.qml)
fn cap_width(ui: &Ui, text: &str, theme: &Theme) -> f32 {
    let g = ui.painter().layout_no_wrap(text.to_string(), t::font(12.0), theme.text);
    (g.size().x + 20.0).max(34.0)
}

/// draws the dialog; returns true when it was closed this frame
pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, sc: &mut Shortcuts) -> bool {
    let mut close = false;
    let _blocker = ui.interact(screen, egui::Id::new("shortcuts-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));
    // DialogBox: maxWidth 820, head 50, body padding 18, a 1px line, foot 56 with one primary button on the right
    let w = 820.0_f32.min(screen.width() - 32.0);
    let inner = w - 36.0;
    let col_w = (inner - 60.0) / 2.0;
    let per_col = (sc.rows.len() + 1) / 2;
    let grid_h = per_col as f32 * 44.0;
    // Shortcuts.qml's Flickable: min(grid.height, the overlay's height - 220)
    let view_h = grid_h.min((screen.height() - 220.0).max(120.0));
    let h = 50.0 + 18.0 + view_h + 18.0 + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("shortcuts-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    ui.painter().rect_filled(head, 10.0, theme.bg2);
    ui.painter().rect_filled(Rect::from_min_size(pos2(head.left(), head.bottom() - 10.0), vec2(rect.width(), 10.0)), 0.0, theme.bg2);
    // DialogBox's head: the title at the head's left, the close button at its right; mirrored in yPlayerRTL
    let rtl = crate::i18n::rtl();
    let (title_x, title_a) = if rtl { (head.right() - 18.0, Align2::RIGHT_CENTER) } else { (head.left() + 18.0, Align2::LEFT_CENTER) };
    t::t(ui.painter(), pos2(title_x, head.center().y), title_a, crate::i18n::tr("Keyboard shortcuts"), 13.0, theme.text2);
    let close_x = if rtl { head.left() + 10.0 } else { head.right() - 40.0 };
    if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(close_x, head.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("x").tip("Close")) {
        close = true;
    }
    let body = Rect::from_min_max(pos2(rect.left() + 18.0, head.bottom() + 18.0), pos2(rect.right() - 18.0, rect.bottom() - 57.0 - 18.0));
    // the Flickable: the wheel moves it, clamped to what there is to see
    let max_scroll = (grid_h - view_h).max(0.0);
    if let Some(p) = ui.ctx().pointer_hover_pos() {
        if body.contains(p) {
            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                sc.scroll = (sc.scroll - dy).clamp(0.0, max_scroll);
            }
        }
    }
    sc.scroll = sc.scroll.clamp(0.0, max_scroll);
    let clip = ui.painter().clip_rect();
    let cp = ui.painter().with_clip_rect(body.intersect(clip));
    for (i, (label, caps)) in sc.rows.iter().enumerate() {
        let col = i / per_col.max(1);
        let rowi = i % per_col.max(1);
        // Shortcuts.qml's Grid runs its columns left to right; mirrored, the first column is at the body's right
        let x = if rtl { body.right() - col_w - col as f32 * (col_w + 60.0) } else { body.left() + col as f32 * (col_w + 60.0) };
        let y = body.top() + rowi as f32 * 44.0 - sc.scroll;
        let item = Rect::from_min_size(pos2(x, y), vec2(col_w, 44.0));
        if item.bottom() < body.top() || item.top() > body.bottom() {
            continue;
        }
        // KeyCaps: a Row of caps, right aligned in the item
        let mut caps_w = 0.0_f32;
        for c in caps.iter() {
            caps_w += if c == "/" { 6.0 + 6.0 } else { cap_width(ui, c, theme) + 6.0 };
        }
        let caps_w = (caps_w - 6.0).max(0.0);
        let label_w = (col_w - caps_w - 16.0).max(40.0);
        // the item is the label with its caps at the far edge: label left and caps right in the reference, label right
        // and caps left in yPlayerRTL. The caps of one action are read in order, so mirrored the first cap is the
        // rightmost of its group.
        let (lrect, lanchor) = if rtl {
            (Rect::from_min_size(pos2(item.right() - label_w, item.center().y - 9.0), vec2(label_w, 18.0)), Align2::RIGHT_CENTER)
        } else {
            (Rect::from_min_size(pos2(item.left(), item.center().y - 9.0), vec2(label_w, 18.0)), Align2::LEFT_CENTER)
        };
        t::t_elided(&cp, lrect, lanchor, crate::i18n::tr(label), 12.0, theme.text2);
        let mut cx = if rtl { item.left() + caps_w } else { item.right() - caps_w };
        for c in caps.iter() {
            if c == "/" {
                if rtl {
                    cx -= 6.0;
                    t::t(&cp, pos2(cx, item.center().y), Align2::CENTER_CENTER, "/", 12.0, theme.dim);
                    cx -= 6.0;
                } else {
                    t::t(&cp, pos2(cx + 6.0, item.center().y), Align2::CENTER_CENTER, "/", 12.0, theme.dim);
                    cx += 12.0;
                }
                continue;
            }
            let cw = cap_width(ui, c, theme);
            let cap_x = if rtl { cx - cw } else { cx };
            let cap = Rect::from_min_size(pos2(cap_x, item.center().y - 16.0), vec2(cw, 32.0));
            // the 2px edge under the cap, 2 in from each side (KeyCaps.qml)
            cp.rect_filled(Rect::from_min_size(pos2(cap.left() + 2.0, cap.bottom() - 1.0), vec2(cw - 4.0, 2.0)), 1.0, theme.edge);
            cp.rect_filled(cap, 6.0, theme.panel2);
            cp.rect_stroke(cap, 6.0, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
            if c == "⏯" {
                // KeyCaps.qml draws the media keys in DejaVu Sans, which has U+23EF; the port's own font has ⏭ ⏮ ⏹
                // but not ⏯, so that one cap came out as an empty box. It is drawn from the icon set instead - the
                // same two marks the menu uses - so the cap reads as play/pause on every platform.
                let s = 12.0;
                let cy = cap.center().y;
                if let Some(tex) = cache.icon(ui.ctx(), "play", theme.text, s) {
                    crate::icon::draw(&cp, tex, Rect::from_min_size(pos2(cap.center().x - s - 1.0, cy - s / 2.0), vec2(s, s)));
                }
                if let Some(tex) = cache.icon(ui.ctx(), "pause", theme.text, s) {
                    crate::icon::draw(&cp, tex, Rect::from_min_size(pos2(cap.center().x + 1.0, cy - s / 2.0), vec2(s, s)));
                }
            } else {
                t::t(&cp, cap.center(), Align2::CENTER_CENTER, c, 12.0, theme.text);
            }
            if rtl {
                cx -= cw + 6.0;
            } else {
                cx += cw + 6.0;
            }
        }
    }
    // Shortcuts.qml:20 `C.ScrollBar.vertical: ScrollBar {}` - the same bar every other surface uses
    // (controls/ScrollBar.qml: 10 wide, 2 of padding, a 6px panel3 thumb, `size < 1 ? AsNeeded : AlwaysOff`)
    // the bar hugs the dialog's own left edge, not the body's: the body is 18 in, and a bar at that edge reads as a
    // border (her finding, 2026-12-24)
    let bar = Rect::from_min_max(pos2(rect.left(), body.top()), pos2(body.right(), body.bottom()));
    crate::ui::scrollbar::draw(ui, theme, bar, view_h, grid_h, sc.scroll);
    // the foot: one primary button on the right
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0)), 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    let ok_x = if rtl { foot.left() + 18.0 } else { foot.right() - 18.0 - 90.0 };
    let ok = Rect::from_min_size(pos2(ok_x, foot.center().y - 16.0), vec2(90.0, 32.0));
    let o = ui.interact(ok, egui::Id::new("shortcuts-close"), Sense::click());
    let hovered = o.hovered();
    let clicked = o.clicked();
    let _ = o.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(ok, crate::theme::RADIUS, if hovered { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), ok.center(), Align2::CENTER_CENTER, crate::i18n::tr("Close"), 13.0, theme.accent_text);
    if clicked {
        close = true;
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    // DialogBox.qml: CloseOnPressOutside - a press on the scrim around the panel closes the dialog
    if _blocker.clicked() {
        close = true;
    }
    close
}
