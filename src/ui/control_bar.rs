// ControlBar.qml - previous, play/pause, next, time, the timeline, length, mute and the volume bar.
// (The buttons of the panels - audio, subtitles, settings, queue, library - come with their panels.)
//
// The bar is drawn in every view, not only while something plays (Main.qml:1292: ControlBar visible: !hideUi &&
// !phone). With no player yet (libVLC starts on its own thread the first time a file is asked for) its numbers
// are zero and its play button asks the window for the reference's togglePlay().
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::settings::Settings;
use crate::theme::Theme;
use crate::ui::playback::Playback;
use crate::ui::seek_bar;
use crate::vlc_player::VlcPlayer;

pub const HEIGHT: f32 = 52.0; // ControlBar.qml: height 52
/// ControlBar.qml: `height: compact ? 60 : 52`
pub const HEIGHT_COMPACT: f32 = 60.0;
/// The width below which the bar takes the reference's compact shape. The reference never switches by width - its
/// `compact` is `Theme.mobile || Settings.values.compactTest` (Main.qml:382) - so the threshold is this port's own,
/// and it is the width at which the wide bar's two clusters stop leaving the timeline any room at all (the drawn
/// widths: 279 px from the left edge for the buttons, the mute and the length, 204 px from the right for the three
/// transport buttons and the elapsed time). Her decision, 2026-12-24: switch to the compact bar below the crossing.
pub const COMPACT_BELOW: f32 = 484.0;

pub fn compact(width: f32) -> bool {
    width < COMPACT_BELOW
}

/// The bar's height at a window width: the reference's 52, or its 60 while the compact bar is in use.
pub fn height(width: f32) -> f32 {
    if compact(width) { HEIGHT_COMPACT } else { HEIGHT }
}

/// What the bar asks the window to do (Playback.qml togglePlay: with nothing playing it starts the first file).
#[derive(Default)]
pub struct Outcome {
    pub toggle_play: bool,
    /// ControlBar.qml's prev/next: `Some(0.0)` is the previous or the next file, `Some(n)` is n seconds back or
    /// forward (Settings → Interface → Player controls → "The buttons beside play": skip mode, #152/#155)
    pub prev: Option<f32>,
    pub next: Option<f32>,
    /// ControlBar.qml: audio, subtitles, settings, queue and library / player, to the right of the volume
    pub audio: bool,
    pub subtitles: bool,
    pub settings: bool,
    pub queue: bool,
    pub library: bool,
    /// ControlBar.qml:63-82: where the badge sits, so its menu opens above it the way `quality.mapToItem` places it
    pub quality_at: Option<egui::Pos2>,
    /// ControlBar.qml:44-80: the quality pill was clicked (the window decides what the click does, since only it
    /// knows whether what plays is a stream the reference would offer qualities for)
    pub quality: bool,
    /// ControlBar.qml #168: the speed cell - a left click opens the choices, the wheel steps a tenth, a middle or
    /// right click goes back to 1×
    pub speed_open: bool,
    pub speed_step: Option<f32>,
    pub speed_one: bool,
    /// her decision, 26 December 2026: a long press on the speed cell toggles 2x (a plain click opens the choices)
    pub speed_toggle: bool,
    /// where the cell sits, so SpeedPopup.qml opens above it
    pub speed_at: Option<Rect>,
}

/// One corner of a rounded rectangle, as the piece the square corner has and the round one does not: a convex
/// polygon from the corner through the quarter arc, drawn anti-aliased by egui itself. This is how the fill's
/// ends are rounded the way Qt rounds them (ControlBar.qml:105-110: the track is radius 4 with clip: true and the
/// fill is its own radius-4 Rectangle), instead of being stepped by colour strips.
pub(crate) fn corner_notch(p: &egui::Painter, corner: egui::Pos2, dir: (f32, f32), r: f32, colour: Color32) {
    let cx = corner.x + dir.0 * r;
    let cy = corner.y + dir.1 * r;
    let n = 8;
    let mut pts = vec![corner];
    for i in 0..=n {
        let a = std::f32::consts::FRAC_PI_2 * (i as f32 / n as f32);
        pts.push(pos2(cx - dir.0 * r * a.cos(), cy - dir.1 * r * a.sin()));
    }
    p.add(egui::Shape::convex_polygon(pts, colour, egui::Stroke::NONE));
}

/// The played part of the volume bar: the gradient across the fill, with its own radius-4 corners. `track` is the
/// bar it sits in, so a corner at the bar's own edge is carved in the window's background colour and one in the
/// middle of the bar in the track's.
fn rounded_fill(ui: &Ui, bar: Rect, fill: Rect, radius: f32, c1: Color32, c2: Color32, track: Color32, bg: Color32, opacity: f32) {
    if fill.width() <= 0.0 || fill.height() <= 0.0 {
        return;
    }
    let ppp = ui.ctx().pixels_per_point().max(1.0);
    let step = 1.0 / ppp;
    let p = ui.painter().with_clip_rect(fill.expand(step));
    let grad = |x: f32| -> Color32 {
        let t = ((x - fill.left()) / fill.width().max(1.0)).clamp(0.0, 1.0);
        Color32::from_rgba_unmultiplied(
            (c1.r() as f32 * (1.0 - t) + c2.r() as f32 * t).round() as u8,
            (c1.g() as f32 * (1.0 - t) + c2.g() as f32 * t).round() as u8,
            (c1.b() as f32 * (1.0 - t) + c2.b() as f32 * t).round() as u8,
            (opacity * 255.0) as u8,
        )
    };
    let mut x = fill.left();
    while x < fill.right() - 0.001 {
        let w = step.min(fill.right() - x);
        p.rect_filled(Rect::from_min_max(pos2(x, fill.top()), pos2(x + w, fill.bottom())), 0.0, grad(x + w / 2.0));
        x += w;
    }
    let r = radius.min(fill.height() / 2.0).min(fill.width() / 2.0);
    let left_edge = (fill.left() - bar.left()).abs() < 0.5;
    let right_edge = (fill.right() - bar.right()).abs() < 0.5;
    let at_left = if left_edge { bg } else { track };
    let at_right = if right_edge { bg } else { track };
    corner_notch(&p, pos2(fill.left(), fill.top()), (1.0, 1.0), r, at_left);
    corner_notch(&p, pos2(fill.left(), fill.bottom()), (1.0, -1.0), r, at_left);
    corner_notch(&p, pos2(fill.right(), fill.top()), (-1.0, 1.0), r, at_right);
    corner_notch(&p, pos2(fill.right(), fill.bottom()), (-1.0, -1.0), r, at_right);
}

pub fn show(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    mut player: Option<&mut VlcPlayer>,
    pb: &mut Playback,
    settings: &mut Settings,
    show_queue: bool,
    // ControlBar.qml's `quality.choosable`: what plays is a stream the reference would offer qualities for. Its tip
    // and its click use this same condition (ControlBar.qml:56 and :65)
    choosable: bool,
    // SeekBar.qml's waveform and preview card (Settings → Waveform / Show preview when hovering the timeline)
    seek_extra: Option<&mut crate::ui::seek_bar::Extra>,
    // SpeedPopup.qml is open: the speed cell's tip gives way, as `show: sa.containsMouse && !speedB.popup` has it
    speed_open: bool,
) -> Outcome {
    let mut out = Outcome::default();
    // ControlBar.qml: `compact` - a narrower bar with the play button at 56x36, one time cell, and no volume, mute,
    // quality, speed, audio, subtitles or queue (their keys keep working)
    let small = compact(rect.width());
    ui.painter().rect_filled(rect, 0.0, theme.bg);
    // the 1px line above it
    ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), 1.0)), 0.0, theme.edge);
    let cy = rect.center().y;
    let playing = player.as_ref().map(|p| p.playing()).unwrap_or(false);
    // diagnostic (YPLAYER_BTNDUMP): the transport state at the moment each frame is drawn, so a capture can be
    // matched to the value the button was drawn from. Off unless the variable is set.
    if std::env::var("YPLAYER_BTNDUMP").is_ok() {
        let st = player.as_ref().map(|p| p.state()).unwrap_or(-1);
        crate::log::line(&format!("btndump: state={st} playing={playing}"));
    }
    let time = player.as_ref().map(|p| p.time()).unwrap_or(0) as f64 / 1000.0;
    let length = player.as_ref().map(|p| p.length()).unwrap_or(0) as f64 / 1000.0;

    // Settings → Interface → Player controls: every button of the bar can be hidden (ctl.*)
    let show_play = settings.get_bool("ctl.play", true);
    let show_prevnext = settings.get_bool("ctl.prevnext", true);
    // ControlBar.qml:21: skipMode "skip" turns the two buttons beside play into seconds back and forward, the
    // count clamped the reference's way: at least 1, at most 3600, ten when the field does not hold a number
    let skip: f32 = if settings.get_str("skipMode", "file") == "skip" {
        settings.get_str("skipSecs", "10").trim().parse::<f32>().unwrap_or(10.0).round().clamp(1.0, 3600.0)
    } else {
        0.0
    };
    // ControlBar.qml:51: the elapsed time beside play is `c.time !== false && !root.compact`
    let show_time = settings.get_bool("ctl.time", true) && !small;
    let mut show_volume = settings.get_bool("ctl.volume", true);
    // The two ends are measured before anything is drawn, so they cannot walk into each other: the middle
    // (the timeline) is given the space that is left over, and when the bar is too narrow the volume bar
    // goes first, then the length, exactly as the reference hides them in a compact window.
    let buttons = [("listBtn", "ctl.library"), ("queueBtn", "ctl.queue"), ("setBtn", "ctl.settings"), ("subBtn", "ctl.subs"), ("eqBtn", "ctl.audio")]
        .iter()
        .filter(|(_, key)| settings.get_bool(key, true))
        .count() as f32;
    // ControlBar.qml:16-30 `squeeze`: in a narrow window the timeline keeps 120 px and the bar gives up, in this
    // order, the speed cell first, then the quality pill, then the volume bar. Nothing else moves and nothing goes
    // into a menu - the two time labels and the mute stay, which is why a 480 px bar still shows them all.
    let show_speed_setting = settings.get_bool("ctl.speed", true);
    // ControlBar.qml:99-101: in compact the mute button and the volume bar are both `!compact`
    let show_volume_btn = show_volume && !small;
    let show_volume_bar = show_volume && !small;
    // the quality pill's own width, measured the way it is drawn below (`ql.implicitWidth + 12`, and its 6px gap)
    let (q_vw, q_vh) = player.as_ref().map(|p| p.video_size()).unwrap_or((0, 0));
    let q_label = crate::ui::playback::quality_label(q_vw, q_vh);
    let quality_wanted = settings.get_bool("ctl.quality", true) && !settings.get_bool("audioOnly", false) && !q_label.is_empty();
    let qual_w = if quality_wanted {
        ui.painter().layout_no_wrap(q_label.clone(), t::font(11.0), theme.muted).size().x + 12.0 + 6.0
    } else {
        0.0
    };
    let w = |on: bool, px: f32| if on { px } else { 0.0 };
    // The reservation has to be the drawn width, item for item. It used to be a second budget (36 px a button, 96
    // for the bar, 36 for the mute) while the drawing took 30, 90 and 30: at a narrow width the squeeze decided what
    // to drop from one set of numbers and the row was then drawn with the other, so the last icon slot and the volume
    // bar overlapped and her Audio button was left half under the track (her frames, 24 December 2026).
    const BTN: f32 = 30.0; // every icon button in the row is a 30x30 cell
    const BAR: f32 = 106.0; // the volume bar: 8 + 90 + 8, the air she asked for on both sides of it
    const MUTE: f32 = 30.0;
    const SPEED: f32 = 50.0; // the speed cell and its gap
    const LINE: f32 = 13.0; // the 1 px divider with 6 px on each side
    let mut room = rect.width() - 26.0
        - w(show_prevnext, 72.0)
        - w(show_play, 52.0)
        - w(show_time, 152.0)
        - w(show_volume, MUTE)
        - w(show_volume_bar, BAR)
        - w(show_speed_setting, SPEED)
        - qual_w
        - LINE
        - buttons * BTN;
    let mut squeeze = 0;
    for x in [w(show_speed_setting, SPEED), qual_w, w(show_volume_bar, BAR)] {
        if room >= 120.0 {
            break;
        }
        room += x;
        squeeze += 1;
    }
    // Diagnostic (YPLAYER_BARDUMP): one line per bar width, so the row can be read instead of inferred from pixels.
    // Her report of the Audio glyph under the track could not be settled by eye or by arithmetic; this prints what
    // the row actually decided - the width, the room left for the timeline, what the squeeze dropped, and the widths
    // the two ends were given.
    if std::env::var("YPLAYER_BARDUMP").is_ok() {
        static LAST: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
        let w = rect.width() as i32;
        if LAST.swap(w, std::sync::atomic::Ordering::Relaxed) != w {
            println!(
                "bar {} room {:.1} squeeze {} buttons {} speed {} bar {} mute {} small {} qual {:.1}",
                w, room, squeeze, buttons, show_speed_setting, show_volume_bar, show_volume_btn, small, qual_w
            );
        }
    }
    let show_speed = show_speed_setting && !small && squeeze < 1;
    let show_quality = quality_wanted && !small && squeeze < 2;
    let show_volume = show_volume_bar && !small && squeeze < 3;

    // ---- left: previous, play/pause, next, then the time (ControlBar.qml:22-40) ----
    // the two clusters are laid out by layout::Row (item 8): the cells are handed out, so the seek bar between them
    // is what the two ends leave free instead of what each widget worked out for itself
    // yPlayerRTL: the leading cluster (prev/play/next, the time) starts from the window's right edge
    let mut left = crate::ui::layout::Dir::leading(rect.left() + 10.0, rect.right() - 10.0, 6.0);
    if show_prevnext {
        let glyph = if skip > 0.0 { "replay" } else { "prevBtn" };
        let tip = if skip > 0.0 {
            crate::i18n::tr("Back %1 s").replacen("%1", &format!("{:.0}", skip), 1)
        } else {
            crate::i18n::tr("Previous (P)").to_string()
        };
        let rect_prev = left.take(30.0, 30.0, cy);
        if icon_button::show(ui, cache, theme, rect_prev, &IconButton::new(glyph).tip(&tip)) {
            out.prev = Some(skip);
        }
    }
    // ControlBar.qml:31-34: `width: root.compact ? 56 : 46; height: root.compact ? 36 : 26; radius: root.compact ? 8 : 5`
    let play_rect = left.take(if small { 56.0 } else { 46.0 }, if small { 36.0 } else { 26.0 }, cy);
    let play = ui.interact(play_rect, egui::Id::new("playbtn"), Sense::click());
    let hot = play.hovered();
    ui.painter().rect_filled(play_rect, if small { 8.0 } else { 5.0 }, if hot { theme.accent2() } else { theme.accent });
    // ControlBar.qml:35: the reference's own filled pair, filled: true, 14x14 in the accent's text colour
    let glyph = if playing { "pause_fill" } else { "play_fill" };
    if let Some(tex) = cache.icon_filled(ui.ctx(), glyph, theme.accent_text, 14.0) {
        crate::icon::draw(ui.painter(), tex, Rect::from_center_size(play_rect.center(), vec2(14.0, 14.0)));
    }
    let tip = if playing { "Pause (Space)" } else { "Play (Space)" };
    let play_clicked = play.clicked();
    if hot {
        crate::controls::tip::show(ui, theme, play_rect, crate::i18n::tr(tip));
    } else {
        crate::controls::tip::clear(ui, play_rect);
    }
    let _ = play.on_hover_cursor(egui::CursorIcon::PointingHand);
    if play_clicked && show_play {
        // Playback.qml:132-136 togglePlay(): the window decides (a file that is playing is paused, nothing
        // playing starts the first file of the view)
        out.toggle_play = true;
    }
    if show_prevnext {
        let glyph = if skip > 0.0 { "forward" } else { "nextBtn" };
        let tip = if skip > 0.0 {
            crate::i18n::tr("Forward %1 s").replacen("%1", &format!("{:.0}", skip), 1)
        } else {
            crate::i18n::tr("Next (N)").to_string()
        };
        let rect_next = left.take(30.0, 30.0, cy);
        if icon_button::show(ui, cache, theme, rect_next, &IconButton::new(glyph).tip(&tip)) {
            out.next = Some(skip);
        }
    }
    if show_time {
        let time_slot = left.take(70.0, 22.0, cy);
        t::t(ui.painter(), time_slot.center(), Align2::CENTER_CENTER, &Playback::fmt(time), 12.0, theme.muted);
    }

    // ---- right: length, mute, volume, then audio, subtitles, settings, queue and library / player ----
    let mut right = crate::ui::layout::Dir::trailing(rect.left() + 10.0, rect.right() - 10.0, 0.0);
    for (name, tip) in [("listBtn", "Library / player (L)"), ("queueBtn", "Queue (Q)"), ("setBtn", "Settings"), ("subBtn", "Subtitles"), ("eqBtn", "Audio")] {
        let key = match name {
            "listBtn" => "ctl.library",
            "queueBtn" => "ctl.queue",
            "setBtn" => "ctl.settings",
            "subBtn" => "ctl.subs",
            _ => "ctl.audio",
        };
        if !settings.get_bool(key, true) {
            continue;
        }
        // ControlBar.qml:159-166: the audio, subtitles and queue buttons are `!root.compact`; settings and
        // library / player are not, so the compact bar keeps those two
        if small && matches!(name, "queueBtn" | "subBtn" | "eqBtn") {
            continue;
        }
        let button = right.take(30.0, 30.0, cy);
        let on = name == "queueBtn" && show_queue;
        if icon_button::show(ui, cache, theme, button, &IconButton::new(name).on(on).tip(tip)) {
            match name {
                "listBtn" => out.library = true,
                "queueBtn" => out.queue = true,
                "setBtn" => out.settings = true,
                "subBtn" => out.subtitles = true,
                _ => out.audio = true,
            }
        }
    }
    // the 1px line between the volume and the buttons (ControlBar.qml): 6px of air on each side of it
    // ControlBar.qml:158: the line is `(c.audio !== false || c.subs !== false) && !root.compact`, and a Row does not
    // lay out an invisible child, so in the compact bar it takes its two 6px gaps with it
    if !small {
        // `skip`, not `back`: back pulls the cursor inward, which put the line and everything after it inside the
        // last icon's slot - the volume bar began six pixels inside the Audio button (her frames, 24 December 2026).
        // The row's unit is the slot, so the air is measured from the slot's edge.
        right.skip(6.0);
        let line_slot = right.take(1.0, 18.0, cy);
        ui.painter().rect_filled(line_slot, 0.0, theme.line);
        right.skip(6.0);
    }
    // ControlBar.qml #168: the playback speed. 44x30, `Theme.panel2` while hovered, the speed at two decimals in
    // the accent unless it is 1×; the wheel changes it by a tenth, a middle or right click sets 1×, a click opens
    // the choices
    if show_speed {
        let cell = right.take(44.0, 30.0, cy);
        let resp = ui.interact(cell, egui::Id::new("speedbtn"), Sense::click_and_drag());
        if resp.hovered() {
            ui.painter().rect_filled(cell, crate::theme::RADIUS, theme.panel2);
        }
        let one = (pb.rate - 1.0).abs() < 0.0005;
        let colour = if !one {
            theme.accent
        } else if resp.hovered() {
            theme.text
        } else {
            theme.muted
        };
        t::t(ui.painter(), cell.center(), Align2::CENTER_CENTER, &format!("{:.2}×", pb.rate), 12.0, colour);
        let hot = resp.hovered();
        let clicked = resp.clicked();
        // the middle and right buttons set 1× (the left one opens the choices). ControlBar.qml's MouseArea covers the
        // cell and nothing else, so this is the cell's own response: a right click anywhere else in the window is not
        // this control's (it used to read the window's input, so every right click reset the speed and raised the OSD)
        let other = resp.secondary_clicked() || resp.middle_clicked();
        let _ = resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
        if hot {
            // ControlBar.qml speedB.wheel(): the wheel over the cell steps the speed and the page behind does not
            // also scroll
            let wheel = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if wheel.abs() > 0.5 {
                ui.ctx().input_mut(|i| {
                    i.raw_scroll_delta = egui::Vec2::ZERO;
                    i.smooth_scroll_delta = egui::Vec2::ZERO;
                });
                out.speed_step = Some(if wheel > 0.0 { 1.0 } else { -1.0 });
            }
            // `Tip { text: qsTr("Speed (scroll to change, middle click for 1×)"); show: sa.containsMouse && !speedB.popup }`
            if !speed_open {
                crate::controls::tip::show(ui, theme, cell, crate::i18n::tr("Speed (scroll to change, middle click for 1×)"));
            }
        } else {
            crate::controls::tip::clear(ui, cell);
        }
        // her decision, 26 December 2026: a long press toggles 2x, a plain click still opens the choices. The press is
        // timed here, and a press that reached the long one does not also open the popup on its release.
        let hold_id = egui::Id::new("speed_hold_start");
        let acted_id = egui::Id::new("speed_hold_acted");
        let now = ui.input(|i| i.time);
        let mut held_acted = false;
        let down = resp.is_pointer_button_down_on() || (ui.input(|i| i.pointer.any_down()) && resp.hovered());
        // a new press starts the clock even when the release before it was never drawn (an event-driven window can skip
        // that frame), which is what made a plain click read as a hold and toggle the speed a second time
        if ui.input(|i| i.pointer.any_pressed()) && resp.hovered() {
            ui.data_mut(|d| {
                d.insert_temp(hold_id, now);
                d.insert_temp(acted_id, false);
            });
        }
        if down {
            let mut start = ui.data(|d| d.get_temp::<f64>(hold_id));
            let t0 = *start.get_or_insert(now);
            if start.is_some() {
                ui.data_mut(|d| d.insert_temp(hold_id, t0));
            }
            if now - t0 > 0.45 {
                let acted = ui.data(|d| d.get_temp::<bool>(acted_id)).unwrap_or(false);
                if !acted {
                    ui.data_mut(|d| d.insert_temp(acted_id, true));
                    out.speed_toggle = true;
                    held_acted = true;
                }
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        } else {
            held_acted = ui.data(|d| d.get_temp::<bool>(acted_id)).unwrap_or(false);
            ui.data_mut(|d| {
                d.remove::<f64>(hold_id);
                d.remove::<bool>(acted_id);
            });
        }
        if clicked && !held_acted {
            out.speed_open = true;
            out.speed_at = Some(cell);
        } else if other {
            out.speed_one = true;
            out.speed_at = Some(cell);
        }
        right.back(6.0);
    }
    // volume bar: 90x18, and only while it is shown - ControlBar.qml gives way here first, and a bar
    // that is not drawn must not take a slot either (0.8.13 drew it and then put the mute button on top).
    if show_volume {
        // ControlBar.qml:94-96: `volShape` is "bar" (90x18, radius 4) or "cone" (90x24, narrow on the left and full
        // height on the right), the same gradient either way
        let cone = settings.get_str("volShape", "bar") == "cone";
        // the glyph beside the slider needs air, and the same air on both sides of it: her report (24 December 2026)
        // was that the horn touched the volume level, and then that the left margin was still narrower than the right
        right.skip(8.0);
        let vol_rect = right.take(90.0, if cone { 24.0 } else { 18.0 }, cy);
        let level = if pb.muted { 0.0 } else { pb.volume };
        let (c1, c2) = (Color32::from_rgb(0x9c, 0xc1, 0x2b), Color32::from_rgb(0xc9, 0xd9, 0x3a));
        if cone {
            let h = vol_rect.height();
            let poly = |right_x: f32| {
                vec![
                    pos2(vol_rect.left(), vol_rect.top() + h * 0.38),
                    pos2(right_x, vol_rect.top()),
                    pos2(right_x, vol_rect.bottom()),
                    pos2(vol_rect.left(), vol_rect.top() + h * 0.62),
                ]
            };
            ui.painter().add(egui::Shape::convex_polygon(poly(vol_rect.right()), theme.track, egui::Stroke::NONE));
            if level > 0.0 {
                let x = vol_rect.left() + vol_rect.width() * level;
                let pts = poly(x);
                let opacity = if pb.muted { 0.35 } else { 1.0 };
                let mut mesh = egui::Mesh::default();
                for p in &pts {
                    let t = ((p.x - vol_rect.left()) / vol_rect.width()).clamp(0.0, 1.0);
                    let col = Color32::from_rgba_unmultiplied(
                        (c1.r() as f32 * (1.0 - t) + c2.r() as f32 * t).round() as u8,
                        (c1.g() as f32 * (1.0 - t) + c2.g() as f32 * t).round() as u8,
                        (c1.b() as f32 * (1.0 - t) + c2.b() as f32 * t).round() as u8,
                        (opacity * 255.0) as u8,
                    );
                    mesh.colored_vertex(*p, col);
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(mesh));
            }
        } else {
            ui.painter().rect_filled(vol_rect, 4.0, theme.track);
            if level > 0.0 {
                let fill = crate::ui::layout::fill(vol_rect, level);
                rounded_fill(ui, vol_rect, fill, 4.0, c1, c2, theme.track, theme.bg, if pb.muted { 0.35 } else { 1.0 });
            }
        }
        let vol = ui.interact(vol_rect, egui::Id::new("volume"), Sense::click_and_drag());
        // ControlBar.qml:130 `onReleased: root.pb.volOsd()` - the level is said once the drag is let go. It has to be
        // asked here: on the frame the drag ends `dragged()` is already false, so the guard below never runs
        if vol.drag_stopped() {
            pb.vol_osd = true;
        }
        if let Some(p) = ui.ctx().pointer_interact_pos().filter(|_| vol.dragged() || vol.clicked()) {
            // Playback.qml:248 `volTop`: the bar stops where the boost meets the ceiling
            let f = crate::i18n::bar_f(vol_rect, p.x).clamp(0.0, pb.vol_top());
            pb.volume = f;
            pb.muted = false;
            if let Some(player) = player.as_mut().map(|p| &mut **p) {
                player.set_muted(false);
                player.set_volume(pb.libvlc_volume());
            }
            settings.set_str("volume", &format!("{:.2}", pb.volume));
            // ControlBar.qml:130 `onReleased: root.pb.volOsd()` - the level is said once the drag is let go, not on
            // every pixel of it
            if vol.clicked() && !vol.dragged() {
                pb.vol_osd = true;
            }
        }
        right.skip(8.0);
    }
    // ControlBar.qml:100-101: the mute button's condition is `c.volume !== false` alone - the squeeze takes the
    // volume bar (squeeze < 3) and never the button, so a narrow bar still shows it. The port hid the two together,
    // which left the length drawn over the last icon at 480 px wide (her finding, 2026-12-24).
    if show_volume_btn {
        let mute_rect = right.take(30.0, 30.0, cy);
        // ControlBar.qml:107: the three levels the reference draws (`vol_mute` / `vol_low` / `vol_high`)
        let icon = if pb.muted || pb.volume == 0.0 { "vol_mute" } else if pb.volume > 0.5 { "vol_high" } else { "vol_low" };
        if icon_button::show(ui, cache, theme, mute_rect, &IconButton::new(icon).tip(if pb.muted { "Unmute (M)" } else { "Mute (M)" }).tip_floor(rect.top())) {
            pb.muted = !pb.muted;
            if let Some(player) = player.as_mut().map(|p| &mut **p) {
                player.set_muted(pb.muted);
            }
        }
    }
    right.back(6.0);
    {
        // ControlBar.qml:87: `width: root.compact ? 56 : 70`
        let len_rect = right.take(if small { 56.0 } else { 70.0 }, 22.0, cy);
        let label = if pb.show_remaining { format!("-{}", Playback::fmt((length - time).max(0.0))) } else { Playback::fmt(length) };
        let hit = ui.interact(len_rect, egui::Id::new("length"), Sense::click());
        let color = if hit.hovered() { theme.text } else { theme.muted };
        t::t(ui.painter(), len_rect.center(), Align2::CENTER_CENTER, &label, 12.0, color);
        let hit_clicked = hit.clicked();
        let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit_clicked {
            pb.show_remaining = !pb.show_remaining;
            settings.set_bool("showRemaining", pb.show_remaining);
        }
    }

    // ControlBar.qml:44-80: the quality pill, left of the length. Its label comes from the picture's own size
    // (Playback.qml:17 qualityLabel), so it is live for a file and for a stream alike.
    if show_quality {
        let (vw, vh) = player.as_ref().map(|p| p.video_size()).unwrap_or((0, 0));
        let label = crate::ui::playback::quality_label(vw, vh);
        if !label.is_empty() {
            right.back(6.0);
            // `width: ql.implicitWidth + 12; height: 18; radius: 4`, 1px border in Theme.line (muted while hovered),
            // the label 11px in Theme.muted (Theme.text while hovered)
            let w = ui.painter().layout_no_wrap(label.clone(), t::font(11.0), theme.muted).size().x + 12.0;
            let pill = right.take(w, 18.0, cy);
            let hit = ui.interact(pill, egui::Id::new("quality"), Sense::click());
            let (border, colour) = if hit.hovered() { (theme.muted, theme.text) } else { (theme.line, theme.muted) };
            ui.painter().rect_stroke(pill, 4.0, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
            t::t(ui.painter(), pill.center(), Align2::CENTER_CENTER, &label, 11.0, colour);
            // ControlBar.qml:56: the tip is "Quality" on a stream and "Video: W × H" on anything else
            let tip = if choosable {
                crate::i18n::tr("Quality").to_string()
            } else {
                crate::i18n::tr("Video: %1 × %2").replacen("%1", &vw.to_string(), 1).replacen("%2", &vh.to_string(), 1)
            };
            if hit.hovered() {
                crate::controls::tip::show(ui, theme, pill, &tip);
            } else {
                crate::controls::tip::clear(ui, pill);
            }
            let clicked = hit.clicked();
            if clicked {
                out.quality_at = Some(pill.left_top());
            }
            let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
            if clicked {
                out.quality = true;
            }
        }
    }

    // ---- the timeline between them ----
    // the time slot is the last cell of the left cluster, and ControlBar.qml puts the seek bar 6px after the cell's
    // own edge, not after the 6px gap that follows every cell, so that one gap is taken back here
    let mut left_edge = left.cursor();
    if show_time {
        left_edge -= left.gap();
    }
    // the free span between the two clusters, whichever side each of them is on
    // ControlBar.qml:169-173: the timeline is anchored `left: leftCtl.right, right: rightCtl.left`. When the bar is
    // too narrow for both rows the span goes negative and QML gives the item no width, so nothing is drawn. The port
    // used to swap the two edges instead, which drew the bar across the items it had run into (360 px wide).
    let (a, b) = (left_edge, right.cursor());
    // in RTL the leading cluster grows leftwards from the right edge and the trailing one rightwards from the left, so
    // the free span runs from b to a - the other way round - and when they have crossed there is none
    let (lo, hi) = if crate::i18n::rtl() { (b, a) } else { (a, b) };
    let seek = Rect::from_min_max(pos2(lo + 6.0, cy - seek_bar::HEIGHT / 2.0), pos2(hi - 6.0, cy + seek_bar::HEIGHT / 2.0));
    if seek.width() > 40.0 {
        let jump: f64 = settings.get_str("jump", "10").parse().unwrap_or(10.0);
        seek_bar::show(ui, theme, seek, player.as_mut().map(|p| &mut **p), pb, jump, seek_extra);
    }
    out
}
