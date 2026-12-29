// player/LyricsView.qml (#lyrics): the song's lines over its blurred cover. Synced lyrics follow the song with the
// current line bright and in the middle (a click on a line jumps there); unsynced lyrics simply scroll. Y goes back
// to the cover (#20). The reference blurs the cover with a MultiEffect at sourceSize 320 and lays a 68% black over
// it; the port draws that same 320px thumbnail stretched over the view - which is where the blur comes from - under
// the same 68% black.
use egui::{pos2, vec2, Align2, Color32, Id, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;
use crate::ui::thumbs::Thumbs;

/// what the view asks the player to do: a clicked line's moment, and the corner switch (Y as well)
#[derive(Default)]
pub struct Out {
    pub seek: Option<f64>,
    pub toggle: bool,
}

/// the lyrics screen over the song (`on`), and always the corner switch while the song has lyrics
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &Ui,
    _theme: &Theme,
    rect: Rect,
    lyrics: Option<&(bool, Vec<(Option<f64>, String)>)>,
    cover: Option<&str>,
    thumbs: &mut Thumbs,
    icons: &mut IconCache,
    size_pct: f32,
    at: f64,
    on: bool,
) -> Out {
    let mut out = Out::default();
    if on {
        if let Some(seek) = screen(ui, rect, lyrics, cover, thumbs, size_pct, at) {
            out.seek = Some(seek);
        }
    }
    // #lyrSwitch: "Show cover" / "Show lyrics", 26 tall and 12 in from the corner (`root.sb.canLyrics &&
    // !root.ctl.phone` - the desktop has no phone controls). Icon and text go white under the pointer.
    let label = if on { "Show cover" } else { "Show lyrics" };
    let galley = ui.painter().layout_no_wrap(label.to_string(), t::font(12.0), Color32::WHITE);
    let icon_px = 15.0;
    let gap = 6.0;
    let width = 18.0 + icon_px + gap + galley.size().x;
    let pill = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 12.0), vec2(width, 26.0));
    let resp = ui.interact(pill, Id::new("lyrSwitch"), Sense::click());
    let hovered = resp.hovered();
    let clicked = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let ink = if hovered { Color32::WHITE } else { Color32::from_rgb(0xdd, 0xdd, 0xdd) };
    let back = if hovered { Color32::from_rgba_unmultiplied(0, 0, 0, 0xbb) } else { Color32::from_rgba_unmultiplied(0, 0, 0, 0x88) };
    ui.painter().rect_filled(pill, 13.0, back);
    let mut x = pill.left() + 9.0;
    if let Some(tex) = icons.icon(ui.ctx(), if on { "audio" } else { "subtitle" }, ink, icon_px) {
        let at = Rect::from_min_size(pos2(x, pill.center().y - icon_px / 2.0), vec2(icon_px, icon_px));
        ui.painter().image(tex, at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    x += icon_px + gap;
    let size = galley.size();
    ui.painter().galley(pos2(x, pill.center().y - size.y / 2.0), galley, ink);
    if clicked {
        out.toggle = true;
    }
    out
}

/// the lines themselves (`root.sb.lyricsOn`): the moment a clicked line asks for, synced lyrics only
fn screen(
    ui: &Ui,
    rect: Rect,
    lyrics: Option<&(bool, Vec<(Option<f64>, String)>)>,
    cover: Option<&str>,
    thumbs: &mut Thumbs,
    size_pct: f32,
    at: f64,
) -> Option<f64> {
    let Some((synced, lines)) = lyrics else { return None };
    let mut painted = false;
    if let Some(cover) = cover {
        // LyricsView.qml:20: `blurEnabled: true; blur: 1; blurMax: 64` over the 320px thumbnail
        if let Some(tex) = thumbs.blurred(ui, cover, rect.size(), 64.0, 1.0) {
            crate::ui::thumbs::draw(ui, &tex, rect);
            painted = true;
        }
    }
    if !painted {
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0x12, 0x12, 0x12));
    }
    // `.lyr-bg`'s Rectangle: color #000000, opacity 0.68
    ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(173));
    if lines.is_empty() {
        return None;
    }
    // `px`: (Settings.values.lyricsSize || 100) / 100 * max(18, min(30, ctl.width * 0.023))
    let px = (size_pct / 100.0) * (rect.width() * 0.023).clamp(18.0, 30.0);
    let width = rect.width() * 0.84;
    let cur = if *synced { crate::subtitles::lyric_index(lines, at) } else { -1 };
    // the lines, wrapped at 84% of the width, each with `topPadding: px * 0.4` and the same below
    let mut galleys = Vec::with_capacity(lines.len());
    let mut heights = Vec::with_capacity(lines.len());
    for (_, text) in lines.iter() {
        let shown = if text.is_empty() { "♪".to_string() } else { text.clone() };
        // `Color32::PLACEHOLDER`: the colour is the line's own opacity, given when it is painted
        let g = ui.painter().layout(crate::shape::shape(&shown).into_owned(), t::font(px), Color32::PLACEHOLDER, width);
        // `lineHeight: 1.3` on the reference's Text: the line box is 1.3 times the text, plus the paddings
        heights.push(g.size().y * 1.3 + px * 0.8);
        galleys.push(g);
    }
    // the column's y: synced - the current line's centre at the middle of the view; unsynced - 28% down
    let mut y = if *synced && cur >= 0 {
        let before: f32 = heights[..cur as usize].iter().sum();
        rect.center().y - (before + heights[cur as usize] / 2.0)
    } else {
        rect.top() + rect.height() * 0.28
    };
    let painter = ui.painter().with_clip_rect(rect);
    let mut seek = None;
    for (i, g) in galleys.iter().enumerate() {
        let on = *synced && i as i32 == cur;
        let empty = lines[i].1.is_empty();
        // opacity: unsynced 0.85; synced - the current line 1, an empty line 0.2, the rest 0.36
        let alpha = if !*synced {
            0.85
        } else if on {
            1.0
        } else if empty {
            0.2
        } else if ui.rect_contains_pointer(Rect::from_min_size(pos2(rect.left() + rect.width() * 0.08, y + px * 0.4), vec2(width, g.size().y))) {
            0.6
        } else {
            0.36
        };
        let color = Color32::from_rgba_unmultiplied(255, 255, 255, (alpha * 255.0) as u8);
        let size = g.size();
        let x = rect.left() + (rect.width() - size.x) / 2.0;
        let top = y + px * 0.4 + (heights[i] - px * 0.8 - size.y) / 2.0;
        // the current line is drawn at 106% (`scale: on ? 1.06 : 1`), about its own centre
        if on {
            let big = ui.painter().layout(crate::shape::shape(&lines[i].1).into_owned(), t::font(px * 1.06), Color32::PLACEHOLDER, width);
            let bs = big.size();
            let at = pos2(rect.left() + (rect.width() - bs.x) / 2.0, top + (size.y - bs.y) / 2.0);
            painter.galley(at, big.clone(), color);
            crate::controls::t::galley_marks(&painter, at, &big, &lines[i].1, px * 1.06, color);
        } else {
            let at = pos2(x, top);
            painter.galley(at, g.clone(), color);
            crate::controls::t::galley_marks(&painter, at, &g, &lines[i].1, px, color);
        }
        if *synced {
            if let Some(t) = lines[i].0 {
                let hit = Rect::from_min_size(pos2(rect.left() + rect.width() * 0.08, top), egui::vec2(width, size.y));
                let resp = ui.interact(hit, egui::Id::new(("lyric", i)), Sense::click());
                let clicked = resp.clicked();
                let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if clicked {
                    seek = Some(t);
                }
            }
        }
        y += heights[i];
    }
    let _ = Align2::CENTER_CENTER;
    seek
}
