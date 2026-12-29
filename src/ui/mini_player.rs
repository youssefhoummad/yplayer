// MiniPlayer.qml - what plays keeps going in a small card at the bottom right while you browse the library:
// the picture (or the music's cover, blurred, or the cat), its progress, the name, the time, play/pause and close.
use egui::{pos2, vec2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::{Theme, RADIUS};
use crate::ui::layout::{anchor, corner, fill, Edge, Vert};

// MiniPlayer.qml (#176): `width: 288; height: col.height + 8`, the column 6 in from each side
pub const WIDTH: f32 = 288.0;
const PAD: f32 = 6.0;
const PICTURE_H: f32 = (WIDTH - 2.0 * PAD) * 9.0 / 16.0; // 155.25
const NAME_H: f32 = 26.0; // px 12 with 8 above and 2 below
const BAR_H: f32 = 30.0;
pub const HEIGHT: f32 = PICTURE_H + 3.0 + NAME_H + BAR_H + 2.0 * PAD;

#[derive(Default)]
pub struct Outcome {
    /// a click on the picture: back to the full player (ctl.showPlayer())
    pub back_to_player: bool,
    pub toggle_play: bool,
    /// the x: pb.stop()
    pub close: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    body: Rect,
    name: &str,
    playing: bool,
    time: f64,
    length: f64,
    audio: bool,
    cover: Option<String>,
    picture: Option<&egui::TextureHandle>,
    thumbs: &mut crate::ui::thumbs::Thumbs,
    cat: &mut crate::ui::pixel_cat::PixelCat,
) -> Outcome {
    let mut out = Outcome::default();
    // Main.qml:1116: 16px in from the body's bottom-right corner, z 4. In Arabic the card sits in the other bottom
    // corner, the one a line of text ends at, with the same 16px in; never outside the body either way, so a small
    // window keeps it on screen
    let at = corner(body, Edge::End, true, 16.0, 16.0, vec2(WIDTH, HEIGHT));
    let rect = crate::ui::layout::clamp_x(
        Rect::from_min_size(pos2(at.left(), at.top().max(body.top())), vec2(WIDTH, HEIGHT)),
        body,
    );
    // #176: "a frame with a light edge and a shadow around it all, so that a dark picture doesn't disappear into the
    // page": `MultiEffect { shadowEnabled: true; shadowVerticalOffset: 6; shadowBlur: 1.0; blurMax: 32 }` around a
    // card of `Theme.panel3` with a 1px edge of the text colour at 34%
    for (i, a) in [(1.0_f32, 10u8), (2.0, 7), (3.0, 4)] {
        let sh = Rect::from_min_size(rect.min + vec2(0.0, 6.0), rect.size()).expand(i);
        ui.painter().rect_filled(sh, 10.0 + i, Color32::from_black_alpha(a));
    }
    let edge = Color32::from_rgba_unmultiplied(theme.text.r(), theme.text.g(), theme.text.b(), (0.34 * 255.0) as u8);
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel3, edge);
    let _ = RADIUS;
    let canvas = Rect::from_min_size(rect.min + vec2(PAD, PAD), vec2(WIDTH - 2.0 * PAD, PICTURE_H));

    // the picture: the video fitted inside, the cover on a dimmed copy of itself, or the placeholder
    ui.painter().rect_filled(canvas, 0.0, theme.stage);
    if !audio {
        if let Some(tex) = picture {
            let size = tex.size_vec2();
            let scale = (canvas.width() / size.x).min(canvas.height() / size.y);
            let target = Rect::from_center_size(canvas.center(), vec2(size.x * scale, size.y * scale));
            ui.painter().with_clip_rect(canvas).image(tex.id(), target, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else if let Some(tex) = cache.icon(ui.ctx(), "ph_video", theme.dim, 26.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_center_size(canvas.center(), vec2(26.0, 26.0)));
        }
    } else {
        // the cover: a blurred copy behind (MultiEffect blur 1, opacity 0.55) and the cover itself in the middle.
        // This port has no blur pass, so the copy behind is dimmed instead - recorded in docs/differences.md.
        let cover_tex = cover.as_deref().and_then(|path| thumbs.texture(ui, path));
        if let Some(path) = cover.as_deref() {
            // MiniPlayer.qml:25: `blurEnabled: true; blur: 1; blurMax: 48; opacity: 0.55`
            if let Some(blur) = thumbs.blurred(ui, path, canvas.size(), 48.0, 1.0) {
                crate::ui::thumbs::draw_tint(ui, &blur, canvas, Color32::from_white_alpha(140));
            }
        }
        if let Some(tex) = &cover_tex {
            let side = PICTURE_H * 132.0 / 180.0;
            crate::ui::thumbs::draw(ui, tex, Rect::from_center_size(canvas.center(), vec2(side, side)));
        } else {
            // MiniPlayer.qml:27: the cat when there is neither a picture nor a cover (it takes no click here: the
            // card's own area is the way back to the player)
            let now = ui.input(|i| i.time);
            cat.show(ui, canvas, crate::ui::pixel_cat::Spot::MiniCanvas, false, now);
        }
    }
    let picture_resp = ui.interact(canvas, egui::Id::new("mini-picture"), Sense::click());
    if picture_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if picture_resp.clicked() {
        out.back_to_player = true;
    }
    if picture_resp.hovered() {
        crate::controls::tip::show(ui, theme, canvas, crate::i18n::tr("Back to player"));
    } else {
        crate::controls::tip::clear(ui, canvas);
    }

    // #miniProg: 3px, the accent over the dark accent
    let prog = Rect::from_min_size(pos2(canvas.left(), canvas.bottom()), vec2(canvas.width(), 3.0));
    ui.painter().rect_filled(prog, 0.0, theme.accent_dark);
    if length > 0.0 {
        let frac = (time / length).clamp(0.0, 1.0) as f32;
        ui.painter().rect_filled(fill(prog, frac), 0.0, theme.accent);
    }
    // the name
    let name_rect = Rect::from_min_size(pos2(canvas.left() + 10.0, prog.bottom() + 8.0), vec2(canvas.width() - 20.0, 16.0));
    t::t_elided(ui.painter(), name_rect, anchor(Edge::Start, Vert::Middle), name, 12.0, theme.text);
    // #miniBar: 30px - the time on the left, play/pause and close on the right
    let bar = Rect::from_min_size(pos2(canvas.left(), name_rect.bottom() + 2.0), vec2(canvas.width(), BAR_H));
    let full = crate::ui::playback::Playback::fmt(time);
    // MiniPlayer.qml: fmt(time).replace(/^00:/, "") - one leading "00:", not every one of them
    let label = full.strip_prefix("00:").unwrap_or(&full).to_string();
    // the bar's cells: the close mark and the play button are one trailing-filled Row 4 in from the bar's edge and 2
    // apart (MiniPlayer.qml's bar row), and the time takes what they leave from 10 in at the other side
    let mut bar_row = crate::ui::layout::Dir::trailing(bar.left() + 4.0, bar.right() - 4.0, 2.0);
    let close_cell = bar_row.take(26.0, 26.0, bar.center().y);
    let play_cell = bar_row.take(26.0, 26.0, bar.center().y);
    let label_rect = bar_row.rest(bar.left() + 10.0, bar.right() - 10.0, bar.center().y, bar.height());
    if icon_button::show(ui, cache, theme, close_cell, &IconButton::new("miniClose").tip("Close")) {
        out.close = true;
    }
    // the time is laid out in what the two buttons leave, so a long label never draws under them
    t::t_elided(ui.painter(), label_rect, anchor(Edge::Start, Vert::Middle), &label, 11.0, theme.muted);
    // MiniPlayer.qml:40: `IconButton { width: 26; height: 26; name: root.ctl.player.playing ? "pause" : "play" }`
    // - the glyph IS the state in the reference. The port passed the state name as the widget's salt and a fixed
    // "miniPlay" as the button's own name, and icon_button::show() rasterises `b.name`, not the salt, so this card
    // drew the same play triangle whether or not it was playing (her report, twice: "play/pause لا تتغير", in PiP)
    let glyph = if playing { "pause" } else { "play" };
    if icon_button::show(ui, cache, theme, play_cell, &IconButton::new(glyph)) {
        out.toggle_play = true;
    }
    out
}
