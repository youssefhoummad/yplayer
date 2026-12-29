// PipWindow.qml - the picture in a small window of its own, on top of the other windows.
//
// The reference opens a second Window with `Qt.Window | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint`, a
// VideoOutput filling it and, on hover, the controls the rest of the player has (#143): back to the app and close at
// the top, and along the bottom the timeline, skip back, play/pause, skip forward, the time, mute and full screen -
// each one dropped when the window is too small to hold it. I, Space and Esc work in it too.
//
// The port draws it as a second egui viewport: the frame's texture is the same one the main window draws, so the
// picture goes on playing in the main window while the small one shows it too - the player is not restarted and
// nothing is re-opened (her instruction of 26 December 2026).
//
// The viewport's callback cannot borrow the window, so the window's state is shared: the callback reads the shared
// state to draw and writes what it wants done into `cmds`, which the main update drains.

use std::sync::{Arc, Mutex};

use egui::{Color32, Rect, TextureHandle, ViewportBuilder, ViewportId};

/// what the small window asks the main window to do
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// the back-to-app button, a double click, Esc or the picture-in-picture key: close it and raise the main window
    Back,
    /// the close button
    Close,
    /// the play/pause button, or Space
    TogglePlay,
    /// the timeline: a place in the file, as a fraction of its length (`pb.seekBar(at(x) * dur)`)
    Seek(f32),
    /// the skip buttons: seconds, negative for back (`pb.jumpBy(±secs)`)
    Jump(f64),
    /// the mute button, or M
    ToggleMute,
    /// the full-screen button: close this window, raise the app, show the player, go full screen
    Fullscreen,
}

// the pictures the small window draws, drawn by the main window because the icon cache lives there
pub const G_BACK: usize = 0;
pub const G_CLOSE: usize = 1;
pub const G_PLAY: usize = 2;
pub const G_PAUSE: usize = 3;
pub const G_REPLAY: usize = 4;
pub const G_FORWARD: usize = 5;
pub const G_VOL_MUTE: usize = 6;
pub const G_VOL_HIGH: usize = 7;
pub const G_VOL_LOW: usize = 8;
pub const G_FULLSCREEN: usize = 9;
pub const G_COUNT: usize = 10;

/// the picture's own state, shared with the viewport's callback
pub struct Shared {
    pub playing: bool,
    pub title: String,
    /// the window's place and size, as it is now
    pub rect: Option<Rect>,
    pub cmds: Vec<Cmd>,
    /// the controls' own pictures, drawn by the main window (the icon cache lives there)
    pub glyphs: [Option<egui::TextureId>; G_COUNT],
    /// the picture's own shape (w/h), so a resize keeps it as PipWindow.qml does
    pub aspect: f32,
    /// the edge being dragged: bit mask (1 left, 2 right, 4 top, 8 bottom), the window it started from, the pointer's
    /// place on the screen when it was pressed, and the geometry asked for last (which is where the window is now)
    pub resizing: Option<(u8, Rect, egui::Pos2, Rect)>,
    /// a size and place the drag asked for (x, y, w, h), sent to the viewport by the main window: a command sent from
    /// inside the viewport's own callback is not applied, the parent's is
    pub resize_to: Option<(f32, f32, f32, f32)>,
    /// `pb.curDur()`, `pb.barTime()`, `pb.volume`, `player.muted` and `Settings.values.jump`, as the player has them
    pub dur: f64,
    pub time: f64,
    pub volume: f32,
    pub muted: bool,
    pub jump: f64,
    /// `Theme.accent`, for the timeline's fill and its knob
    pub accent: Color32,
}

pub struct Pip {
    pub open: bool,
    pub shared: Arc<Mutex<Shared>>,
}

impl Default for Pip {
    fn default() -> Self {
        Self {
            open: false,
            shared: Arc::new(Mutex::new(Shared {
                playing: false,
                title: String::new(),
                rect: None,
                cmds: Vec::new(),
                glyphs: [None; G_COUNT],
                aspect: 16.0 / 9.0,
                resizing: None,
                resize_to: None,
                dur: 0.0,
                time: 0.0,
                volume: 1.0,
                muted: false,
                jump: 10.0,
                accent: Color32::from_rgb(242, 140, 27),
            })),
        }
    }
}

/// PipWindow.qml: `minimumWidth: 200; minimumHeight: 112`
pub const MIN_W: f32 = 200.0;
pub const MIN_H: f32 = 112.0;
/// PipWindow.qml: `width: 400; height: 225`
const DEF_W: f32 = 400.0;
const DEF_H: f32 = 225.0;

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("yplayer-pip")
}

/// Playback.qml:29 `fmt(s)`: "HH:MM:SS", and the small window drops a leading "00:" (`replace(/^00:/, "")`)
fn short_time(s: f64) -> String {
    let s = if s.is_finite() && s > 0.0 { s.floor() as i64 } else { 0 };
    let full = format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60);
    full.strip_prefix("00:").map(|r| r.to_string()).unwrap_or(full)
}

impl Pip {
    /// PipWindow.qml's `place()`: where it was last, if that is still on a screen; else the bottom-right corner of the
    /// screen, 24 from the edges and 48 up for the taskbar.
    pub fn place(&self, ctx: &egui::Context) -> Rect {
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1920.0, 1080.0));
        let saved = self.shared.lock().ok().and_then(|s| s.rect);
        if let Some(r) = saved {
            let on = r.width() >= MIN_W && r.height() >= MIN_H && r.min.x + 40.0 < monitor.x && r.min.y + 40.0 < monitor.y;
            if on {
                return r;
            }
        }
        Rect::from_min_size(
            egui::pos2((monitor.x - DEF_W - 24.0).max(0.0), (monitor.y - DEF_H - 24.0 - 48.0).max(0.0)),
            egui::vec2(DEF_W, DEF_H),
        )
    }

    /// the window's place as it was last left, for Settings (`pipRect`)
    pub fn saved(&self) -> Option<Rect> {
        self.shared.lock().ok().and_then(|s| s.rect)
    }

    pub fn set_saved(&mut self, r: Option<Rect>) {
        if let Ok(mut s) = self.shared.lock() {
            s.rect = r;
        }
    }

    /// a size and place the drag asked for, taken by the main window and sent to the viewport from there
    pub fn take_resize(&mut self) -> Option<(f32, f32, f32, f32)> {
        self.shared.lock().ok().and_then(|mut s| s.resize_to.take())
    }

    /// a command put in from outside (a test hook): it goes through the same handler the small window's own
    /// buttons go through
    pub fn push(&mut self, c: Cmd) {
        if let Ok(mut s) = self.shared.lock() {
            s.cmds.push(c);
        }
    }

    /// the commands the small window left for this frame
    pub fn take(&mut self) -> Vec<Cmd> {
        let mut out = Vec::new();
        if let Ok(mut s) = self.shared.lock() {
            out.append(&mut s.cmds);
        }
        out
    }

    /// what the player has, for the controls (PipWindow.qml reads it off `pip.ctl.pb` and `pip.ctl.player`)
    #[allow(clippy::too_many_arguments)]
    pub fn set_state(&mut self, dur: f64, time: f64, volume: f32, muted: bool, jump: f64, accent: Color32) {
        if let Ok(mut s) = self.shared.lock() {
            s.dur = dur;
            s.time = time;
            s.volume = volume;
            s.muted = muted;
            s.jump = jump;
            s.accent = accent;
        }
    }

    /// draw the window this frame. `texture` is the frame the main window is showing - the same texture, so the
    /// picture is the same picture and the main window keeps playing.
    pub fn show(&mut self, ctx: &egui::Context, texture: Option<&TextureHandle>, playing: bool, title: &str, glyphs: [Option<egui::TextureId>; G_COUNT]) {
        let aspect = texture
            .map(|t| {
                let s = t.size_vec2();
                if s.y > 0.0 {
                    s.x / s.y
                } else {
                    16.0 / 9.0
                }
            })
            .unwrap_or(16.0 / 9.0);
        if !self.open {
            return;
        }
        let place = self.place(ctx);
        if let Ok(mut s) = self.shared.lock() {
            s.playing = playing;
            s.title = title.to_string();
            s.glyphs = glyphs;
            s.aspect = aspect;
            if s.rect.is_none() {
                s.rect = Some(place);
            }
        }
        let shared = self.shared.clone();
        let tex_id = texture.map(|t| t.id());
        ctx.show_viewport_deferred(
            id(),
            ViewportBuilder::default()
                .with_title(if title.is_empty() { "yPlayer".to_string() } else { title.to_string() })
                .with_decorations(false)
                .with_always_on_top()
                .with_resizable(true)
                .with_min_inner_size([MIN_W, MIN_H])
                .with_inner_size([place.width(), place.height()])
                .with_position([place.min.x, place.min.y]),
            move |ctx, _class| {
                let (playing, rect, glyphs, ar, dur, time, volume, muted, jump, accent) = match shared.lock() {
                    Ok(s) => (s.playing, s.rect, s.glyphs, s.aspect, s.dur, s.time, s.volume, s.muted, s.jump, s.accent),
                    Err(_) => return,
                };
                let mut cmds: Vec<Cmd> = Vec::new();
                let mut want: Option<(f32, f32, f32, f32)> = None;
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.fill(Color32::BLACK))
                    .show(ctx, |ui| {
                        let full = ui.max_rect();
                        // PipWindow.qml: `VideoOutput { anchors.fill: parent; fillMode: Stretch }` - the window keeps
                        // the picture's shape, so the picture fills it
                        if let Some(id) = tex_id {
                            ui.painter().image(id, full, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1920.0, 1080.0));

                        // PipWindow.qml: `MouseArea { anchors.fill: parent; hoverEnabled: true; onPressed: startSystemMove()
                        // onDoubleClicked: close + raiseMain }` - the picture is the window's drag handle and a double
                        // click goes back to the app
                        let area = ui.interact(full, egui::Id::new("pip-area"), egui::Sense::click_and_drag());
                        if area.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if area.double_clicked() {
                            cmds.push(Cmd::Back);
                        }

                        // the eight grips (#143): 7 wide bands inset 14 at the ends, 14 x 14 at the corners
                        const BAND: f32 = 7.0;
                        const CORNER: f32 = 14.0;
                        let (l, r, t, b) = (full.min.x, full.max.x, full.min.y, full.max.y);
                        let grips: [(Rect, u8); 8] = [
                            (Rect::from_min_max(egui::pos2(l + CORNER, t), egui::pos2(r - CORNER, t + BAND)), 4),
                            (Rect::from_min_max(egui::pos2(l + CORNER, b - BAND), egui::pos2(r - CORNER, b)), 8),
                            (Rect::from_min_max(egui::pos2(l, t + CORNER), egui::pos2(l + BAND, b - CORNER)), 1),
                            (Rect::from_min_max(egui::pos2(r - BAND, t + CORNER), egui::pos2(r, b - CORNER)), 2),
                            (Rect::from_min_size(full.min, egui::vec2(CORNER, CORNER)), 1 | 4),
                            (Rect::from_min_max(egui::pos2(r - CORNER, b - CORNER), full.max), 2 | 8),
                            (Rect::from_min_max(egui::pos2(r - CORNER, t), egui::pos2(r, t + CORNER)), 2 | 4),
                            (Rect::from_min_max(egui::pos2(l, b - CORNER), egui::pos2(l + CORNER, b)), 1 | 8),
                        ];
                        for (i, (gr, mask)) in grips.iter().enumerate() {
                            let resp = ui.interact(*gr, egui::Id::new(("pip-grip", i)), egui::Sense::drag());
                            if resp.hovered() {
                                ui.output_mut(|o| o.cursor_icon = cursor_for(*mask));
                            }
                            if resp.drag_started() {
                                // the pointer's place on the screen, taken from the window's own place: converting
                                // through the window wobbles once the window starts moving under the pointer
                                if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                                    let geo = rect.unwrap_or(full);
                                    let screen = egui::pos2(geo.min.x + p.x, geo.min.y + p.y);
                                    if let Ok(mut sh) = shared.lock() {
                                        sh.resizing = Some((*mask, geo, screen, geo));
                                    }
                                }
                            }
                            if resp.dragged() {
                                let p = ctx.input(|i| i.pointer.interact_pos());
                                let st = shared.lock().ok().and_then(|sh| sh.resizing);
                                if let (Some(p), Some((m, start, from, geo))) = (p, st) {
                                    let cur = egui::pos2(geo.min.x + p.x, geo.min.y + p.y);
                                    let (dx, dy) = (cur.x - from.x, cur.y - from.y);
                                    // PipWindow.qml's dragResize(): how much wider, averaged over the dragged sides
                                    let mut grow = 0.0f32;
                                    let mut n = 0.0f32;
                                    if m & 2 != 0 {
                                        grow += dx;
                                        n += 1.0;
                                    }
                                    if m & 1 != 0 {
                                        grow -= dx;
                                        n += 1.0;
                                    }
                                    if m & 8 != 0 {
                                        grow += dy * ar;
                                        n += 1.0;
                                    }
                                    if m & 4 != 0 {
                                        grow -= dy * ar;
                                        n += 1.0;
                                    }
                                    if n > 0.0 {
                                        grow /= n;
                                        let mut w = (start.width() + grow).max(MIN_W).min(monitor.x - 16.0).min((monitor.y - 16.0) * ar);
                                        let h = (w / ar).round().max(MIN_H);
                                        w = w.round();
                                        let mut nx = if m & 1 != 0 {
                                            start.max.x - w
                                        } else if m & 2 != 0 {
                                            start.min.x
                                        } else {
                                            start.min.x + (start.width() - w) / 2.0
                                        };
                                        let mut ny = if m & 4 != 0 {
                                            start.max.y - h
                                        } else if m & 8 != 0 {
                                            start.min.y
                                        } else {
                                            start.min.y + (start.height() - h) / 2.0
                                        };
                                        nx = nx.max(0.0).min((monitor.x - w).max(0.0));
                                        ny = ny.max(0.0).min((monitor.y - h).max(0.0));
                                        let geo2 = Rect::from_min_size(egui::pos2(nx, ny), egui::vec2(w, h));
                                        if let Ok(mut sh) = shared.lock() {
                                            sh.resizing = Some((m, start, from, geo2));
                                            sh.resize_to = Some((nx, ny, w, h));
                                        }
                                        want = Some((nx, ny, w, h));
                                    }
                                }
                            }
                            if resp.drag_stopped() {
                                if let Ok(mut sh) = shared.lock() {
                                    if let Some((_, _, _, geo)) = sh.resizing {
                                        sh.rect = Some(geo);
                                    }
                                    sh.resizing = None;
                                }
                            }
                        }

                        // #143: which of the controls fit. `line: dur > 0 && width >= 300 && height >= 150`,
                        // `time: line && width >= 380`, `skips: dur > 0 && width >= 240` - the time goes first, then
                        // the timeline, then the skip buttons
                        let w = full.width();
                        let h = full.height();
                        let line = dur > 0.0 && w >= 300.0 && h >= 150.0;
                        let time_on = line && w >= 380.0;
                        let skips = dur > 0.0 && w >= 240.0;

                        // `opacity: hov.hovered || seek.dragging || pip.showUi ? 1 : 0` over 150 ms: the whole block of
                        // controls fades with the mouse
                        let over = ui.rect_contains_pointer(full);
                        let fade = ctx.animate_bool_with_time(egui::Id::new("pip-controls"), over, 0.15);
                        ui.set_opacity(fade);

                        // the two shades: `Rectangle { height: Math.min(64, parent.height / 2); gradient: "#b0000000" ->
                        // "#00000000" }` above, and the same the other way round below (`min(line ? 104 : 72, h / 2)`)
                        let top_h = 64.0f32.min(h / 2.0);
                        shade(ui, Rect::from_min_max(egui::pos2(l, t), egui::pos2(r, t + top_h)), 0xb0, true);
                        let bot_h = (if line { 104.0f32 } else { 72.0 }).min(h / 2.0);
                        shade(ui, Rect::from_min_max(egui::pos2(l, b - bot_h), egui::pos2(r, b)), 0xd0, false);

                        // `component Btn: IconButton { width: 32; height: 32; iconSize: 19; iconColor: "#ffffff";
                        // color: hovered ? "#38ffffff" : "transparent" }`
                        let btn = |ui: &mut egui::Ui, rect: Rect, id: &str, glyph: usize| -> (bool, bool) {
                            let resp = ui.interact(rect, egui::Id::new(id), egui::Sense::click());
                            let hov = resp.hovered();
                            if hov {
                                ui.painter().rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(255, 255, 255, 0x38));
                            }
                            if let Some(g) = glyphs[glyph] {
                                let ir = Rect::from_center_size(rect.center(), egui::vec2(19.0, 19.0));
                                ui.painter().image(g, ir, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            (resp.clicked(), hov)
                        };

                        let mut hot = false;
                        // top: back to the app (left, 8 in) and close (right, 8 in)
                        let (back, hb) = btn(ui, Rect::from_min_size(egui::pos2(l + 8.0, t + 8.0), egui::vec2(32.0, 32.0)), "pip-back", G_BACK);
                        let (close, hc) = btn(ui, Rect::from_min_size(egui::pos2(r - 8.0 - 32.0, t + 8.0), egui::vec2(32.0, 32.0)), "pip-close", G_CLOSE);
                        hot |= hb || hc;
                        if back {
                            cmds.push(Cmd::Back);
                        }
                        if close {
                            cmds.push(Cmd::Close);
                        }

                        // the row: `anchors { left: 8; right: 8; bottom: 7 } height: 32`
                        let row = Rect::from_min_max(egui::pos2(l + 8.0, b - 7.0 - 32.0), egui::pos2(r - 8.0, b - 7.0));
                        let mid_w = if skips { 96.0 } else { 32.0 };
                        let sound_w = 64.0;
                        let mid_x = if time_on { row.min.x } else { row.min.x + (row.width() - mid_w - sound_w) / 2.0 };

                        // the timeline: `anchors { left: 14; right: 14; bottom: row.top } height: 20`
                        let tl = Rect::from_min_max(egui::pos2(l + 14.0, row.min.y - 20.0), egui::pos2(r - 14.0, row.min.y));
                        let seek = ui.interact(tl, egui::Id::new("pip-seek"), egui::Sense::click_and_drag());
                        let drag = seek.dragged() || seek.drag_started();
                        let mut frac = if dur > 0.0 { (time / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
                        if drag {
                            if let Some(p) = seek.interact_pointer_pos() {
                                frac = ((p.x - tl.min.x) / tl.width()).clamp(0.0, 1.0);
                            }
                        }
                        if line {
                            let over = seek.hovered() || drag;
                            let th = if over { 6.0 } else { 4.0 };
                            let track = Rect::from_center_size(tl.center(), egui::vec2(tl.width(), th));
                            ui.painter().rect_filled(track, 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 0x59));
                            let fill = Rect::from_min_size(track.min, egui::vec2(track.width() * frac, th));
                            ui.painter().rect_filled(fill, 2.0, accent);
                            if over {
                                ui.painter().circle_filled(egui::pos2(tl.min.x + tl.width() * frac, tl.center().y), 6.0, accent);
                            }
                        }
                        hot |= seek.hovered();
                        if seek.drag_stopped() || (seek.clicked() && !drag) {
                            cmds.push(Cmd::Seek(frac));
                        }

                        // `Row { id: mid; x: ui.time ? 0 : (parent.width - width - sound.width) / 2 }`
                        let mut x = mid_x;
                        if skips {
                            let (b1, h1) = btn(ui, Rect::from_min_size(egui::pos2(x, row.min.y), egui::vec2(32.0, 32.0)), "pip-back-s", G_REPLAY);
                            hot |= h1;
                            if b1 {
                                cmds.push(Cmd::Jump(-jump));
                            }
                            x += 32.0;
                        }
                        let (pb1, hp1) = btn(ui, Rect::from_min_size(egui::pos2(x, row.min.y), egui::vec2(32.0, 32.0)), "pip-play", if playing { G_PAUSE } else { G_PLAY });
                        hot |= hp1;
                        if pb1 {
                            cmds.push(Cmd::TogglePlay);
                        }
                        x += 32.0;
                        if skips {
                            let (b2, h2) = btn(ui, Rect::from_min_size(egui::pos2(x, row.min.y), egui::vec2(32.0, 32.0)), "pip-fwd", G_FORWARD);
                            hot |= h2;
                            if b2 {
                                cmds.push(Cmd::Jump(jump));
                            }
                            x += 32.0;
                        }

                        // `T { visible: ui.time; anchors { left: mid.right; leftMargin: 8 } }` - "m:ss / m:ss"
                        if time_on {
                            let shown = if drag { (frac as f64 * dur) } else { time };
                            let text = format!("{} / {}", short_time(shown), short_time(dur));
                            ui.painter().text(
                                egui::pos2(mid_x + mid_w + 8.0, row.center().y),
                                egui::Align2::LEFT_CENTER,
                                text,
                                egui::FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                        }

                        // `Row { id: sound; x: ui.time ? parent.width - width : mid.x + mid.width }`
                        let sx = if time_on { row.max.x - sound_w } else { mid_x + mid_w };
                        let vol_glyph = if muted || volume == 0.0 { G_VOL_MUTE } else if volume > 0.5 { G_VOL_HIGH } else { G_VOL_LOW };
                        let (m1, hm) = btn(ui, Rect::from_min_size(egui::pos2(sx, row.min.y), egui::vec2(32.0, 32.0)), "pip-mute", vol_glyph);
                        let (m2, hf) = btn(ui, Rect::from_min_size(egui::pos2(sx + 32.0, row.min.y), egui::vec2(32.0, 32.0)), "pip-fs", G_FULLSCREEN);
                        hot |= hm || hf;
                        if m1 {
                            cmds.push(Cmd::ToggleMute);
                        }
                        if m2 {
                            cmds.push(Cmd::Fullscreen);
                        }

                        ui.set_opacity(1.0);
                        let _ = hot;
                    });

                // the keys while this window has the focus (`Keys.onPressed`): the picture-in-picture key or Esc goes
                // back to the app, Space plays and pauses, M mutes, the arrows jump as the app's own keys do
                let (esc, pipkey, space, m, left, right) = ctx.input(|i| {
                    (
                        i.key_pressed(egui::Key::Escape),
                        i.key_pressed(egui::Key::I),
                        i.key_pressed(egui::Key::Space),
                        i.key_pressed(egui::Key::M),
                        i.key_pressed(egui::Key::ArrowLeft),
                        i.key_pressed(egui::Key::ArrowRight),
                    )
                });
                if esc || pipkey {
                    cmds.push(Cmd::Back);
                } else if space {
                    cmds.push(Cmd::TogglePlay);
                } else if m {
                    cmds.push(Cmd::ToggleMute);
                } else if left {
                    cmds.push(Cmd::Jump(-jump));
                } else if right {
                    cmds.push(Cmd::Jump(jump));
                }

                // the window's own place, read back each frame so it is remembered where it was left
                if shared.lock().map(|s| s.resizing.is_none()).unwrap_or(false) {
                    if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
                        if let Ok(mut s) = shared.lock() {
                            s.rect = Some(r);
                        }
                    }
                }
                if ctx.input(|i| i.viewport().close_requested()) {
                    if let Ok(mut s) = shared.lock() {
                        s.cmds.push(Cmd::Close);
                    }
                }
                if let Ok(mut s) = shared.lock() {
                    s.cmds.append(&mut cmds);
                }
                // one step, from here and from the main window: the viewport's own command is the one the backend
                // applies while the drag is running
                if let Some((x, y, w, h)) = want {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
                }
            },
        );
    }
}

/// a one-way shade over the picture: `alpha` at the edge nearest the picture's middle, nothing at the other edge
fn shade(ui: &mut egui::Ui, rect: Rect, alpha: u8, at_top: bool) {
    use egui::epaint::{Vertex, WHITE_UV};
    let strong = Color32::from_rgba_unmultiplied(0, 0, 0, alpha);
    let clear = Color32::TRANSPARENT;
    let (a, b) = if at_top { (strong, clear) } else { (clear, strong) };
    let mut mesh = egui::Mesh::default();
    mesh.vertices.push(Vertex { pos: rect.left_top(), uv: WHITE_UV, color: a });
    mesh.vertices.push(Vertex { pos: rect.right_top(), uv: WHITE_UV, color: a });
    mesh.vertices.push(Vertex { pos: rect.right_bottom(), uv: WHITE_UV, color: b });
    mesh.vertices.push(Vertex { pos: rect.left_bottom(), uv: WHITE_UV, color: b });
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn cursor_for(mask: u8) -> egui::CursorIcon {
    match mask {
        1 | 2 => egui::CursorIcon::ResizeHorizontal,
        4 | 8 => egui::CursorIcon::ResizeVertical,
        5 | 10 => egui::CursorIcon::ResizeNwSe,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}
