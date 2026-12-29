// PlayerView.qml - the picture on the stage. (Chunk 2, first part: the video surface only; the control
// bar, the seek bar and the panels come next.)
use egui::{pos2, vec2, Color32, Rect, Ui};

use crate::icon::{self, IconCache};
use crate::theme::Theme;
use crate::ui::stage::Stage;
use crate::vlc_player::VlcPlayer;

/// PlayerView.qml mouseAction(a): the action the right or middle button asks for, as the key action that does the
/// same thing (so it goes through the same path a key does).
fn mouse_action_of(a: &str) -> Option<&'static str> {
    match a {
        "fullscreen" => Some("fullscreen"),
        "play" => Some("playPause"),
        "stop" => Some("stop"),
        "mute" => Some("mute"),
        "quit" => Some("quit"),
        _ => None,
    }
}

/// Draws the picture the player has, letterboxed on the stage, and takes the next frame.
pub fn show(
    ui: &Ui,
    player: &mut VlcPlayer,
    texture: &mut Option<egui::TextureHandle>,
    theme: &Theme,
    rect: Rect,
    icons: &mut IconCache,
    volume: &mut f32,
    muted: &mut bool,
    stage_state: &mut Stage,
    settings: &crate::settings::Settings,
    cues: &[crate::subtitles::Cue],
    sub_delay: f64,
    sub_speed: f64,
    sub_dur: f64,
    right_click: &mut Option<egui::Pos2>,
    mouse_action: &mut Option<&'static str>,
    hdr: &str,
    // PlayerView.qml `#idle` .np-cover: the song's cover, when the item is audio and has one (and no lyrics show);
    // `cover_pct` is Settings → Music player → Cover size, percent of the shorter side (40 by default)
    idle_art: Option<&str>,
    cover_pct: f32,
    thumbs: &mut crate::ui::thumbs::Thumbs,
    // PlayerView.qml `audio` (the item is a song) and `lyricsOn` (the lyrics screen covers the player)
    audio: bool,
    lyrics_on: bool,
    // `abColors`: the cover's two colours (library.cpp coverColors) for the gradient, when there is a cover
    ab_colors: Option<(Color32, Color32)>,
    // `ctl.quick.open`: a press on the picture with the quick settings open only closes them (#98)
    quick_open: &mut bool,
    // PlayerView.qml:165-174 (#143): while picture-in-picture is open this window draws no picture, and its
    // "Back to this window" button asks for it back
    pip_open: bool,
    pip_back: &mut bool,
    // where the quick panel is drawn while it is open (Main's `quick_panel_rect`): a press inside it belongs to the
    // panel, which in the reference is a popup over the picture, so it must not close it
    quick_rect: egui::Rect,
    // Playback.qml #46 `pb.fast` (the hold at 2x) and `pb.speed`, for the 2x badge under the top edge
    fast: bool,
    speed: f64,
    // `player.stalled` (#163): a stream that waits for data shows the spinner too
    stalled: bool,
    // player/PixelCat.qml: the cat of the idle panel, and the meow its tricks ask for
    cat: &mut crate::ui::pixel_cat::PixelCat,
    // a file has been opened and its first picture has not arrived yet: the idle cat is not drawn while the stage is
    // about to hold a picture (her finding, 0.9.46 - the cat stood there for about 400 ms at every first play)
    opening: bool,
    // the live subtitle line for this moment, empty when the reader has nothing to say (livesubs.cpp, #132)
    live: &str,
) -> bool {
    // the stage: black while a picture plays, the stage colour and its floor when nothing does.
    // PlayerView.qml draws the same stage when there is no picture, and sound only (#126) is the case where pictures
    // still arrive but are not meant to be seen: this port hands libVLC a memory-video output, so the reference's
    // `:no-video` (and the `:vout=dummy` a Linux build asks for) does not stop the frames - the output is ours. The
    // picture is therefore not drawn while sound only is on, and the subtitles are, as on a picture-less file.
    let audio_only = settings.get_bool("audioOnly", false);
    let has_picture = texture.is_some() && !audio_only;
    let ab_mode = settings.get_str("audioBg", "blur");
    let ab_on = audio && ab_mode != "stage";
    ui.painter().rect_filled(rect, 0.0, if has_picture { Color32::BLACK } else { theme.stage });
    // PlayerView.qml:190-216 #audioBg (Settings → Interface → Music background): the cover blurred, a gradient of
    // its two colours, or black, all dimmed; "stage" keeps the normal stage. Hidden while the lyrics show.
    if ab_on && !lyrics_on {
        let grad = ab_mode != "black" && !(ab_mode == "blur" && idle_art.is_some());
        if grad {
            // CSS linear-gradient(135deg, …): the line runs corner to corner through the middle; without a cover the
            // reference's own dark pair (#3a3a46 → #121214)
            let (c1, c2) = ab_colors.unwrap_or((Color32::from_rgb(0x3a, 0x3a, 0x46), Color32::from_rgb(0x12, 0x12, 0x14)));
            gradient_135(ui.painter(), rect, c1, c2);
        }
        if ab_mode == "blur" {
            if let Some(art) = idle_art {
                // PlayerView.qml:214: `blurEnabled: true; blur: 1; blurMax: 64; saturation: 0.3`
                if let Some(tex) = thumbs.blurred(ui, art, rect.size(), 64.0, 0.3) {
                    crate::ui::thumbs::draw(ui, &tex, rect);
                }
            }
        }
        let dim = if ab_mode == "black" { 1.0 } else { settings.get_str("audioBgDim", "65").parse::<f32>().unwrap_or(65.0) / 100.0 };
        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha((dim.clamp(0.0, 1.0) * 255.0) as u8));
    }
    if !has_picture {
        // PlayerView.qml:51-54: the floor only while the audio background is off and the lyrics are away
        if !ab_on && !lyrics_on {
            let floor = Rect::from_min_max(pos2(rect.left(), rect.bottom() - rect.height() * 0.27), rect.max);
            ui.painter().rect_filled(floor, 0.0, theme.floor);
        }
        // PlayerView.qml:219-227: the song's cover, a square of min(width, height) * coverSize / 100 in the middle,
        // radius 8, the picture cropped to fill it (Image.PreserveAspectCrop)
        if let Some(art) = idle_art {
            let side = rect.width().min(rect.height()) * cover_pct / 100.0;
            let cover = Rect::from_center_size(rect.center(), egui::vec2(side, side));
            if let Some(tex) = thumbs.texture(ui, art) {
                crate::ui::thumbs::draw(ui, &tex, cover);
            }
            // the rounded corners: the piece each square corner has and the round one does not, in the stage colour
            for (corner, dir) in [
                (cover.left_top(), (1.0, 1.0)),
                (cover.right_top(), (-1.0, 1.0)),
                (cover.left_bottom(), (1.0, -1.0)),
                (cover.right_bottom(), (-1.0, -1.0)),
            ] {
                crate::ui::control_bar::corner_notch(ui.painter(), corner, dir, 8.0, theme.stage);
            }
        }
    }
    // PlayerView.qml:228-235: the pixel cat, `visible: !(root.audio && root.art !== "")`, clickable: a click is a
    // trick, and the meow trick plays its sound at the film's own volume (#77)
    if !opening && !(audio && idle_art.is_some()) && !lyrics_on {
        let now = ui.input(|i| i.time);
        cat.show(ui, rect, crate::ui::pixel_cat::Spot::PlayerPanel, true, now);
        if cat.take_meow() && crate::ui::pixel_cat::PixelCat::meow_sounds("meow", *muted, *volume) {
            if let Some(path) = crate::ui::pixel_cat::meow_file() {
                player.play_effect(path.to_string_lossy().as_ref(), volume.min(1.0) * 0.5);
            }
        }
    }
    // a click plays or pauses, a double click goes full screen, a held button plays at 2x (#46),
    // and the wheel sets the volume
    // Controls → Mouse: what a double click, a click and the wheel do (PlayerView.qml:282-292)
    let dbl = settings.get_str("dblclick", "fullscreen");
    let left = settings.get_str("leftClick", "play");
    let wheel_mode = settings.get_str("wheel", "volume");
    let stage = ui.interact(rect, egui::Id::new("stage"), egui::Sense::click_and_drag());
    // PlayerView.qml:262-266 (#98): `onPressed: if (root.ctl.quick.open) { root.ctl.quick.open = false;
    // skipClick = true; return; }` - a press on the picture with the quick settings open only closes them. The
    // skipClick flag swallows the whole click, so it is not a play/pause, not the right button's menu, not the
    // middle button's action and not a 2x hold; it stays set until the button comes up.
    if *quick_open
        && ui.input(|i| i.pointer.any_pressed())
        && ui.ctx().pointer_latest_pos().map_or(false, |p| rect.contains(p) && !quick_rect.contains(p))
    {
        *quick_open = false;
        stage_state.swallow_press = true;
    }
    let skip = stage_state.swallow_press;
    // PlayerView.qml:276-282: the right button opens the player's own menu (Settings -> Controls -> Mouse)
    if stage.secondary_clicked() && !skip {
        match settings.get_str("rightClick", "menu").as_str() {
            "menu" => *right_click = ui.ctx().pointer_interact_pos(),
            other => *mouse_action = mouse_action_of(other),
        }
    }
    // PlayerView.qml:280: the middle button does what Settings -> Controls -> Mouse says ("none" by default)
    if stage.middle_clicked() && !skip {
        *mouse_action = mouse_action_of(&settings.get_str("middleClick", "none"));
    }
    // PlayerView.qml's MouseArea only counts two clicks it saw itself. egui counts them across widgets, so the
    // second half of a card's double click (the click that opens the player) would land on the stage and toggle
    // full screen on the frame the player appears, which slides both bars away by design.
    // PlayerView.qml:114-121: over a disc's menu the picture takes the mouse itself - a move sends "mouse-moved" to
    // every video output, a click sends "mouse-clicked", and that click does not also toggle play/pause. The point is
    // mapped from the picture's own box to the video's pixels (Engine.qml:188-191 dvdMouse).
    let mut dvd_swallow = false;
    if player.dvd_menu_active() {
        if let Some(pos) = ui.ctx().pointer_latest_pos() {
            if rect.contains(pos) {
                let (vw, vh) = player.video_size();
                if vw > 0 && vh > 0 {
                    let fx = (((pos.x - rect.left()) / rect.width()) * vw as f32).round() as i32;
                    let fy = (((pos.y - rect.top()) / rect.height()) * vh as f32).round() as i32;
                    let click = stage.clicked() && !skip;
                    player.dvd_mouse(fx, fy, click);
                    dvd_swallow = click;
                }
            }
        }
    }
    let both_on_stage = stage_state.last_click_at.map_or(false, |t| t.elapsed() < std::time::Duration::from_millis(350));
    if stage.clicked() {
        stage_state.last_click_at = Some(std::time::Instant::now());
    }
    if stage.double_clicked() && !skip {
        if both_on_stage {
            if dbl == "fullscreen" {
                crate::window_frame::toggle_fullscreen(ui.ctx());
            } else {
                let playing = player.playing();
                if playing { player.pause() } else { player.play() }
                stage_state.clicked(playing);
            }
        }
    } else if stage.clicked() && left != "none" && !skip && !dvd_swallow {
        // a press that lasted was the 2x hold, not a click (PlayerView.qml:293, the hold timer's 450 ms)
        let held = stage_state.press_at.take().map(|at| at.elapsed() > std::time::Duration::from_millis(450)).unwrap_or(false);
        if !held {
            let playing = player.playing();
            if playing {
                player.pause()
            } else {
                player.play()
            }
            stage_state.clicked(playing);
        }
    }
    // PlayerView.qml:264 `if (skipClick) { skipClick = false; return; }` - the flag is cleared by the click it
    // swallows, and only by that. A press released off the picture leaves it set and swallows the next click,
    // which is the reference's own behaviour and is logged as such.
    if skip && (stage.clicked() || stage.secondary_clicked() || stage.middle_clicked()) {
        stage_state.swallow_press = false;
    }
    // PlayerView.qml:293-294: a 450 ms hold on the picture starts the 2x (fastStart(0)), and that press no longer
    // counts as a click; the release ends it (fastEnd())
    if stage.is_pointer_button_down_on() && !skip {
        let at = *stage_state.press_at.get_or_insert_with(|| {
            crate::log::line("stage: press");
            std::time::Instant::now()
        });
        if at.elapsed() > std::time::Duration::from_millis(450) && !stage_state.holding {
            stage_state.holding = true;
            stage_state.fast_start = true;
            crate::log::line(&format!("stage: held {} ms", at.elapsed().as_millis()));
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    } else if stage_state.holding {
        stage_state.holding = false;
        stage_state.fast_end = true;
    } else {
        stage_state.press_at = None;
    }
    if stage.hovered() {
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        if wheel.abs() > 0.5 {
            match wheel_mode.as_str() {
                "seek" => {
                    // Playback.qml:292: five seconds each way
                    let now = player.time();
                    player.seek((now + if wheel > 0.0 { 5000 } else { -5000 }).max(0));
                }
                "none" => {}
                _ => {
                    // Playback.qml:248 `volTop`: the wheel stops at the bar's top, which the boost and the ceiling set
                    let gain = settings.get_str("gain", "100").parse::<f32>().unwrap_or(100.0).max(1.0);
                    let max_out = (settings.get_str("maxVolume", "200").parse::<f32>().unwrap_or(200.0) / 100.0).clamp(0.1, 2.0);
                    let top = (max_out * 100.0 / gain).min(1.0);
                    *volume = (*volume + if wheel > 0.0 { 0.05 } else { -0.05 }).clamp(0.0, top);
                    *muted = false;
                    player.set_muted(false);
                    player.set_volume((*volume * 100.0).round() as i32);
                }
            }
        }
    }
    // Main.qml:596: autoCropOn follows Settings.values.autoCrop
    player.set_auto_crop_on(settings.get_bool("autoCrop", false));
    let mut fresh = false;
    // what the shader path needs, filled inside the frame block and used where the picture is painted
    let mut gpu: Option<(Vec<Color32>, usize, usize, crate::ui::video_shader::Params, Vec<Color32>)> = None;
    // the picture as the upscale needs it: its own pixels and its own size (PlayerView.qml:124 ShaderEffectSource)
    let mut up_src: Option<(Vec<Color32>, usize, usize)> = None;
    // the colour filters' parameters for the chain's pass 0 (difference #2): filled with the frame, used where the
    // turned picture is painted
    let mut colour_params: Option<crate::ui::video_shader::Params> = None;
    if let Some(frame) = player.frame() {
        fresh = true;
        let (w, h) = (frame.width as usize, frame.height as usize);
        // libVLC writes RV32: a 32-bit RGB word, which on a little-endian machine lands in memory as
        // B, G, R, X. egui's texture wants R, G, B, A, so the two ends are exchanged here (before this,
        // red played as blue). The fourth byte is unused by RV32; alpha is set to 255 here.
        // #154: Main.qml:603 hands the player `hdr` only while Settings -> Video's HDR to SDR is on; the reference does
        // the mapping in its video shader (videofx.frag), this port in the one place it turns a frame into a texture
        let mode = if settings.get_bool("hdrToSdr", true) { hdr } else { "" };
        // videofx.frag's main() after the HDR map: brightness, contrast and saturation (the three the quick panel's
        // Filters section carries here). The reference's sliders are 0-200 %, 0-200 % and 0-300 %, and the shader
        // divides each by 100.
        let num = |k: &str, d: f32| settings.get_str(k, &d.to_string()).parse::<f32>().unwrap_or(d);
        let (bright, contrast, sat) = (num("vf.brightness", 100.0) / 100.0, num("vf.contrast", 100.0) / 100.0, num("vf.saturate", 100.0) / 100.0);
        // videofx.frag:55-93's chain in the same order - gamma, sharpen, brightness, contrast, saturate, sepia, and the
        // film grain on top (0.8.103). QuickPanel.qml:161-170 / VideoPage.qml carry the four sliders.
        let gamma = num("vf.gamma", 1.0).clamp(0.1, 3.0);
        let sharpen = num("vf.sharpen", 0.0).clamp(0.0, 2.0);
        let sepia = num("vf.sepia", 0.0).clamp(0.0, 100.0) / 100.0;
        // videofx.frag:75-88: the hue rotation (degrees) and the grayscale flag, both set by the presets
        let hue = num("vf.hue", 0.0).to_radians();
        let gray = settings.get_bool("vf.gray", false);
        // videofx.frag:16-17: the two the Color effects group carries (QuickPanel.qml:167-168)
        let posterize = settings.get_bool("vf.posterize", false);
        let negate = settings.get_bool("vf.negate", false);
        let grain = num("vf.grain", 0.0).clamp(0.0, 10.0);
        let chain = (gamma - 1.0).abs() > 0.001 || sharpen > 0.0 || sepia > 0.0 || grain > 0.0 || hue.abs() > 1e-4 || gray
            || posterize || negate;   // PlayerView.qml:92 asks for the filter only when one of them is on
        let colour = chain || (bright - 1.0).abs() > 0.001 || (contrast - 1.0).abs() > 0.001 || (sat - 1.0).abs() > 0.001;
        // the shader samples the source texture for sharpen's four neighbours, before the HDR map: the same values
        let time = ui.input(|i| i.time) as f32;
        let rand = |p: [f32; 2]| -> f32 {
            let v = (p[0] * 12.9898 + p[1] * 78.233).sin() * 43758.5453;
            v - v.floor()
        };
        let src: Vec<[f32; 3]> = if sharpen > 0.0 {
            frame.pixels.iter().map(|p| [p.r() as f32 / 255.0, p.g() as f32 / 255.0, p.b() as f32 / 255.0]).collect()
        } else {
            Vec::new()
        };
        let at = |x: isize, y: isize| -> [f32; 3] {
            let xx = x.clamp(0, w as isize - 1) as usize;
            let yy = y.clamp(0, h as isize - 1) as usize;
            src[yy * w + xx]
        };
        // the shader path, when it is asked for, needs the picture as it came: the CPU block below consumes it
        // PlayerView.qml:44-45 (#81): with sharp upscaling on, the picture has to be here per pixel - the two passes
        // take it at its own size - so the GPU colour chain stands down for that frame rather than the upscale
        // running on an empty picture
        let upscale_on = settings.get_bool("vf.upscale", false);
        let shader_on = crate::ui::video_shader::wanted(settings.get_bool("gpuFilters", false)) && !upscale_on;
        let shader_src = if shader_on { Some(frame.pixels.clone()) } else { None };
        let params = crate::ui::video_shader::Params {
            mode: if mode == "pq" { 1 } else if mode == "hlg" { 2 } else { 0 },
            colour,
            chain,
            gamma,
            sharpen,
            bright,
            contrast,
            sat,
            hue,
            sepia,
            gray,
            posterize,
            negate,
            grain,
            time,
        };
        // difference #2 of 0.9.9: the chain carries the colour filters in its own pass 0, so `gpuFilters` and the
        // sharp upscaling no longer exclude each other - the filters colour the picture and the chain sharpens it,
        // which is the reference's order
        // no `up()` here: that is only true once video_shader has built its program, and it only builds inside its
        // own draw() - with the chain drawing, nothing would ever build it. Pass 0 tries the build itself and falls
        // back to the plain picture when it cannot.
        colour_params = if settings.get_bool("gpuFilters", false) {
            Some(params.clone())
        } else {
            None
        };
        // the chain's pass 0 colours the picture itself, so it needs the picture as it came; taken here, before the
        // per-pixel path consumes the frame's own buffer
        let raw_for_chain = if upscale_on && colour_params.is_some() { Some(frame.pixels.clone()) } else { None };
        // With the shader up and the texture already the picture's size, the per-pixel work is skipped: the shader
        // draws the same picture from the same bytes (proven identical, see video_shader.rs), so doing it twice only
        // costs time. The first frame of a new size still runs it: that is where the texture gets its size (the
        // aspect comes from it) and the frame the comparison is made on.
        let same_size = texture.as_ref().map(|t| t.size() == [w, h]).unwrap_or(false);
        let skip_cpu = shader_src.is_some() && same_size && crate::ui::video_shader::up();
        let mut pixels = Vec::with_capacity(w * h);
        if skip_cpu {
            // nothing per pixel: the shader draws the picture below
        } else if mode == "pq" || mode == "hlg" || colour {
            for (i, px) in frame.pixels.iter().enumerate() {
                let mut c = [px.r() as f32 / 255.0, px.g() as f32 / 255.0, px.b() as f32 / 255.0];
                if mode == "pq" || mode == "hlg" {
                    c = to_sdr(c, mode);
                }
                if chain {
                    if (gamma - 1.0).abs() > 0.001 {
                        for v in c.iter_mut() {
                            *v = v.max(0.0).powf(1.0 / gamma);
                        }
                    }
                    if sharpen > 0.0 {
                        // videofx.frag:59-64: c * (1 + 4k) - k * (the four neighbours), k = sharpen / 2
                        let k = sharpen / 2.0;
                        let (x, y) = ((i % w) as isize, (i / w) as isize);
                        let n = at(x, y - 1);
                        let s2 = at(x, y + 1);
                        let e = at(x + 1, y);
                        let wv = at(x - 1, y);
                        for ch in 0..3 {
                            let sum = n[ch] + s2[ch] + e[ch] + wv[ch];
                            c[ch] = (c[ch] * (1.0 + 4.0 * k) - sum * k).clamp(0.0, 1.0);
                        }
                    }
                    if (sat - 1.0).abs() <= 0.001 && (bright - 1.0).abs() <= 0.001 && (contrast - 1.0).abs() <= 0.001 {
                        // nothing between gamma and sepia to do
                    }
                }
                if posterize {
                    // videofx.frag:66: floor(c * 5) / 4, capped at 1 - the five steps, before the brightness
                    for v in c.iter_mut() {
                        *v = ((*v * 5.0).floor() / 4.0).min(1.0);
                    }
                }
                if colour {
                    for v in c.iter_mut() {
                        *v *= bright;
                    }
                    for v in c.iter_mut() {
                        *v = (*v - 0.5) * contrast + 0.5;
                    }
                    if (sat - 1.0).abs() > 0.001 {
                        // the shader's mat3, read as columns: each row adds up to 1, so a grey stays grey
                        let m = [
                            [0.213 + 0.787 * sat, 0.715 - 0.715 * sat, 0.072 - 0.072 * sat],
                            [0.213 - 0.213 * sat, 0.715 + 0.285 * sat, 0.072 - 0.072 * sat],
                            [0.213 - 0.213 * sat, 0.715 - 0.715 * sat, 0.072 + 0.928 * sat],
                        ];
                        let mut o = [0.0; 3];
                        for r in 0..3 {
                            o[r] = m[r][0] * c[0] + m[r][1] * c[1] + m[r][2] * c[2];
                        }
                        c = o;
                    }
                }
                if hue.abs() > 1e-4 {
                    // videofx.frag:75-80, the same matrix, mat3 read as columns
                    let (co, si) = (hue.cos(), hue.sin());
                    let o = [
                        (0.213 + co * 0.787 - si * 0.213) * c[0] + (0.213 - co * 0.213 + si * 0.143) * c[1] + (0.213 - co * 0.213 - si * 0.787) * c[2],
                        (0.715 - co * 0.715 - si * 0.715) * c[0] + (0.715 + co * 0.285 + si * 0.140) * c[1] + (0.715 - co * 0.715 + si * 0.715) * c[2],
                        (0.072 - co * 0.072 + si * 0.928) * c[0] + (0.072 - co * 0.072 - si * 0.283) * c[1] + (0.072 + co * 0.928 + si * 0.072) * c[2],
                    ];
                    c = o;
                }
                if sepia > 0.0 {
                    // videofx.frag:81-87: the Filter Effects sepia matrix, mat3 read as columns
                    let a = 1.0 - sepia;
                    let o = [
                        (0.393 + 0.607 * a) * c[0] + (0.769 - 0.769 * a) * c[1] + (0.189 - 0.189 * a) * c[2],
                        (0.349 - 0.349 * a) * c[0] + (0.686 + 0.314 * a) * c[1] + (0.168 - 0.168 * a) * c[2],
                        (0.272 - 0.272 * a) * c[0] + (0.534 - 0.534 * a) * c[1] + (0.131 + 0.869 * a) * c[2],
                    ];
                    c = o;
                }
                if gray {
                    // videofx.frag:88: the luma of the Filter Effects spec
                    let y = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
                    c = [y, y, y];
                }
                if negate {
                    // videofx.frag:88: after the grayscale, before the film grain
                    for v in c.iter_mut() {
                        *v = 1.0 - *v;
                    }
                }
                if grain > 0.0 {
                    // videofx.frag:89-92: an overlay of moving noise, one sample per two pixels, grain/10 * 0.35
                    let (x, y) = ((i % w) as f32, (i / w) as f32);
                    let n = rand([(x / 2.0).floor() + time * 61.0, (y / 2.0).floor() + time * 37.0]);
                    let k = grain / 10.0 * 0.35;
                    for ch in 0..3 {
                        let v = c[ch];
                        let o = if v < 0.5 { 2.0 * v * n } else { 1.0 - 2.0 * (1.0 - v) * (1.0 - n) };
                        c[ch] = v + (o - v) * k;
                    }
                }
                let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels.push(Color32::from_rgb(q(c[0]), q(c[1]), q(c[2])));
            }
        } else {
            // the picture moves into the texture instead of being copied into it: with nothing to change per pixel,
            // the frame's own buffer is what egui uploads (her finding, 2026-12-23)
            pixels = frame.pixels;
        }
        if skip_cpu {
            if let Some(src) = shader_src {
                gpu = Some((src, w, h, params.clone(), Vec::new()));
            }
        } else {
            let image = egui::ColorImage::new([w, h], pixels);
            if let Some(src) = shader_src {
                gpu = Some((src, w, h, params.clone(), image.pixels.clone()));
            }
            // Main.qml:1228 `Sharp upscaling` (vf.upscale) used to be a NEAREST sampler here, which only made the
            // pixels square: the reference's own chain (Catmull-Rom then RCAS) is drawn below, and the texture is
            // the linear one it always was
            let sharp = settings.get_bool("vf.upscale", false);
            let opts = egui::TextureOptions::LINEAR;
            // the filter the texture actually got, written once each time it changes, so a frame and the log can be
            // read together (the row itself is in the settings window and the queue panel's menu)
            static LAST_SHARP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
            if LAST_SHARP.swap(i32::from(sharp), std::sync::atomic::Ordering::Relaxed) != i32::from(sharp) {
                crate::log::line(&format!(
                    "picture: texture LINEAR - sharp upscaling {} (Catmull-Rom then RCAS, when the picture is lifted by more than 5%)",
                    if sharp { "on" } else { "off" }
                ));
            }
            if upscale_on {
                // the chain colours the picture itself in pass 0 when the filters are on, so it must be given the
                // picture as it came, not the per-pixel path's already-coloured copy (which would colour it twice)
                let for_chain = raw_for_chain.clone().unwrap_or_else(|| image.pixels.clone());
                up_src = Some((for_chain, w, h));
            }
            match texture {
                Some(tex) => tex.set(image, opts),
                None => *texture = Some(ui.ctx().load_texture("video", image, opts)),
            }
        }
    }
    let target;
    if let Some(tex) = texture.as_ref().filter(|_| !audio_only && !pip_open) {
        // PlayerView.qml:56-78 (the stage's box): the picture in its real shape, fitted, filled (cropped) or
        // stretched (Video -> Aspect ratio). `full` is the picture's own size, `cw`/`ch` the part of it that is shown,
        // taken from the crop: your own Video -> Crop first, else the black bars the port found (#137).
        let full = tex.size_vec2();
        // PlayerView.qml:64-72: your own crop (Video -> Crop) or else the black bars Vela found (#137,
        // Settings -> Video). The bars are in the picture's pixels - this port's frame is the picture, so sx is 1.
        // PlayerView.qml:66-72: your own crop (Video -> Crop) comes first; the black bars are only used when it is
        // empty - `ownSet || !autoCrop ? ownCrop : autoCrop()`
        let num = |k: &str| -> i32 { settings.get_str(k, "0").parse().unwrap_or(0) };
        let own = (num("vf.crop.t"), num("vf.crop.b"), num("vf.crop.l"), num("vf.crop.r"));
        let own_set = own != (0, 0, 0, 0);
        let crop = if own_set || !settings.get_bool("autoCrop", false) { own } else { player.auto_crop() };
        let (ct, cb, cl, cr) = (crop.0 as f32, crop.1 as f32, crop.2 as f32, crop.3 as f32);
        let sx = 1.0;
        let cw = (full.x - (cl + cr) * sx).max(1.0);
        let ch = (full.y - ct - cb).max(1.0);
        let ar = cw / ch;
        let mode = settings.get_str("aspect", "");
        let wide = rect.width() / rect.height() > ar;
        let (bw, bh) = if mode == "stretch" {
            (rect.width(), rect.height())
        } else if wide != (mode == "fill") {
            (rect.height() * ar, rect.height())
        } else {
            (rect.width(), rect.width() / ar)
        };
        // the box the visible part fills, centred on the stage; the picture is that box times the whole picture over
        // the visible part, and the stage clips what a filled picture pushes out of it (PlayerView.qml's clip: true)
        let bx = Rect::from_center_size(rect.center(), vec2(bw, bh));
        // PlayerView.qml:76-78: the picture is the box times the whole picture over the visible part, moved out by
        // the crop on the left and the top
        target = Rect::from_min_size(
            pos2(bx.left() - cl * sx * bx.width() / cw, bx.top() - ct * bx.height() / ch),
            vec2(bx.width() * full.x / cw, bx.height() * full.y / ch),
        );
        // PlayerView.qml:71-78: the box carries `rotation: vf.rotate` and `transform: Scale { xScale: zoom *
        // (mirror ? -1 : 1); yScale: zoom }`, both about the box's centre. A rotated picture overflows the box and the
        // stage clips it, as the reference does - the box itself keeps the aspect ratio's shape.
        let rotate: f32 = settings.get_str("vf.rotate", "0").parse().unwrap_or(0.0);
        let zoom: f32 = settings.get_str("vf.zoom", "1").parse::<f32>().unwrap_or(1.0).max(0.05);
        let mirror = settings.get_bool("vf.mirror", false);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if rotate == 0.0 && (zoom - 1.0).abs() < 0.001 && !mirror {
            // with the shader asked for, the same arithmetic runs on the GPU over the same rectangle, and the CPU
            // result underneath is left as the fallback and as the comparison (YPLAYER_SHADER=1, off by default)
            let on_gpu = match &gpu {
                Some((src, gw, gh, params, cpu)) => crate::ui::video_shader::draw(ui, target, src, *gw, *gh, params.clone(), cpu.clone()),
                None => false,
            };
            let drawn_up = on_gpu
                || match up_src.as_ref() {
                    Some((src, uw, uh))
                        if crate::ui::upscale::wanted(true, target.width(), ui.ctx().pixels_per_point(), *uw) =>
                    {
                        crate::ui::upscale::draw(ui, target, src, *uw, *uh, colour_params.clone())
                    }
                    _ => false,
                };
            if !drawn_up {
                ui.painter().with_clip_rect(rect).image(tex.id(), target, uv, Color32::WHITE);
            }
        } else {
            let c = bx.center();
            let (sin, cos) = rotate.to_radians().sin_cos();
            let place = |p: egui::Pos2| -> egui::Pos2 {
                let mut v = p - c;
                v.x *= zoom * if mirror { -1.0 } else { 1.0 };
                v.y *= zoom;
                // (y grows downwards, so this turns clockwise for a positive angle, as Qt's `rotation` does)
                c + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
            };
            let corners = [target.left_top(), target.right_top(), target.right_bottom(), target.left_bottom()];
            let placed = corners.map(place);
            // 0.9.45: the sharp upscaling on a turned picture is written (upscale::draw_quad) but not switched on: the
            // third pass draws nothing at all in this environment - measured with a solid red fragment shader, where
            // the red never appeared - so the draw call is not rasterising, not the sampling. See docs/differences.md.
            let up_drawn = match up_src.as_ref() {
                Some((src, uw, uh))
                    if crate::ui::upscale::wanted(true, target.width(), ui.ctx().pixels_per_point(), *uw) =>
                {
                    crate::ui::upscale::draw_quad(ui, placed, src, *uw, *uh, colour_params.clone())
                }
                _ => false,
            };
            if !up_drawn {
                let uvs = [uv.left_top(), uv.right_top(), uv.right_bottom(), uv.left_bottom()];
                let mut mesh = egui::Mesh::with_texture(tex.id());
                for (p, t) in placed.iter().zip(uvs.iter()) {
                    mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv: *t, color: Color32::WHITE });
                }
                mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                ui.painter().with_clip_rect(rect).add(egui::Shape::mesh(mesh));
            }
        }
    }
    // PlayerView.qml:165-174 (#143): while picture-in-picture is open only that window draws the video. This one
    // goes black with the reference's own column - "Playing in picture-in-picture", then the way back.
    if pip_open && !audio_only {
        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
        let line = crate::i18n::tr("Playing in picture-in-picture");
        let label = crate::i18n::tr("Back to this window");
        let bw = crate::ui::layout::measure(ui, label, 13.0) + 32.0;
        // the line's own height is the 15px font's; t::t draws it (and reverses an Arabic line into its reading order)
        let (gh, gap, bh) = (18.0, 14.0, 32.0);
        let top = rect.center().y - (gh + gap + bh) / 2.0;
        crate::controls::t::t(ui.painter(), pos2(rect.center().x, top + gh / 2.0), egui::Align2::CENTER_CENTER, line, 15.0, Color32::WHITE);
        let brect = Rect::from_min_size(pos2(rect.center().x - bw / 2.0, top + gh + gap), vec2(bw, bh));
        if crate::controls::button::button_at(ui, theme, brect, label, false, true) {
            *pip_back = true;
        }
    }
    // livesubs.cpp (#132): what the reader has for this moment, drawn exactly where a subtitle goes
    if !live.is_empty() {
        draw_subtitles(ui, settings, rect, &[live.to_string()]);
    }
    // SubtitleView.qml: the cue of this moment at the bottom of the picture, in the settings' own style
    if !cues.is_empty() {
        let at = player.time() as f64 / 1000.0;
        if let Some(lines) = crate::subtitles::lines_at(cues, at, sub_delay, sub_dur, sub_speed) {
            // SubtitleView.qml:297 `anchors.fill: parent`: the lines sit at the bottom of the stage, not of the
            // picture's box, so a letterboxed or filled picture does not move them (before the aspect modes this
            // port anchored them to the picture)
            draw_subtitles(ui, settings, rect, &lines);
        }
    }
    // PlayerView.qml:328-337 #fastBadge: while the play key is held at 2x, a pill at the top of the picture with
    // `max(2, speed) + "×"` and the fast glyph. The reference fades it in over 150ms and slides it from 12 to 18; here
    // it is drawn only while it is on, which is the state the animation ends in.
    if fast {
        let label = format!("{}×", (speed.max(2.0)) as i64);
        let w = crate::ui::layout::measure(ui, &label, 15.0) + 6.0 + 18.0;
        let pill = Rect::from_center_size(pos2(rect.center().x, rect.top() + 18.0 + 16.0), vec2(w + 28.0, 32.0));
        ui.painter().rect_filled(pill, 16.0, Color32::from_rgba_unmultiplied(0, 0, 0, 0xaa));
        let mut row = crate::ui::layout::Dir::leading(pill.left() + 14.0, pill.right() - 14.0, 6.0);
        let text_cell = row.take(crate::ui::layout::measure(ui, &label, 15.0), 32.0, pill.center().y);
        crate::controls::t::t(ui.painter(), text_cell.center(), egui::Align2::CENTER_CENTER, &label, 15.0, Color32::WHITE);
        let icon_cell = row.take(18.0, 18.0, pill.center().y);
        if let Some(tex) = icons.icon_filled(ui.ctx(), "fast", Color32::WHITE, 18.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_center_size(icon_cell.center(), vec2(18.0, 18.0)));
        }
    }
    // the play/pause flash: a disc with the icon, gone in under half a second
    if let Some((playing, strength)) = stage_state.flash() {
        let disc = Rect::from_center_size(rect.center(), vec2(84.0, 84.0));
        let alpha = (strength * 190.0) as u8;
        ui.painter().rect_filled(disc, 42.0, Color32::from_rgba_unmultiplied(0, 0, 0, alpha));
        let glyph = if playing { "pause_fill" } else { "play_fill" };
        // PlayerView.qml:308: the flash draws the filled pair too (26 in the reference, 34 here on the disc)
        if let Some(tex) = icons.icon_filled(ui.ctx(), glyph, Color32::from_white_alpha((strength * 255.0) as u8), 34.0) {
            icon::draw(ui.painter(), tex, Rect::from_center_size(disc.center(), vec2(34.0, 34.0)));
        }
    }
    // the spinner while libVLC opens or buffers (player.loading), and for a stream that waits for data (#163).
    // PlayerView.qml:317-328: a 44px circle with a 3px border in #22ffffff, and an accent quarter-arc (3 wide, radius
    // 20.5) that turns once in 800 ms.
    let state = player.state();
    if state == 1 || state == 2 || stalled {
        let t = ui.input(|i| i.time) as f64;
        let centre = rect.center();
        let r = 20.5;
        ui.painter().circle_stroke(centre, r, egui::Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 0x22)));
        let turn = (t / 0.8 * std::f64::consts::TAU) as f32;
        let start = -std::f32::consts::FRAC_PI_2 + turn;
        let mut points = Vec::new();
        for i in 0..=16 {
            let a = start + (i as f32 / 16.0) * std::f32::consts::FRAC_PI_2;
            points.push(egui::pos2(centre.x + r * a.cos(), centre.y + r * a.sin()));
        }
        for w in points.windows(2) {
            ui.painter().line_segment([w[0], w[1]], egui::Stroke::new(3.0_f32, theme.accent));
        }
    }
    let _ = icons;
    fresh
}

/// SubtitleView.qml: each line in its own box, centred, 6% up from the bottom, with the outline and the shadow.
fn draw_subtitles(ui: &Ui, settings: &crate::settings::Settings, rect: Rect, lines: &[String]) {
    let size = settings.get_str("subSize", "100").parse::<f32>().unwrap_or(100.0);
    let px = (size / 100.0) * (rect.width() * 0.026).clamp(16.0, 40.0);
    let color = crate::theme::parse_hex(&settings.get_str("subColor", "#ffffff")).unwrap_or(Color32::WHITE);
    let outline = crate::theme::parse_hex(&settings.get_str("subOutline", "#0c0c0c")).unwrap_or(Color32::BLACK);
    let bg_alpha = (settings.get_str("subBg", "60").parse::<f32>().unwrap_or(60.0) / 100.0).clamp(0.0, 1.0);
    let shadow = settings.get_bool("subShadow", false);
    // SubtitleView.qml:41: `font.family: Settings.values.subFont || "Segoe UI"` - the chosen face when this port can
    // load it, the interface's own proportional face otherwise
    let family_name = settings.get_str("subFont", "Segoe UI");
    crate::theme::ensure_subtitle_font(ui.ctx(), &family_name);
    let font = if crate::theme::subtitle_family_ready(ui.ctx()) {
        egui::FontId::new(px, egui::FontFamily::Name("sub".into()))
    } else {
        egui::FontId::proportional(px)
    };
    // Arabic subtitles join and order their letters like the interface does (src/shape.rs); a Latin line comes back
    // unchanged, so the same path draws both
    let logical: Vec<String> = lines.to_vec();
    let shaped: Vec<String> = lines.iter().map(|l| crate::shape::shape(l).into_owned()).collect();
    let lines: &[String] = &shaped;
    let max_w = rect.width() * 0.9 - 20.0;
    // one layout per colour: egui paints a galley in the colour it was laid out with and ignores the colour the
    // paint call is given, so laying it out once in white drew the outline and the shadow white too, which
    // thickened every letter by two pixels (this is what made the subtitles look bold)
    let galleys: Vec<_> = lines.iter().map(|l| ui.painter().layout(l.clone(), font.clone(), color, max_w)).collect();
    let outline_galleys: Vec<_> = lines.iter().map(|l| ui.painter().layout(l.clone(), font.clone(), outline, max_w)).collect();
    let shadow_galleys: Vec<_> = lines.iter().map(|l| ui.painter().layout(l.clone(), font.clone(), Color32::BLACK, max_w)).collect();
    let line_h: f32 = galleys.iter().map(|g| g.size().y * 1.5).sum();
    let mut y = rect.bottom() - rect.height() * 0.06 - line_h;
    for (i, galley) in galleys.iter().enumerate() {
        let w = galley.size().x;
        let h = galley.size().y;
        let box_rect = Rect::from_center_size(pos2(rect.center().x, y + h * 1.5 / 2.0), vec2(w + 20.0, h + 4.0));
        ui.painter().rect_filled(box_rect, 4.0, Color32::from_rgba_unmultiplied(0, 0, 0, (bg_alpha * 255.0) as u8));
        // on whole pixels: the outline is the glyph drawn 8 times at a 1px offset, and a fractional origin makes
        // each of those copies land between pixels, which both thickens the outline and smears the fill
        let text_pos = pos2((rect.center().x - w / 2.0).round(), (y + h * 0.25).round());
        // Qt's Text.Outline is one pixel each way (Text.Outline in SubtitleView.qml); px/16 made it nearly two
        let step = 1.0;
        if shadow {
            // #107: the line again, black, with the same 1px outline, a little down and to the right, at 0.85
            let off = px * 0.07;
            let mut shadow_painter = ui.painter().clone();
            shadow_painter.set_opacity(0.85);
            let sh = &shadow_galleys[i];
            for (dx, dy) in [(-step, 0.0), (step, 0.0), (0.0, -step), (0.0, step), (-step, -step), (step, -step), (-step, step), (step, step)] {
                shadow_painter.galley(text_pos + vec2(off + dx, off + dy), sh.clone(), Color32::BLACK);
            }
            shadow_painter.galley(text_pos + vec2(off, off), sh.clone(), Color32::BLACK);
        }
        // the outline: the line in its outline colour all around, then the line itself on top (Qt's Text.Outline)
        for (dx, dy) in [(-step, 0.0), (step, 0.0), (0.0, -step), (0.0, step), (-step, -step), (step, -step), (-step, step), (step, step)] {
            ui.painter().galley(text_pos + vec2(dx, dy), outline_galleys[i].clone(), outline);
        }
        ui.painter().galley(text_pos, galley.clone(), color);
        // the harakat of a subtitle line, each over its own letter (a Qur'anic line is full of them)
        crate::controls::t::galley_marks(ui.painter(), text_pos, galley, &logical[i], px, color);
        y += h * 1.5;
    }
}

/// videofx.frag's pqToNits() (#154): the PQ (SMPTE 2084) curve, from the coded value to light in nits
fn pq_to_nits(e: [f32; 3]) -> [f32; 3] {
    const M1: f32 = 0.1593017578125;
    const M2: f32 = 78.84375;
    const C1: f32 = 0.8359375;
    const C2: f32 = 18.8515625;
    const C3: f32 = 18.6875;
    let mut out = [0.0; 3];
    for i in 0..3 {
        let p = e[i].max(0.0).powf(1.0 / M2);
        out[i] = 10000.0 * ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1);
    }
    out
}

/// videofx.frag's hlgToNits(): the HLG (BT.2100) curve, on a 1000-nit display with the system gamma of 1.2
fn hlg_to_nits(e: [f32; 3]) -> [f32; 3] {
    const A: f32 = 0.17883277;
    const B: f32 = 0.28466892;
    const C: f32 = 0.55991073;
    let mut s = [0.0; 3];
    for i in 0..3 {
        let lo = e[i] * e[i] / 3.0;
        let hi = (((e[i] - C) / A).exp() + B) / 12.0;
        s[i] = if e[i] >= 0.5 { hi } else { lo };
    }
    let y = 0.2627 * s[0] + 0.6780 * s[1] + 0.0593 * s[2];
    let k = 1000.0 * y.max(1e-6).powf(0.2);
    [s[0] * k, s[1] * k, s[2] * k]
}

/// videofx.frag's toSdr() (#154), done on the CPU: light in nits, SDR white at 203 nits, an extended Reinhard curve
/// that rolls the highlights off to about 1000 nits, BT.2020 to BT.709, then the sRGB curve of an ordinary screen.
fn to_sdr(e: [f32; 3], mode: &str) -> [f32; 3] {
    let n = if mode == "hlg" { hlg_to_nits(e) } else { pq_to_nits(e) };
    let mut l = [n[0] / 203.0, n[1] / 203.0, n[2] / 203.0];
    let y = 0.2627 * l[0] + 0.6780 * l[1] + 0.0593 * l[2];
    let w = 1000.0 / 203.0;
    let yo = y * (1.0 + y / (w * w)) / (1.0 + y);
    let k = if y > 0.0 { yo / y } else { 0.0 };
    for v in l.iter_mut() {
        *v *= k;
    }
    // BT.2020 -> BT.709. GLSL's mat3 constructor takes COLUMNS, so videofx.frag's
    // mat3(1.6605, -0.1246, -0.0182, -0.5876, 1.1329, -0.1006, -0.0728, -0.0083, 1.1187) has the rows
    // (1.6605, -0.5876, -0.0728), (-0.1246, 1.1329, -0.0083) and (-0.0182, -0.1006, 1.1187) - each row adds up to 1,
    // which is what keeps a grey grey (read as rows it does not, and a grey came out magenta).
    let m = [
        [1.6605, -0.5876, -0.0728],
        [-0.1246, 1.1329, -0.0083],
        [-0.0182, -0.1006, 1.1187],
    ];
    let mut out = [0.0; 3];
    for r in 0..3 {
        let v = (m[r][0] * l[0] + m[r][1] * l[1] + m[r][2] * l[2]).clamp(0.0, 1.0);
        out[r] = if v < 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    }
    out
}

/// CSS `linear-gradient(135deg, a, b)` over `rect`: the line runs from the top-left corner to the bottom-right one,
/// so the colour is a function of the distance along that diagonal. egui interpolates vertex colours, so a strip of
/// thin quads across the diagonal draws it.
fn gradient_135(p: &egui::Painter, rect: Rect, a: Color32, b: Color32) {
    let n = 32usize;
    let mut mesh = egui::Mesh::default();
    let d = egui::vec2(1.0, 1.0).normalized();
    let perp = egui::vec2(-d.y, d.x);
    let len = (rect.width() + rect.height()) * 0.75;
    let span = (rect.width() + rect.height()) * 0.5;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let c = Color32::from_rgb(
            (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
            (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
            (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        );
        let base = rect.center() + d * ((t * 2.0 - 1.0) * span);
        mesh.colored_vertex(base - perp * len, c);
        mesh.colored_vertex(base + perp * len, c);
    }
    for i in 0..n as u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    p.with_clip_rect(rect).add(egui::Shape::mesh(mesh));
}
