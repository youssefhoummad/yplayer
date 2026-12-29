// SeekBar.qml - the timeline: an 18px track, the played part in the dark accent, a 6x20 accent handle.
// Hovering shows the time there; a drag seeks on release; the wheel seeks by the jump step.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::theme::Theme;
use crate::ui::playback::Playback;
use crate::vlc_player::VlcPlayer;

pub const HEIGHT: f32 = 22.0;

/// SeekBar.qml:104-105: `const at = area.hf * root.dur, lb = root.pb.markLabel(at); return lb ? lb + " · " +
/// root.pb.fmt(at) : root.pb.fmt(at);` - the tip under the pointer, with the chapter or bookmark name it falls in.
pub fn tip_text(bookmarks: &[(f64, String)], chapters: &[(f64, String)], at: f64, dur: f64) -> String {
    let lb = mark_label(bookmarks, chapters, at, dur);
    if lb.is_empty() {
        Playback::fmt(at)
    } else {
        format!("{} · {}", lb, Playback::fmt(at))
    }
}

/// Playback.qml:321-329 `markLabel(at)`: a bookmark within 1 % of the length of `at` wins with its own name; failing
/// that, the last chapter that starts at or before it - its title, or "Chapter N" when the file gave it none.
fn mark_label(bookmarks: &[(f64, String)], chapters: &[(f64, String)], at: f64, dur: f64) -> String {
    let near = (dur * 0.01).max(1.0);
    if let Some(b) = bookmarks.iter().find(|(t, _)| (*t - at).abs() <= near) {
        return b.1.clone();
    }
    let mut found: Option<(usize, &(f64, String))> = None;
    for (i, c) in chapters.iter().enumerate() {
        if c.0 <= at + 0.001 {
            found = Some((i, c));
        }
    }
    match found {
        Some((_, (_, title))) if !title.is_empty() => title.clone(),
        Some((i, _)) => crate::i18n::fill("Chapter {}", &[&(i + 1).to_string()]),
        None => String::new(),
    }
}

/// Draws the bar and applies what the user does to it. With no player yet (nothing has been opened since the
/// app started) the bar is drawn at zero and takes no input: the reference always has a player object, this
/// port starts libVLC on its own thread the first time a file is asked for.
/// What the timeline needs for the preview card and the waveform (SeekBar.qml:17-46 and :102-166).
pub struct Extra<'a> {
    /// Settings → "Waveform in the timeline for music": the song's bars, when they have been read
    pub wave: Option<&'a [u8]>,
    /// Settings → "Show preview when hovering the timeline"
    pub preview_on: bool,
    /// the file that plays, and whether it is a song
    pub src: &'a str,
    pub audio: bool,
    pub board: &'a crate::ui::frames::Board,
    pub exact: &'a mut crate::ui::frames::Exact,
    pub thumbs: &'a mut crate::ui::thumbs::Thumbs,
    /// player/PixelCat.qml: the cat that sits in the preview box while the frame is not ready
    pub cat: &'a mut crate::ui::pixel_cat::PixelCat,
    /// Playback.qml markLabel(at): the chapters and bookmarks as (seconds, name) - the name of the last one at or
    /// before the pointer's moment
    pub marks: &'a [(f64, String)],
    /// SeekBar.qml:57-60 `root.pb.chapters()`: the chapter starts, drawn as a 3px line through the track
    pub chapters: &'a [(f64, String)],
    /// SeekBar.qml:70-75 `root.pb.bookmarks()`: the pins above the track
    pub bookmarks: &'a [(f64, String)],
    /// SeekBar.qml:61-67 `root.pb.ab`: the A-B zone, A and B in seconds
    pub ab: (Option<f64>, Option<f64>),
}

pub fn show(ui: &Ui, theme: &Theme, rect: Rect, player: Option<&mut VlcPlayer>, pb: &mut Playback, jump: f64, mut extra: Option<&mut Extra>) {
    let (now, length) = match player.as_ref() {
        Some(p) => (p.time() as f64 / 1000.0, p.length() as f64 / 1000.0),
        None => (0.0, 0.0),
    };
    let fraction = match pb.dragging {
        Some(f) => f,
        None => {
            if length > 0.0 {
                (now / length).clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        }
    };

    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 18.0));
    let painter = ui.painter();
    painter.rect_filled(track, 4.0, theme.track);
    // SeekBar.qml:17-46 (#114): the song's waveform as bars in the track, the played ones in the accent colour; the
    // plain played fill is not drawn while the bars are there (`visible: !root.waveOn`)
    let wave = extra.as_ref().and_then(|e| e.wave);
    match wave {
        Some(bars) if !bars.is_empty() => {
            let n = ((track.width() - 16.0) / 6.0).floor().max(1.0) as usize;
            for k in 0..n {
                let a = k * bars.len() / n;
                let b = (a + 1).max((k + 1) * bars.len() / n).min(bars.len());
                let mut v = 0u8;
                for x in &bars[a..b] {
                    v = v.max(*x);
                }
                let cx = if crate::i18n::rtl() {
                    track.right() - 8.0 - (k as f32 + 0.5) * (track.width() - 16.0) / n as f32
                } else {
                    track.left() + 8.0 + (k as f32 + 0.5) * (track.width() - 16.0) / n as f32
                };
                let h = (v as f32 / 255.0 * (track.height() - 8.0)).round().max(2.0);
                let col = if crate::i18n::bar_f(track, cx) <= fraction { theme.accent } else { theme.dim };
                painter.rect_filled(
                    Rect::from_center_size(pos2(cx, track.center().y), vec2(3.0, h)),
                    1.5,
                    col,
                );
            }
        }
        _ => {
            if fraction > 0.0 {
                // yPlayerRTL: the bar mirrors as one thing - the played part grows from the edge the interface reads
                // from, the rest of the track stays behind it, and the handle (bar_x) rides that same end. The fill
                // used to grow from the left while the handle mirrored, so the two sat at opposite ends of the same
                // position.
                painter.rect_filled(crate::ui::layout::fill(track, fraction), 4.0, theme.accent_dark);
            }
        }
    }
    // SeekBar.qml:57-60: a chapter's start, a 3px line of the background colour through the track, for every
    // chapter that starts more than half a second in and ends more than half a second before the end
    if let Some(e) = extra.as_deref() {
        if length > 0.0 {
            for (start, _) in e.chapters.iter() {
                if *start > 0.5 && *start < length - 0.5 {
                    let x = crate::i18n::bar_x(track, (*start / length) as f32);
                    painter.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(3.0, track.height())), 0.0, theme.bg);
                }
            }
        }
    }
    // SeekBar.qml:61-67 (.abzone): from A to B, 2px accent edge, the inside a fifth of the accent once B is set
    if let Some(e) = extra.as_deref() {
        if let (Some(a), true) = (e.ab.0, length > 0.0) {
            let xa = crate::i18n::bar_x(track, (a / length).clamp(0.0, 1.0) as f32);
            let (x0, x1) = match e.ab.1 {
                Some(b) => {
                    let xb = crate::i18n::bar_x(track, (b / length).clamp(0.0, 1.0) as f32);
                    (xa.min(xb), xa.max(xb))
                }
                None => (xa.min(xa + 6.0), xa.min(xa + 6.0) + 6.0),
            };
            let zone = Rect::from_min_max(pos2(x0, track.top() - 3.0), pos2((x1).max(x0 + 4.0), track.bottom() + 3.0));
            if e.ab.1.is_some() {
                painter.rect_filled(zone, 5.0, egui::Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), 56));
            }
            painter.rect_stroke(zone, 5.0, egui::Stroke::new(2.0_f32, theme.accent), egui::StrokeKind::Inside);
        }
    }
    // the handle: 6x20
    let handle_x = crate::i18n::bar_x(track, fraction);
    painter.rect_filled(Rect::from_center_size(pos2(handle_x, track.center().y), vec2(6.0, 20.0)), 3.0, theme.accent);

    // SeekBar.qml:70-75: a bookmark is an 8x8 accent pin turned 45 degrees, 6 above the track, with a dark edge
    if let Some(e) = extra.as_deref() {
        if length > 0.0 {
            for (t0, _) in e.bookmarks.iter() {
                let x = crate::i18n::bar_x(track, (*t0 / length).clamp(0.0, 1.0) as f32);
                let c = pos2(x, track.top() - 6.0);
                let d = 5.6_f32; // half of 8 rotated 45 degrees
                let pts = vec![pos2(c.x, c.y - d), pos2(c.x + d, c.y), pos2(c.x, c.y + d), pos2(c.x - d, c.y)];
                painter.add(egui::Shape::convex_polygon(pts, theme.accent, egui::Stroke::new(1.5_f32, egui::Color32::from_black_alpha(136))));
            }
        }
    }

    let Some(player) = player else { return };
    // the mouse: a little taller than the bar, as the reference's MouseArea
    let area = Rect::from_min_max(pos2(rect.left(), rect.top() - 12.0), pos2(rect.right(), rect.bottom() + 8.0));
    let resp = ui.interact(area, egui::Id::new("seekbar"), Sense::click_and_drag());
    let pointer = ui.ctx().pointer_interact_pos();
    let hovered = resp.hovered();
    let clicked = resp.clicked();
    let dragged = resp.dragged();
    let drag_stopped = resp.drag_stopped();
    if hovered {
        if let Some(p) = pointer {
            let f = crate::i18n::bar_f(track, p.x).clamp(0.0, 1.0);
            if length > 0.0 {
                let at = f as f64 * length;
                // SeekBar.qml:104-105: the chapter or bookmark name at that moment, then " · " and the time
                let label = match extra.as_deref() {
                    Some(e) => tip_text(e.bookmarks, e.marks, at, length),
                    None => Playback::fmt(at),
                };
                // SeekBar.qml:103-107 (#seekTip): the box is its own text plus 12 wide and the line plus 4 tall, its
                // base 10 above the bar's top, black with white 11px text, kept inside the bar; the text is centred in
                // it (`T { anchors.centerIn: parent }`)
                let w = crate::ui::layout::text_width(ui, &label, t::font(11.0)) + 12.0;
                let line = ui.painter().layout_no_wrap("Ag".to_string(), t::font(11.0), Color32::WHITE).size().y;
                let h = line + 4.0;
                let x = (crate::i18n::bar_x(track, f) - w / 2.0).clamp(track.left(), track.right() - w);
                let tip = Rect::from_min_size(pos2(x, rect.top() - 10.0 - h), vec2(w, h));
                painter.rect_filled(tip, 4.0, Color32::BLACK);
                t::t(ui.painter(), tip.center(), Align2::CENTER_CENTER, &label, 11.0, Color32::WHITE);
            }
            if let Some(e) = extra.as_deref_mut() {
                preview(ui, theme, rect, track, f, length, e);
            }
            if dragged || clicked {
                pb.dragging = Some(f);
            }
        }
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if drag_stopped || (clicked && pb.dragging.is_some()) {
        if let Some(f) = pb.dragging.take() {
            if length > 0.0 {
                player.seek((f as f64 * length * 1000.0) as i64);
            }
        }
    }
    // the wheel seeks by the jump step (SeekBar.qml:84-90, Settings → Playback)
    if hovered {
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        if wheel.abs() > 0.5 && length > 0.0 {
            let step = jump;
            let target = (now + if wheel > 0.0 { step } else { -step }).clamp(0.0, length);
            player.seek((target * 1000.0) as i64);
        }
    }
    let _ = Color32::TRANSPARENT;
}

/// SeekBar.qml:102-166 (#seekPreview): the card above the timeline with the frame at that moment, the chapter or
/// bookmark name and the time. A song shows only the time, and only the plain tip, unless it has a named chapter
/// (SeekBar.qml:115 `cardMode`).
fn preview(ui: &Ui, _theme: &Theme, rect: Rect, track: Rect, f: f32, length: f64, e: &mut Extra) {
    if !e.preview_on || length <= 0.0 {
        return;
    }
    let at = f as f64 * length;
    let mark = mark_label(e.bookmarks, e.marks, at, length);
    let has_mark = !mark.is_empty();
    if e.audio && !has_mark {
        return;
    }
    let painter = ui.painter();
    // the picture: the nearest storyboard frame at once, the exact frame once the pointer settles
    let img = if !e.audio && !e.src.is_empty() {
        e.exact.want(e.src, at);
        match e.exact.at(e.src, at) {
            Some(p) => Some(p.to_path_buf()),
            None => e.board.nearest(at).map(|p| p.to_path_buf()),
        }
    } else {
        None
    };
    // the card: 236 wide, a 216x122 picture for a video, the name above it and the time under it
    let w = 236.0_f32;
    let title_h = if has_mark { 26.0 } else { 0.0 };
    let pic_h = if e.audio { 0.0 } else { 122.0 };
    let h = title_h + pic_h + 30.0 + 14.0;
    let cx = crate::i18n::bar_x(track, f);
    let screen = ui.ctx().screen_rect();
    let x = (cx - w / 2.0).clamp(screen.left() + 8.0, screen.right() - 8.0 - w);
    let y = rect.top() - 12.0 - h;
    let card = Rect::from_min_size(pos2(x.round(), y.round()), vec2(w, h));
    painter.rect_filled(card, 18.0, Color32::from_rgb(0x19, 0x19, 0x19));
    let mut cy = card.top() + 10.0;
    if has_mark {
        t::t_elided(painter, Rect::from_min_size(pos2(card.left() + 10.0, cy), vec2(216.0, 18.0)), Align2::CENTER_CENTER, &mark, 14.0, Color32::from_rgb(0xe8, 0xe8, 0xe8));
        cy += 19.0;
    }
    if !e.audio {
        let box_rect = Rect::from_min_size(pos2(card.left() + 10.0, cy), vec2(216.0, 122.0));
        painter.rect_filled(box_rect, 9.0, Color32::BLACK);
        // SeekBar.qml:165-170 puts the stage, the floor and the pixel cat here while the frame is not ready
        if img.is_none() {
            let now = ui.input(|i| i.time);
            e.cat.show(ui, box_rect, crate::ui::pixel_cat::Spot::PreviewBox, false, now);
        }
        if let Some(path) = img {
            if let Some(tex) = e.thumbs.texture(ui, &path.to_string_lossy()) {
                // Image.PreserveAspectFit: the whole frame inside the box
                let size = tex.size_vec2();
                let scale = (box_rect.width() / size.x).min(box_rect.height() / size.y);
                let draw = Rect::from_center_size(box_rect.center(), vec2(size.x * scale, size.y * scale));
                let p = ui.painter().with_clip_rect(box_rect);
                p.image(tex.id(), draw, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        cy += 122.0;
    }
    let label = Playback::fmt(at);
    t::t(ui.painter(), pos2(card.center().x, cy + 15.0), Align2::CENTER_CENTER, &label, 16.0, Color32::from_rgb(0xa0, 0xa0, 0xa0));
}

#[cfg(test)]
mod tip_tests {
    use super::*;

    fn chapters() -> Vec<(f64, String)> {
        vec![(0.0, "Opening".to_string()), (30.0, "Chapter two".to_string()), (60.0, String::new())]
    }

    // SeekBar.qml:104-105 with Playback.qml:321-329: the name of the chapter the pointer is in, then " · " and the time
    #[test]
    fn the_tip_names_the_chapter_at_the_pointer() {
        assert_eq!(tip_text(&[], &chapters(), 31.0, 90.0), format!("Chapter two · {}", Playback::fmt(31.0)));
        assert_eq!(tip_text(&[], &chapters(), 0.0, 90.0), format!("Opening · {}", Playback::fmt(0.0)));
        // before the first chapter there is no name to show
        assert_eq!(tip_text(&[], &[(12.0, "Later".to_string())], 3.0, 90.0), Playback::fmt(3.0));
    }

    // a chapter the file gave no title comes out as "Chapter N", its own position in the list, as markLabel does
    #[test]
    fn an_unnamed_chapter_is_numbered() {
        // through the same string path the app uses, so the check holds in either language
        let numbered = crate::i18n::fill("Chapter {}", &["3"]);
        assert_eq!(tip_text(&[], &chapters(), 61.0, 90.0), format!("{} · {}", numbered, Playback::fmt(61.0)));
    }

    // a bookmark within 1 % of the length wins over the chapter it sits in
    #[test]
    fn a_bookmark_near_the_pointer_wins() {
        let bm = vec![(31.4, "The good bit".to_string())];
        assert_eq!(tip_text(&bm, &chapters(), 31.0, 90.0), format!("The good bit · {}", Playback::fmt(31.0)));
        // on a 100-minute file 1 % is 60 s, so a bookmark 469 s away is out of reach and the chapter shows instead
        let far = vec![(500.0, "The good bit".to_string())];
        assert_eq!(tip_text(&far, &chapters(), 31.0, 6000.0), format!("Chapter two · {}", Playback::fmt(31.0)));
    }

    // a bar with no chapters and no bookmarks shows the time alone
    #[test]
    fn the_tip_is_the_time_when_there_is_no_name() {
        assert_eq!(tip_text(&[], &[], 12.0, 90.0), Playback::fmt(12.0));
    }
}
