// QuickPanel.qml - the quick settings in the player: Playback, Video, Audio and Subtitles over the picture, a
// preset per tab at the bottom (in the reference only when the store's Pro is on) and "Open advanced settings".
// The Audio and Subtitles tabs read the file's tracks from libVLC itself, as the reference does.
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;
use crate::ui::settings_window::{self, dead, g, r, Ctx, Form, Kind, PanelState, Row};

pub const WIDTH: f32 = 400.0;
const TABS: &[(&str, &str, &str)] = &[("playback", "Playback", "playback"), ("video", "Video", "video"), ("audio", "Audio", "audio"), ("subs", "Subtitles", "subtitle")];

pub struct QuickPanel {
    pub open: bool,
    pub tab: &'static str,
    pub st: PanelState,
}

impl Default for QuickPanel {
    fn default() -> Self {
        Self { open: false, tab: "playback", st: PanelState::default() }
    }
}

impl QuickPanel {
    /// QuickPanel.qml toggle(t): the same tab again closes it, another tab opens on it.
    pub fn toggle(&mut self, tab: Option<&'static str>) {
        if self.open && (tab.is_none() || tab == Some(self.tab)) {
            self.open = false;
            return;
        }
        self.open = true;
        if let Some(t) = tab {
            self.tab = t;
        }
    }
}

#[derive(Default)]
pub struct Outcome {
    pub open_settings: Option<&'static str>,
    /// Playback.qml setSpeed: "Speed 1.25×" over the picture
    pub osd: Option<String>,
    /// QuickPanel.qml:207 "Load file": the subtitle file picker (Main.qml:685 addSubtitleFile)
    pub load_subtitle: bool,
    /// QuickPanel.qml:208 "Search online": Main.qml:688 searchSubtitles(), the OpenSubtitles dialog
    pub search_online: bool,
}

const R_CROP: &str = "No crop, rotate, zoom or mirror: the picture is shown as it comes.";
const R_SYNC: &str = "No delay engine: libVLC's audio and subtitle delays are not set by this port.";
const R_LIVE: &str = "No Whisper engine: live subtitles are not ported.";

const REPEAT: &[(&str, &str)] = &[("off", "Off"), ("one", "Current"), ("all", "All")];
const RESUME_MODE: &[(&str, &str)] = &[("always", "Always"), ("ask", "Ask"), ("never", "Never")];
// the row's own label already says what these are (مدة التخطي), so the values carry the Arabic unit
const JUMPS: &[(&str, &str)] = &[("5", "5 ث"), ("10", "10 ث"), ("30", "30 ث"), ("60", "1 دقيقة")];
// QuickPanel.qml:116: the picture in its own shape, filled (cropped) or stretched
const ASPECT: &[(&str, &str)] = &[("", "Default"), ("fill", "Fill (crop)"), ("stretch", "Stretch")];
// QuickPanel.qml:119-121: the picture's own rotation, zoom and mirror (Settings -> vf.*)
const ROTATE: &[(&str, &str)] = &[("0", "0°"), ("90", "90°"), ("180", "180°"), ("270", "270°")];
const ZOOM: &[(&str, &str)] = &[("1", "1×"), ("1.25", "1.25×"), ("1.5", "1.5×"), ("2", "2×")];

// the Playback tab: the reference's Defaults section, row for row
const PLAYBACK: &[Row] = &[
    r("Defaults", "Speed", Kind::Slider("speed", 1.0, 0.25, 4.0, 0.05, "×")),
    r("Defaults", "Repeat", Kind::Select("repeat", "off", REPEAT)),
    r("Defaults", "Shuffle", Kind::Toggle("shuffle", false)),
    r("Defaults", "Autoplay next item", Kind::Toggle("autoNext", true)),
    r("Defaults", "Skip interval", Kind::Select("jump", "10", JUMPS)),
    r("Defaults", "Resume where you left off", Kind::Select("resumeMode", "always", RESUME_MODE)),
];

// the Video tab: Picture, then Filters
const VPRESET_OPTIONS: &[(&str, &str)] =
    &[("", "Default"), ("vivid", "Vivid"), ("cinema", "Cinema"), ("bw", "Black & white"), ("warm", "Warm"), ("vintage", "Vintage")];

const VIDEO: &[Row] = &[
    // QuickPanel.qml:243: the preset Select. In the reference it sits in the panel's foot beside "Open advanced
    // settings"; here it opens the Video tab, so it is the first row of that tab (logged in docs/differences.md).
    r("Preset", "Picture preset", Kind::Select("vfPreset", "", VPRESET_OPTIONS)),
    r("Picture", "Aspect ratio", Kind::Select("aspect", "", ASPECT)),
    r("Picture", "Remove black bars", Kind::Toggle("autoCrop", false)),
    r("Picture", "HDR to SDR", Kind::Toggle("hdrToSdr", true)),
    r("Picture", "Rotate", Kind::Select("vf.rotate", "0", ROTATE)),
    r("Picture", "Zoom", Kind::Select("vf.zoom", "1", ZOOM)),
    r("Picture", "Mirror", Kind::Toggle("vf.mirror", false)),
    r("Picture", "Crop", Kind::CropGrid),
    // QuickPanel.qml:154 `Toggle { path: "vf.upscale" }`: the reference's own sharp upscaling, drawn by
    // src/ui/upscale.rs (Catmull-Rom, then RCAS at 0.1) when the picture is lifted by more than 5%
    r("Filters", "Sharp upscaling", Kind::Toggle("vf.upscale", false)),
    r("Filters", "Brightness", Kind::Slider("vf.brightness", 100.0, 0.0, 200.0, 1.0, "%")),
    r("Filters", "Contrast", Kind::Slider("vf.contrast", 100.0, 0.0, 200.0, 1.0, "%")),
    r("Filters", "Saturation", Kind::Slider("vf.saturate", 100.0, 0.0, 300.0, 1.0, "%")),
    // QuickPanel.qml:159-165: the Collapse under Saturation, closed until it is opened - Hue, Gamma, Sharpen and
    // Film grain, in that order, inside it
    g(1, "Filters", "Expand settings", Kind::Collapse(1, false, "Expand settings", "Collapse settings", 0.0)),
    g(1, "Filters", "Hue", Kind::SignedSlider("vf.hue", 0.0, -180.0, 180.0, 1.0, "°")),
    g(1, "Filters", "Gamma", Kind::Slider("vf.gamma", 1.0, 0.1, 3.0, 0.01, "")),
    g(1, "Filters", "Sharpen", Kind::Slider("vf.sharpen", 0.0, 0.0, 2.0, 0.05, "")),
    g(1, "Filters", "Film grain", Kind::Slider("vf.grain", 0.0, 0.0, 10.0, 0.5, "")),
    // QuickPanel.qml:165-171: an 8px gap, then the "Color effects" Collapse - Negative, Posterize, Grayscale and
    // Sepia intensity inside it
    g(2, "Filters", "Color effects", Kind::Collapse(2, false, "Color effects", "Collapse color effects", 8.0)),
    // QuickPanel.qml:167-168: two switches on videofx.frag's invert (:88) and quantise (:66), which the shader chain
    // and the per-pixel path both carry now
    g(2, "Filters", "Negative", Kind::Toggle("vf.negate", false)),
    g(2, "Filters", "Posterize", Kind::Toggle("vf.posterize", false)),
    g(2, "Filters", "Grayscale", Kind::Toggle("vf.gray", false)),
    g(2, "Filters", "Sepia intensity", Kind::Slider("vf.sepia", 0.0, 0.0, 100.0, 1.0, "%")),
];

// the Audio tab: the file's audio tracks (live), then the defaults that need an engine this port has not
use crate::ui::settings_window::EQ_OPTIONS;

const AUDIO: &[Row] = &[
    // QuickPanel.qml:244-245: the equalizer preset Select, VLC's own ten-band equalizer (0.8.107)
    r("Preset", "Equalizer", Kind::Select("eqPreset", "flat", EQ_OPTIONS)),
    // EffectRows.qml:23, 49-55: the switch and the eleven sliders (preamp, then the ten bands)
    r("Equalizer", "Equalizer", Kind::Toggle("eqOn", false)),
    // EffectRows.qml:21-41 in the quick settings (`vertical: false`): the eleven sliders sit in a Collapse that
    // starts closed, its labels "Expand settings" / "Collapse settings"
    g(3, "Equalizer", "Expand settings", Kind::Collapse(3, false, "Expand settings", "Collapse settings", 0.0)),
    g(3, "Equalizer", "", Kind::EqBand(0)),
    g(3, "Equalizer", "", Kind::EqBand(1)),
    g(3, "Equalizer", "", Kind::EqBand(2)),
    g(3, "Equalizer", "", Kind::EqBand(3)),
    g(3, "Equalizer", "", Kind::EqBand(4)),
    g(3, "Equalizer", "", Kind::EqBand(5)),
    g(3, "Equalizer", "", Kind::EqBand(6)),
    g(3, "Equalizer", "", Kind::EqBand(7)),
    g(3, "Equalizer", "", Kind::EqBand(8)),
    g(3, "Equalizer", "", Kind::EqBand(9)),
    g(3, "Equalizer", "", Kind::EqBand(10)),
    r("Defaults", "Audio track", Kind::Tracks(false)),
    // QuickPanel.qml:186: 0-200 %, the volume the bar asks for scaled by it and capped by Maximum volume (#139)
    r("Defaults", "Volume boost", Kind::Slider("gain", 100.0, 0.0, 200.0, 1.0, "%")),
    r("Defaults", "Audio delay", Kind::SignedSlider("audioDelay", 0.0, -1000.0, 1000.0, 10.0, " ms")),
    // QuickPanel.qml:194-197 / EffectRows.qml:41-72: the Effects section - the compressor, the spatial audio (reverb)
    // and the stereo widening, each a switch and its sliders, on VLC's own audio filters (0.8.109)
    r("Effects", "Compressor", Kind::Toggle("compOn", false)),
    // EffectRows.qml:42-47: the compressor's six sliders in a Collapse of their own
    g(4, "Effects", "Expand settings", Kind::Collapse(4, false, "Expand settings", "Collapse settings", 0.0)),
    g(4, "Effects", "Threshold", Kind::Slider("comp.threshold", -11.0, -60.0, 0.0, 0.5, " dB")),
    g(4, "Effects", "Ratio", Kind::Slider("comp.ratio", 4.0, 1.0, 20.0, 0.5, " : 1")),
    g(4, "Effects", "Knee", Kind::Slider("comp.knee", 5.0, 0.0, 40.0, 0.5, " dB")),
    g(4, "Effects", "Attack", Kind::Slider("comp.attack", 25.0, 1.0, 500.0, 1.0, " ms")),
    g(4, "Effects", "Release", Kind::Slider("comp.release", 100.0, 10.0, 1000.0, 5.0, " ms")),
    g(4, "Effects", "Make-up gain", Kind::Slider("comp.makeup", 7.0, 0.0, 24.0, 0.5, " dB")),
    r("Effects", "Spatial audio (reverb)", Kind::Toggle("reverbOn", false)),
    // EffectRows.qml:48-53: the reverb's five sliders
    g(5, "Effects", "Expand settings", Kind::Collapse(5, false, "Expand settings", "Collapse settings", 0.0)),
    g(5, "Effects", "Size", Kind::Slider("reverb.size", 8.0, 0.0, 10.0, 0.1, "")),
    g(5, "Effects", "Width", Kind::Slider("reverb.width", 10.0, 0.0, 10.0, 0.1, "")),
    g(5, "Effects", "Wet", Kind::Slider("reverb.wet", 4.0, 0.0, 10.0, 0.1, "")),
    g(5, "Effects", "Dry", Kind::Slider("reverb.dry", 5.0, 0.0, 10.0, 0.1, "")),
    g(5, "Effects", "Damp", Kind::Slider("reverb.damp", 5.0, 0.0, 10.0, 0.1, "")),
    r("Effects", "Stereo widening", Kind::Toggle("widenOn", false)),
    // EffectRows.qml:54-59: the widening's four sliders
    g(6, "Effects", "Expand settings", Kind::Collapse(6, false, "Expand settings", "Collapse settings", 0.0)),
    g(6, "Effects", "Delay", Kind::Slider("widen.delay", 20.0, 1.0, 100.0, 1.0, " ms")),
    g(6, "Effects", "Feedback", Kind::Slider("widen.feedback", 0.2, 0.0, 0.9, 0.01, " %")),
    g(6, "Effects", "Crossfeed", Kind::Slider("widen.crossfeed", 0.3, 0.0, 0.8, 0.01, " %")),
    g(6, "Effects", "Dry mix", Kind::Slider("widen.dry", 0.8, 0.0, 1.0, 0.01, " %")),
];

// the Subtitles tab: the file's subtitle tracks (live), then the rest
const SPRESET_OPTIONS: &[(&str, &str)] = &[("", "Default"), ("big", "Large and yellow"), ("cinema", "Cinema"), ("clean", "No background")];

const SUBS: &[Row] = &[
    // QuickPanel.qml:246: the subtitles tab's own preset Select, in the foot of the reference's panel
    r("Preset", "Subtitle preset", Kind::Select("subPreset", "", SPRESET_OPTIONS)),
    r("Defaults", "Subtitle track", Kind::Tracks(true)),
    r("Defaults", "Preferred language", Kind::TextInput("subLang", "e.g. en, nl")),
    r("Defaults", "Load file", Kind::Action("load_subtitle", ".srt / .ass / .vtt…")),
    r("Defaults", "Search online", Kind::Action("search_online", "OpenSubtitles…")),
    dead("Defaults", "Live subtitles", Form::Button("Start"), R_LIVE),
    // QuickPanel.qml:213-221: the Synchronization section, on Subtitles.qml's own session values
    r("Synchronization", "Subtitle delay", Kind::SessionSlider("delay", -60.0, 60.0, 0.05, 0.0, " ث")),
    r("Synchronization", "", Kind::Scale(&["\u{202A}−10 ث\u{202C}", "\u{202A}0 ث\u{202C}", "\u{202A}+10 ث\u{202C}"])),
    r("Synchronization", "Subtitle speed", Kind::SessionSlider("speed", 0.5, 2.0, 0.001, 1.0, "")),
    r("Synchronization", "Duration factor", Kind::SessionSlider("dur", 0.0, 5.0, 0.05, 0.0, " ث")),
    r("Appearance", "Font", Kind::FontSelect),
    r("Appearance", "Size", Kind::Slider("subSize", 100.0, 50.0, 250.0, 1.0, "%")),
    r("Appearance", "Text color", Kind::ColorField("subColor")),
    r("Appearance", "Outline color", Kind::ColorField("subOutline")),
    r("Appearance", "Background", Kind::Slider("subBg", 60.0, 0.0, 100.0, 1.0, "%")),
];

fn rows(tab: &str) -> &'static [Row] {
    match tab {
        "video" => VIDEO,
        "audio" => AUDIO,
        "subs" => SUBS,
        _ => PLAYBACK,
    }
}

pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, rect: Rect, qp: &mut QuickPanel, cx: &mut Ctx) -> Outcome {
    let mut out = Outcome::default();
    if !qp.open {
        return out;
    }
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    // a click inside the panel does not reach the player
    let _keep = ui.interact(rect, egui::Id::new("quick-panel"), Sense::click_and_drag());

    // the tabs (44px, the chosen one underlined in the accent). QuickPanel.qml's .qtabs is a bg2 band with the
    // panel's 10px radius on top and square corners where the body starts.
    let tabs = Rect::from_min_size(rect.min, vec2(rect.width(), 44.0));
    crate::ui::panel::band(ui, tabs, 10.0, theme.bg2, true);
    // the tab strip is one Row of equal cells: QuickPanel.qml lays the four tabs out as a Row with
    // `width: parent.width / 4` each, so the cells come from the row and not from an index times a width
    let tw = tabs.width() / TABS.len() as f32;
    // yPlayerRTL: the strip starts at the leading edge, so the first tab is the right-hand one in Arabic
    let mut tab_row = crate::ui::layout::Dir::leading(tabs.left(), tabs.right(), 0.0);
    for (id, label, icon) in TABS.iter() {
        let tab = tab_row.take(tw, tabs.height(), tabs.center().y);
        let resp = ui.interact(tab, egui::Id::new(("quick-tab", *id)), Sense::click());
        let on = qp.tab == *id;
        let center = tab.center();
        let label_w = ui.painter().layout_no_wrap((*label).to_string(), t::font(13.0), theme.text).size().x;
        let x = center.x - (label_w + 24.0) / 2.0;
        // yPlayerRTL: the pair mirrors - the icon takes the right of the label, so the tab reads icon-first from the
        // right like every other row of this interface
        // yPlayerRTL: the pair mirrors - icon to the right of the label, and the label's own edge moves to x, or the
        // two would overlap by the icon's 17px
        let icon_x = if crate::i18n::rtl() { x + label_w + 7.0 } else { x };
        let label_x = if crate::i18n::rtl() { x } else { x + 24.0 };
        if let Some(tex) = cache.icon(ui.ctx(), icon, if on { theme.accent } else { theme.muted }, 17.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(icon_x, center.y - 8.5), vec2(17.0, 17.0)));
        }
        t::t(ui.painter(), pos2(label_x, center.y), Align2::LEFT_CENTER, crate::i18n::tr(label), 13.0, if on { theme.text } else { theme.muted });
        if on {
            ui.painter().rect_filled(Rect::from_min_size(pos2(tab.left(), tab.bottom() - 2.0), vec2(tab.width(), 2.0)), 0.0, theme.accent);
        }
        let hit = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit {
            qp.tab = id;
            qp.st.scroll = 0.0;
        }
    }

    // the foot: "Open advanced settings". .qfoot is a bg2 band with the panel's radius at the bottom and square
    // corners at the top, and the body stops at its top edge (QuickPanel.qml: anchors bottom: foot.top)
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 46.0), vec2(rect.width(), 46.0));
    crate::ui::panel::band(ui, foot, 10.0, theme.bg2, false);
    let adv = Rect::from_min_size(pos2(foot.left() + 8.0, foot.center().y - 18.0), vec2(foot.width() - 16.0, 36.0));
    let adv_resp = ui.interact(adv, egui::Id::new("quick-advanced"), Sense::click());
    let adv_color = if adv_resp.hovered() { theme.text } else { theme.muted };
    let text = crate::i18n::tr("Open advanced settings");
    let w = ui.painter().layout_no_wrap(crate::shape::shape(text).into_owned(), t::font(13.0), theme.text).size().x;
    let x = adv.center().x - (w + 24.0) / 2.0;
    let icon_x = if crate::i18n::rtl() { x + w + 8.0 } else { x };
    let label_x = if crate::i18n::rtl() { x } else { x + 24.0 };
    if let Some(tex) = cache.icon(ui.ctx(), "settings", adv_color, 16.0) {
        crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(icon_x, adv.center().y - 8.0), vec2(16.0, 16.0)));
    }
    t::t(ui.painter(), pos2(label_x, adv.center().y), Align2::LEFT_CENTER, text, 13.0, adv_color);
    let adv_hit = adv_resp.clicked();
    let _ = adv_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if adv_hit {
        out.open_settings = Some(if qp.tab == "subs" { "subtitles" } else { qp.tab });
    }

    // the page (Flickable .qbody: 18px at the leading edge, the scrollbar at the trailing one - 18 at the right and 2
    // at the left in Arabic, which is the margin she asked for)
    let body = if crate::i18n::rtl() {
        Rect::from_min_max(pos2(rect.left() + 2.0, tabs.bottom()), pos2(rect.right() - 18.0, foot.top()))
    } else {
        Rect::from_min_max(pos2(rect.left() + 18.0, tabs.bottom()), pos2(rect.right() - 2.0, foot.top()))
    };
    let list = rows(qp.tab);
    // QuickPanel.qml: the Loader is body.width - 26 and the page's Column is body.width - 10, which is the width
    // the rows are actually drawn at
    let p = settings_window::plan(ui, list, "", body.width() - 10.0, "quick", &qp.st);
    let max_scroll = (settings_window::plan_height(&p) + 10.0 - body.height()).max(0.0);
    if body.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let delta = ui.ctx().input(|i| i.raw_scroll_delta.y) * cx.settings.scroll_factor();
        if delta.abs() > 0.5 {
            qp.st.scroll -= delta;
        }
    }
    qp.st.scroll = qp.st.scroll.clamp(0.0, max_scroll);
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(body);
    let mut so = settings_window::Outcome::default();
    // QuickPanel.qml:116-124: the page's Column is body.width - 10 and the ScrollBar is the Flickable's own, 10px at
    // the body's right edge. The rows therefore stop where the bar begins - the bar used to be drawn over their last
    // 10px, which is what cut the value column at the panel's edge.
    let content = if crate::i18n::rtl() {
        Rect::from_min_max(pos2(body.left() + crate::ui::scrollbar::WIDTH, body.top()), body.max)
    } else {
        Rect::from_min_max(body.min, pos2(body.right() - crate::ui::scrollbar::WIDTH, body.bottom()))
    };
    settings_window::draw_plan(ui, cache, theme, content, body, 0.0, settings_window::plan_height(&p), list, &p, "quick", &mut qp.st, cx, &mut so);
    // QuickPanel.qml:90 `C.ScrollBar.vertical: ScrollBar {}` on the .qbody Flickable
    // the bar goes against the panel's own left edge, not the body's 18px inset
    let bar_zone = egui::Rect::from_min_max(egui::pos2(rect.left(), body.top()), egui::pos2(rect.right(), body.bottom()));
    crate::ui::scrollbar::draw_flush_left(ui, theme, bar_zone, body.height(), settings_window::plan_height(&p) + 10.0, qp.st.scroll);
    if so.osd.is_some() {
        out.osd = so.osd.clone();
    }
    if so.load_subtitle {
        out.load_subtitle = true;
    }
    if so.search_online {
        out.search_online = true;
    }
    ui.set_clip_rect(old_clip);
    out
}
