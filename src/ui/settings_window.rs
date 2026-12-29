// SettingsWindow.qml and the pages under pages/: the settings window of the reference - 980 wide, up to 760 high,
// the categories (230px, bg2) on the left with the search field above them and About at the bottom, the page's
// title bar and its rows on the right. Searching shows the matching settings of every category under that
// category's name, and the title bar says "Search: "…"" while it does (SettingsWindow.qml:105).
//
// Every row of every page of the reference is here, in its own section and order. A row whose engine this port
// does not have is drawn disabled, in the reference's own shape, with a short line under it saying why
// (`Kind::Dead` / `Kind::Unread`): no live control that does nothing.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::theme::faded;
use crate::icon::IconCache;
use crate::settings::Settings;
use crate::theme::{Theme, RADIUS};
use crate::vlc_player::VlcPlayer;

pub const WIDTH: f32 = 980.0;
pub const HEIGHT: f32 = 760.0;
const SIDE: f32 = 230.0;

/// SettingsWindow.qml `cats`: a one-element entry is a group heading, three elements are a page.
pub const CATS: &[(&str, &str, &str)] = &[
    ("App", "", ""),
    ("general", "General", "settings"),
    ("interface", "Interface", "pointer"),
    ("privacy", "Privacy", "shield"),
    ("controls", "Controls", "keyboard"),
    ("Media", "", ""),
    ("playback", "Playback", "play"),
    ("video", "Video", "video"),
    ("audio", "Audio", "audio"),
    ("subtitles", "Subtitles", "subtitle"),
    ("library", "Library", "library"),
    ("System", "", ""),
    ("network", "Network", "network"),
    ("performance", "Performance", "general"),
    ("recording", "Recording", "record"),
    ("extensions", "Extensions", "puzzle"),
];

pub fn title(page: &str) -> &'static str {
    match page {
        "about" => "About",
        "general" => "Global settings",
        "interface" => "Interface",
        "privacy" => "Privacy",
        "controls" => "Controls",
        "playback" => "Playback",
        "video" => "Video",
        "audio" => "Audio defaults",
        "subtitles" => "Subtitles",
        "library" => "Library",
        "network" => "Network",
        "performance" => "Performance",
        "recording" => "Recording",
        "extensions" => "Extensions",
        _ => "Settings",
    }
}

pub struct SettingsWindow {
    pub open: bool,
    pub page: &'static str,
    pub query: String,
    pub query_focused: bool,
    /// the caret and the selection in the search field (text_model.rs)
    pub sel: crate::ui::text_model::Sel,
    /// the field's right-click menu: where it was opened, and its open submenu (EditMenu.qml)
    pub edit_menu: Option<(egui::Pos2, Option<usize>)>,
    /// the Remove confirmation: the folder waiting for an answer
    pub confirm_remove: Option<String>,
    /// the open Select and how far the page is scrolled (the reference's Flickable .gcontent)
    pub st: PanelState,
    /// how far the category list is scrolled (the reference's ListView in .gside)
    pub cats_scroll: f32,
}

impl SettingsWindow {
    /// SettingsWindow.qml's onClosed: SettingsSearch.q = "" - closing empties the search and the field lets the keys go,
    /// so the window opens again on its category rather than on a search nobody typed this time
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.query_focused = false;
        self.st.listening = None;
    }
}

impl Default for SettingsWindow {
    fn default() -> Self {
        Self { open: false, page: "general", query: String::new(), sel: crate::ui::text_model::Sel::default(), edit_menu: None, query_focused: false, confirm_remove: None, st: PanelState::default(), cats_scroll: 0.0 }
    }
}

#[derive(Default)]
pub struct Outcome {
    /// QuickPanel.qml:207 "Load file": the subtitle file picker
    pub load_subtitle: bool,
    /// QuickPanel.qml:208 "Search online": Main.qml:688 searchSubtitles()
    pub search_online: bool,
    pub close: bool,
    pub add_folder: bool,
    pub rescan: bool,
    pub remove_folder: Option<String>,
    pub open_folder: Option<String>,
    /// FolderRow.qml's Browse: the setting whose folder is being chosen
    pub pick_folder: Option<&'static str>,
    pub changed: bool,
    pub clear_positions: bool,
    /// SubtitlesPage.qml:135-144: "Add font file…" and the trash button of a font you added
    pub add_font: bool,
    /// AudioPage.qml:47 "Choose SoundFont": the .sf2/.sf3 picker
    pub pick_soundfont: bool,
    /// livesubs.cpp (#132): the model download and the model file picker
    pub live_download: bool,
    pub live_pick: bool,
    /// GeneralPage.qml:28: the sentence "Set as default player" put under the row
    pub default_note: Option<String>,
    pub remove_font: Option<String>,
    /// AboutPage.qml:38: the "What's new" button, dialogs/WhatsNew.qml
    pub whatsnew: bool,
    /// VideoPage.qml:37 resetVideoFilters(): every vf.* setting back to its default
    pub reset_vf: bool,
    /// NetworkPage.qml:36: the row closes the settings and opens dialogs/Network.qml
    pub network: bool,
    /// NetworkPage.qml:44-58: the play button of a stream in the history - the settings close and it plays
    pub open_stream: Option<String>,
    /// AboutPage.qml's LinkButtons (Qt.openUrlExternally) and Extensions' "Find more extensions": a url to open in the
    /// browser. Only the reference's own addresses, never anything typed into the app.
    pub open_url: Option<String>,
    pub clear_watched: bool,
    /// the settings window asks for the advanced pages (the quick panel's "Open advanced settings")
    pub open_settings: Option<&'static str>,
    /// Playback.qml setSpeed: the short message over the window ("Speed 1.25×")
    pub osd: Option<String>,
    /// ExtensionsPage.qml: an extension switched on or off, one removed, and where more are
    pub ext_toggle: Option<(String, bool)>,
    pub ext_remove: Option<String>,
    pub ext_browse: bool,
    /// ExtensionsPage.qml: "Install from file…", the catalog's Try again, and Install/Update of a catalog row
    pub ext_install_file: bool,
    pub ext_catalog_retry: bool,
    pub ext_install: Option<String>,
}

/// The shape of a disabled control: the reference's own control, drawn greyed (SettingRow.qml's controls).
#[derive(Clone, Copy)]
pub enum Form {
    Toggle,
    Select(&'static str),
    Button(&'static str),
    Slider(&'static str, f32),
    Text(&'static str),
}

/// One row of a settings page, as the reference builds it: a section, a label and a control.
pub enum Kind {
    Toggle(&'static str, bool),
    Select(&'static str, &'static str, &'static [(&'static str, &'static str)]),
    Action(&'static str, &'static str),
    /// the libVLC track list of the file that plays (the quick panel's Audio and Subtitles tabs)
    Tracks(bool),
    /// a slider this port does apply: key, default, min, max, step, and what the value reads as
    Slider(&'static str, f32, f32, f32, f32, &'static str),
    /// QuickPanel.qml:213-227: a slider on one of Subtitles.qml's session values instead of a setting - the key
    /// ("delay", "speed" or "dur"), min, max, step, and the suffix of what it reads as
    SessionSlider(&'static str, f32, f32, f32, f32, &'static str),
    /// QuickPanel.qml:216-218: the scale under the delay slider, three muted labels (left, centre, right)
    Scale(&'static [&'static str]),
    /// controls/ColorField.qml: the colour's hex value, editable in a 180x34 box, with a chip of the colour at its
    /// right (Subtitles → Text color / Outline color)
    ColorField(&'static str),
    /// EffectRows.qml:34-46 (the settings page's `vertical: true`): the equalizer as eleven upright sliders in one
    /// block, 290 tall, each 40 wide with the value above and the band's name below (0.8.114)
    EqBands,
    /// NetworkPage.qml:39-58: the streams opened before (`networkHistory`), one 36px row each with a link icon, the
    /// address elided in the middle and a play button; the note "No streams opened yet." when there are none
    Streams,
    /// EffectRows.qml:51-55: one of the equalizer's eleven sliders - 0 is the preamp (-8..20 dB), 1..10 the bands
    /// (-20..20 dB), all step 0.1, on `eq`'s own array (0.8.108)
    EqBand(u8),
    /// QuickPanel.qml:187 / AudioPage.qml:35: a centred slider on a setting whose value reads with a sign
    /// ("+250 ms"): key, default, min, max, step, and the unit after the number
    SignedSlider(&'static str, f32, f32, f32, f32, &'static str),
    /// pages/FontSelect.qml: the subtitle face - a Select over the fonts you added, its own defaults, every family
    /// installed on this computer and the one in use, writing `subFont`
    FontSelect,
    /// AudioPage.qml:41: the SoundFont libVLC's FluidSynth plays MIDI with - the chosen path, or "Built-in
    /// (FluidR3 Mono)" when none is chosen
    SoundFont,
    /// AudioPage.qml:43-45: the SoundFonts the enabled extensions add, "None" first; writes `soundfont`
    ExtSoundfont,
    /// SubtitlesPage.qml:95-96: the voice the reader speaks in - a Select over the engine's own list, the system's
    /// default first, writing `readVoice` (the voice's name, "" for the system's default)
    TtsVoice,
    /// GeneralPage.qml:27-28: the sentence `setDefaultPlayer()` returns, drawn under the button as the reference's
    /// `defNote` (nothing until the button is pressed)
    DefaultNote,
    /// SubtitlesPage.qml:104-107 `OsAccount`: the OpenSubtitles account - the state paragraph, Username and
    /// Password with Log in, or Log out once signed in, and the message line under them
    OsAccount,
    /// SubtitlesPage.qml:113-140: the fonts you added yourself - one 36px row each on the track colour, the name in
    /// its own face, a trash button at the row's trailing edge - and the reference's note when there are none
    CustomFonts,
    /// a line of the page (Note.qml)
    Note(&'static str),
    /// text at the right of the row (About's credits)
    Value(&'static str),
    /// GeneralPage.qml:20 "Accent color" — controls/Swatches.qml: a row of colour squares on the track colour, the
    /// chosen one ringed in its own colour
    Swatches(&'static str, &'static [&'static str]),
    /// GeneralPage.qml: "Theme from an extension" — a Select over the themes the enabled extensions add, with
    /// "None" first. Picking one sets `theme` to "ext:<key>" and, when the theme names one, the accent too.
    ExtTheme,
    /// ControlsPage.qml: one Playback.qml action with its keys as key caps and a Change button (the action's id
    /// in keys::ACTIONS). Clicking Change listens for the next key press (the page's catcher).
    Keys(&'static str),
    /// TextField.qml: a free text setting, with its placeholder (muted until something is typed)
    TextInput(&'static str, &'static str),
    /// FolderRow.qml: the path (read only), Browse and Open, for a setting that names a folder
    FolderRow(&'static str),
    /// QuickPanel.qml:122-160: the crop grid - Top/Bottom/Left/Right in px, a link button beside each pair that makes
    /// the pair share its value, writing vf.crop.t / .b / .l / .r
    CropGrid,
    /// ControlsPage.qml: the ghost "Reset to defaults" button under the shortcut list, which sets `keys` to {}.
    ResetKeys,
    /// controls/Collapse.qml: a folded group - its group id, whether it starts open, its two labels (closed and open)
    /// and how much room sits above its 40px head (QuickPanel.qml:165 puts 8 between the two in the video tab)
    Collapse(u8, bool, &'static str, &'static str, f32),
    /// PerformancePage.qml:17-18: the Select over Windows' own per-app graphics preference. Its value is not a
    /// setting - it is read back from the registry each frame - and a pick writes the registry and, when Windows
    /// takes it, shows the reference's own line over the window (src/gpu.rs)
    Gpu,
    /// a control whose engine this port has, but not for this setting: "Not read by this port: <key>."
    Unread(Form, &'static str),
    /// a control whose engine this port does not have at all, with the reason under the row
    Dead(Form, &'static str),
}

pub struct Row {
    pub section: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    /// the Collapse this row belongs to, 0 for none: a closed group's rows are not planned, and its rows draw inset
    /// 12 from the page's edges inside the group's own background (Collapse.qml)
    pub group: u8,
}

pub const fn r(section: &'static str, label: &'static str, kind: Kind) -> Row {
    Row { section, label, kind, group: 0 }
}

/// a row inside a Collapse: the same row, tagged with the group that folds it
pub const fn g(group: u8, section: &'static str, label: &'static str, kind: Kind) -> Row {
    Row { section, label, kind, group }
}
/// a row whose setting nothing in this port reads (the reason is made from the key)
pub const fn unread(section: &'static str, label: &'static str, key: &'static str, form: Form) -> Row {
    Row { section, label, kind: Kind::Unread(form, key), group: 0 }
}
pub const fn dead(section: &'static str, label: &'static str, form: Form, why: &'static str) -> Row {
    Row { section, label, kind: Kind::Dead(form, why), group: 0 }
}
/// the same, inside a Collapse
pub const fn gdead(group: u8, section: &'static str, label: &'static str, form: Form, why: &'static str) -> Row {
    Row { section, label, kind: Kind::Dead(form, why), group }
}
pub const fn note(section: &'static str, text: &'static str) -> Row {
    Row { section, label: "", kind: Kind::Note(text), group: 0 }
}

/// defaults.json:190 "accents" — the reference's own ten
const ACCENTS: &[&str] = &["#f28c1b", "#ff0033", "#d4472f", "#b08f27", "#24a148", "#1f9bb5", "#2f62d6", "#8b3cf0", "#e0479e", "#b8b8b8"];

// GeneralPage.qml:9 draws Dark, Black and Light; Automatic is the fourth, hers (24 December 2026), and it takes the
// system's own light or dark choice (src/sys_theme.rs)
const THEMES: &[(&str, &str)] = &[("dark", "Dark"), ("black", "Black"), ("light", "Light"), ("auto", "Automatic")];
const VIEWS: &[(&str, &str)] = &[("videos", "Videos"), ("music", "Music"), ("home", "Home"), ("recent", "Recent")];
const REPEAT: &[(&str, &str)] = &[("off", "Off"), ("one", "Current"), ("all", "All")];
const RESUME_MODE: &[(&str, &str)] = &[("always", "Always"), ("ask", "Ask"), ("never", "Never")];
const JUMPS: &[(&str, &str)] = &[("5", "5 seconds"), ("10", "10 seconds"), ("30", "30 seconds"), ("60", "1 minute")];
const WHEEL: &[(&str, &str)] = &[("volume", "Volume"), ("seek", "Seek"), ("none", "Nothing")];
const LEFT_CLICK: &[(&str, &str)] = &[("play", "Play / pause"), ("none", "Nothing")];
const DBL_CLICK: &[(&str, &str)] = &[("fullscreen", "Fullscreen"), ("play", "Play / pause")];
const SNAP_FORMAT: &[(&str, &str)] = &[("png", "PNG"), ("jpg", "JPG")];
const DEINTERLACE: &[(&str, &str)] = &[("auto", "Automatic"), ("off", "Off"), ("on", "On")];
// VideoPage.qml:11 / QuickPanel.qml:116: the picture in its own shape, filled (cropped) or stretched
const ASPECT: &[(&str, &str)] = &[("", "Default"), ("fill", "Fill (crop)"), ("stretch", "Stretch")];
const RIGHT_CLICK: &[(&str, &str)] = &[("menu", "Menu"), ("fullscreen", "Fullscreen on / off"), ("play", "Play / pause")];
const MIDDLE_CLICK: &[(&str, &str)] =
    &[("none", "Nothing"), ("play", "Play / pause"), ("stop", "Stop"), ("fullscreen", "Fullscreen on / off"), ("mute", "Mute"), ("quit", "Quit yPlayer")];

// ---- the reasons a row has no engine (shown under the row, short and exact) ----
/// QuickPanel.qml:23-28 `vpresets`: the five picture presets, each the values it sets on the filters. `None` is the
/// base the reference assigns first (`Settings.defaultValue("vf")`), so a preset that leaves a filter out resets it.
const VPRESETS: &[(&str, &str, &[(&str, f32)])] = &[
    ("", "Default", &[]),
    ("vivid", "Vivid", &[("vf.brightness", 105.0), ("vf.contrast", 115.0), ("vf.saturate", 160.0), ("vf.gamma", 1.0), ("vf.sepia", 0.0), ("vf.grain", 0.0)]),
    ("cinema", "Cinema", &[("vf.brightness", 95.0), ("vf.contrast", 120.0), ("vf.saturate", 85.0), ("vf.gamma", 1.1), ("vf.sepia", 0.0), ("vf.grain", 0.0)]),
    ("bw", "Black & white", &[("vf.brightness", 100.0), ("vf.contrast", 115.0), ("vf.saturate", 0.0), ("vf.gamma", 1.0), ("vf.sepia", 0.0), ("vf.grain", 0.0)]),
    ("warm", "Warm", &[("vf.brightness", 103.0), ("vf.contrast", 105.0), ("vf.saturate", 115.0), ("vf.gamma", 1.0), ("vf.sepia", 15.0), ("vf.grain", 0.0)]),
    ("vintage", "Vintage", &[("vf.brightness", 98.0), ("vf.contrast", 90.0), ("vf.saturate", 70.0), ("vf.gamma", 1.0), ("vf.sepia", 45.0), ("vf.grain", 4.0)]),
];

/// QuickPanel.qml:37-46 videoPreset(): the preset's values onto the filters, leaving crop, rotation, zoom and mirror
/// alone. A filter the preset does not name goes back to its default, as the reference's Object.assign does.
fn apply_vpreset(cx: &mut Ctx, key: &str) {
    let Some((_, _, values)) = VPRESETS.iter().find(|(k, _, _)| *k == key) else { return };
    let defaults = [("vf.brightness", 100.0), ("vf.contrast", 100.0), ("vf.saturate", 100.0), ("vf.gamma", 1.0), ("vf.sepia", 0.0), ("vf.grain", 0.0)];
    for (k, d) in defaults {
        let v = values.iter().find(|(pk, _)| *pk == k).map(|(_, v)| *v).unwrap_or(d);
        cx.settings.set_str(k, &fmt_num(v));
    }
    // the two the reference's presets set outside that list: `hue` (Warm is -10 degrees) and `gray` (Black & white)
    let hue = if key == "warm" { -10.0 } else { 0.0 };
    cx.settings.set_str("vf.hue", &fmt_num(hue));
    cx.settings.set_bool("vf.gray", key == "bw");
}

/// Effects.js EQ_PRESETS: name, then [preamp, 60 Hz, 170, 310, 600, 1k, 3k, 6k, 12k, 14k, 16k] in dB. VLC's own
/// ten-band equalizer takes them through libvlc_audio_equalizer_set_preamp / _set_amp_at_index (vlcplayer.cpp:690-695).
pub const EQ_PRESETS: &[(&str, &str, [f32; 11])] = &[
    ("flat", "Flat", [12.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("classical", "Classical", [12.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -7.2, -7.2, -7.2, -9.6]),
    ("club", "Club", [6.0, 0.0, 0.0, 8.0, 5.6, 5.6, 5.6, 3.2, 0.0, 0.0, 0.0]),
    ("dance", "Dance", [5.0, 9.6, 7.2, 2.4, 0.0, 0.0, -5.6, -7.2, -7.2, 0.0, 0.0]),
    ("fullbass", "Full bass", [5.0, -8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2]),
    ("fullbasstreble", "Bass & treble", [4.0, 7.2, 5.6, 0.0, -7.2, -4.8, 1.6, 8.0, 11.2, 12.0, 12.0]),
    ("fulltreble", "Full treble", [3.0, -9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8]),
    ("headphones", "Headphones", [4.0, 4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4]),
    ("largehall", "Large hall", [5.0, 10.4, 10.4, 5.6, 5.6, 0.0, -4.8, -4.8, -4.8, 0.0, 0.0]),
    ("live", "Live", [7.0, -4.8, 0.0, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4]),
    ("party", "Party", [6.0, 7.2, 7.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 7.2, 7.2]),
    ("pop", "Pop", [6.0, -1.6, 4.8, 7.2, 8.0, 5.6, 0.0, -2.4, -2.4, -1.6, -1.6]),
    ("reggae", "Reggae", [8.0, 0.0, 0.0, 0.0, -5.6, 0.0, 6.4, 6.4, 0.0, 0.0, 0.0]),
    ("rock", "Rock", [5.0, 8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2]),
    ("ska", "Ska", [6.0, -2.4, -4.8, -4.0, 0.0, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6]),
    ("soft", "Soft", [5.0, 4.8, 1.6, 0.0, -2.4, 0.0, 4.0, 8.0, 9.6, 11.2, 12.0]),
    ("softrock", "Soft rock", [6.0, 4.0, 4.0, 2.4, 0.0, -4.0, -5.6, -3.2, 0.0, 2.4, 8.8]),
    ("techno", "Techno", [5.0, 8.0, 5.6, 0.0, -5.6, -4.8, 0.0, 8.0, 9.6, 9.6, 8.8]),
];

/// Effects.js presetOptions(): the eighteen presets, in its order
pub const EQ_OPTIONS: &[(&str, &str)] = &[
    ("flat", "Flat"), ("classical", "Classical"), ("club", "Club"), ("dance", "Dance"), ("fullbass", "Full bass"),
    ("fullbasstreble", "Bass & treble"), ("fulltreble", "Full treble"), ("headphones", "Headphones"),
    ("largehall", "Large hall"), ("live", "Live"), ("party", "Party"), ("pop", "Pop"), ("reggae", "Reggae"),
    ("rock", "Rock"), ("ska", "Ska"), ("soft", "Soft"), ("softrock", "Soft rock"), ("techno", "Techno"),
    // Effects.js:27 appends ['custom', 'Custom'] - the state a preset falls into once a band is moved
    ("custom", "Custom"),
];

/// Effects.js BAND_LABELS, for the eleven sliders' labels
pub const EQ_BANDS: [&str; 11] = ["Preamp", "60 Hz", "170 Hz", "310 Hz", "600 Hz", "1 KHz", "3 KHz", "6 KHz", "12 KHz", "14 KHz", "16 KHz"];

/// `eq` as the eleven numbers the equalizer takes, from the JSON array the reference stores
fn eq_values(settings: &crate::settings::Settings) -> [f32; 11] {
    let mut out = [0.0f32; 11];
    let raw = settings.get_str("eq", "[12.0,0,0,0,0,0,0,0,0,0,0]");
    if let Ok(v) = serde_json::from_str::<Vec<f32>>(&raw) {
        for (i, x) in v.iter().take(11).enumerate() {
            out[i] = *x;
        }
    }
    out
}

/// EffectRows.qml:16 `band(i, v)`: the band written back, the preset marked custom unless it already is, the
/// equalizer switched on, and VLC told
fn set_eq_band(cx: &mut Ctx, i: usize, v: f32) {
    let mut eq = eq_values(cx.settings);
    eq[i] = v;
    cx.settings.set_str("eq", &serde_json::to_string(&eq.to_vec()).unwrap_or_default());
    if cx.settings.get_str("eqPreset", "flat") != "custom" {
        cx.settings.set_str("eqPreset", "custom");
    }
    if !cx.settings.get_bool("eqOn", false) {
        cx.settings.set_bool("eqOn", true);
    }
    if let Some(p) = cx.player.as_deref_mut() {
        p.set_equalizer(Some(eq));
    }
}


/// Engine.qml:34 `onChanged`: a change to comp*/reverb*/widen* re-applies the audio filters while the same file plays.
/// The reference sets them as variables on the player and on its audio output, which rebuilds the filters in place
/// (vlcplayer.cpp:670-682). This port reaches the same filters through media options, and libVLC takes those when the
/// media is set, so the file is opened again at the position it is at - the sound changes at once, with the short
/// re-init a new open costs. Logged in docs/differences.md.
fn reapply_audio_filters(cx: &mut Ctx) {
    let Some(p) = cx.player.as_deref_mut() else { return };
    let src = p.source.clone();
    if src.is_empty() || !(cx.settings.get_bool("compOn", false) || cx.settings.get_bool("reverbOn", false) || cx.settings.get_bool("widenOn", false)) {
        return;
    }
    let at = p.time().max(0);
    let options = crate::ui::main_window::open_options(cx.settings, &src);
    p.open(&src, at, &options);
    crate::log::line(&format!("audio filters re-applied on the playing file: {src} at {at} ms"));
}

/// The bands of a stored preset, or None for "custom" and for a name this port does not know.
pub fn eq_bands(preset: &str) -> Option<[f32; 11]> {
    EQ_PRESETS.iter().find(|(k, _, _)| *k == preset).map(|(_, _, b)| *b)
}

/// QuickPanel.qml:58-61 subPreset(): the four subtitle presets, each [subFont, subSize, subColor, subOutline, subBg]
const SPRESETS: &[(&str, &str, [&str; 5])] = &[
    ("", "Default", ["Segoe UI", "100", "#ffffff", "#0c0c0c", "60"]),
    ("big", "Large and yellow", ["Segoe UI", "150", "#ffe14d", "#000000", "0"]),
    ("cinema", "Cinema", ["Georgia", "115", "#f0f0f0", "#000000", "0"]),
    ("clean", "No background", ["Arial", "100", "#ffffff", "#000000", "0"]),
];

/// QuickPanel.qml:59-61: the preset's five values onto the subtitle settings, all at once
fn apply_spreset(cx: &mut Ctx, key: &str) {
    let Some((_, _, values)) = SPRESETS.iter().find(|(k, _, _)| *k == key) else { return };
    let keys = ["subFont", "subSize", "subColor", "subOutline", "subBg"];
    for (i, k) in keys.iter().enumerate() {
        cx.settings.set_str(k, values[i]);
    }
}

const R_UPD: &str = "No updater: this port is built and shipped by hand.";
const R_ONBOARD: &str = "No welcome screen: this port has no onboarding.";
const R_LOG: &str = "No ffmpeg log: this port writes its own log (log.rs).";
const R_CROP: &str = "No crop, rotate, zoom or mirror: the picture is shown as it comes.";
/// AudioPage.qml:31: the ceiling - No limit is 200 %, the rest of the list steps down to 50 %
const MAX_VOLUME: &[(&str, &str)] = &[
    ("200", "No limit"),
    ("100", "100 %"),
    ("90", "90 %"),
    ("80", "80 %"),
    ("70", "70 %"),
    ("60", "60 %"),
    ("50", "50 %"),
];
const R_OUTDEV: &str = "No audio-output choice: the libVLC output is left at its default.";
const R_SYNC: &str = "No delay engine: libVLC's audio and subtitle delays are not set by this port.";
const R_LIVE: &str = "No Whisper engine: live subtitles are not ported.";
/// livesubs.cpp:75-84: whisper.cpp's models with the sizes the download shows before it starts
const LIVE_MODELS: &[(&str, &str)] = &[
    ("tiny", "Tiny - 75 MB"),
    ("tiny.en", "Tiny (English) - 75 MB"),
    ("base", "Base - 142 MB"),
    ("small", "Small - 466 MB"),
    ("large-v3-turbo-q5_0", "Large v3 Turbo - 547 MB"),
];

/// Whisper's own language codes, the ones a person is likely to need here first (livesubs.cpp takes a code or "auto")
const LIVE_LANGS: &[(&str, &str)] = &[
    ("auto", "Detect"),
    ("en", "English"),
    ("ar", "العربية"),
    ("fr", "Français"),
    ("es", "Español"),
    ("de", "Deutsch"),
    ("nl", "Nederlands"),
    ("tr", "Türkçe"),
];
/// the speech engine is ported (speech-dispatcher on Linux, SAPI on Windows), so the reason a Voice row can have
/// nothing behind it is the system's own: it has no voice engine, or an engine with no voices (difference #11)
const R_TTS: &str = "No voice engine on this system: there are no voices to choose, so reading aloud stays off.";
const R_YTDLP: &str = "No yt-dlp: links to video sites are not resolved by this port.";
const R_REPO: &str = "The project's own repository does not exist yet, so this link is disabled.";
const R_EXT: &str = "No extension engine: .velaext themes, fonts, SoundFonts and stations are not ported.";
const R_REC_AUDIO: &str = "The reference declares recAudio and reads it nowhere, so the switch changes nothing there and nothing here.";
const R_WEB: &str = "No browser opener: this port opens files and folders only.";
const R_EQ: &str = "The compressor, spatial audio and stereo widening work in the player's quick settings (Audio tab). This page does not draw its own rows for them yet.";

// ---- GeneralPage.qml ----
const GENERAL: &[Row] = &[
    r("Appearance", "Interface language", Kind::Select("uiLang", crate::i18n::DEFAULT_LANG, LANGS)),
    r("Appearance", "Theme", Kind::Select("theme", "dark", THEMES)),
    r("Appearance", "Theme from an extension", Kind::ExtTheme),
    // GeneralPage.qml:20: `min: 75, max: 150, step: 5, path: "uiScale", fmt: v => v + "%", ticks: 2`
    r("Appearance", "Interface size", Kind::Slider("uiScale", 100.0, 75.0, 150.0, 5.0, "%")),
    r("Appearance", "Accent color", Kind::Swatches("accent", ACCENTS)),
    // GeneralPage.qml:27: `defNote.text = ctl.setDefaultPlayer()` - the reference registers nothing; it opens
    // Windows' own Default apps page and puts the sentence it returns under the row (system.cpp:305-318)
    r("Default player", "Open videos and music with yPlayer", Kind::Action("set_default", "Set as default player")),
    r("Default player", "", Kind::DefaultNote),
    r("Startup", "Start page", Kind::Select("startView", "videos", VIEWS)),
    r("Startup", "Show confirmation and error dialogs", Kind::Toggle("confirmDialogs", true)),
    r("Startup", "Check for updates automatically", Kind::Dead(Form::Toggle, R_UPD)),
    r("Startup", "Show welcome screen again", Kind::Dead(Form::Button("Start onboarding"), R_ONBOARD)),
    r("Diagnostics", "Save a log", Kind::Dead(Form::Toggle, R_LOG)),
    r("Diagnostics", "Log file", Kind::Dead(Form::Text("yPlayer.log"), R_LOG)),
    r("Diagnostics", "Log details", Kind::Dead(Form::Select("Errors only"), R_LOG)),
];

// ---- InterfacePage.qml ----
const INTERFACE: &[Row] = &[
    // Rail.qml:12 (Main.qml:198): the rail 200px wide with the views' names, and the library panel hidden meanwhile
    r("Layout", "Sidebar with labels", Kind::Toggle("navExpanded", false)),
    r("Layout", "Show the file name in the title bar", Kind::Toggle("titleName", true)),
    r("Layout", "Show the folder in the title bar", Kind::Toggle("titleFolder", true)),
    // library.cpp:95-100 setCleanNames(): every name in the library is read again when this changes
    r("Layout", "Clean up titles", Kind::Toggle("cleanTitles", true)),
    // Main.qml:751-765 (#148): "last" is the size and place the window was left at, kept only while that place is
    // still on a screen and the size is at least 400x300; "maximized"; "normal" is the app's own size
    r("Layout", "Window at start", Kind::Select("startWindow", "last", START_WINDOW)),
    // InterfacePage.qml (#176): a file opened from outside gets its own window, and what plays goes on
    r("Layout", "Open files in a new window", Kind::Toggle("newWindow", false)),
    unread("Layout", "Picture-in-picture button in the title bar", "titlePip", Form::Toggle),
    r("Layout", "Call the music section \"Audio\"", Kind::Toggle("audioLabel", false)),
    r("Layout", "Rounded window corners", Kind::Value("Set by Windows")),
    r("Layout", "Hide sidebar while media plays", Kind::Toggle("autoHideSide", true)),
    // Main.qml:1113 (#110): the player moves aside for the queue, or the queue lies over the video
    r("Layout", "Queue beside the video", Kind::Toggle("queueBeside", false)),
    r("Layout", "Resize window to the video", Kind::Toggle("fitWindow", false)),
    r("Layout", "Show mini player while browsing", Kind::Toggle("miniPlayer", true)),
    // SeekBar.qml:102-166 (#seekPreview): the card with the frame at that moment, the chapter name and the time
    r("Layout", "Show preview when hovering the timeline", Kind::Toggle("seekPreview", false)),
    // SeekBar.qml:17-46 (#114): the song's loudness as bars in the track
    r("Layout", "Waveform in the timeline for music", Kind::Toggle("waveform", true)),
    r("Layout", "Show thumbnails", Kind::Toggle("showThumbs", true)),
    // Card.qml:121-123 (#168): the label with the title, length, size and date, after the mouse rests on a card
    r("Layout", "Show details when pointing at a file", Kind::Toggle("cardInfo", true)),
    r("Layout", "Dim watched items", Kind::Toggle("dimWatched", true)),
    // PlayerView.qml:190-216: the music's background - the cover blurred, two of its colours, black, or the stage
    r("Music player", "Background", Kind::Select("audioBg", "blur", AUDIO_BG)),
    // PlayerView.qml:215: `(Settings.values.audioBgDim ?? 65) / 100` over the background
    r("Music player", "Background dimming", Kind::Slider("audioBgDim", 65.0, 0.0, 90.0, 5.0, "%")),
    // PlayerView.qml:223: a square of min(width, height) * coverSize / 100
    r("Music player", "Cover size", Kind::Slider("coverSize", 40.0, 15.0, 100.0, 5.0, "%")),
    note("Music player", "Press Y or use the button in the corner of the player to switch between the cover and the lyrics."),
    r("Player controls", "Previous / next", Kind::Toggle("ctl.prevnext", true)),
    r("Player controls", "The buttons beside play", Kind::Select("skipMode", "files", SKIP_MODE)),
    r("Player controls", "Skip seconds", Kind::TextInput("skipSecs", "10")),
    r("Player controls", "Play / pause", Kind::Toggle("ctl.play", true)),
    r("Player controls", "Time", Kind::Toggle("ctl.time", true)),
    r("Player controls", "Video quality", Kind::Toggle("ctl.quality", true)),
    r("Player controls", "Volume", Kind::Toggle("ctl.volume", true)),
    // InterfacePage.qml:50: the control bar's speed cell, turned off here - the switch the reference has and this page
    // never drew, so the key was honoured by the bar and unreachable from the interface
    r("Player controls", "Speed", Kind::Toggle("ctl.speed", true)),
    r("Player controls", "Volume bar shape", Kind::Select("volShape", "bar", VOL_SHAPE)),
    r("Player controls", "Audio", Kind::Toggle("ctl.audio", true)),
    r("Player controls", "Subtitles", Kind::Toggle("ctl.subs", true)),
    r("Player controls", "Settings", Kind::Toggle("ctl.settings", true)),
    r("Player controls", "Queue", Kind::Toggle("ctl.queue", true)),
    r("Player controls", "Library / player", Kind::Toggle("ctl.library", true)),
    note("Player controls", "Hidden controls still work with the keyboard. Press F1 for all shortcuts."),
    r("Fullscreen", "Hide the mouse cursor", Kind::Toggle("hideCursor", true)),
    r("Fullscreen", "Hide cursor and controls after", Kind::Slider("hideCursorDelay", 2.5, 1.0, 10.0, 0.5, " s")),
];

// ---- PrivacyPage.qml ----
const PRIVACY: &[Row] = &[
    // Playback.qml:68 / PrivacyPage.qml:11: only while this is on does what plays go to the front of Recent
    r("History", "Remember recently played", Kind::Toggle("rememberRecent", true)),
    r("History", "Remember playback position", Kind::Toggle("resume", true)),
    r("History", "Clear recent items", Kind::Dead(Form::Button("Clear"), "Not read by this port: no recent list is kept.")),
    r("History", "Clear playback positions", Kind::Action("clear_positions", "Clear")),
    r("History", "Clear thumbnail cache", Kind::Dead(Form::Button("Clear"), "Not read by this port: the thumbnail files are the reference's own cache.")),
    r("History", "Clear network history", Kind::Dead(Form::Button("Clear"), "Not read by this port: no network history is kept.")),
    note("Data", "yPlayer does not collect any data. Everything is stored locally on this device."),
    r("Data", "Privacy policy", Kind::Dead(Form::Button("Open"), R_WEB)),
];

// ---- ControlsPage.qml: Playback.qml's actions list, in its order, with the reference's default keys ----
const CONTROLS: &[Row] = &[
    r("Keyboard shortcuts", "Play / pause", Kind::Keys("playPause")),
    r("Keyboard shortcuts", "Stop", Kind::Keys("stop")),
    r("Keyboard shortcuts", "Next", Kind::Keys("next")),
    r("Keyboard shortcuts", "Previous", Kind::Keys("prev")),
    r("Keyboard shortcuts", "Hold for 2× speed", Kind::Keys("fastHold")),
    r("Keyboard shortcuts", "Seek forward", Kind::Keys("seekFwd")),
    r("Keyboard shortcuts", "Seek backward", Kind::Keys("seekBack")),
    r("Keyboard shortcuts", "Seek 3 s forward", Kind::Keys("seekFwdShort")),
    r("Keyboard shortcuts", "Seek 3 s backward", Kind::Keys("seekBackShort")),
    r("Keyboard shortcuts", "Seek 1 min forward", Kind::Keys("seekFwdMin")),
    r("Keyboard shortcuts", "Seek 1 min backward", Kind::Keys("seekBackMin")),
    r("Keyboard shortcuts", "Seek 5 min forward", Kind::Keys("seekFwd5Min")),
    r("Keyboard shortcuts", "Seek 5 min backward", Kind::Keys("seekBack5Min")),
    r("Keyboard shortcuts", "Volume up", Kind::Keys("volUp")),
    r("Keyboard shortcuts", "Volume down", Kind::Keys("volDown")),
    r("Keyboard shortcuts", "Mute", Kind::Keys("mute")),
    r("Keyboard shortcuts", "Fullscreen", Kind::Keys("fullscreen")),
    r("Keyboard shortcuts", "Picture-in-picture on / off", Kind::Keys("pip")),
    r("Keyboard shortcuts", "Library / player", Kind::Keys("library")),
    r("Keyboard shortcuts", "Show / hide queue", Kind::Keys("queue")),
    r("Keyboard shortcuts", "Show / hide sidebar", Kind::Keys("sidebar")),
    r("Keyboard shortcuts", "Rescan", Kind::Keys("rescan")),
    r("Keyboard shortcuts", "Show lyrics", Kind::Keys("lyrics")),
    r("Keyboard shortcuts", "Cycle subtitle track", Kind::Keys("subs")),
    r("Keyboard shortcuts", "Live subtitles on / off", Kind::Keys("liveSubs")),
    r("Keyboard shortcuts", "Read subtitles aloud on / off", Kind::Keys("readAloud")),
    r("Keyboard shortcuts", "Cycle audio track", Kind::Keys("audio")),
    r("Keyboard shortcuts", "Subtitle delay −", Kind::Keys("subMinus")),
    r("Keyboard shortcuts", "Subtitle delay +", Kind::Keys("subPlus")),
    r("Keyboard shortcuts", "Sync subtitles automatically", Kind::Keys("subSync")),
    r("Keyboard shortcuts", "Snapshot", Kind::Keys("snapshot")),
    r("Keyboard shortcuts", "Record", Kind::Keys("record")),
    r("Keyboard shortcuts", "Slower", Kind::Keys("slower")),
    r("Keyboard shortcuts", "Normal speed", Kind::Keys("normalSpeed")),
    r("Keyboard shortcuts", "Next frame", Kind::Keys("frameNext")),
    r("Keyboard shortcuts", "Previous frame", Kind::Keys("framePrev")),
    r("Keyboard shortcuts", "Next chapter / bookmark", Kind::Keys("nextChapter")),
    r("Keyboard shortcuts", "Previous chapter / bookmark", Kind::Keys("prevChapter")),
    r("Keyboard shortcuts", "Add bookmark", Kind::Keys("bookmark")),
    r("Keyboard shortcuts", "A-B repeat (set A, set B, off)", Kind::Keys("abRepeat")),
    r("Keyboard shortcuts", "Chapters and bookmarks", Kind::Keys("bookmarks")),
    r("Keyboard shortcuts", "DVD menu", Kind::Keys("dvdMenu")),
    r("Keyboard shortcuts", "Audio delay − (sound earlier)", Kind::Keys("audioEarlier")),
    r("Keyboard shortcuts", "Audio delay + (sound later)", Kind::Keys("audioLater")),
    note("Keyboard shortcuts", "Click Change and press the new key. Esc cancels, Backspace removes the key. A key can belong to one action only."),
    r("Keyboard shortcuts", "Reset to defaults", Kind::ResetKeys),
    r("Mouse", "Scroll wheel in player", Kind::Select("wheel", "volume", WHEEL)),
    r("Mouse", "Left-click in player", Kind::Select("leftClick", "play", LEFT_CLICK)),
    r("Mouse", "Double-click in player", Kind::Select("dblclick", "fullscreen", DBL_CLICK)),
    r("Mouse", "Right-click in player", Kind::Select("rightClick", "menu", RIGHT_CLICK)),
    r("Mouse", "Middle-click in player", Kind::Select("middleClick", "none", MIDDLE_CLICK)),
    r("Mouse", "Scroll speed", Kind::Slider("scrollSpeed", 150.0, 50.0, 400.0, 50.0, "%")),
    note("Mouse", "How far the mouse wheel scrolls the library, lists and settings. 100% is your system's own speed."),
];

// ---- PlaybackPage.qml ----
// PerformancePage.qml:11: the reference appends one sentence on Linux, where Automatic is the processor
#[cfg(target_os = "linux")]
const HW_INFO: &str = "Decodes video on the graphics card instead of the processor: much less work for 4K and HEVC films, so a laptop stays cooler and quieter. Automatic uses Direct3D 11 (DXVA2 on older systems). Off: only the processor, for a graphics driver that shows a wrong picture. Applies at once. On Linux, Automatic uses the processor: choose VA-API to decode on the graphics card.";
#[cfg(not(target_os = "linux"))]
const HW_INFO: &str = "Decodes video on the graphics card instead of the processor: much less work for 4K and HEVC films, so a laptop stays cooler and quieter. Automatic uses Direct3D 11 (DXVA2 on older systems). Off: only the processor, for a graphics driver that shows a wrong picture. Applies at once.";

const SKIP_MODE: &[(&str, &str)] = &[("files", "Previous / next file"), ("skip", "Skip")];
/// InterfacePage.qml:31-33: Background - Blur, Gradient, Black, Default (the normal stage)
/// InterfacePage.qml:15-16 (#148): Window at start
const START_WINDOW: &[(&str, &str)] = &[("last", "As last time"), ("maximized", "Maximized"), ("normal", "Normal size")];
/// The two languages the app carries. Each is written in itself: a language picker that translates its own options is
/// no use to the person looking for their own language in it.
const LANGS: &[(&str, &str)] = &[("ar", "العربية"), ("en", "English")];

const AUDIO_BG: &[(&str, &str)] = &[("blur", "Blur"), ("gradient", "Gradient"), ("black", "Black"), ("stage", "Default")];

const VOL_SHAPE: &[(&str, &str)] = &[("bar", "Bar"), ("cone", "Cone")];

const SUB_ENCODING: &[(&str, &str)] = &[
    ("auto", "Automatic"),
    ("1252", "Western (Windows-1252)"),
    ("1250", "Central European (1250)"),
    ("1251", "Cyrillic (1251)"),
    ("1253", "Greek (1253)"),
    ("1254", "Turkish (1254)"),
    ("1255", "Hebrew (1255)"),
    ("1256", "Arabic (1256)"),
    ("1257", "Baltic (1257)"),
    ("1258", "Vietnamese (1258)"),
    ("utf8", "UTF-8"),
];

#[cfg(target_os = "windows")]
const HW_DECODE: &[(&str, &str)] = &[("auto", "Automatic"), ("d3d11va", "Direct3D 11"), ("dxva2", "DXVA2"), ("off", "Off")];
#[cfg(target_os = "linux")]
const HW_DECODE: &[(&str, &str)] = &[("auto", "Automatic"), ("vaapi", "VA-API"), ("off", "Off")];
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
const HW_DECODE: &[(&str, &str)] = &[("auto", "Automatic"), ("off", "Off")];

const NET_BUFFER: &[(&str, &str)] = &[("0", "Default"), ("1", "1 second"), ("3", "3 seconds"), ("5", "5 seconds"), ("10", "10 seconds"), ("30", "30 seconds"), ("60", "60 seconds")];

const MAX_QUALITY: &[(&str, &str)] = &[("0", "Best available"), ("1080", "1080p"), ("720", "720p"), ("480", "480p"), ("360", "360p")];

const PLAYBACK: &[Row] = &[
    // PlaybackPage.qml:8 (#131): a player property (set_fast_seek), applied on the version change and on the change
    r("Engine", "Fast seek", Kind::Toggle("fastSeek", false)),
    // Engine.qml:96-99: the extensions whose files play through the reference's own FFmpeg stream
    r("Engine", "Always play with FFmpeg", Kind::TextInput("classicTypes", "e.g. tgv, bik")),
    // PlaybackPage.qml:12 (#141): read by open_options_len as :network-caching, and the adaptive buffer from 30 s
    r("Engine", "Network buffer", Kind::Select("netBuffer", "0", NET_BUFFER)),
    // Engine.qml:31-38 (#123): parsed by extra_args(), given to libVLC at the start and to every media as :name=value
    r("Engine", "Extra VLC options", Kind::TextInput("vlcArgs", "e.g. --network-caching=60000")),
    // PlaybackPage.qml:18 (#127): the ceiling for streams that come in several qualities, read by open_options_len
    r("Engine", "Maximum stream quality", Kind::Select("maxQuality", "0", MAX_QUALITY)),
    r("Defaults", "Repeat", Kind::Select("repeat", "off", REPEAT)),
    r("Defaults", "Shuffle", Kind::Toggle("shuffle", false)),
    r("Defaults", "Autoplay next item", Kind::Toggle("autoNext", true)),
    r("Defaults", "Move files to the trash after playing", Kind::Toggle("trashAfter", false)),
    r("Defaults", "Resume where you left off", Kind::Select("resumeMode", "always", RESUME_MODE)),
    // Main.qml:118 (#110): nothing else is queued after the file that was chosen
    r("Defaults", "Play only the file you choose", Kind::Toggle("playOne", false)),
    r("Defaults", "Skip interval", Kind::Select("jump", "10", JUMPS)),
];

// ---- VideoPage.qml ----
const VIDEO: &[Row] = &[
    r("Playback mode", "Default aspect ratio", Kind::Select("aspect", "", ASPECT)),
    r("Playback mode", "HDR to SDR", Kind::Toggle("hdrToSdr", true)),
    r("Playback mode", "Remove black bars automatically", Kind::Toggle("autoCrop", false)),
    r("Playback mode", "Deinterlacing", Kind::Select("deinterlace", "auto", DEINTERLACE)),
    // VideoPage.qml:19 (#126): the reference's `Toggle { path: "audioOnly" }`. The engine side was already here -
    // open_options_len pushes `:no-video` (the reference's own option) and `opts_watch` reopens what plays when it
    // changes - and player_view hides the picture on it; only the row was drawn dead.
    r("Playback mode", "Sound only", Kind::Toggle("audioOnly", false)),
    r("Playback mode", "Power saving", Kind::Toggle("powerSave", false)),
    r("Snapshots", "Format", Kind::Select("snapshotFormat", "png", SNAP_FORMAT)),
    r("Snapshots", "Folder", Kind::FolderRow("snapshotDir")),
    // Main.qml:1228: the sampler the picture is drawn with (vf.upscale), the same setting the video menu carries
    r("Filters", "Sharp upscaling", Kind::Toggle("vf.upscale", false)),
    // VideoPage.qml:37-38 / Main.qml:359 resetVideoFilters(): every video filter back to its default at once
    r("Filters", "Reset video filters", Kind::Action("reset_vf", "Reset video filters")),
];

// ---- AudioPage.qml (the reference shows the effects only in its Pro build) ----
const AUDIO: &[Row] = &[
    // AudioPage.qml's own equalizer block (EffectRows.qml with vertical: true): the switch, the preset, the eleven
    // upright sliders - live now that the equalizer is (0.8.114). The Effects rows below stay as the note says.
    r("Equalizer", "Equalizer", Kind::Toggle("eqOn", false)),
    r("Equalizer", "Equalizer preset", Kind::Select("eqPreset", "flat", EQ_OPTIONS)),
    // EffectRows.qml:21-41 on the settings page (`vertical: true`): the eleven upright sliders in a Collapse that
    // starts open, its labels "Close equalizer" / "Open equalizer"
    g(7, "Equalizer", "Close equalizer", Kind::Collapse(7, true, "Open equalizer", "Close equalizer", 0.0)),
    g(7, "Equalizer", "", Kind::EqBands),
    note("Effects", R_EQ),
    // AudioPage.qml: Engine.qml:24 - `setStereo(surround === false)`: on keeps the file's own channels, off downmixes
    r("Speakers", "Surround sound (5.1 / 7.1)", Kind::Toggle("surround", true)),
    dead("Speakers", "Passthrough (Dolby / DTS to receiver)", Form::Toggle, R_OUTDEV),
    r("Tracks and languages", "Preferred language", Kind::TextInput("audioLang", "e.g. en, nl")),
    // AudioPage.qml:29-31 (#139): the volume scaled by this, capped by Maximum volume below it
    r("Volume", "Volume boost", Kind::Slider("gain", 100.0, 0.0, 200.0, 1.0, "%")),
    // AudioPage.qml:30-31 (#139): the ceiling on what leaves the app, whatever the bar, the wheel or the keys say
    r("Volume", "Maximum volume", Kind::Select("maxVolume", "200", MAX_VOLUME)),
    r("Audio sync", "Audio delay", Kind::SignedSlider("audioDelay", 0.0, -1000.0, 1000.0, 10.0, " ms")),
    // AudioPage.qml:41-49: the SoundFont, the one an extension adds (only while there is one), and the two buttons
    r("MIDI", "SoundFont", Kind::SoundFont),
    r("MIDI", "SoundFont from an extension", Kind::ExtSoundfont),
    r("MIDI", "Choose SoundFont", Kind::Action("sf_pick", "Choose SoundFont")),
    r("MIDI", "Use the built-in SoundFont", Kind::Action("sf_builtin", "Use built-in")),
];

// SubtitlesPage.qml:97-101: the three lists of the Read aloud section, in the reference's own order
const READ_RATE: &[(&str, &str)] = &[("-6", "Slow"), ("-3", "A little slower"), ("0", "Normal"), ("3", "A little faster"), ("6", "Fast"), ("10", "Fastest")];
const READ_VOLUME: &[(&str, &str)] = &[("50", "50 %"), ("75", "75 %"), ("100", "100 %")];
const READ_DUCK: &[(&str, &str)] = &[("100", "Unchanged"), ("60", "60 %"), ("40", "40 %"), ("20", "20 %"), ("0", "Silent")];

// ---- SubtitlesPage.qml ----
const SUBTITLES: &[Row] = &[
    r("Tracks and languages", "Load subtitles automatically", Kind::Toggle("subAuto", true)),
    // SubtitlesPage.qml:15-16 (#158): the character set the subtitle reader uses, ffmpeg's -sub_charenc here
    r("Tracks and languages", "Character set of subtitle files", Kind::Select("subEncoding", "auto", SUB_ENCODING)),
    r("Tracks and languages", "Preferred language", Kind::TextInput("subLang", "e.g. en, nl")),
    r("Appearance", "Font", Kind::FontSelect),
    r("Appearance", "Size", Kind::Slider("subSize", 100.0, 50.0, 250.0, 1.0, "%")),
    r("Appearance", "Text color", Kind::ColorField("subColor")),
    r("Appearance", "Outline color", Kind::ColorField("subOutline")),
    r("Appearance", "Background opacity", Kind::Slider("subBg", 60.0, 0.0, 100.0, 1.0, "%")),
    r("Appearance", "Drop shadow", Kind::Toggle("subShadow", false)),
    // SubtitlesPage.qml (#132): live subtitles are live now - the reader in src/livesubs.rs - so the section's rows
    // are real ones: the language, the English translation, and the model file the reader loads
    note("Live subtitles (Whisper)", "Whisper listens to what is playing and writes what is said, on this computer; nothing is sent anywhere. Turn it on and off with V. It needs a model: Tiny is the fastest, Base is the one to start with, Small and Large v3 Turbo are better and slower. Download one below, or choose a model file you already have."),
    r("Live subtitles (Whisper)", "Language", Kind::Select("liveLang", "auto", LIVE_LANGS)),
    r("Live subtitles (Whisper)", "Translate into English", Kind::Toggle("liveTranslate", false)),
    r("Live subtitles (Whisper)", "Model", Kind::Select("liveModelId", "base", LIVE_MODELS)),
    r("Live subtitles (Whisper)", "Download the model", Kind::Action("live_download", "Download")),
    r("Live subtitles (Whisper)", "Choose a model file", Kind::Action("live_pick", "Choose…")),
    r("Live subtitles (Whisper)", "Model file (advanced)", Kind::TextInput("liveModel", "ggml-base.bin")),
    // SubtitlesPage.qml:88-102 (#138): the section's note, then the switch, the voice, the speed, the reader's
    // volume and how far the film's own sound goes down. The values and their defaults are the reference's
    // (defaults.json:84-88); the voice list is the engine's own, as `readSec.ra.voiceOptions` is (:96)
    note("Read aloud", "The computer's own voices read the subtitles aloud, also the live subtitles. On Windows these are the narrator voices; more come with a language pack (Settings → Time & language → Speech). Nothing is sent anywhere. Turn it on and off with T."),
    r("Read aloud", "Read subtitles aloud", Kind::Toggle("readAloud", false)),
    r("Read aloud", "Voice", Kind::TtsVoice),
    r("Read aloud", "Speed", Kind::Select("readRate", "0", READ_RATE)),
    r("Read aloud", "Voice volume", Kind::Select("readVolume", "100", READ_VOLUME)),
    r("Read aloud", "Film sound while reading", Kind::Select("readDuck", "40", READ_DUCK)),
    // SubtitlesPage.qml:104-107: `OsAccount { subs: page.ctl.subs }` - the whole account block, not a row with a
    // button (OsAccount.qml)
    r("Online subtitles (OpenSubtitles)", "", Kind::OsAccount),
    // live since the .lrc is read and drawn for a file that is not in the library either (main_window.rs:1074):
    // lrcAuto is what the open path asks, lyricsView is what shows the screen
    r("Lyrics", "Load lyrics (.lrc) automatically", Kind::Toggle("lrcAuto", true)),
    r("Lyrics", "Show lyrics full-screen for music", Kind::Toggle("lyricsView", true)),
    // SubtitlesPage.qml:111: `min: 50, max: 300, path: "lyricsSize"` - the lyrics view already reads it
    // (lyrics_view.rs:95, the reference's own formula in LyricsView.qml:12), so only the row was missing
    r("Lyrics", "Lyrics text size", Kind::Slider("lyricsSize", 100.0, 50.0, 300.0, 1.0, "%")),
    note("Lyrics", "Separate from the subtitle size above. Lyrics shown as subtitles use the subtitle size."),
    // SubtitlesPage.qml:113-140: the fonts you added (their own list), then the primary "Add font file…" button
    r("Your fonts", "", Kind::CustomFonts),
    r("Your fonts", "", Kind::Action("add_font", "Add font file…")),
];

// ---- NetworkPage.qml ----
const NETWORK: &[Row] = &[
    dead("Video sites", "Links to video sites", Form::Select("Play them"), R_YTDLP),
    dead("Video sites", "yt-dlp", Form::Text("Not downloaded"), R_YTDLP),
    dead("Video sites", "Sign in with the cookies of", Form::Select("Off"), R_YTDLP),
    // NetworkPage.qml:36: `page.ctl.closeSettings(); page.ctl.doAct("url")`
    r("Streams", "Open network stream", Kind::Action("network", "Open…")),
    // NetworkPage.qml:39-58 .histlist: the streams opened before, newest first, each with a play button; the note
    // "No streams opened yet." when there are none, drawn by the row itself
    r("Streams", "", Kind::Streams),
];

// ---- PerformancePage.qml ----
const PERFORMANCE: &[Row] = &[
    // PerformancePage.qml:10-14 (#159/#171): read by open_options_len as :avcodec-hw, with the platform's own list
    r("Video decoding", "Hardware decoding", Kind::Select("hwDecode", "auto", HW_DECODE)),
    // PerformancePage.qml:15-19: the row exists on Windows only (`shown: Qt.platform.os === "windows" && !System.store`),
    // and there it writes Windows' own per-app GPU preference into the registry for yPlayer's own exe, then shows
    // "Applies after a restart of Vela" when Windows takes it (src/gpu.rs). The `shown` condition is this cfg, so the
    // row is built into the Windows exe and left out of a build for another system, as the reference leaves it out.
    #[cfg(target_os = "windows")]
    r("Video decoding", "Graphics card", Kind::Gpu),
    // PerformancePage.qml:22-24: whether the probe makes the picture at all (library.cpp's m_thumbs, from `thumbs`);
    // InterfacePage.qml:27 `showThumbs` is the separate question of drawing it, and that row stays on its own page
    r("Library", "Generate thumbnails", Kind::Toggle("thumbs", true)),
];

// ---- RecordingPage.qml ----
const RECORDING: &[Row] = &[
    r("Recording", "Recording folder", Kind::FolderRow("recDir")),
    // RecordingPage.qml:13: the reference declares `recAudio` in defaults.json and reads it nowhere - not the QML, not
    // the C++ - so the row does nothing there and does nothing here. The reference's defect, kept as it is.
    dead("Recording", "Include audio", Form::Toggle, R_REC_AUDIO),
    note("Recording", "Press R (or Shift+R) during playback to record."),
];

// ---- ExtensionsPage.qml ----
const EXTENSIONS: &[Row] = &[
    note("Installed", "No extensions installed."),
    note("Installed", "Install one below, or drop a .velaext file here."),
    dead("Installed", "Install from file…", Form::Button("Install from file…"), R_EXT),
    dead("Installed", "Find more extensions", Form::Button("Find more extensions"), R_EXT),
    note("Get extensions", R_EXT),
    note("Get extensions", "Extensions add colour themes, SoundFonts for MIDI, fonts for subtitles and radio or TV stations. They hold no programs, only that data."),
];

// ---- AboutPage.qml (its head, its note and its credits; the head is drawn by show()) ----
const ABOUT: &[Row] = &[
    note("About", "Plays with libVLC, the engine of VLC media player. Not made by or affiliated with VideoLAN, the makers of VLC."),
    r("Updates", "Check for updates automatically", Kind::Dead(Form::Toggle, R_UPD)),
    dead("Updates", "Check for updates", Form::Button("Check for updates"), R_UPD),
    // AboutPage.qml:38: `page.ctl.dialog("dialogs/WhatsNew.qml", { since: "" })` - the port has the dialog
    // (whatsnew.rs) and opens it from the "…" menu (main_window.rs:5117); this row opens the same one
    r("Updates", "What's new", Kind::Action("whatsnew", "What's new")),
    r("Credits", "Design", Kind::Value("Juxtopposed – “I Redesigned VLC After 25 Years”")),
    // AboutPage.qml:50-52: the two LinkButtons under Design (a play icon on the first, none on the second)
    r("Credits", "Watch the video", Kind::Action("web_video", "Watch the video")),
    r("Credits", "Figma file", Kind::Action("web_figma", "Figma file")),
    r("Credits", "Code", Kind::Value("© 2026 Stan Otermans · MIT license")),
    r("Credits", "MIDI", Kind::Value("FluidSynth (LGPL) · FluidR3 Mono SoundFont (MIT)")),
    r("Credits", "Built with", Kind::Value("Rust · libVLC 3 (LGPL/GPL) · FFmpeg (LGPL/GPL)")),
    // AboutPage.qml:70-74: LinkButtons, i.e. Qt.openUrlExternally on the reference's own addresses
    // yPlayerRTL: her decision - the three repository links stay on the page, in place, with their labels, but
    // disabled: no click, no hover, and open_url stays None for them. AboutPage.qml:70-74 has them live.
    dead("Links", "GitHub", Form::Button("GitHub"), R_REPO),
    dead("Links", "Website", Form::Button("Website"), R_REPO),
    dead("Links", "Report a problem", Form::Button("Report a problem"), R_REPO),
    note("Links", "\"VLC\" and the VLC cone logo are trademarks of VideoLAN."),
];

/// SettingRow.qml `info`: the explanation the ⓘ of a row opens, copied from the reference's pages.
pub fn info_for(page: &str, label: &str) -> &'static str {
    match (page, label) {
        ("general", "Theme") => "Black is pure black (AMOLED): easier on the eyes in the dark and saves battery on OLED screens.",
        ("general", "Theme from an extension") => "Colour themes that extensions add (Settings → Extensions). Choosing one of the themes above goes back to yPlayer's own.",
        ("general", "Start page") => "The library page the app opens on.",
        ("general", "Show confirmation and error dialogs") => "Ask for confirmation before deleting or clearing.",
        ("general", "Save a log") => "Write ffmpeg and playback messages to a file.",
        ("interface", "Show the file name in the title bar") => "Off: the title bar and the taskbar only say yPlayer.",
        ("interface", "Clean up titles") => "Shows \"Movie Name (2023)\" or \"S01E02 Episode Title\" instead of the file name with dots, website names and tags like 1080p or WEB-DL. Names you set yourself stay.",
        ("interface", "Window at start") => "As last time: the size, place and maximised or not, as you left it.",
        ("interface", "Picture-in-picture button in the title bar") => "Next to the window buttons while a video plays.",
        ("interface", "Rounded window corners") => "Windows 11 rounds window corners automatically.",
        ("interface", "Hide sidebar while media plays") => "Gives videos and music the full width. The sidebar button (Q) brings it back.",
        ("interface", "Queue beside the video") => "The video moves aside for the queue. Off: the queue lies over the video.",
        ("interface", "Resize window to the video") => "Matches the window to the video's shape when a new video starts, up to 70% of the screen, and again after you resize it (no black bars).",
        ("interface", "Waveform in the timeline for music") => "Shows how loud a song is across its length, so you can find its parts.",
        ("interface", "Show details when pointing at a file") => "The whole title with the length, size and date, after the mouse rests on a file in the library.",
        ("interface", "Background") => "Blur and gradient use the colors of the album cover.",
        ("interface", "The buttons beside play") => "Go to the previous or next file, or skip back and forward in what plays. P and N still go to the previous and next file.",
        ("interface", "Skip seconds") => "How far the buttons beside play skip back and forward.",
        ("interface", "Video quality") => "The quality of the picture next to the length, such as 480p SD or 1080p Full HD. For streams it changes when the stream changes quality.",
        ("interface", "Hide the mouse cursor") => "When off, the cursor stays visible in fullscreen; only the controls hide.",
        ("privacy", "Remember recently played") => "When off, nothing you played is kept after a restart: no recent list, no watched marks and no files you only opened.",
        ("controls", "Right-click in player") => "With another choice than the menu, the menu is still under ⋯ in the title bar.",
        ("playback", "Fast seek") => "Like VLC’s own setting. Jumps to the nearest keyframe instead of the exact moment: quicker in large files, less precise. Applies from the next file on.",
        ("playback", "Always play with FFmpeg") => "File types (extensions) that VLC reads and decodes with FFmpeg, for files that don't play well otherwise. Separate them with commas. Also in the right-click menu of a file.",
        ("playback", "Network buffer") => "How much of a stream yPlayer loads ahead before it plays. More helps against stuttering on a slow or unsteady connection, but a stream takes longer to start. HLS and DASH streams (.m3u8, .mpd, most streaming sites) already keep about 15 seconds themselves, so for those only 30 and 60 seconds make a difference. Applies from the next stream on.",
        ("playback", "Extra VLC options") => "VLC command-line options for settings that aren't in yPlayer, separated by spaces, e.g. --network-caching=60000. Options that work per file apply from the next file on, the others after a restart. Options VLC doesn't know are ignored.",
        ("playback", "Maximum stream quality") => "For streams that come in several qualities (HLS and DASH, such as .m3u8, and YouTube): the stream never plays above this, which saves data and work. Applies from the next stream on.",
        ("playback", "Move files to the trash after playing") => "A file on this computer that plays to its end goes to the Recycle Bin (Windows) or the Trash, and out of the library. Handy for episodes you only watch once. Undo puts it back; it also stays in the Recycle Bin or Trash until you empty it. Streams and links are never touched.",
        ("playback", "Play only the file you choose") => "Nothing else is queued after it. Off: the other files of the same list play next.",
        ("video", "HDR to SDR") => "HDR videos (HDR10, HLG) are mapped to your screen's normal range, so their colours and brightness look right instead of flat and pale. Off: the picture as it is in the file.",
        ("video", "Remove black bars automatically") => "Black bars inside the video (letterbox or pillarbox) are cut off. yPlayer finds them in the first seconds and after a seek. Your own crop (Video → Crop) goes first.",
        ("video", "Deinterlacing") => "Removes the comb lines of interlaced video (old TV recordings, DVDs). Automatic only does it for interlaced video; Off saves processing power.",
        ("video", "Sound only") => "Plays a video's sound and leaves the picture out. Verified on Windows (0.8.344): :no-video stops the picture, the sound and the timeline carry on, and the stage colour is what shows - black in the dark theme, #d9d8d6 in the light one. Also settable from settings.json with \"audioOnly\": true.",
        ("video", "Power saving") => "Decodes video with less work (H.264's in-loop filter skipped, faster decoding, no post-processing): a slightly less sharp picture, but less battery and fan noise, and smoother on slow computers.",
        ("video", "Sharp upscaling") => "Scales low-resolution videos up with a sharper method and sharpens the edges (AMD FidelityFX's RCAS).",
        ("audio", "Surround sound (5.1 / 7.1)") => "Keeps the surround channels of films and music, also when the file is converted. Turn it off to always get stereo. Your speakers or receiver must be set to 5.1 or 7.1 in the system sound settings.",
        ("audio", "Passthrough (Dolby / DTS to receiver)") => "Sends Dolby Digital, Dolby TrueHD (Atmos), DTS and DTS-HD unchanged to an AV receiver or soundbar over HDMI or S/PDIF, which decodes them. The equalizer, effects and volume of the app do not apply to that sound. Takes effect after restarting the app.",
        ("audio", "Preferred language") => "When a file has several audio tracks, the one in this language plays. Several languages: the first one the file has. Applies from the next file on.",
        ("audio", "Maximum volume") => "yPlayer never plays louder than this, whatever the volume bar, the mouse wheel, the keys or the boost say. It protects small laptop speakers. For sudden loud moments, the compressor (Effects, above) helps too.",
        ("audio", "SoundFont") => "The instrument sounds used to play MIDI files (.sf2 or .sf3).",
        ("subtitles", "Load subtitles automatically") => "Loads .srt/.ass files with the same name as the video.",
        ("subtitles", "Character set of subtitle files") => "For subtitle files that aren't saved as UTF-8 (often older Spanish, French, Russian or Arabic subtitles): Automatic uses UTF-8 when the file is, else your system's own. Choose another when letters come out wrong.",
        ("subtitles", "Preferred language") => "Embedded subtitles in this language are selected automatically.",
        ("subtitles", "Font") => "Your own fonts, followed by every font installed on this computer.",
        ("subtitles", "Drop shadow") => "A dark shadow behind the letters. Set the background opacity to 0% for subtitles without a box.",
        ("subtitles", "Language") => "The language that is spoken. Detecting it takes a moment at the start.",
        ("subtitles", "Translate into English") => "Whisper writes the subtitles in English, whatever language is spoken.",
        ("subtitles", "Speed") => "From slow (−10) to fast (10).",
        ("subtitles", "Film sound while reading") => "How loud the film itself stays while a line is read.",
        ("subtitles", "Load lyrics (.lrc) automatically") => "Loads a .lrc file with the same name as the song, also when subtitles are not loaded automatically.",
        ("subtitles", "Show lyrics full-screen for music") => "Shows the lyrics large, following the song. Off: lyrics appear as subtitles. For videos, .lrc files are always shown as subtitles.",
        ("network", "Links to video sites") => "A link to a page on YouTube, Vimeo, Twitch, SoundCloud and other sites plays through yt-dlp, a free program that finds the video behind the page. Any web page: also links to other sites (yt-dlp knows over a thousand).",
        ("network", "yt-dlp") => "Downloaded once from yt-dlp's own page on GitHub (about 18 MB) and checked, the first time a link to a video site plays, or here. It updates itself once a week, because sites change often.",
        ("network", "Sign in with the cookies of") => "For videos that need you to be signed in: age-restricted videos on YouTube, and videos on Twitter/X or Facebook. yt-dlp uses the cookies of the browser you choose, where you are signed in to that site. It reads them on this computer; nothing is sent anywhere else. Firefox works best: on Windows, Chrome, Edge and Brave lock their cookies while they are open.",
        ("performance", "Hardware decoding") => HW_INFO,
        ("performance", "Graphics card") => "On a computer with two graphics cards (a laptop with built-in and gaming graphics): which one yPlayer uses. Power saving keeps the battery going longer, High performance handles the heaviest videos. This is Windows' own setting for yPlayer (Settings → System → Display → Graphics) and applies after yPlayer is restarted.",
        ("quick", "Sharp upscaling") => "Scales low-resolution videos up with a sharper method and sharpens the edges (AMD FidelityFX's RCAS).",
        ("quick", "Live subtitles") => "Whisper writes what is said as subtitles, on this computer (Shift+V).",
        _ => "",
    }
}

/// The rows of one page. `None`: the page draws itself (Library, with its folder list).
pub fn rows_for(page: &str) -> Option<&'static [Row]> {
    Some(match page {
        "general" => GENERAL,
        "interface" => INTERFACE,
        "privacy" => PRIVACY,
        "controls" => CONTROLS,
        "playback" => PLAYBACK,
        "video" => VIDEO,
        "audio" => AUDIO,
        "subtitles" => SUBTITLES,
        "network" => NETWORK,
        "performance" => PERFORMANCE,
        "recording" => RECORDING,
        "extensions" => EXTENSIONS,
        "about" => ABOUT,
        _ => return None,
    })
}

/// OsAccount.qml's paragraph, by state: no build key, signed in (with the name), or the invitation to sign in.
fn account_line(st: &PanelState) -> String {
    if !crate::ui::search_subs::online() {
        return crate::i18n::tr(crate::ui::search_subs::E_NOKEY).to_string();
    }
    if st.osub.session.user.is_empty() {
        crate::i18n::tr("Downloading subtitles needs a free OpenSubtitles.com account (20 downloads per day). Searching works without one. Your password is not stored.").to_string()
    } else {
        crate::i18n::tr("Logged in to OpenSubtitles as {}.").replace("{}", &st.osub.session.user)
    }
}

/// What a page keeps while it is drawn: the open select, and how far it is scrolled.
#[derive(Default)]
pub struct PanelState {
    pub select_open: Option<&'static str>,
    pub scroll: f32,
    /// SettingRow.qml infoOpen: the row whose explanation is open under it
    pub info_open: Option<&'static str>,
    /// the Network page's history, read once a frame by show() so plan() and the draw agree on the height
    pub streams: Vec<String>,
    /// only for the log line that says the history was read (debug aid, not drawn)
    pub last_streams: usize,
    /// ControlsPage.qml `listening`: the action whose Change button waits for the next key press
    pub listening: Option<&'static str>,
    /// TextField.qml: the setting whose text field has the caret, and what is typed in it
    pub edit: Option<&'static str>,
    pub edit_text: String,
    /// Slider.qml `editing` (#58): the slider whose value box is open - its id and what is typed in it. The reference
    /// puts this in the component, so every slider has it, not only the ones with `box: true`.
    pub slider_edit: Option<(String, String)>,
    /// the extensions page's own content height, measured while drawing it: that page draws top to bottom in one
    /// pass, so the wheel (read before the drawing) uses the height the last frame measured
    pub ext_total: f32,
    /// QuickPanel.qml:123 `cropGrid.linked`: whether Top/Bottom (v) and Left/Right (h) share their value
    pub crop_link_v: bool,
    pub crop_link_h: bool,
    /// Collapse.qml `open`: what the reader has done to each group, by group id; `None` is the row's own default
    pub groups: [Option<bool>; 8],
    /// GeneralPage.qml:28 `defNote.text`: what "Set as default player" answered, drawn under the row
    pub default_note: String,
    /// SubtitlesPage.qml:104-107: the OpenSubtitles account block's own state - the same one the search dialog uses,
    /// so the fields, the sign-in and the answer are in one place
    pub osub: crate::ui::search_subs::SearchSubs,
}

impl PanelState {
    /// Collapse.qml `open`: what the reader chose, or the group's own default
    pub fn group_open(&self, group: u8, default: bool) -> bool {
        self.groups.get(group as usize).copied().flatten().unwrap_or(default)
    }
}

/// What the rows read and change: the settings, the player (the track lists) and the library's folders.
pub struct Ctx<'a> {
    pub settings: &'a mut Settings,
    pub player: Option<&'a mut VlcPlayer>,
    /// Subtitles.qml's own session values, which the quick panel's Synchronization sliders move (sb.delay,
    /// sb.speed, sb.dur): not settings, so they go with the run and not with settings.json
    pub sub_delay: &'a mut f64,
    pub sub_speed: &'a mut f64,
    pub sub_dur: &'a mut f64,
    pub folders: &'a [std::path::PathBuf],
    /// Extensions.cpp: what is installed, for Settings → Extensions
    pub extensions: &'a [crate::extensions::Ext],
    /// ExtensionsPage.qml `message` / `failed`, and the catalog with the id being downloaded
    pub ext_message: Option<(String, bool)>,
    pub catalog_state: String,
    pub catalog: &'a [crate::extensions::CatalogEntry],
    pub catalog_downloading: String,
}

/// The height of one line of `px` text, as the font lays it out.
fn line_h(ui: &Ui, px: f32) -> f32 {
    ui.painter().layout_no_wrap("M".to_owned(), t::font(px), Color32::WHITE).size().y
}

/// A sentence broken into lines the way it is read: word by word, in its own order, each candidate measured after it
/// has been shaped.
///
/// The paragraph used to be shaped and reordered as a whole and handed to epaint to wrap, which decided the breaks
/// on the reversed sentence; each row was then read back out of the galley and drawn again as a fresh string, so it
/// was shaped a second time from characters already in visual order. One row of that came out wrong - the first word
/// of every explanation panel sat alone above the paragraph - and the breaks were the reversed sentence's, not hers.
/// The break is decided here, once, on the sentence itself; wrapped() shapes each finished line once and draws it.
fn wrap_lines(_ui: &Ui, text: &str, px: f32, width: f32) -> Vec<String> {
    // parley decides where the paragraph breaks (src/text_break.rs): UAX #14 over the sentence itself, so a word is
    // never split and the breaks are the ones the text asks for. The greedy wrapper it replaces decided the breaks on
    // words alone and broke an over-long word at its last hyphen or slash - that rule is gone with it.
    //
    // The width is asked at the size the label is DRAWN at, not the reference's own px: t::font draws every label one
    // point up, so a paragraph broken at px is 8% wider than its box once drawn and the last word of each line runs
    // past it. That is how the catalog's description landed under the Install button on the extensions page - the
    // column is 582 wide there and its widest drawn line measured 638, 58 px of it under the button (0.8.361).
    crate::text_break::paragraph(text, width, t::draw_px(px))
}

/// The cells of a settings row, decided in one place.
///
/// Every one of these rows is drawn in the reference in a left-to-right window: the label takes the row from one
/// edge, the control takes a fixed width at the other, and a mark (the select's chevron, the menu item's tick) sits
/// near the control's own edge. In Arabic the row reads the other way, and the port decided that again at each of
/// the twenty-one sites, each with its own pair of numbers - which had already drifted: the same select field was
/// 27 wide with the mark 9 in on one page and 26 with the mark 8 in on another.
///
/// `control_w` is the width the control takes on its side, `label_inset` the air the label keeps on the far edge,
/// and `mark_ltr` / `mark_rtl` where the mark starts, measured from the row's own edge on the side it starts from.
/// The two numbers are written next to each other here so a drift is visible instead of buried.
pub(crate) struct Cells {
    pub label: Rect,
    pub align: Align2,
    pub mark_x: f32,
}

pub(crate) fn cells(rect: Rect, control_w: f32, label_inset: f32, mark_ltr: f32, mark_rtl: f32) -> Cells {
    if crate::i18n::rtl() {
        Cells {
            label: Rect::from_min_max(pos2(rect.left() + control_w, rect.top()), pos2(rect.right() - label_inset, rect.bottom())),
            align: Align2::RIGHT_CENTER,
            mark_x: rect.left() + mark_rtl,
        }
    } else {
        Cells {
            label: Rect::from_min_max(pos2(rect.left() + label_inset, rect.top()), pos2(rect.right() - control_w, rect.bottom())),
            align: Align2::LEFT_CENTER,
            mark_x: rect.right() - mark_ltr,
        }
    }
}

pub(crate) fn wrapped_h(ui: &Ui, text: &str, px: f32, width: f32) -> f32 {
    wrap_lines(ui, text, px, width).len() as f32 * line_h(ui, px)
}

/// QML's String(number): 1, 1.25, 1.5 (no trailing zeros)
/// A number drawn inside Arabic text, in one left-to-right run (U+2066 … U+2069): a − or + is a neutral character,
/// so without the run the bidi algorithm puts it on the wrong side of the digits and "−10" is drawn as "10−".
pub fn ltr_run(text: &str) -> String {
    if crate::i18n::rtl() {
        // an embedded left-to-right run: the sign, the digits and the unit keep the order they are written in, so
        // "-10 ث" reads with the sign first and the unit after the number
        format!("\u{202A}{text}\u{202C}")
    } else {
        text.to_string()
    }
}

/// QML's String(number): 1, 1.25, 1.5 (no trailing zeros)
pub fn fmt_num(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// SettingRow.qml .frow-note: the explanation panel's height (10px padding, 12.5px text, lineHeight 1.5)
fn note_h(ui: &Ui, text: &str, width: f32) -> f32 {
    wrapped_h(ui, text, 12.5, width - 24.0) * 1.5 + 20.0
}

pub(crate) fn wrapped(ui: &Ui, pos: egui::Pos2, text: &str, px: f32, width: f32, color: Color32) {
    // a paragraph follows the build's direction: its lines end at the right in yPlayerRTL, as a QML Text with an
    // automatic layout direction does under an Arabic locale. Each line is shaped once, as the sentence it is, and
    // laid against the edge its direction reads from; the height reserved for it comes from the same list of lines
    // (wrapped_h), so the panel and its text cannot disagree about how many lines there are.
    let font = t::font(px);
    let lh = line_h(ui, px);
    let right = pos.x + width;
    for (i, line) in wrap_lines(ui, text, px, width).iter().enumerate() {
        let galley = ui.painter().layout_no_wrap(crate::shape::shape(line).into_owned(), font.clone(), color);
        let x = crate::ui::layout::line_start(egui::Rect::from_min_max(pos, egui::pos2(right, pos.y)), galley.size().x);
        ui.painter().galley(egui::pos2(x.round(), (pos.y + i as f32 * lh).round()), galley, color);
    }
}

/// a disabled control's colour: the same control, faded

/// Toggle.qml's switch, placed on the row it belongs to: the 66x30 track on the row's trailing edge.
fn toggle(ui: &Ui, theme: &Theme, at: Rect, on: bool, live: bool) -> bool {
    // the switch sits on the row's trailing edge: the same call the select's field and the two buttons beside a path
    // take, so the row's own end is decided in one place (src/ui/layout.rs)
    let track = crate::ui::layout::Dir::trailing(at.left(), at.right(), 0.0).take(66.0, 30.0, at.center().y);
    toggle_at(ui, theme, track, on, live)
}

/// Toggle.qml, drawn on a track that is already placed. Every call site comes through here - the settings rows, their
/// disabled form, and the extensions page - so the switch has one drawing wherever it stands.
///
/// Toggle.qml itself: a 66x30 Rectangle, radius 7, the track colour under a 1px line; a 33x22 panel on the dark accent
/// behind the label when on; a 24x22 knob, radius 4, on the accent when on and #444444 when off; the label 11px, the
/// accent when on and the muted colour when off. It places every part from the track's left edge: the panel at x:3
/// (width 33), the label at x:3 when on and x:27 when off, the knob at x:39 when on and x:3 when off - each part 3
/// from the edge it touches.
///
/// Two things here are her rules and not a reading of the reference. 1. The drawing mirrors in Arabic: the knob goes
/// left when on and right when off, the panel and the label go with it, each part keeping its distance from the edge it
/// touches (x' = 66 - x - width). Toggle.qml has no RTL drawing to read. 2. The knob is centred vertically: 4 above
/// and 4 below. Toggle.qml has `y: 3` with a 22-tall knob in a 30-tall track, which is 3 above and 5 below - not
/// centred - so the centring is a deliberate divergence from the reference, on her word (2026-12-25), and not a
/// reference read that should be reverted to 3.
fn toggle_at(ui: &Ui, theme: &Theme, track: Rect, on: bool, live: bool) -> bool {
    let f = |c: Color32| if live { c } else { faded(theme, c) };
    let rtl = crate::i18n::rtl();
    // a part placed at x from the track's left, mirrored to the same distance from the track's right
    let at_x = |x: f32, w: f32| if rtl { track.left() + 66.0 - x - w } else { track.left() + x };
    ui.painter().rect_filled(track, 7.0, f(theme.track));
    ui.painter().rect_stroke(track, 7.0, egui::Stroke::new(1.0_f32, f(theme.line)), egui::StrokeKind::Inside);
    let knob_y = track.top() + (30.0 - 22.0) / 2.0;
    if on {
        let panel = Rect::from_min_size(pos2(at_x(3.0, 33.0), track.top() + 3.0), vec2(33.0, 22.0));
        ui.painter().rect_filled(panel, 4.0, f(theme.accent_dark));
    }
    let (label_x, label_w) = if on { (3.0, 33.0) } else { (27.0, 36.0) };
    let label = Rect::from_min_size(pos2(at_x(label_x, label_w), track.top()), vec2(label_w, 30.0));
    t::t(ui.painter(), label.center(), Align2::CENTER_CENTER, if on { "ON" } else { "OFF" }, 11.0, f(if on { theme.accent } else { theme.muted }));
    let knob = Rect::from_min_size(pos2(at_x(if on { 39.0 } else { 3.0 }, 24.0), knob_y), vec2(24.0, 22.0));
    ui.painter().rect_filled(knob, 4.0, f(if on { theme.accent } else { Color32::from_rgb(0x44, 0x44, 0x44) }));
    if !live {
        return false;
    }
    let resp = ui.interact(track, egui::Id::new(("toggle", track.left() as i32, track.top() as i32)), Sense::click());
    let hit = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    hit
}

/// Select.qml: the value in a field with a chevron; the options open under it.
/// `live` false draws Select.qml disabled: the same field, the same value and the same chevron, every colour faded and
/// no input taken. The disabled rows used to draw their own faded copy of this field beside it (a second Select in the
/// same file); they call this with `live: false` now, so there is one drawing of the component and its disabled state
/// cannot drift away from its live one.
pub fn select(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    field_rect: Rect,
    id: &'static str,
    shown: &str,
    open: bool,
    options: &[(String, String)],
    live: bool,
) -> (bool, Option<String>, bool) {
    // Select.qml:16: the border is accent while the list is open or while Tab focus is on the field
    let resp = ui.interact(field_rect, egui::Id::new(("select", id)), Sense::click());
    let f = |c: Color32| if live { c } else { faded(theme, c) };
    ui.painter().rect_filled(field_rect, RADIUS, f(theme.track));
    let line = if live && (open || resp.has_focus()) { theme.accent } else { f(theme.line) };
    ui.painter().rect_stroke(field_rect, RADIUS, egui::Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
    // Select.qml: the value 10 in from the field's edge and the chevron on the other side. In yPlayerRTL the value
    // is on the field's right and the chevron on its left, which is the same field read the other way round.
    let Cells { label: text_rect, align: text_a, mark_x: chev_x } = cells(field_rect, 27.0, 10.0, 21.0, 9.0);
    let shown_txt = if id == "uiLang" { shown } else { crate::i18n::tr(shown) };
    t::t_elided(ui.painter(), text_rect, text_a, shown_txt, 13.0, f(theme.text));
    if let Some(tex) = cache.icon(ui.ctx(), "chevron", f(theme.muted), 12.0) {
        crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(chev_x, field_rect.center().y - 6.0), vec2(12.0, 12.0)));
    }
    if !live {
        return (false, None, false);
    }
    let hit = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if hit {
        return (true, None, false);
    }
    let mut picked = None;
    if open {
        // Select.qml: the list is a ListView whose height is `Math.min(contentHeight, 320)`, clipped and scrolled,
        // and it opens above the box when the window has no room for it below
        let row_h = 30.0;
        let content_h = options.len() as f32 * row_h + 8.0;
        let visible_h = content_h.min(320.0);
        let screen = ui.ctx().screen_rect();
        let mut top = field_rect.bottom() + 4.0;
        if top + visible_h > screen.bottom() - 4.0 {
            let above = field_rect.top() - 4.0 - visible_h;
            if above > screen.top() + 4.0 {
                top = above;
            } else {
                top = (screen.bottom() - 4.0 - visible_h).max(screen.top() + 4.0);
            }
        }
        let list = Rect::from_min_size(pos2(field_rect.left(), top), vec2(field_rect.width(), visible_h));
        let scroll_id = egui::Id::new(("select-scroll", id));
        let mut scroll: f32 = ui.ctx().data(|d| d.get_temp(scroll_id)).unwrap_or(0.0);
        scroll = scroll.clamp(0.0, (content_h - visible_h).max(0.0));
        if let Some(p) = ui.ctx().pointer_hover_pos() {
            if list.contains(p) {
                let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
                if dy != 0.0 {
                    scroll = (scroll - dy).clamp(0.0, (content_h - visible_h).max(0.0));
                }
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));
        // The list is a popup over the page: its own layer, above everything. It used to be painted on a
        // foreground layer but its rows were interacted with in the page's own layer, where every row drawn after
        // the Select - the row under it, and its own field - sat on top of the list and took the click: with Light
        // chosen, the list's first row (Dark) lay over the "Theme from an extension" field and could not be picked.
        let id_ = egui::Id::new(("select-popup", id));
        egui::Area::new(id_).order(egui::Order::Foreground).fixed_pos(list.min).constrain(false).show(ui.ctx(), |ui| {
            let p = ui.painter();
            p.rect_filled(list, 6.0, theme.panel2);
            p.rect_stroke(list, 6.0, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
            let mut y = list.top() + 4.0 - scroll;
            let clip = ui.painter().with_clip_rect(list);
            for (value, label) in options {
                let item = Rect::from_min_size(pos2(list.left() + 4.0, y), vec2(list.width() - 8.0, 30.0));
                let visible = item.bottom() > list.top() && item.top() < list.bottom();
                let r = ui.interact(item, egui::Id::new(("select-opt", id, value.as_str())), Sense::click());
                if visible {
                    if r.hovered() {
                        clip.rect_filled(item, 4.0, theme.panel3);
                    }
                    // Select.qml's MenuItem `checked`: the choice in use carries a check at its right
                    let checked = label == shown;
                    let Cells { label: row_rect, align: row_a, mark_x: tick_x } = cells(item, 24.0, 6.0, 22.0, 8.0);
                    let label = if id == "uiLang" { label } else { crate::i18n::tr(label) };
                    t::t_elided(&clip, row_rect, row_a, label, 13.0, if checked { theme.text } else { theme.text2 });
                    if checked {
                        if let Some(tex) = cache.icon(ui.ctx(), "check", theme.accent, 14.0) {
                            crate::icon::draw(&clip, tex, Rect::from_min_size(pos2(tick_x, item.center().y - 7.0), vec2(14.0, 14.0)));
                        }
                    }
                }
                if r.clicked() && visible {
                    picked = Some(value.clone());
                }
                y += 30.0;
            }
        });
        // Select.qml's list is a `C.Popup` with no `closePolicy` of its own, so it takes the default
        // CloseOnEscape | CloseOnPressOutside: a press anywhere but the list and its own box closes the list. It is
        // not modal, so QQuickPopupPrivate::blockInput does not block that press - the control under the pointer
        // still gets it, which is why this closes the list and returns without taking the press.
        let dismissed = ui.ctx().input(|i| i.pointer.any_pressed())
            && ui.ctx().pointer_interact_pos().map_or(false, |p| !list.contains(p) && !field_rect.contains(p));
        if dismissed {
            return (false, None, true);
        }
    }
    (false, picked, false)
}

/// The button of a row (Button.qml): its text in a rounded box; `primary` in the accent.
/// KeyCaps.qml `names`: what a key is written as on its cap.
fn cap_name(last: &str) -> String {
    let last = crate::keys::arrow_swap(last);
    let last: &str = &last;
    let named = match last {
        "Space" => "Space",
        "ArrowRight" => "\u{2192}",
        "ArrowLeft" => "\u{2190}",
        "ArrowUp" => "\u{2191}",
        "ArrowDown" => "\u{2193}",
        "MediaPlayPause" => "\u{23ef}",
        "MediaTrackNext" => "\u{23ed}",
        "MediaTrackPrevious" => "\u{23ee}",
        "MediaStop" => "\u{23f9}",
        "Enter" => "Enter",
        "Backspace" => "\u{232b}",
        "Tab" => "Tab",
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "Home" => "Home",
        "End" => "End",
        "Insert" => "Ins",
        "Delete" => "Del",
        "Escape" => "Esc",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_string();
    }
    if last.chars().count() == 1 {
        return last.to_uppercase();
    }
    last.to_string()
}

/// KeyCaps.qml `parts(key)`: "ArrowRight" is one cap, "Shift+ArrowLeft" is two, "S" is SHIFT and S.
fn key_parts(key: &str) -> Vec<String> {
    let raw: Vec<&str> = key.split('+').collect();
    let n = raw.len();
    let mut parts: Vec<String> = raw
        .iter()
        .enumerate()
        .filter(|(i, x)| !x.is_empty() || *i == n - 1)
        .map(|(_, x)| (*x).to_string())
        .collect();
    let last = parts.pop().unwrap_or_else(|| "+".to_string());
    if last.chars().count() == 1 && last.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false) {
        parts.push("SHIFT".to_string());
        parts.push(last);
    } else {
        parts.push(cap_name(&last));
    }
    parts
}

/// The caps of a row of keys, with the "/" between two keys (KeyCaps.qml `items`): the cap and whether a slash
/// comes before it.
fn caps_of(keys: &[String]) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        for (j, part) in key_parts(k).into_iter().enumerate() {
            out.push((i > 0 && j == 0, part));
        }
    }
    out
}

fn caps_w(ui: &Ui, caps: &[(bool, String)]) -> f32 {
    crate::controls::key_caps::caps_w(ui, caps)
}

fn draw_caps(ui: &Ui, cache: &mut IconCache, theme: &Theme, left: f32, cy: f32, caps: &[(bool, String)]) {
    crate::controls::key_caps::draw(ui, cache, theme, left, cy, caps)
}

/// Button.qml with kind "ghost": no background until hovered, 6px 12px compact (30 tall) or 7px 16px (32 tall).
fn ghost_w(ui: &Ui, text: &str, compact: bool) -> f32 {
    // the width of the word as it is drawn: in Arabic that is the translated one, and a width taken from the English
    // one would size the button for text it never shows - in the face it is drawn in too, because Button.qml:37 gives
    // a ghost the DemiBold one, which is wider than the regular face the label was measured in before 0.9.3
    crate::ui::layout::text_width(ui, crate::i18n::tr(text), t::font_bold(13.0)) + if compact { 24.0 } else { 32.0 }
}

fn ghost_button(ui: &Ui, theme: &Theme, rect: Rect, text: &str) -> bool {
    let resp = ui.interact(rect, egui::Id::new(("ghost", text, rect.left() as i32, rect.top() as i32)), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, RADIUS, theme.panel2);
    }
    t::t_bold(ui.painter(), rect.center(), Align2::CENTER_CENTER, crate::i18n::tr(text), 13.0, theme.text2);
    let hit = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    hit
}

fn button(ui: &Ui, theme: &Theme, right: f32, cy: f32, text: &str, primary: bool, live: bool) -> bool {
    crate::controls::button::button_at(ui, theme, Rect::from_min_size(pos2(right - 220.0, cy - 16.0), vec2(220.0, 32.0)), text, primary, live)
}


/// TextField.qml: the value, or its placeholder in the muted colour.
fn field(ui: &Ui, theme: &Theme, rect: Rect, text: &str, live: bool) {
    ui.painter().rect_filled(rect, 4.0, if live { theme.panel2 } else { faded(theme, theme.panel2) });
    let color = if !live { faded(theme, theme.muted) } else { theme.dim };
    t::t_field(ui.painter(), Rect::from_min_max(pos2(rect.left() + 10.0, rect.top()), pos2(rect.right() - 10.0, rect.bottom())), text, 13.0, color);
}

/// Slider.qml, the whole of it: the label and the value on top, the 20px track under them, `ticks - 1` two-pixel
/// marks over the fill (QuickPanel.qml:158/187, AudioPage.qml:29/35, GeneralPage.qml:20), and `center: true` filling
/// from zero out to the value (the delay slider). One function, because Slider.qml is one component: the three that
/// stood here - `slider`, `slider_centre`, `slider_ticks` - were the same drawing under three names, and every call
/// site had to know which name carried which of the component's properties. Returns the new fraction.
#[allow(clippy::too_many_arguments)]
/// Slider.qml commit(): `parseFloat(text.replace(",", "."))` - the leading number of what was typed, a comma read as
/// the decimal mark, and nothing when there is no number in it.
fn parse_leading_number(text: &str) -> Option<f32> {
    let t = text.trim().replace(',', ".");
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        let sign = i == 0 && (c == '-' || c == '+');
        if c.is_ascii_digit() || c == '.' || sign {
            out.push(c);
        } else if !out.is_empty() {
            break;
        } else {
            return None;
        }
    }
    out.trim_end_matches('.').parse::<f32>().ok()
}

fn slider(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    id: &str,
    label: &str,
    value: &str,
    frac: f32,
    live: bool,
    centre: Option<f32>,
    ticks: i32,
    min: f32,
    max: f32,
    edit: &mut Option<(String, String)>,
    step: f32,
    // Slider.qml `box: true`: the value sits in the box all the time, not only while it is being typed in
    always_box: bool,
) -> Option<f32> {
    let label_color = if live { theme.text2 } else { faded(theme, theme.text2) };
    // yPlayerRTL: the label on the row's right and the value on its left
    let (lx, la, vx, va) = if crate::i18n::rtl() {
        (rect.right(), Align2::RIGHT_CENTER, rect.left(), Align2::LEFT_CENTER)
    } else {
        (rect.left(), Align2::LEFT_CENTER, rect.right(), Align2::RIGHT_CENTER)
    };
    t::t(ui.painter(), pos2(lx, rect.top() + 13.0), la, crate::i18n::tr(label), 13.0, label_color);
    let row_y = rect.top() + 13.0;
    // Slider.qml:52-63 (#58): a click on the value opens a box in its place - 110 wide, the track colour, radius, and
    // an accent border while the caret is in it. Enter sets the typed number, Escape puts the old one back.
    // Slider.qml `box: true`: the box is the row's value from the start. It shows the value the slider has whenever
    // the caret is not in it, so a change made with the keys or the track still reads correctly.
    if always_box {
        let te_id = egui::Id::new(("slider_edit", id));
        let focused = ui.memory(|m| m.has_focus(te_id));
        if !focused {
            *edit = Some((id.to_string(), value.to_string()));
        }
    }
    let editing_this = edit.as_ref().map(|(k, _)| k == id).unwrap_or(false);
    if editing_this {
        let bw = 110.0f32;
        let bh = 30.0f32;
        let bx = if crate::i18n::rtl() { rect.left() } else { rect.right() - bw };
        let box_rect = Rect::from_min_size(pos2(bx, row_y - bh / 2.0), vec2(bw, bh));
        ui.painter().rect_filled(box_rect, 7.0, theme.track);
        let field = box_rect.shrink2(vec2(10.0, 4.0));
        let te_id = egui::Id::new(("slider_edit", id));
        let buf = &mut edit.as_mut().unwrap().1;
        let resp = ui.put(
            field,
            egui::TextEdit::singleline(buf)
                .id(te_id)
                .desired_width(field.width())
                .margin(vec2(0.0, 3.0))
                .frame(false)
                .text_color(theme.text),
        );
        let border = if resp.has_focus() { theme.accent } else { theme.line };
        ui.painter().rect_stroke(box_rect, 7.0, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
        let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        if enter {
            // Slider.qml commit(): parseFloat(text.replace(",", ".")), clamped to min..max
            let typed = parse_leading_number(&edit.as_ref().map(|(_, t)| t.clone()).unwrap_or_default());
            *edit = None;
            if let Some(n) = typed {
                let v = n.clamp(min, max);
                return Some(if max > min { (v - min) / (max - min) } else { 0.0 });
            }
            return None;
        }
        if esc {
            *edit = None;
            return None;
        }
        // Slider.qml `box: true`: the box is the row's value for good, so the row carries on to the track under it.
        // Only a box opened by a click on the value, and not yet committed, ends the row here.
        if !always_box {
            return None;
        }
    } else {
        t::t(ui.painter(), pos2(vx, row_y), va, value, 13.0, if live { theme.muted } else { faded(theme, theme.muted) });
    }
    if live && !editing_this {
        // the value's own hit area, 4 out on every side (Slider.qml:55 `anchors.margins: -4`), with the I-beam
        let vw = crate::ui::layout::measure(ui, value, 13.0).max(16.0);
        let vrect = if crate::i18n::rtl() {
            Rect::from_min_size(pos2(rect.left() - 4.0, row_y - 12.0), vec2(vw + 8.0, 24.0))
        } else {
            Rect::from_min_size(pos2(rect.right() - vw - 4.0, row_y - 12.0), vec2(vw + 8.0, 24.0))
        };
        let resp = ui
            .interact(vrect, egui::Id::new(("slider_value", id)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::Text);
        if resp.clicked() {
            // Slider.qml:56 `edit.selectAll(); edit.forceActiveFocus()`: the box opens with the caret in it
            *edit = Some((id.to_string(), value.to_string()));
            ui.memory_mut(|m| m.request_focus(egui::Id::new(("slider_edit", id))));
        }
    }
    let track = Rect::from_min_size(pos2(rect.left(), rect.top() + 28.0), vec2(rect.width(), 20.0));
    ui.painter().rect_filled(track, 6.0, if live { theme.track } else { faded(theme, theme.track) });
    // Slider.qml: `p` is where the value sits on the track and `c` where zero sits (only `center: true` differs);
    // the fill runs between them, so a centred slider fills from 0 out to the value either way.
    let (a, b) = match centre {
        Some(c) => (c.min(frac), c.max(frac)),
        None => (0.0, frac),
    };
    // yPlayerRTL: the control mirrors with the interface, here and not at the call sites. The track's inner span runs
    // from its right end when the interface reads right to left, so a fraction 0 sits at the right edge and 1 at the
    // left: the fill leaves the right edge and grows leftwards, a centred slider's fill leaves the centre towards the
    // side its value is on, the thumb rides the same end, the tick marks mirror with it, and a click or a drag is read
    // from the same edge - so the right end is the maximum and dragging left lowers the value, as the label and the
    // value above the track already do.
    // The axis is the reference's own and does not turn with the interface: Slider.qml:87-91 puts the thumb at
    // `x: 2 + (track.width - 4) * p - width / 2` and Slider.qml:96-99 reads a press as
    // `min + clamp((x - 2) / (width - 4)) * (max - min)`, both in the item's own left-to-right coordinates, and
    // nothing in qt/qml sets LayoutMirroring - so the low end stays on the left in Arabic too, and dragging right
    // raises the value. (This port had mirrored it; that was its own reading, not the file's.)
    let span = track.width() - 4.0;
    let x_of = |f: f32| track.left() + 2.0 + span * f;
    let (xa, xb) = (x_of(a), x_of(b));
    let fill = Rect::from_min_max(
        pos2(xa.min(xb), track.top() + 2.0),
        pos2(xa.max(xb), track.bottom() - 2.0),
    );
    ui.painter().rect_filled(fill, 4.0, if live { theme.accent_dark } else { faded(theme, theme.accent_dark) });
    if ticks > 1 {
        // Slider.qml:85-88: `x: 2 + (track.width - 4) * (index + 1) / ticks - 2; y: 2; width: 2; height: track.height - 4`
        for i in 1..ticks {
            let pos = track.left() + 2.0 + span * (i as f32) / (ticks as f32) - 2.0;
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(pos, track.top() + 2.0), vec2(2.0, track.height() - 4.0)),
                0.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, if live { 0x14 } else { 0x0a }),
            );
        }
    }
    let thumb = Rect::from_center_size(pos2(x_of(frac), track.center().y), vec2(8.0, 24.0));
    ui.painter().rect_filled(thumb, 4.0, if live { theme.accent } else { faded(theme, theme.accent) });
    if !live {
        return None;
    }
    let resp = ui.interact(track, egui::Id::new(("slider", rect.top() as i32)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    // Slider.qml:101: a double click puts a centred slider back to 0
    if resp.double_clicked() && centre.is_some() {
        return Some(((0.0 - min) / (max - min)).clamp(0.0, 1.0));
    }
    // Slider.qml:71-74: the track takes the focus on a press and keeps it until another control takes it, so the
    // arrow keys step this slider by `step` and nothing else. egui's own focus is not enough on its own here: the
    // settings page holds text fields, and one of them took the focus back after the first arrow press, which left
    // the second press stepping nothing (100% -> 101% instead of 102%). The track therefore remembers that the press
    // landed on it - until a press lands on another slider or elsewhere - and takes egui's focus back when it steps.
    let act_id = egui::Id::new("yplayer_active_slider");
    if resp.clicked() {
        resp.request_focus();
        ui.data_mut(|d| d.insert_temp(act_id, id.to_string()));
    }
    let mut active = ui.data(|d| d.get_temp::<String>(act_id)).map(|s| s == id).unwrap_or(false);
    if active && ui.input(|i| i.pointer.any_pressed()) && !resp.hovered() {
        ui.data_mut(|d| d.remove::<String>(act_id));
        active = false;
    }
    // QML does not swap the two pairs when the layout is mirrored, so neither does this.
    if (resp.has_focus() || active) && step > 0.0 && max > min {
        let mut delta = 0.0f32;
        ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                delta = -1.0;
            }
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                delta = 1.0;
            }
        });
        if delta != 0.0 {
            resp.request_focus();
            return Some((frac + delta * step / (max - min)).clamp(0.0, 1.0));
        }
    }
    if let Some(p) = ui.ctx().pointer_interact_pos().filter(|_| resp.dragged() || resp.clicked()) {
        // Slider.qml:96-99 `at(x)`: read from the track's left edge, in the interface's reading direction or not
        let f = (p.x - track.left()) / track.width();
        return Some(f.clamp(0.0, 1.0));
    }
    None
}


pub enum Entry {
    Section(&'static str),
    Row(usize),
    Reason(String),
    Note(String),
}

fn reason_of(kind: &Kind) -> Option<String> {
    match kind {
        Kind::Dead(_, why) => Some((*why).to_string()),
        // the Voice row's engine is the system's, so the row itself is live or not depending on the machine
        Kind::TtsVoice if !crate::tts::engine_has_voices() => Some(R_TTS.to_string()),
        Kind::Unread(_, key) => Some(format!("Not read by this port: {key}.")),
        _ => None,
    }
}

/// Slider.qml: the slider control's height - 6 top padding, the label row, 8 spacing, a 24 track box, 6 bottom.
const SLIDER_BLOCK: f32 = 58.0;
/// SettingRow.qml:38: a row is its control's height plus 8, so a slider's row is 66.
const SLIDER_ROW: f32 = SLIDER_BLOCK + 8.0;

fn form_of(kind: &Kind) -> Option<&Form> {
    match kind {
        Kind::Dead(form, _) | Kind::Unread(form, _) => Some(form),
        _ => None,
    }
}

/// The rows of a page laid out top to bottom: the sections with something to show, their rows, and the line
/// under a row that has no engine. `query` hides every row whose label does not contain it (SettingsSearch.q).
pub fn plan(ui: &Ui, rows: &[Row], query: &str, width: f32, page: &'static str, st: &PanelState) -> Vec<(Entry, f32)> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<(Entry, f32)> = Vec::new();
    let mut last = "\u{0}";
    for (i, row) in rows.iter().enumerate() {
        if let Kind::Note(text) = &row.kind {
            if q.is_empty() {
                let h = wrapped_h(ui, text, 12.0, width) + 16.0 + crate::glyph_mesh::spike_extra();
                if row.section != last {
                    out.push((Entry::Section(row.section), 34.0));
                    last = row.section;
                }
                out.push((Entry::Note((*text).to_string()), h));
            }
            continue;
        }
        if matches!(row.kind, Kind::ResetKeys) && !q.is_empty() {
            continue;
        }
        // SubtitlesPage.qml:95 `shown: !!readSec.ra` - with no speech engine the Voice row is not drawn at all, the
        // way the reference leaves it out (the reason note that used to stand under it is gone with the row)
        if matches!(row.kind, Kind::TtsVoice) && !crate::tts::engine_available() {
            continue;
        }
        // Collapse.qml `visible: shown && (!searching || SettingsSearch.any(body))` and `height: head + (open ||
        // searching ? body + 10 : 0)`: a closed group plans its head and nothing else, and a search opens them all
        if row.group != 0 && !matches!(row.kind, Kind::Collapse(..)) {
            let head = rows.iter().find(|r| r.group == row.group && matches!(r.kind, Kind::Collapse(..)));
            let default = match head.map(|r| &r.kind) {
                Some(Kind::Collapse(_, open, ..)) => *open,
                _ => false,
            };
            if q.is_empty() && !st.group_open(row.group, default) {
                continue;
            }
        }
        // SettingsSearch.q `match(label)`: `qsTr(label).toLowerCase().indexOf(q) >= 0` - the label the row DRAWS, so
        // an Arabic word finds the Arabic rows. Filtering on the English label alone found nothing in the RTL build,
        // where the row on screen says «الترجمة» and the table still says "Subtitles".
        if !q.is_empty() && !crate::i18n::tr(row.label).to_lowercase().contains(&q) {
            continue;
        }
        if row.section != last {
            out.push((Entry::Section(row.section), 34.0));
            last = row.section;
        }
        // SettingRow.qml:38: the row is Math.max(42, the control's height + 8, the label's + 8). A slider's control
        // is 58 (Slider.qml), so its row is 66 - a live slider (Kind::Slider) had no form, fell through to 42 and
        // its 52 tall block drew 10px into the row under it (the Speed slider over the Repeat select).
        let h = match (&row.kind, form_of(&row.kind)) {
            // NetworkPage.qml: one 36px row a stream, 4px apart, and the note's own height when there are none
            (Kind::DefaultNote, _) => {
                if st.default_note.is_empty() { 0.0 } else { wrapped_h(ui, &st.default_note, 12.0, width) + 16.0 }
            }
            (Kind::OsAccount, _) => {
                // OsAccount.qml: the paragraph, 8 under it the fields row (32) or Log out, and the message line
                let online = crate::ui::search_subs::online();
                let line = account_line(st);
                let mut h = wrapped_h(ui, &line, 12.0, width);
                if online {
                    h += 8.0 + 32.0 + 8.0;
                }
                if !st.osub.login_msg.is_empty() {
                    h += wrapped_h(ui, &st.osub.login_msg, 12.0, width) + 4.0;
                }
                h + 16.0
            }
            (Kind::CustomFonts, _) => {
                // .folderlist: 36-tall rows, 4 apart, 6 above and below; the note alone when the list is empty
                let n = crate::fonts::custom().len() as f32;
                if n == 0.0 { 34.0 } else { 36.0 * n + 4.0 * (n - 1.0) + 12.0 }
            }
            (Kind::Streams, _) => {
                if st.streams.is_empty() { 34.0 } else { 36.0 * st.streams.len() as f32 + 4.0 * (st.streams.len() as f32 - 1.0) + 8.0 }
            }
            (Kind::Slider(..), _) => SLIDER_ROW,
            (Kind::SessionSlider(..), _) => SLIDER_ROW,
            // QuickPanel.qml:216-218: the scale is a 14px line of its own
            (Kind::Scale(_), _) => 22.0,
            (Kind::Keys(_), _) => 46.0,
            (Kind::ResetKeys, _) => 52.0,
            // Collapse.qml: the head is 40, and the 8 some of them keep above it
            (Kind::Collapse(_, _, _, _, above), _) => 40.0 + *above,
            (Kind::FolderRow(_), _) => 42.0,
            (Kind::TextInput(..), _) => 42.0,
            (Kind::ColorField(_), _) => 42.0,
            (Kind::FontSelect, _) => 42.0,
            (Kind::TtsVoice, _) => 42.0,
            (Kind::SignedSlider(..), _) => SLIDER_ROW,
            (Kind::EqBand(..), _) => SLIDER_ROW,
            (Kind::EqBands, _) => 298.0,
            (Kind::Swatches(..), _) => 44.0,
            // QuickPanel.qml:124-127: the label's own SettingRow, then the grid's two 38 rows, 8 apart, 8 under them
            (Kind::CropGrid, _) => 42.0 + 38.0 + 8.0 + 38.0 + 8.0,
            (_, Some(Form::Slider(..))) => SLIDER_ROW,
            _ => 42.0,
        };
        // SettingRow.qml: an open explanation is a panel under the row. A row with no explanation of its own shows
        // the reason it has no engine behind the same dot (draw_row's fallback), so the height planned here has to
        // come from that same string: planned from the explanation alone, a dead row reserved nothing and its panel
        // opened over the row below it.
        let info = match info_for(page, row.label) {
            "" => reason_of(&row.kind).unwrap_or_default(),
            text => text.to_string(),
        };
        let h = if !info.is_empty() && st.info_open == Some(row.label) { h + note_h(ui, &info, width) + 8.0 } else { h };
        // Collapse.qml `height: head.height + (open ? body.height + 10 : 0)`: the 10 sits under the group's last row
        let h = if row.group != 0 && rows.get(i + 1).map_or(true, |n| n.group != row.group) { h + 10.0 } else { h };
        // a disabled control's reason is not printed under the row: the reference keeps it behind the ⓘ
        // (SettingRow.qml:57-73), which is what makes its rows 42px and ours taller
        out.push((Entry::Row(i), h));
    }
    out
}

pub fn plan_height(plan: &[(Entry, f32)]) -> f32 {
    plan.iter().map(|(_, h)| *h).sum()
}

/// The height of the row itself, without an open explanation's panel under it: where its label and its control sit.
fn row_content_h(row: &Row) -> f32 {
    match (&row.kind, form_of(&row.kind)) {
        (Kind::Slider(..), _) => SLIDER_ROW,
        (Kind::SignedSlider(..), _) => SLIDER_ROW,
        (Kind::EqBand(..), _) => SLIDER_ROW,
        (Kind::EqBands, _) => 298.0,
        (Kind::SessionSlider(..), _) => SLIDER_ROW,
        (Kind::Scale(_), _) => 22.0,
        (Kind::Keys(_), _) => 46.0,
        (Kind::ResetKeys, _) => 52.0,
        (_, Some(Form::Slider(..))) => SLIDER_ROW,
        _ => 42.0,
    }
}

/// Draws one row and its control; a control with no engine is drawn disabled, in the reference's shape.
fn draw_row(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, rect: Rect, row: &Row, page: &'static str, st: &mut PanelState, cx: &mut Ctx, out: &mut Outcome) {
    // controls/Collapse.qml `head`: 40 tall, the label 12 in from the leading edge in Theme.muted, a chevron 12 in
    // from the other edge turned a quarter once the group is open (rotation 90), and the whole band toggles it
    if let Kind::Collapse(group, default_open, off, on, above) = row.kind {
        let head = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 40.0), pos2(rect.right(), rect.bottom()));
        let _ = above;
        let open = st.group_open(group, default_open);
        let resp = ui.interact(head, egui::Id::new(("collapse", page, group)), Sense::click());
        if resp.clicked() {
            st.groups[group as usize] = Some(!open);
            ui.ctx().request_repaint();
        }
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let label = crate::i18n::tr(if open { on } else { off });
        if crate::i18n::rtl() {
            t::t(ui.painter(), pos2(head.right() - 12.0, head.center().y), Align2::RIGHT_CENTER, label, 13.0, theme.muted);
        } else {
            t::t(ui.painter(), pos2(head.left() + 12.0, head.center().y), Align2::LEFT_CENTER, label, 13.0, theme.muted);
        }
        let icon_x = if crate::i18n::rtl() { head.left() + 12.0 } else { head.right() - 24.0 };
        if let Some(tex) = cache.icon(ui.ctx(), "chevron", theme.muted, 12.0) {
            let r = Rect::from_min_size(pos2(icon_x, head.center().y - 6.0), vec2(12.0, 12.0));
            if open {
                crate::ui::channels_view::draw_turned(ui.painter(), tex, r);
            } else {
                crate::icon::draw(ui.painter(), tex, r);
            }
        }
        return;
    }
    // GeneralPage.qml:28 `Note { id: defNote; visible: text !== "" }`: what Windows answered, under the button
    if matches!(row.kind, Kind::DefaultNote) {
        if !st.default_note.is_empty() {
            wrapped(ui, pos2(rect.left(), rect.top() + 6.0), &st.default_note, 12.0, rect.width(), theme.muted);
        }
        return;
    }
    // SubtitlesPage.qml:104-107 and OsAccount.qml: the OpenSubtitles account. The reference draws the state
    // paragraph, then either Username and Password with a primary "Log in" (Enter in the password signs in too), or
    // a ghost "Log out" once signed in, and the answer under them; the search dialog carries the same block, so the
    // two share one state (search_subs::SearchSubs) and one set of fields.
    if matches!(row.kind, Kind::OsAccount) {
        use crate::ui::search_subs as os;
        st.osub.poll_login();
        let mut y = rect.top();
        let online = os::online();
        let line = account_line(st);
        let h = wrapped_h(ui, &line, 12.0, rect.width());
        wrapped(ui, pos2(rect.left(), y), &line, 12.0, rect.width(), theme.muted);
        y += h + 8.0;
        if online && st.osub.session.user.is_empty() {
            let mut acc = crate::ui::layout::Dir::leading(rect.left(), rect.right(), 8.0);
            let user_rect = acc.take(200.0, 32.0, y + 16.0);
            let pass_rect = acc.take(200.0, 32.0, y + 16.0);
            let login_rect = acc.take(90.0, 32.0, y + 16.0);
            if ui.interact(user_rect, egui::Id::new("osub-page-u"), Sense::click()).clicked() {
                st.osub.focus = 2;
            }
            if ui.interact(pass_rect, egui::Id::new("osub-page-p"), Sense::click()).clicked() {
                st.osub.focus = 3;
            }
            os::field(ui, theme, "osub-page-user", user_rect, &mut st.osub.user_in, &mut st.osub.user_sel, st.osub.focus == 2, crate::i18n::tr("Username"), false);
            os::field(ui, theme, "osub-page-pass", pass_rect, &mut st.osub.pass_in, &mut st.osub.pass_sel, st.osub.focus == 3, crate::i18n::tr("Password"), true);
            let l = ui.interact(login_rect, egui::Id::new("osub-page-login"), Sense::click());
            let hot = l.hovered();
            let clicked = l.clicked();
            ui.painter().rect_filled(login_rect, RADIUS, if hot { theme.accent2() } else { theme.accent });
            t::t(ui.painter(), login_rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("Log in"), 13.0, theme.accent_text);
            let pass_enter = st.osub.focus == 3 && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
            if clicked || pass_enter {
                os::start_login(&mut st.osub);
            }
            y += 32.0 + 8.0;
        } else if online {
            // Log out: Button.qml's ghost - transparent until hovered, its word in the DemiBold face
            let out_rect = Rect::from_min_size(pos2(rect.left(), y), vec2(90.0, 32.0));
            let o = ui.interact(out_rect, egui::Id::new("osub-page-logout"), Sense::click());
            let hot = o.hovered();
            let clicked = o.clicked();
            if hot {
                ui.painter().rect_filled(out_rect, RADIUS, theme.panel2);
            }
            t::t_bold(ui.painter(), out_rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("Log out"), 13.0, theme.text);
            if clicked {
                if let Some(key) = crate::open_subs::key() {
                    crate::open_subs::logout(&mut st.osub.session, &key);
                }
            }
            y += 32.0 + 8.0;
        }
        if !st.osub.login_msg.is_empty() {
            wrapped(ui, pos2(rect.left(), y), &st.osub.login_msg, 12.0, rect.width(), theme.muted);
        }
        return;
    }
    // SubtitlesPage.qml:116-131 .folderlist: the fonts you added, one 36px row each on the track colour with the
    // theme's radius and 4 between them - a subtitle icon 8 in from the leading edge, the name beside it, and a trash
    // button 4 in from the trailing edge whose tip is "Remove" - and the reference's own note when there are none
    if matches!(row.kind, Kind::CustomFonts) {
        let mut y = rect.top() + 6.0;
        let fonts = crate::fonts::custom();
        if fonts.is_empty() {
            wrapped(ui, pos2(rect.left(), y), crate::i18n::tr("Add .ttf, .otf or .woff files to use them for subtitles. They are copied into the app, so you can delete the originals."), 12.0, rect.width(), theme.muted);
            return;
        }
        let rtl = crate::i18n::rtl();
        // every added font's face in one atlas, before the first row is drawn
        let preview_ready = crate::theme::ensure_preview_fonts(ui.ctx(), &fonts.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
        for (name, _file) in fonts {
            let r = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 36.0));
            ui.painter().rect_filled(r, RADIUS, theme.track);
            let icon_rect = if rtl {
                Rect::from_min_size(pos2(r.right() - 24.0, r.center().y - 8.0), vec2(16.0, 16.0))
            } else {
                Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 8.0), vec2(16.0, 16.0))
            };
            if let Some(tex) = cache.icon(ui.ctx(), "subtitle", theme.text2, 16.0) {
                crate::icon::draw(ui.painter(), tex, icon_rect);
            }
            let (name_rect, align) = if rtl {
                (Rect::from_min_max(pos2(r.left() + 34.0, r.top()), pos2(r.right() - 34.0, r.bottom())), Align2::RIGHT_CENTER)
            } else {
                (Rect::from_min_max(pos2(r.left() + 34.0, r.top()), pos2(r.right() - 34.0, r.bottom())), Align2::LEFT_CENTER)
            };
            // SubtitlesPage.qml:123 `font.family: modelData.name`: the name is drawn in the font's own face, a
            // preview of it. Falls back to the interface face when the file cannot be loaded as a font. Every added
            // font's face is built in one atlas before the rows are drawn, one family each.
            if preview_ready {
                let face = egui::FontId::new(13.0, crate::theme::preview_family(&name));
                let anchor = if rtl { name_rect.right_center() } else { name_rect.left_center() };
                ui.painter().with_clip_rect(name_rect).text(anchor, align, &name, face, theme.text2);
            } else {
                t::t_elided(ui.painter(), name_rect, align, &name, 13.0, theme.text2);
            }
            let bx = if rtl { r.left() + 4.0 } else { r.right() - 38.0 };
            if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(bx, r.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("trash").tip("Remove")) {
                out.remove_font = Some(name.clone());
            }
            y += 40.0;
        }
        return;
    }
    // NetworkPage.qml:39-58 .histlist: the streams opened before, one 36px row each - a link icon, the address elided
    // in the middle, and a play button that opens it - and the reference's own note when there are none
    if matches!(row.kind, Kind::Streams) {
        let mut y = rect.top();
        if st.streams.is_empty() {
            wrapped(ui, pos2(rect.left(), y + 6.0), crate::i18n::tr("No streams opened yet."), 12.0, rect.width(), theme.muted);
            return;
        }
        // NetworkPage.qml:39-58: the link icon and the address start at the row's left in the reference and the play
        // button is anchored to its right; in yPlayerRTL the two ends swap, so the icon and the address start at the
        // row's right and the button sits on the left
        let rtl = crate::i18n::rtl();
        for url in st.streams.clone() {
            let r = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 36.0));
            ui.painter().rect_filled(r, RADIUS, theme.track);
            let icon_rect = if rtl {
                Rect::from_min_size(pos2(r.right() - 24.0, r.center().y - 8.0), vec2(16.0, 16.0))
            } else {
                Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 8.0), vec2(16.0, 16.0))
            };
            if let Some(tex) = cache.icon(ui.ctx(), "link", theme.text2, 16.0) {
                crate::icon::draw(ui.painter(), tex, icon_rect);
            }
            let (addr_rect, addr_align) = if rtl {
                (Rect::from_min_max(pos2(r.left() + 44.0, r.top()), pos2(r.right() - 34.0, r.bottom())), Align2::RIGHT_CENTER)
            } else {
                (Rect::from_min_max(pos2(r.left() + 34.0, r.top()), pos2(r.right() - 44.0, r.bottom())), Align2::LEFT_CENTER)
            };
            t::t_elided(ui.painter(), addr_rect, addr_align, &url, 13.0, theme.text2);
            let play_x = if rtl { r.left() + 8.0 } else { r.right() - 38.0 };
            if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(play_x, r.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("play").tip("Play")) {
                out.open_stream = Some(url.clone());
            }
            y += 40.0;
        }
        return;
    }
    // a control that centres itself in the rect it is handed gets the row's own content height, never the row plus an
    // open explanation's panel: centred in the whole rect the control dropped onto the panel's top edge, and the panel
    // painted over it
    let content = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.top() + row_content_h(row)));
    // SettingRow.qml: the label sits in the row's own height (42, 46 with key caps, 58 for a slider), not in the
    // taller row an open explanation makes
    let cy = rect.top() + match (&row.kind, form_of(&row.kind)) {
        (Kind::Slider(..), _) => 33.0,
        (Kind::SessionSlider(..), _) => 33.0,
        (Kind::SignedSlider(..), _) => 33.0,
        (Kind::EqBand(..), _) => 33.0,
        (Kind::EqBands, _) => 145.0,
        (Kind::Keys(_), _) => 23.0,
        (Kind::ResetKeys, _) => 26.0,
        (_, Some(Form::Slider(..))) => 33.0,
        _ => 21.0,
    };
    // ControlsPage.qml's reset row is a button on its own, with no label beside it
    let own_label = !matches!(form_of(&row.kind), Some(Form::Slider(..))) && !matches!(row.kind, Kind::Slider(..)) && !matches!(row.kind, Kind::SessionSlider(..)) && !matches!(row.kind, Kind::SignedSlider(..)) && !matches!(row.kind, Kind::EqBand(..)) && !matches!(row.kind, Kind::ResetKeys);
    let info = match info_for(page, row.label) {
        "" => reason_of(&row.kind).unwrap_or_default(),
        text => text.to_string(),
    };
    let info = info.as_str();
    let info_open = !info.is_empty() && st.info_open == Some(row.label);
    // SettingRow.qml:42: the label gets everything the control leaves, minus 40. The quick panel's selects are the
    // reference's 160 wide (QuickPanel.qml), the settings window's are 220.
    let ctrl_w = if page == "quick" { 160.0 } else { 220.0 };
    // ControlsPage.qml: an action with keys of its own is written in the accent colour
    let label_color = match &row.kind {
        Kind::Keys(id) if cx.settings.get_keys().contains_key(*id) => theme.accent,
        _ => theme.text2,
    };
    if own_label {
        // SettingRow.qml centres the label in the row's own content row, not in the height an open explanation
        // adds below it: centred in the whole rect, the label sat on the panel's top edge and was cut in half
        let content_bottom = rect.top() + row_content_h(row);
        // the row's label cell, from the one place that decides which side the control takes: the content height is
        // this row's own (an open explanation adds to the rect below the label), so the rect handed over ends there
        let content = Rect::from_min_max(rect.min, pos2(rect.max.x, content_bottom));
        let Cells { label: lr, align: la, .. } = cells(content, ctrl_w + 40.0, 0.0, 0.0, 0.0);
        t::t_elided(ui.painter(), lr, la, crate::i18n::tr(row.label), 13.0, label_color);
        // SettingRow.qml:43-52: the ⓘ next to the label, in the accent while its explanation is open
        if !info.is_empty() {
            // the dot follows the label as it is drawn, not as it is written in English: in Arabic the drawn label
            // is a different width, and measuring the English one put the dot inside the Arabic text
            // measured through the path that draws it: the shaped string, not the raw one. An Arabic label that is
            // measured unshaped comes out wider than it is drawn (its letters are joined and overlapped when drawn),
            // and the dot was pushed out by the difference - 94px clear of its label on one row, 8 on another.
            let shaped_label = crate::shape::shape(crate::i18n::tr(row.label));
            let label_w = ui
                .painter()
                .layout_no_wrap(shaped_label.to_string(), t::font(13.0), label_color)
                .size()
                .x
                .min(lr.width());
            let icon_x = if crate::i18n::rtl() { (rect.right() - label_w - 8.0 - 15.0).max(lr.left()) } else { rect.left() + label_w + 8.0 };
            // the dot sits in the row's own content height, not in the row plus an open panel: centred in the whole
            // rect it fell inside the panel, and the panel is drawn over it, so the dot vanished once opened
            let icon = Rect::from_min_size(pos2(icon_x, rect.top() + row_content_h(row) / 2.0 - 7.5), vec2(15.0, 15.0));
            let resp = ui.interact(icon, egui::Id::new(("info", page, row.label)), Sense::click());
            let color = if info_open || resp.hovered() { theme.accent } else { theme.dim };
            if let Some(tex) = cache.icon(ui.ctx(), "info", color, 15.0) {
                crate::icon::draw(ui.painter(), tex, icon);
            }
            let hit = resp.clicked();
            let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit {
                st.info_open = if info_open { None } else { Some(row.label) };
                // the panel changes the page's height, and the height was planned before this click was read: without
                // a frame of its own the panel would open under the next row, over it
                ui.ctx().request_repaint();
            }
        }
    }
    let right = rect.right();
    // the row's control is one cell anchored to the row's right edge: SettingRow.qml puts the control at the
    // row's right and gives the label everything it leaves, minus 40. Each control declares its width once, here,
    // instead of every arm subtracting its own width from `right`.
    let mut ctl_row = crate::ui::layout::Dir::trailing(rect.left(), right, 0.0);
    let dead_form = form_of(&row.kind).copied();
    match &row.kind {
        // drawn and returned above, before the label and the control
        Kind::Streams | Kind::CustomFonts | Kind::OsAccount | Kind::DefaultNote | Kind::Collapse(..) => {}
        Kind::Toggle(key, default) => {
            let on = cx.settings.get_bool(key, *default);
            if toggle(ui, theme, content, on, true) {
                cx.settings.set_bool(key, !on);
                // EffectRows.qml:23: `eqOn` off takes the equalizer off the player (NULL), on puts the bands back
                if *key == "surround" {
                    if let Some(p) = cx.player.as_deref_mut() {
                        let ok = p.set_stereo(!on);
                        crate::log::line(&format!("stereo mode: {} ({} )", if on { "stereo (downmix)" } else { "as in the file" }, if ok { "libVLC call made" } else { "libVLC call unavailable" }));
                    }
                }
                if *key == "compOn" || *key == "reverbOn" || *key == "widenOn" {
                    reapply_audio_filters(cx);
                }
                if *key == "eqOn" {
                    let bands = if on { None } else { Some(eq_values(cx.settings)) };
                    if let Some(p) = cx.player.as_deref_mut() {
                        p.set_equalizer(bands);
                    }
                }
                out.changed = true;
            }
        }
        Kind::Select(key, default, options) => {
            let value = cx.settings.get_str(key, default);
            // Select.qml:10: `root.current ? label : ""` — a value that is not one of the options shows nothing
            let shown = crate::i18n::tr(options.iter().find(|(v, _)| *v == value).map(|(_, l)| *l).unwrap_or(""));
            // a select's labels are interface text like any other: they go through i18n so an Arabic row can carry them
            let opts: Vec<(String, String)> = options.iter().map(|(v, l)| (v.to_string(), crate::i18n::tr(l).to_string())).collect();
            let field_rect = ctl_row.take(ctrl_w, 32.0, cy);
            let open = st.select_open == Some(key);
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, key, shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some(key) };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                cx.settings.set_str(key, &v);
                // the interface language: the whole window is laid out again from the new direction on the next frame
                if *key == "uiLang" {
                    crate::i18n::set_lang(&v);
                }
                // QuickPanel.qml:37-46: a preset sets the whole filter chain at once
                if *key == "vfPreset" {
                    apply_vpreset(cx, &v);
                }
                if *key == "subPreset" {
                    apply_spreset(cx, &v);
                }
                // QuickPanel.qml:245: the equalizer preset - the name, the bands and "on", then VLC's equalizer
                if *key == "eqPreset" {
                    if let Some(bands) = eq_bands(&v) {
                        let arr = serde_json::to_string(&bands.to_vec()).unwrap_or_default();
                        cx.settings.set_str("eq", &arr);
                        cx.settings.set_str("eqOn", "true");
                        if let Some(p) = cx.player.as_deref_mut() {
                            let ok = p.set_equalizer(Some(bands));
                            crate::log::line(&format!("equalizer: {v} {}, libVLC call {}", if ok { "set" } else { "not available" }, if ok { "made" } else { "skipped" }));
                        }
                    }
                }
                st.select_open = None;
                out.changed = true;
            }
        }
        Kind::Gpu => {
            // PerformancePage.qml:17-18: `value: System.gpuPreference()`, and `onPicked` writes it and then shows
            // "Applies after a restart of Vela" - but only when `System.setGpuPreference(v)` said yes, so a build
            // that is not Windows picks nothing, changes nothing and says nothing (system.cpp:214 returns false)
            let value = crate::gpu::preference();
            let shown = crate::gpu::OPTIONS.iter().find(|(v, _)| *v == value).map(|(_, l)| *l).unwrap_or("");
            let opts: Vec<(String, String)> =
                crate::gpu::OPTIONS.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect();
            let field_rect = ctl_row.take(ctrl_w, 32.0, cy);
            let open = st.select_open == Some("gpuPref");
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, "gpuPref", shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some("gpuPref") };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                if let Ok(n) = v.parse::<i32>() {
                    if crate::gpu::set(n) {
                        out.osd = Some(crate::i18n::tr("Applies after a restart of yPlayer").to_string());
                        out.changed = true;
                    }
                }
                st.select_open = None;
            }
        }
        Kind::FontSelect => {
            // FontSelect.qml is a Select (Select.qml: 220 wide in the settings window, 160 in the quick panel) whose
            // options are the reference's own defaults, then every family on the computer, then the value in use
            let value = cx.settings.get_str("subFont", "Segoe UI");
            let opts = crate::fonts::options(&value);
            let shown = opts.iter().find(|(v, _)| *v == value).map(|(_, l)| l.clone()).unwrap_or_default();
            let field_rect = ctl_row.take(ctrl_w, 32.0, cy);
            let open = st.select_open == Some("subFont");
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, "subFont", &shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some("subFont") };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                cx.settings.set_str("subFont", &v);
                st.select_open = None;
                out.changed = true;
            }
        }
        Kind::TtsVoice if !crate::tts::engine_has_voices() => {
            // the system has no voices: the same field, drawn by the same function with live: false, and the reason
            // behind the row's own ⓘ (difference #11)
            let field_rect = ctl_row.take(150.0, 30.0, cy);
            let _ = select(ui, cache, theme, field_rect, row.label, "", false, &[], false);
        }
        Kind::TtsVoice => {
            // SubtitlesPage.qml:95-96: `Select { width: 260; path: "readVoice"; options: readSec.ra.voiceOptions }` -
            // the engine's voices, each shown as "name (language)", and the system's default first (ReadAloud.qml:17)
            let value = cx.settings.get_str("readVoice", "");
            let opts = crate::tts::shared().lock().map(|t| t.voice_options()).unwrap_or_default();
            let shown = opts.iter().find(|(v, _)| *v == value).map(|(_, l)| l.clone()).unwrap_or_default();
            let field_rect = ctl_row.take(ctrl_w, 32.0, cy);
            let open = st.select_open == Some("readVoice");
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, "readVoice", &shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some("readVoice") };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                cx.settings.set_str("readVoice", &v);
                st.select_open = None;
                out.changed = true;
            }
        }
        Kind::Swatches(key, colors) => {
            // Swatches.qml: the box is the row of squares plus 10 wide, 36 tall, on the track colour, radius 7;
            // each square 26 with 6 between them, 5 in from the left, and the chosen one ringed 4 out in its colour
            let w = colors.len() as f32 * 26.0 + (colors.len().saturating_sub(1)) as f32 * 6.0 + 10.0;
            // the box sits in the row's control column, which is the row's trailing edge: the base decides which
            // physical side that is, and the box no longer covers the label in the Arabic layout
            let bar = crate::ui::layout::Dir::trailing(rect.left(), right, 0.0).take(w, 36.0, cy);
            ui.painter().rect_filled(bar, 7.0, theme.track);
            let value = cx.settings.get_str(key, "#f28c1b").to_lowercase();
            // the squares read from the box's leading edge, 5 in and 6 apart, through the same base call
            let mut row = crate::ui::layout::Dir::leading(bar.left() + 5.0, bar.right() - 5.0, 6.0);
            for c in colors.iter() {
                let sq = row.take(26.0, 26.0, bar.center().y);
                let resp = ui.interact(sq, egui::Id::new(("swatch", *key, *c)), Sense::click());
                if value == c.to_lowercase() {
                    if let Some(col) = crate::theme::parse_hex(c) {
                        ui.painter().rect_stroke(sq.expand(4.0), 6.0, egui::Stroke::new(2.0_f32, col), egui::StrokeKind::Inside);
                    }
                }
                if let Some(col) = crate::theme::parse_hex(c) {
                    ui.painter().rect_filled(sq, 4.0, col);
                }
                let hit = resp.clicked();
                let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if hit {
                    cx.settings.set_str(key, c);
                    out.changed = true;
                }
            }
        }
        Kind::SoundFont => {
            // AudioPage.qml:41-42: `TextField { width: 260; text: Settings.values.soundfont || qsTr("Built-in (FluidR3
            // Mono)"); input.readOnly: true; input.color: Theme.muted }` - a field with no Browse beside it
            let field = ctl_row.take(260.0, 32.0, cy);
            ui.painter().rect_filled(field, 4.0, theme.panel2);
            let set = cx.settings.get_str("soundfont", "");
            let shown = if set.is_empty() { crate::i18n::tr("Built-in (FluidR3 Mono)").to_string() } else { set };
            let ta = if crate::i18n::rtl() { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            t::t_elided(ui.painter(), Rect::from_min_max(pos2(field.left() + 10.0, field.top()), pos2(field.right() - 10.0, field.bottom())), ta, &shown, 13.0, theme.muted);
        }
        Kind::ExtSoundfont => {
            let fonts = crate::extensions::soundfonts_of(cx.extensions);
            let value = cx.settings.get_str("soundfont", "");
            let shown = fonts.iter().find(|f| f.file == value).map(|f| f.name.clone()).unwrap_or_else(|| "None".to_string());
            let mut opts: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
            for f in &fonts {
                opts.push((f.file.clone(), f.name.clone()));
            }
            let field_rect = ctl_row.take(240.0, 32.0, cy);
            let open = st.select_open == Some("extsoundfont");
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, "extsoundfont", &shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some("extsoundfont") };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                // AudioPage.qml:45 `onPicked: v => Settings.set("soundfont", v)`
                cx.settings.set_str("soundfont", &v);
                st.select_open = None;
                out.changed = true;
            }
        }
        Kind::ExtTheme => {
            let themes = crate::extensions::themes_of(cx.extensions);
            let value = cx.settings.get_str("theme", "dark");
            let shown = if value.starts_with("ext:") {
                themes.iter().find(|t| format!("ext:{}", t.key) == value).map(|t| t.name.clone()).unwrap_or_else(|| "None".to_string())
            } else {
                "None".to_string()
            };
            let mut opts: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
            for t in &themes {
                opts.push((format!("ext:{}", t.key), t.name.clone()));
            }
            let field_rect = ctl_row.take(240.0, 32.0, cy);
            let open = st.select_open == Some("exttheme");
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, "exttheme", &shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some("exttheme") };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                // GeneralPage.qml: `Settings.set("theme", v || "dark"); if (t && t.accent) Settings.set("accent", t.accent)`
                cx.settings.set_str("theme", if v.is_empty() { "dark" } else { &v });
                if let Some(t) = themes.iter().find(|t| format!("ext:{}", t.key) == v) {
                    if !t.accent.is_empty() {
                        cx.settings.set_str("accent", &t.accent);
                    }
                }
                st.select_open = None;
                out.changed = true;
            }
        }
        Kind::Action(id, text) => {
            // SettingRow.qml puts the control in the cell at the row's right - the row's left in yPlayerRTL, where
            // the label sits on the right. Drawn at `right` in both directions, the button covered the label.
            let cell = ctl_row.take(220.0, 32.0, cy);
            if button(ui, theme, cell.right(), cy, text, false, true) {
                match *id {
                    "clear_positions" => out.clear_positions = true,
                    "whatsnew" => out.whatsnew = true,
                    "add_font" => out.add_font = true,
                    "live_download" => out.live_download = true,
                    "live_pick" => out.live_pick = true,
                    "set_default" => {
                        // GeneralPage.qml:27 `defNote.text = ctl.setDefaultPlayer()`: the sentence comes back and
                        // is drawn under the row; on Windows a page is opened with it (system.cpp:305-336)
                        let (url, note) = crate::default_player::set_default();
                        out.open_url = url;
                        st.default_note = note;
                    }
                    "reset_vf" => out.reset_vf = true,
                    // AudioPage.qml:47-48: a .sf2/.sf3 file picker, and the built-in one back
                    "sf_pick" => out.pick_soundfont = true,
                    "sf_builtin" => {
                        cx.settings.set_str("soundfont", "");
                        out.changed = true;
                    }
                    "network" => out.network = true,
                    "load_subtitle" => out.load_subtitle = true,
                    "search_online" => out.search_online = true,
                    // AboutPage.qml's Links and Credits buttons: the reference's own addresses
                    "web_github" => out.open_url = Some("https://github.com/stanotermans/vlcmediaplayerv2".to_string()),
                    "web_site" => out.open_url = Some("https://stanotermans.github.io/vlcmediaplayerv2/".to_string()),
                    "web_issues" => out.open_url = Some("https://github.com/stanotermans/vlcmediaplayerv2/issues".to_string()),
                    "web_video" => out.open_url = Some("https://www.youtube.com/watch?v=ERFeOgqk324".to_string()),
                    "web_figma" => out.open_url = Some("https://www.figma.com/design/7fsD7tE4rIOTEfaLAAQiDY/VLC-Redesign--Community-".to_string()),
                    _ => {}
                }
            }
        }
        Kind::Tracks(subs) => {
            let (tracks, current) = match cx.player.as_deref_mut() {
                Some(p) if *subs => (p.spu_tracks(), p.spu_track()),
                Some(p) => (p.audio_tracks(), p.audio_track()),
                None => (Vec::new(), -1),
            };
            let mut opts: Vec<(String, String)> = Vec::new();
            if *subs {
                opts.push(("-1".to_string(), "Off".to_string()));
            }
            for (id, name) in &tracks {
                opts.push((id.to_string(), if name.is_empty() { format!("Track {id}") } else { name.clone() }));
            }
            let shown = opts.iter().find(|(v, _)| v.parse::<i32>().ok() == Some(current)).map(|(_, l)| l.clone()).unwrap_or_else(|| "Default".to_string());
            let id: &'static str = if *subs { "tracks-subs" } else { "tracks-audio" };
            let field_rect = ctl_row.take(170.0, 30.0, cy);
            let open = st.select_open == Some(id);
            let (clicked, picked, dismissed) = select(ui, cache, theme, field_rect, id, &shown, open, &opts, true);
            if clicked {
                st.select_open = if open { None } else { Some(id) };
            }
            if dismissed {
                st.select_open = None;
            }
            if let Some(v) = picked {
                if let (Ok(track), Some(p)) = (v.parse::<i32>(), cx.player.as_deref_mut()) {
                    if *subs {
                        p.set_spu(track);
                    } else {
                        p.set_audio_track(track);
                    }
                }
                st.select_open = None;
                out.changed = true;
            }
        }
        Kind::Value(text) => {
            // SettingRow.qml: the value is written against the far edge of the control column. In the build that reads
            // right to left the column is on the left, so the value sits there and starts at the row's left edge; in
            // the Latin build it stays in the right 220, right-aligned as the reference has it.
            let (vr, va) = if crate::i18n::rtl() {
                // the value column takes the room its own string needs, up to the label's share: the copyright row
                // was cut to "© 2026 Stan Oter…" in a fixed 220 and the MIT notice lost the holder's name
                let need = crate::ui::layout::measure(ui, &crate::i18n::tr(text), 13.0);
                let w = need.max(220.0).min((rect.width() - 160.0).max(220.0));
                (Rect::from_min_max(pos2(rect.left(), rect.top()), pos2(rect.left() + w, rect.bottom())), Align2::LEFT_CENTER)
            } else {
                (Rect::from_min_max(pos2(rect.left() + 220.0, rect.top()), pos2(rect.right(), rect.bottom())), Align2::RIGHT_CENTER)
            };
            t::t_elided(ui.painter(), vr, va, crate::i18n::tr(text), 13.0, theme.text2);
        }
        Kind::Note(_) => {}
        Kind::Slider(key, default, min, max, step, suffix) => {
            let value: f32 = cx.settings.get_str(key, &default.to_string()).parse().unwrap_or(*default);
            let frac = ((value - min) / (max - min)).clamp(0.0, 1.0);
            // Slider.qml's own fmt on these rows: QuickPanel.qml:161-163 read toFixed(2), toFixed(2) and toFixed(1)
            let shown = match *key {
                "vf.gamma" | "vf.sharpen" => format!("{value:.2}"),
                "vf.grain" => format!("{value:.1}"),
                // EffectRows.qml:49-51: the reverb sliders read `f1(v)`, the widening ones `f1(v * 100) + " %"`
                // (and the delay `f1(v) + " ms"`)
                k if k.starts_with("reverb.") => format!("{value:.1}"),
                "widen.delay" => format!("{value:.1} ms"),
                k if k.starts_with("widen.") => format!("{:.1} %", value * 100.0),
                _ => format!("{}{}", fmt_num(value), suffix),
            };
            // Slider.qml: the control is 58 tall (6 + the label row + 8 + a 24 track box + 6), centred in its row
            let area = Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), vec2(rect.width(), SLIDER_BLOCK));
            // Slider.qml's `ticks` as each live declaration sets it: GeneralPage.qml:20 (2), QuickPanel.qml:161-163
            // (Gamma 9, Sharpen 4, Film grain 10) and QuickPanel.qml:170 (Sepia 2). AudioPage.qml:29 `Volume boost`
            // is still a dead form here.
            let ticks = match *key {
                "uiScale" => 2,
                "vf.gamma" => 9,
                "vf.sharpen" => 4,
                "vf.grain" => 10,
                "vf.sepia" => 2,
                _ => 0,
            };
            if let Some(f) = slider(ui, theme, area, row.label, row.label, &shown, frac, true, None, ticks, *min, *max, &mut st.slider_edit, *step, *key == "speed") {
                let raw = min + f * (max - min);
                let v = ((raw / step).round() * step).clamp(*min, *max);
                let v = (v * 100.0).round() / 100.0;
                cx.settings.set_str(key, &fmt_num(v));
                // EffectRows.qml:49-72: the compressor, spatial and widening sliders are heard while the file plays
                if key.starts_with("comp.") || key.starts_with("reverb.") || key.starts_with("widen.") {
                    reapply_audio_filters(cx);
                }
                // GeneralPage.qml:20: the interface's own scale, the whole window with it
                if *key == "uiScale" {
                    ui.ctx().set_pixels_per_point(v / 100.0);
                }
                // Playback.qml:265: the player's rate follows the setting
                if *key == "speed" {
                    if let Some(p) = cx.player.as_deref_mut() {
                        p.set_rate(v as f64);
                    }
                    out.osd = Some(crate::i18n::fill("Speed {}×", &[&format!("{v}")]));
                }
                out.changed = true;
            }
        }
        Kind::SessionSlider(key, min, max, step, _default, suffix) => {
            // Subtitles.qml's sb.delay / sb.speed / sb.dur: session values, so the slider reads and writes the run's
            // own number and never settings.json
            let raw = match *key {
                "delay" => *cx.sub_delay,
                "speed" => *cx.sub_speed,
                _ => *cx.sub_dur,
            };
            let value = raw as f32;
            // QuickPanel.qml:211: `min: -max; max: Math.max(60, Math.ceil(Math.abs(root.sb.delay)))` - the delay's
            // track grows with the delay, so a delay past a minute can still be set (and undone) from it
            let (min, max) = if *key == "delay" { delay_range(value) } else { (*min, *max) };
            let frac = ((value - min) / (max - min)).clamp(0.0, 1.0);
            // Slider.qml's own fmt on each row: toFixed(3) + " s" for the delay and the duration factor, toFixed(3)
            // for the speed
            let shown = if *key == "speed" { format!("{value:.3}") } else { ltr_run(&format!("{value:.3}{suffix}")) };
            // Slider.qml `center: true`: the delay's fill starts at 0 on a -60..60 track
            let centre = if *key == "delay" { Some(((0.0 - min) / (max - min)).clamp(0.0, 1.0)) } else { None };
            let area = Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), vec2(rect.width(), SLIDER_BLOCK));
            if let Some(f) = slider(ui, theme, area, row.label, row.label, &shown, frac, true, centre, 0, min, max, &mut st.slider_edit, *step, true) {
                let v = min + f * (max - min);
                // Slider.qml setValue(): the step is counted from min, then rounded to six places
                let v = (((v - min) / step).round() * step + min) as f64;
                let v = (v * 1e6).round() / 1e6;
                match *key {
                    "delay" => {
                        *cx.sub_delay = v;
                        // QuickPanel.qml:214: onMoved also sends it to libVLC (VlcPlayer::setSpuDelay)
                        if let Some(p) = cx.player.as_deref_mut() {
                            p.set_spu_delay(v);
                        }
                    }
                    "speed" => *cx.sub_speed = v,
                    _ => *cx.sub_dur = v,
                }
                out.changed = true;
            }
        }
        Kind::EqBands => {
            // EffectRows.qml:37-45: a Row of eleven upright sliders, 40 wide each, 290 tall, spaced (width - 11*40)/10
            let eq = eq_values(cx.settings);
            let spacing = (rect.width() - 11.0 * 40.0) / 10.0;
            // EffectRows.qml's Row mirrors under a right-to-left locale like every other Row: the preamp column stands
            // at the block's right edge and the bands run leftwards from it, so 16 KHz ends at the left
            let eq_rtl = crate::i18n::rtl();
            for i in 0..11usize {
                let col_x = if eq_rtl {
                    rect.right() - 40.0 - i as f32 * (40.0 + spacing)
                } else {
                    rect.left() + i as f32 * (40.0 + spacing)
                };
                let col = Rect::from_min_size(pos2(col_x, rect.top()), vec2(40.0, 290.0));
                let (min, max) = if i == 0 { (-8.0f32, 20.0f32) } else { (-20.0f32, 20.0f32) };
                let v = eq[i];
                let frac = ((v - min) / (max - min)).clamp(0.0, 1.0);
                t::t(ui.painter(), pos2(col.center().x, col.top() + 8.0), Align2::CENTER_CENTER, &format!("{v:.1}"), 11.0, theme.muted);
                let track = Rect::from_min_size(pos2(col.center().x - 3.0, col.top() + 22.0), vec2(6.0, 214.0));
                ui.painter().rect_filled(track, 3.0, theme.track);
                let filled = track.height() * frac;
                ui.painter().rect_filled(Rect::from_min_size(pos2(track.left(), track.bottom() - filled), vec2(6.0, filled)), 3.0, theme.accent_dark);
                ui.painter().rect_filled(Rect::from_center_size(pos2(track.center().x, track.bottom() - filled), vec2(24.0, 8.0)), 4.0, theme.accent);
                t::t(ui.painter(), pos2(col.center().x, col.top() + 252.0), Align2::CENTER_CENTER, crate::i18n::tr(EQ_BANDS[i]), 10.0, theme.muted);
                let hit = Rect::from_min_size(pos2(col.left(), track.top()), vec2(col.width(), track.height()));
                let resp = ui.interact(hit, egui::Id::new(("eqband-v", rect.top() as i32, i)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.dragged() || resp.clicked() {
                    if let Some(p) = ui.ctx().pointer_interact_pos() {
                        let f = ((track.bottom() - p.y) / track.height()).clamp(0.0, 1.0);
                        let raw = min + f * (max - min);
                        let nv = (((raw / 0.1).round() * 0.1).clamp(min, max) * 10.0).round() / 10.0;
                        set_eq_band(cx, i, nv);
                        out.changed = true;
                    }
                }
            }
        }
        Kind::EqBand(i) => {
            // EffectRows.qml:51-55: min -8 / max 20 for the preamp, -20..20 for the ten bands, step 0.1, `f1(v) dB`
            let i = *i as usize;
            let eq = eq_values(cx.settings);
            let (min, max) = if i == 0 { (-8.0f32, 20.0f32) } else { (-20.0f32, 20.0f32) };
            let value = eq[i.min(10)];
            let frac = ((value - min) / (max - min)).clamp(0.0, 1.0);
            let shown = format!("{:.1} dB", value);
            let area = Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), vec2(rect.width(), SLIDER_BLOCK));
            if let Some(f) = slider(ui, theme, area, EQ_BANDS[i.min(10)], EQ_BANDS[i.min(10)], &shown, frac, true, None, 0, min, max, &mut st.slider_edit, 0.1, true) {
                let raw = min + f * (max - min);
                let v = ((raw / 0.1).round() * 0.1).clamp(min, max);
                let v = (v * 10.0).round() / 10.0;
                set_eq_band(cx, i.min(10), v);
                out.changed = true;
            }
        }
        Kind::SignedSlider(key, default, min, max, step, suffix) => {
            // QuickPanel.qml:187 / AudioPage.qml:35: `min -1000, max 1000, step 10, center: true`,
            // `fmt: v => (v > 0 ? "+" : "") + v + " ms"` - a setting, and the player follows it (Engine.qml:36)
            let value: f32 = cx.settings.get_str(key, &default.to_string()).parse().unwrap_or(*default);
            let frac = ((value - min) / (max - min)).clamp(0.0, 1.0);
            let shown = ltr_run(&format!("{}{}{}", if value > 0.0 { "+" } else { "" }, fmt_num(value), suffix));
            let centre = Some(((0.0 - min) / (max - min)).clamp(0.0, 1.0));
            let area = Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), vec2(rect.width(), SLIDER_BLOCK));
            // AudioPage.qml:35 / QuickPanel.qml:187: `ticks: 2` - one mark at the end of each half of the track
            let ticks = if *key == "audioDelay" { 2 } else { 0 };
            if let Some(f) = slider(ui, theme, area, row.label, row.label, &shown, frac, true, centre, ticks, *min, *max, &mut st.slider_edit, *step, false) {
                let raw = min + f * (max - min);
                let v = ((raw / step).round() * step).clamp(*min, *max);
                let v = (v * 100.0).round() / 100.0;
                cx.settings.set_str(key, &fmt_num(v));
                if *key == "audioDelay" {
                    if let Some(p) = cx.player.as_deref_mut() {
                        p.set_audio_delay(v as f64);
                    }
                }
                out.changed = true;
            }
        }
        Kind::Scale(marks) => {
            // QuickPanel.qml:216-218: an Item 14 high, the left and right labels on its edges and the middle one
            // centred, all 11px in the muted colour
            let band = Rect::from_min_size(pos2(rect.left(), rect.top()), vec2(rect.width(), 14.0));
            if let Some((first, rest)) = marks.split_first() {
                t::t(ui.painter(), pos2(band.left(), band.center().y), Align2::LEFT_CENTER, first, 11.0, theme.muted);
                if let Some(last) = rest.last() {
                    t::t(ui.painter(), pos2(band.right(), band.center().y), Align2::RIGHT_CENTER, last, 11.0, theme.muted);
                }
                if rest.len() > 1 {
                    t::t(ui.painter(), band.center(), Align2::CENTER_CENTER, rest[0], 11.0, theme.muted);
                }
            }
        }
        Kind::Keys(id) => {
            // ControlsPage.qml: the right of the row, 10 apart, anchored to its right edge: "Press a key…" while it
            // listens, the caps of the action's keys (or "No key"), and the Change button
            let keys = crate::keys::keys_for(cx.settings, id);
            let listening = st.listening == Some(*id);
            let cw = ghost_w(ui, "Change", true);
            // ControlsPage.qml anchors this Row to the row's right; under a right-to-left layout that is the row's left
            let (change, x) = if crate::i18n::rtl() {
                (Rect::from_min_size(pos2(rect.left(), cy - 15.0), vec2(cw, 30.0)), rect.left() + cw + 10.0)
            } else {
                (Rect::from_min_size(pos2(right - cw, cy - 15.0), vec2(cw, 30.0)), right - cw - 10.0)
            };
            if ghost_button(ui, theme, change, crate::i18n::tr("Change")) {
                st.listening = if listening { None } else { Some(*id) };
            }
            if listening {
                // the reference blinks it between full and 0.4 opacity, a second each way
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                let t = ui.ctx().input(|i| i.time);
                let ph = (t / 2.0).fract();
                let k = if ph < 0.5 { ph * 2.0 } else { (1.0 - ph) * 2.0 };
                let color = theme.accent.gamma_multiply((1.0 - 0.6 * k as f32).clamp(0.0, 1.0));
                let tw = crate::ui::layout::text_width(ui, crate::i18n::tr("Press a key…"), t::font(13.0));
                let tx = if crate::i18n::rtl() { x } else { x - tw };
                t::t(ui.painter(), pos2(tx, cy), Align2::LEFT_CENTER, crate::i18n::tr("Press a key…"), 13.0, color);
            } else if keys.is_empty() {
                let tw = crate::ui::layout::text_width(ui, crate::i18n::tr("No key"), t::font(13.0));
                let tx = if crate::i18n::rtl() { x } else { x - tw };
                t::t(ui.painter(), pos2(tx, cy), Align2::LEFT_CENTER, crate::i18n::tr("No key"), 13.0, theme.muted);
            } else {
                let caps = caps_of(&keys);
                let w = caps_w(ui, &caps);
                // in Arabic the cluster starts at the row's left edge and runs right, so the caps grow from x instead of
                // ending at it
                if crate::i18n::rtl() {
                    // a Row of caps is mirrored too: the action's first key is the rightmost one in Arabic
                    // the separator belongs to the cap after it, so it is rebuilt rather than carried over: reversed
                    // as they are, the slashes land in front of the first cap and nowhere else
                    let rev: Vec<(bool, String)> = caps.iter().rev().enumerate().map(|(i, (_, cap))| (i > 0, cap.clone())).collect();
                    draw_caps(ui, cache, theme, x, cy, &rev);
                } else {
                    draw_caps(ui, cache, theme, x - w, cy, &caps);
                }
            }
        }
        Kind::ResetKeys => {
            // ControlsPage.qml: a ghost button at the left of its own row (10 above, 10 under)
            let reset = crate::i18n::tr("Reset to defaults");
            let w = ghost_w(ui, reset, false);
            // ControlsPage.qml puts this button at its row's leading edge; leading is what this port mirrors, so in
            // an Arabic window it sits at the row's right (docs/differences.md)
            let btn = crate::ui::layout::Dir::leading(rect.left(), rect.right(), 0.0).take(w, 32.0, cy);
            if ghost_button(ui, theme, btn, reset) {
                cx.settings.set_keys(&std::collections::BTreeMap::new());
                out.changed = true;
            }
        }
        Kind::TextInput(key, placeholder) => {
            // TextField.qml: a box on panel2, the value in the text colour, the placeholder in the muted one, and the
            // caret while it is being typed in (the search field's own way of taking keys)
            // the field is the row's control, so it takes the control cell: at the row's right in a left-to-right
            // window and at its left in an Arabic one, where the label owns the right (the same cell every other
            // control takes; drawn at `right` in both directions it sat on top of the label)
            let field_rect = ctl_row.take(ctrl_w, 32.0, cy);
            let editing = st.edit == Some(*key);
            let value = cx.settings.get_str(key, "");
            let shown = if editing { st.edit_text.clone() } else { value.clone() };
            let resp = ui.interact(field_rect, egui::Id::new(("text", *key)), Sense::click());
            if resp.clicked() && !editing {
                st.edit = Some(*key);
                st.edit_text = value.clone();
                // take the keyboard through egui's focus: without a focused widget the platform never hands the
                // typed characters over, and the field showed a caret that swallowed everything typed into it
                resp.request_focus();
            }
            let _ = resp.on_hover_cursor(egui::CursorIcon::Text);
            ui.painter().rect_filled(field_rect, 4.0, theme.panel2);
            let inner = Rect::from_min_max(pos2(field_rect.left() + 10.0, field_rect.top()), pos2(field_rect.right() - 10.0, field_rect.bottom()));
            if shown.is_empty() {
                t::t_placeholder(ui.painter(), inner, crate::i18n::tr(placeholder), 13.0, theme.muted);
            } else {
                t::t_field(ui.painter(), inner, &shown, 13.0, theme.text);
            }
            if editing {
                // the caret: a 1px line after what is typed, blinking once a second like the reference's
                let caret_x = t::field_caret_x(ui.painter(), inner, &shown, 13.0);
                let t = ui.ctx().input(|i| i.time);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                if (t * 2.0) as i64 % 2 == 0 {
                    let x = caret_x;
                    ui.painter().rect_filled(Rect::from_min_size(pos2(x, inner.top() + 8.0), vec2(1.0, 16.0)), 0.0, theme.text);
                }
                ui.ctx().input(|i| {
                    for event in &i.events {
                        match event {
                            egui::Event::Text(txt) => st.edit_text.push_str(txt),
                            egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                                st.edit_text.pop();
                            }
                            egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } | egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => {
                                st.edit = None;
                            }
                            _ => {}
                        }
                    }
                });
                cx.settings.set_str(key, &st.edit_text);
                out.changed = true;
            }
        }
        Kind::ColorField(key) => {
            // controls/ColorField.qml: a 180x34 box on the track colour, a 1px border in the line colour (the accent
            // while it is being typed in), the hex value at its left in upper case, and a 28x26 chip of the colour 4
            // in from the right. Typing ends on Enter or on a click outside: a valid #rrggbb is stored in lower case,
            // anything else puts the old value back (the reference's onEditingFinished).
            let default = if *key == "subOutline" { "#0c0c0c" } else { "#ffffff" };
            let value = cx.settings.get_str(key, default);
            // the control cell, as the row's other controls take it: the field moves to the left in an Arabic window
            let field_rect = ctl_row.take(180.0, 34.0, cy);
            let editing = st.edit == Some(*key);
            let resp = ui.interact(field_rect, egui::Id::new(("color", *key)), Sense::click());
            if resp.clicked() && !editing {
                st.edit = Some(*key);
                st.edit_text = value.to_uppercase();
                resp.request_focus();
            }
            let resp = resp.on_hover_cursor(egui::CursorIcon::Text);
            ui.painter().rect_filled(field_rect, RADIUS, theme.track);
            let border = if editing { theme.accent } else { theme.line };
            ui.painter().rect_stroke(field_rect, RADIUS, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
            let shown = if editing { st.edit_text.clone() } else { value.to_uppercase() };
            // the chip takes the field's last 32px, so the text's run stops 40 in from the right edge
            let text_span = Rect::from_min_max(pos2(field_rect.left() + 10.0, field_rect.top()), pos2(field_rect.right() - 40.0, field_rect.bottom()));
            t::t_field(ui.painter(), text_span, &shown, 13.0, theme.text);
            // the chip: the colour itself, and the reference's faint white hairline round it
            let chip = Rect::from_min_size(pos2(field_rect.right() - 32.0, field_rect.center().y - 13.0), vec2(28.0, 26.0));
            let rgb = crate::theme::parse_hex(&value).unwrap_or(Color32::WHITE);
            ui.painter().rect_filled(chip, 4.0, rgb);
            ui.painter().rect_stroke(chip, 4.0, egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 0x33)), egui::StrokeKind::Inside);
            // the chip is the reference's button for the system colour dialog, which this port does not have: it is
            // drawn faded and says so when it is clicked (docs/differences.md)
            let chip_resp = ui.interact(chip, egui::Id::new(("colorchip", *key)), Sense::click());
            if chip_resp.clicked() {
                crate::log::line("colour picker: this port has no colour dialog - type the hex value in the field");
            }
            if editing {
                let caret_x = {
                    let inner = Rect::from_min_max(pos2(field_rect.left() + 10.0, field_rect.top()), pos2(chip.left() - 2.0, field_rect.bottom()));
                    t::field_caret_x(ui.painter(), inner, &shown, 13.0)
                };
                let t = ui.ctx().input(|i| i.time);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                if (t * 2.0) as i64 % 2 == 0 {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(caret_x, field_rect.top() + 9.0), vec2(1.0, 16.0)), 0.0, theme.text);
                }
                let mut done = false;
                let mut cancel = false;
                ui.ctx().input(|i| {
                    for event in &i.events {
                        match event {
                            egui::Event::Text(txt) => {
                                // hex digits and the hash only: the reference's field takes any text and judges it
                                // at the end, and so does this one - the value is only stored when it matches
                                st.edit_text.push_str(txt);
                            }
                            egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                                st.edit_text.pop();
                            }
                            egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => done = true,
                            egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => cancel = true,
                            _ => {}
                        }
                    }
                });
                // a click anywhere else finishes the edit too (the reference's editingFinished)
                let clicked_out = ui.ctx().input(|i| i.pointer.any_pressed()) && !resp.hovered() && !chip_resp.hovered();
                if done || clicked_out {
                    let text = st.edit_text.trim().to_lowercase();
                    let ok = text.len() == 7
                        && text.starts_with('#')
                        && text[1..].chars().all(|c| c.is_ascii_hexdigit());
                    if ok {
                        cx.settings.set_str(key, &text);
                        out.changed = true;
                    }
                    st.edit = None;
                } else if cancel {
                    st.edit = None;
                }
            }
        }
        Kind::CropGrid => {
            // QuickPanel.qml:122-160: the label's own row, then a Grid of three cells a line - two 38 tall fields and a
            // 30 wide link button, 8 apart, 8 under the last line. A field is Theme.track with the name at x=12, a 50
            // wide right-aligned number before the "px" unit 12 in from the right; the link button joins a pair.
            let g = Rect::from_min_size(pos2(rect.left(), rect.top() + 42.0), vec2(rect.width(), 38.0 + 8.0 + 38.0 + 8.0));
            let cell_w = (g.width() - 30.0 - 16.0) / 2.0;
            let cells = [("Top", "t", "b", true), ("Bottom", "b", "t", true), ("Left", "l", "r", false), ("Right", "r", "l", false)];
            for (i, (label, key, other, vertical)) in cells.iter().enumerate() {
                let row_i = i / 2;
                let col_i = i % 2;
                // yPlayerRTL: the pair runs from the leading side - the first cell takes the right edge in Arabic -
                // and the link button takes the trailing end, which is where the reference's Row mirrors to
                let x = if crate::i18n::rtl() {
                    g.right() - cell_w - col_i as f32 * (cell_w + 8.0)
                } else {
                    g.left() + col_i as f32 * (cell_w + 8.0)
                };
                let y = g.top() + row_i as f32 * (38.0 + 8.0);
                let cell = Rect::from_min_size(pos2(x, y), vec2(cell_w, 38.0));
                ui.painter().rect_filled(cell, 8.0, theme.track);
                // the name at the cell's leading edge, the unit at its trailing edge, the number between the two
                let (name_at, name_align, unit_at, unit_align) = if crate::i18n::rtl() {
                    (pos2(cell.right() - 12.0, cell.center().y), Align2::RIGHT_CENTER, pos2(cell.left() + 12.0, cell.center().y), Align2::LEFT_CENTER)
                } else {
                    (pos2(cell.left() + 12.0, cell.center().y), Align2::LEFT_CENTER, pos2(cell.right() - 12.0, cell.center().y), Align2::RIGHT_CENTER)
                };
                t::t(ui.painter(), name_at, name_align, crate::i18n::tr(label), 13.0, theme.muted);
                t::t(ui.painter(), unit_at, unit_align, "px", 13.0, theme.dim);
                let field_key: &'static str = match *key {
                    "t" => "vf.crop.t",
                    "b" => "vf.crop.b",
                    "l" => "vf.crop.l",
                    _ => "vf.crop.r",
                };
                let value = cx.settings.get_str(field_key, "0");
                let editing = st.edit == Some(field_key);
                let shown = if editing { st.edit_text.clone() } else { value.clone() };
                let field_x = if crate::i18n::rtl() {
                    cell.left() + 12.0 + 20.0 + 6.0
                } else {
                    cell.right() - 12.0 - 20.0 - 6.0 - 50.0
                };
                let field = Rect::from_min_size(pos2(field_x, cell.center().y - 8.0), vec2(50.0, 16.0));
                let resp = ui.interact(field, egui::Id::new(("crop", field_key)), Sense::click());
                let clicked = resp.clicked();
                if clicked && !editing {
                    st.edit = Some(field_key);
                    st.edit_text = value.clone();
                    resp.request_focus();
                }
                let _ = resp.on_hover_cursor(egui::CursorIcon::Text);
                if crate::i18n::rtl() {
                    t::t(ui.painter(), pos2(field.left(), field.center().y), Align2::LEFT_CENTER, &shown, 13.0, theme.text);
                } else {
                    t::t(ui.painter(), pos2(field.right(), field.center().y), Align2::RIGHT_CENTER, &shown, 13.0, theme.text);
                }
                if editing {
                    // the same caret and keys as the text fields (TextField.qml)
                    let t = ui.ctx().input(|i| i.time);
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                    if (t * 2.0) as i64 % 2 == 0 {
                        let caret_x = if crate::i18n::rtl() { field.left() - 2.0 } else { field.right() + 1.0 };
                        ui.painter().rect_filled(Rect::from_min_size(pos2(caret_x, field.top()), vec2(1.0, field.height())), 0.0, theme.text);
                    }
                    let mut done = false;
                    ui.ctx().input(|i| {
                        for event in &i.events {
                            match event {
                                egui::Event::Text(txt) => {
                                    if txt.chars().all(|c| c.is_ascii_digit()) {
                                        st.edit_text.push_str(txt);
                                    }
                                }
                                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                                    st.edit_text.pop();
                                }
                                egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } | egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => {
                                    done = true;
                                }
                                _ => {}
                            }
                        }
                    });
                    let v: i32 = st.edit_text.trim().parse().unwrap_or(0).clamp(0, 2000);
                    cx.settings.set_str(field_key, &v.to_string());
                    // a linked pair takes the same value (QuickPanel.qml:145-147)
                    let linked = if *vertical { st.crop_link_v } else { st.crop_link_h };
                    if linked {
                        let other_key: &'static str = match *other {
                            "t" => "vf.crop.t",
                            "b" => "vf.crop.b",
                            "l" => "vf.crop.l",
                            _ => "vf.crop.r",
                        };
                        cx.settings.set_str(other_key, &v.to_string());
                    }
                    out.changed = true;
                    if done {
                        st.edit = None;
                    }
                }
            }
            // the two link buttons, centred in their 30 wide cells to the right of each pair
            for (i, vertical) in [true, false].iter().enumerate() {
                let y = g.top() + i as f32 * (38.0 + 8.0);
                let link_x = if crate::i18n::rtl() { g.left() } else { g.right() - 30.0 };
                let cell = Rect::from_min_size(pos2(link_x, y), vec2(30.0, 38.0));
                let on = if *vertical { st.crop_link_v } else { st.crop_link_h };
                if icon_button::show(ui, cache, theme, cell, &IconButton::new("link").on(on).tip("Link")) {
                    if *vertical {
                        st.crop_link_v = !st.crop_link_v;
                    } else {
                        st.crop_link_h = !st.crop_link_h;
                    }
                }
            }
        }
        Kind::FolderRow(key) => {
            // FolderRow.qml: a 260 wide read-only field with the path, then Browse and Open, 6 apart
            let folder = {
                let set = cx.settings.get_str(key, "");
                // RecordingPage.qml:12 falls back to Library::recordingsDir() for recDir; every other FolderRow (the
                // snapshot folder) falls back to the pictures folder, as FolderRow.qml does
                let fallback = if *key == "recDir" { crate::settings::recordings_dir() } else { crate::settings::snapshots_dir() };
                if set.is_empty() { fallback } else { set }
            };
            let open_w = ghost_w(ui, "Open", true);
            let browse_w = ghost_w(ui, "Browse", true);
            // FolderRow.qml is a Row of field, Browse, Open, anchored to the row's right; under an RTL locale Qt
            // mirrors that Row, so the field stands nearest the label and the two buttons run leftwards from it.
            // Drawn unmirrored the buttons sat between the label and its own path.
            let (field_rect, browse, open) = if crate::i18n::rtl() {
                let open = Rect::from_min_size(pos2(rect.left(), cy - 15.0), vec2(open_w, 30.0));
                let browse = Rect::from_min_size(pos2(open.right() + 6.0, cy - 15.0), vec2(browse_w, 30.0));
                let field = Rect::from_min_size(pos2(browse.right() + 6.0, cy - 16.0), vec2(260.0, 32.0));
                (field, browse, open)
            } else {
                let field = Rect::from_min_size(pos2(right - open_w - 6.0 - browse_w - 6.0 - 260.0, cy - 16.0), vec2(260.0, 32.0));
                let browse = Rect::from_min_size(pos2(field.right() + 6.0, cy - 15.0), vec2(browse_w, 30.0));
                let open = Rect::from_min_size(pos2(browse.right() + 6.0, cy - 15.0), vec2(open_w, 30.0));
                (field, browse, open)
            };
            ui.painter().rect_filled(field_rect, 4.0, theme.panel2);
            // a read-only field's text takes the field's own side, as Qt aligns it under the same layout direction
            let ta = if crate::i18n::rtl() { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            t::t_elided(ui.painter(), Rect::from_min_max(pos2(field_rect.left() + 10.0, field_rect.top()), pos2(field_rect.right() - 10.0, field_rect.bottom())), ta, &folder, 13.0, theme.muted);
            if ghost_button(ui, theme, browse, "Browse") {
                out.pick_folder = Some(*key);
            }
            if ghost_button(ui, theme, open, "Open") {
                out.open_folder = Some(folder);
            }
        }
        Kind::Dead(..) | Kind::Unread(..) => {
            let form = dead_form.unwrap_or(Form::Toggle);
            match form {
                Form::Toggle => {
                    toggle(ui, theme, content, false, false);
                }
                Form::Select(shown) => {
                    // a disabled Select is the same field, drawn by the same function with live: false
                    let field_rect = ctl_row.take(150.0, 30.0, cy);
                    let _ = select(ui, cache, theme, field_rect, row.label, shown, false, &[], false);
                }
                Form::Button(text) => {
                    // the button is the row's control, so it takes the control's cell: drawn at the row's own right
                    // edge it ran under the label, which in yPlayerRTL sits on that same side
                    let cell = ctl_row.take(220.0, 32.0, cy);
                    button(ui, theme, cell.right(), cy, text, false, false);
                }
                Form::Slider(value, frac) => {
                    slider(ui, theme, Rect::from_min_size(pos2(rect.left(), rect.top() + 4.0), vec2(rect.width(), SLIDER_BLOCK)), row.label, row.label, value, frac, false, None, 0, 0.0, 1.0, &mut None, 0.0, false);
                }
                Form::Text(placeholder) => {
                    // a placeholder is interface text and goes through the table; a live field's text is the value
                    // itself (a path, a name) and is drawn as it is
                    let field_rect = ctl_row.take(200.0, 32.0, cy);
                    field(ui, theme, field_rect, crate::i18n::tr(placeholder), false);
                }
            }
        }
    }
    // SettingRow.qml:57-73: the explanation, in a panel under the row
    if info_open {
        let base = row_content_h(row);
        let h = note_h(ui, info, rect.width());
        let panel = Rect::from_min_size(pos2(rect.left(), rect.top() + base + 4.0), vec2(rect.width(), h));
        ui.painter().rect_filled(panel, RADIUS, theme.panel2);
        ui.painter().rect_stroke(panel, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
        wrapped(ui, pos2(panel.left() + 12.0, panel.top() + 10.0), crate::i18n::tr(info), 12.5, panel.width() - 24.0, theme.text);
    }
}

pub fn draw_plan(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, area: Rect, flick: Rect, inset: f32, total: f32, rows: &[Row], plan: &[(Entry, f32)], page: &'static str, st: &mut PanelState, cx: &mut Ctx, out: &mut Outcome) {
    // `inset`: how far below the clip edge the plan starts when nothing is scrolled. The page scrolls as one column,
    // so the inset moves with the scroll and content leaves through `area.top()`, not through the inset line; `total`
    // is what the bar measures, so a page with a head above its rows still gets a proportional thumb.
    let mut y = area.top() + inset - st.scroll;
    let mut first = true;
    // Collapse.qml: which row is the last of its group, so the group's box rounds its bottom corners there
    let mut last_of_group = vec![false; plan.len()];
    {
        let mut seen: Option<u8> = None;
        for j in (0..plan.len()).rev() {
            match &plan[j].0 {
                Entry::Row(i) => {
                    let g = rows[*i].group;
                    last_of_group[j] = g != 0 && seen != Some(g);
                    seen = if g != 0 { Some(g) } else { None };
                }
                _ => seen = None,
            }
        }
    }
    for (j, (entry, h)) in plan.iter().enumerate() {
        let visible = y + *h > area.top() && y < area.bottom();
        match entry {
            Entry::Section(title) => {
                if visible {
                    if !first {
                        ui.painter().rect_filled(Rect::from_min_size(pos2(area.left(), y - 2.0), vec2(area.width(), 1.0)), 0.0, theme.line);
                    }
                    if crate::i18n::rtl() {
                        t::t(ui.painter(), pos2(area.right(), y + 20.0), Align2::RIGHT_CENTER, crate::i18n::tr(title), 15.0, theme.text);
                    } else {
                        t::t(ui.painter(), pos2(area.left(), y + 20.0), Align2::LEFT_CENTER, title, 15.0, theme.text);
                    }
                }
            }
            Entry::Row(i) => {
                if visible {
                    let row = &rows[*i];
                    let mut rect = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), *h));
                    if row.group != 0 {
                        // Collapse.qml: `radius: 8; color: Theme.alpha(Theme.panel2, 0.5)` behind the head and the
                        // body, and the body a Column 12 in from the edges (`x: 12; width: root.width - 24`)
                        let head = matches!(row.kind, Kind::Collapse(..));
                        let last = last_of_group[j];
                        let bg = if head {
                            rect
                        } else {
                            Rect::from_min_max(pos2(rect.left() + 12.0, rect.top()), pos2(rect.right() - 12.0, rect.bottom()))
                        };
                        let c = |on: bool| if on { 8 } else { 0 };
                        let corners = egui::CornerRadius { nw: c(head), ne: c(head), sw: c(last), se: c(last) };
                        let p = theme.panel2;
                        ui.painter().rect_filled(bg, corners, egui::Color32::from_rgba_unmultiplied(p.r(), p.g(), p.b(), 128));
                        if !head {
                            rect = bg;
                        }
                    }
                    draw_row(ui, cache, theme, rect, row, page, st, cx, out);
                }
            }
            Entry::Reason(text) => {
                if visible {
                    wrapped(ui, pos2(area.left(), y + 2.0), crate::i18n::tr(text), 11.0, area.width(), theme.muted);
                }
            }
            Entry::Note(text) => {
                if visible {
                    let body = crate::i18n::tr(text);
                    wrapped(ui, pos2(area.left(), y + 8.0), body, 12.0, area.width(), theme.muted);
                    // The glyph-mesh spike (src/glyph_mesh.rs): the same note drawn from the shaped glyphs themselves,
                    // beside the codepoint path that draws it today, so the two can be read against each other in one
                    // frame. Only with YPLAYER_GLYPHMESH set.
                    if crate::glyph_mesh::spike_on() {
                        let right = area.right();
                        let mut cy = y + 34.0;
                        let caption = |at: f32, s: &str| {
                            ui.painter().text(pos2(area.left(), at), Align2::LEFT_TOP, s, t::font(9.0), theme.muted);
                        };
                        caption(cy, "glyph mesh - shaped glyphs, one quad per glyph");
                        cy += 12.0;
                        crate::glyph_mesh::line(ui.painter(), pos2(right, cy), Align2::RIGHT_TOP, body, 12.0, theme.text);
                        cy += 20.0;
                        caption(cy, "codepoints - what draws today");
                        cy += 12.0;
                        t::t(ui.painter(), pos2(right, cy), Align2::RIGHT_TOP, body, 12.0, theme.text);
                        cy += 20.0;
                        caption(cy, "marks - glyph mesh");
                        cy += 12.0;
                        crate::glyph_mesh::line(ui.painter(), pos2(right, cy), Align2::RIGHT_TOP, "عَالٍ مُحَمَّدٌ", 12.0, theme.text);
                        cy += 20.0;
                        caption(cy, "marks - codepoints");
                        cy += 12.0;
                        t::t(ui.painter(), pos2(right, cy), Align2::RIGHT_TOP, "عَالٍ مُحَمَّدٌ", 12.0, theme.text);
                    }
                }
            }
        }
        first = false;
        y += *h;
    }
    // ScrollBar.qml: the bar at the flickable's right edge, not on the rows' controls (it carries the flickable's
    // own clip, so the page's 24px content inset does not cut it off)
    // yPlayerRTL: the Quickpanel draws its own bar hard against the panel's left edge (her call), so the page
    // renderer must not draw a second one 18px inside it
    if page != "quick" {
        page_bar(ui, theme, flick, area, total, st.scroll);
    }
}

/// The page's bar, at the flickable's edge.
///
/// The painter is clipped to the page body while a page draws, and the body starts 24 in from the flickable, so the
/// bar - which stands at the flickable's own edge (SettingsWindow.qml:117, a ScrollBar on the Flickable) - was drawn
/// outside that clip and cut away on every page: the pages scrolled with no bar at all. It is drawn here with the clip
/// widened to the flickable, and only for the bar, so nothing else on the page draws outside the body (0.8.363).
fn page_bar(ui: &mut Ui, theme: &Theme, flick: Rect, area: Rect, total: f32, scroll: f32) {
    let old = ui.clip_rect();
    ui.set_clip_rect(old.union(flick));
    crate::ui::scrollbar::draw(ui, theme, flick, area.height(), total.max(area.height()), scroll);
    ui.set_clip_rect(old);
}

/// The wheel over the page scrolls it (Flickable + WheelScroll in the reference).
fn wheel(ui: &Ui, area: Rect, st: &mut PanelState, total: f32, scroll_factor: f32) {
    let max_scroll = (total - area.height()).max(0.0);
    if area.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let delta = ui.ctx().input(|i| i.raw_scroll_delta.y) * scroll_factor;
        if delta.abs() > 0.5 {
            st.scroll -= delta;
        }
    }
    st.scroll = st.scroll.clamp(0.0, max_scroll);
}

#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, win: &mut SettingsWindow, cx: &mut Ctx) -> Outcome {
    let mut out = Outcome::default();
    // NetworkPage.qml:40 `Settings.values.networkHistory || []`: read once a frame, so plan() and the draw of the
    // history row agree on how tall it is
    win.st.streams = if win.page == "network" { cx.settings.get_str_list("networkHistory") } else { Vec::new() };
    if win.page == "network" && win.st.streams.len() != win.st.last_streams {
        crate::log::line(&format!("network page: {} streams in the history", win.st.streams.len()));
        win.st.last_streams = win.st.streams.len();
    }
    // the window sits in the middle of the app's body, over everything in it. The reference creates this dialog on
    // `C.Overlay.overlay` (Main.qml:348), which covers the whole content item - title bar included - but this port
    // draws its own title bar (36 px, Main.qml:36) instead of the system's, so a dialog over it hid the window's own
    // close, minimise and title (her finding, 2026-12-24). It is placed in the body instead: below the title bar and
    // above the control bar, which is the area the reference's own panels use.
    const TITLE_BAR: f32 = 36.0;
    let mut area = screen;
    area.min.y += TITLE_BAR;
    area.max.y -= crate::ui::control_bar::height(screen.width());
    let w = WIDTH.min(area.width() - 40.0);
    let h = HEIGHT.min(area.height() - 40.0);
    let rect = Rect::from_center_size(area.center(), vec2(w, h));
    // a modal window: it takes every click, so nothing behind it can be used while it is open (the reference's
    // DialogBox does the same). Registered before the window's own widgets, which therefore still get theirs.
    let _blocker = ui.interact(area, egui::Id::new("settings-modal"), Sense::click_and_drag());
    // DialogBox.qml: CloseOnPressOutside - the window takes its own presses, so the scrim keeps the ones around it
    let _panel = ui.interact(rect, egui::Id::new("settings-panel"), Sense::click());
    ui.painter().rect_filled(area, 0.0, Color32::from_black_alpha(153));
    // SettingsWindow.qml is a DialogBox: its body is Theme.panel (light #FAFAFA), not the window's bg
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    // yPlayerRTL: the pages list sits on the window's right edge
    let side = if crate::i18n::rtl() {
        Rect::from_min_size(pos2(rect.right() - SIDE, rect.top()), vec2(SIDE, rect.height()))
    } else {
        Rect::from_min_size(rect.min, vec2(SIDE, rect.height()))
    };
    ui.painter().rect_filled(side, 10.0, theme.bg2);

    // the search field
    let search = Rect::from_min_size(pos2(side.left() + 10.0, side.top() + 10.0), vec2(side.width() - 20.0, 34.0));
    // SettingsWindow.qml:49: the search field is Theme.track (light #D9D9D9), not panel2
    ui.painter().rect_filled(search, 4.0, theme.track);
    // SettingsWindow.qml:49: border.color: input.activeFocus ? Theme.accent : "transparent" - the field shows that it
    // has the keys, which is the only thing on this side of the window that says so
    if win.query_focused {
        ui.painter().rect_stroke(search, 4.0, egui::Stroke::new(1.0_f32, theme.accent), egui::StrokeKind::Inside);
    }
    // Browser.qml:66's icon, in the settings window's own search: 9 px in from the field's physical left
    // her instruction (2026-12-25): the magnifier at the field's right edge in Arabic, the text running left from it
    let srtl = crate::i18n::rtl();
    if let Some(tex) = cache.icon(ui.ctx(), "search", theme.muted, 14.0) {
        let ix = if srtl { search.right() - 9.0 - 14.0 } else { search.left() + 9.0 };
        crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(ix, search.top() + 8.0), vec2(14.0, 14.0)));
    }
    let inner = if srtl { crate::ui::layout::field_text(search, 10.0, 30.0) } else { crate::ui::layout::field_text(search, 30.0, 10.0) };
    // the field's own right-click menu (EditMenu.qml), and the selection under the text
    crate::ui::text_model::open_on_right_click(ui, search, &mut win.edit_menu, crate::ui::menu::OWNER_SETTINGS_FIELD);
    crate::ui::text_model::draw_selection(ui, inner, &win.query, &win.sel, 13.0, theme.accent_soft);
    // the placeholder at the field's physical left (TextField.qml:30 anchors it vertically only), the typed run by
    // its own script through t_field, and the caret the model places reads that same rule
    if win.query.is_empty() {
        t::t_placeholder(ui.painter(), inner, crate::i18n::tr("Search"), 13.0, theme.dim);
    } else {
        t::t_field(ui.painter(), inner, &win.query, 13.0, theme.text);
    }
    let search_resp = ui.interact(search, egui::Id::new("settings-search"), Sense::click());
    if search_resp.clicked() {
        win.query_focused = true;
        // the ring is drawn before this handler runs, so it needs one more frame to show
        ui.ctx().request_repaint();
    }
    let _ = search_resp.on_hover_cursor(egui::CursorIcon::Text);
    if win.query_focused {
        // TextField.qml's caret: a 1px line where the next character goes, blinking once a second
        let caret_x = crate::ui::text_model::index_x(ui, inner, &win.query, win.sel.caret, 13.0);
        let now = ui.ctx().input(|i| i.time);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        if (now * 2.0) as i64 % 2 == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(caret_x, search.top() + 9.0), vec2(1.0, 16.0)), 0.0, theme.text);
        }
        // TextField.qml's keys, from the shared model: the caret, the selection, Home/End, Ctrl+A/C/X/V,
        // Backspace and Delete (text_model.rs). A change re-filters and puts the page back at its top.
        // the field's own menu owns Escape while it is open, so the field keeps its caret and focus
        let menu_has_escape = win.edit_menu.is_some() && ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
        let out = if menu_has_escape {
            crate::ui::text_model::Out::default()
        } else {
            crate::ui::text_model::keys(ui, &mut win.query, &mut win.sel, true, false)
        };
        if out.changed {
            win.st.scroll = 0.0;
            win.st.info_open = None;
        }
        crate::ui::text_model::mouse(ui, inner, &win.query, &mut win.sel, 13.0, true);
    }

    // the categories: a column of slots under the search field, clipped and scrolled the way the reference's
    // ListView is (clip: true, WheelScroll, ScrollBar), so a short window scrolls the list instead of drawing it
    // past the window's bottom edge
    let about_slot = Rect::from_min_size(pos2(side.left() + 10.0, side.bottom() - 46.0), vec2(side.width() - 20.0, 36.0));
    let list = Rect::from_min_max(pos2(side.left() + 10.0, search.bottom() + 10.0), pos2(side.right() - 10.0, about_slot.top() - 6.0));
    let cats_total: f32 = CATS.iter().map(|(_, c, _)| if c.is_empty() { 30.0 } else { 36.0 }).sum();
    let cats_max = (cats_total - list.height()).max(0.0);
    if list.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let delta = ui.ctx().input(|i| i.raw_scroll_delta.y) * cx.settings.scroll_factor();
        if delta.abs() > 0.5 {
            win.cats_scroll -= delta;
        }
    }
    win.cats_scroll = win.cats_scroll.clamp(0.0, cats_max);
    let list_clip = ui.clip_rect();
    ui.set_clip_rect(list.intersect(list_clip));
    let mut y = list.top() - win.cats_scroll;
    for (id, cat, icon) in CATS {
        if cat.is_empty() {
            if crate::i18n::rtl() {
                t::t(ui.painter(), pos2(list.right() - 10.0, y + 14.0), Align2::RIGHT_CENTER, crate::i18n::tr(id), 12.0, theme.muted);
            } else {
                t::t(ui.painter(), pos2(list.left() + 10.0, y + 14.0), Align2::LEFT_CENTER, id, 12.0, theme.muted);
            }
            y += 30.0;
            continue;
        }
        let r = Rect::from_min_size(pos2(list.left(), y), vec2(list.width(), 36.0));
        let resp = ui.interact(r, egui::Id::new(("cat", *id)), Sense::click());
        let on = win.page == *id && win.query.is_empty();
        if on || resp.hovered() {
            ui.painter().rect_filled(r, RADIUS, theme.panel2);
        }
        // the row reads from the side the window's language reads from: the icon at that edge, the name beside it
        let (icon_x, name_x, name_a) = if crate::i18n::rtl() {
            (r.right() - 28.0, r.right() - 40.0, Align2::RIGHT_CENTER)
        } else {
            (r.left() + 10.0, r.left() + 40.0, Align2::LEFT_CENTER)
        };
        if let Some(tex) = cache.icon(ui.ctx(), icon, if on { theme.accent } else { theme.muted }, 18.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(icon_x, r.center().y - 9.0), vec2(18.0, 18.0)));
        }
        t::t(ui.painter(), pos2(name_x, r.center().y), name_a, crate::i18n::tr(cat), 13.0, if on { theme.text } else { theme.text2 });
        let hit = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit {
            win.page = id;
            win.query.clear();
            win.st.scroll = 0.0;
            win.st.info_open = None;
        }
        y += 36.0;
    }
    ui.set_clip_rect(list_clip);
    // the list's scrollbar: ScrollBar.qml at the list's right edge (SidePanel/SettingsWindow's ListView)
    crate::ui::scrollbar::draw(ui, theme, list, list.height(), cats_total, win.cats_scroll);
    // the line the reference draws at the list's bottom edge, just above About
    ui.painter().rect_filled(Rect::from_min_max(pos2(side.left() + 10.0, about_slot.top() - 1.0), pos2(side.right() - 10.0, about_slot.top())), 0.0, theme.line);

    // About, at the bottom of the list
    let about = about_slot;
    let about_resp = ui.interact(about, egui::Id::new("cat-about"), Sense::click());
    if (win.page == "about" && win.query.is_empty()) || about_resp.hovered() {
        ui.painter().rect_filled(about, RADIUS, theme.panel2);
    }
    let (about_icon_x, about_text_x, about_a) = if crate::i18n::rtl() {
        (about.right() - 28.0, about.right() - 40.0, Align2::RIGHT_CENTER)
    } else {
        (about.left() + 10.0, about.left() + 40.0, Align2::LEFT_CENTER)
    };
    if let Some(tex) = cache.icon(ui.ctx(), "info", if win.page == "about" { theme.accent } else { theme.muted }, 18.0) {
        crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(about_icon_x, about.center().y - 9.0), vec2(18.0, 18.0)));
    }
    t::t(ui.painter(), pos2(about_text_x, about.center().y), about_a, crate::i18n::tr("About"), 13.0, if win.page == "about" { theme.text } else { theme.text2 });
    if about_resp.clicked() {
        win.page = "about";
        win.query.clear();
        win.st.scroll = 0.0;
        win.st.info_open = None;
    }

    // the page's title bar: "Search: "…"" while searching (SettingsWindow.qml:105)
    let main = if crate::i18n::rtl() {
        Rect::from_min_max(rect.min, pos2(side.left(), rect.bottom()))
    } else {
        Rect::from_min_max(pos2(side.right(), rect.top()), rect.max)
    };
    let top = Rect::from_min_size(main.min, vec2(main.width(), 50.0));
    ui.painter().rect_filled(top, 10.0, theme.bg2);
    let heading = if win.query.trim().is_empty() {
        crate::i18n::tr(title(win.page)).to_string()
    } else if crate::i18n::rtl() {
        format!("بحث: \"{}\"", win.query.trim())
    } else {
        format!("Search: \"{}\"", win.query.trim())
    };
    // the title bar's grid: the close button is a cell anchored 18 in from the right (the reference's
    // rightMargin: 18), and the heading gets the rest of the bar from 24 in, so at a narrow width it elides
    // instead of running under the button
    let mut top_row = crate::ui::layout::Dir::trailing(top.left() + 18.0, top.right() - 18.0, 0.0);
    let close_cell = top_row.take(30.0, 30.0, top.center().y);
    // the heading may use the close button's own padding, as the reference's title does: its T is drawn at 24 with
    // no width, so at a narrow width it runs up to the button's icon and no further. The cell ends where the
    // button's 16px icon starts inside its 30px cell, so the title elides only when it would reach the icon.
    let (heading_cell, heading_a) = if crate::i18n::rtl() {
        let mut c = Rect::from_min_max(pos2(close_cell.right() + 24.0, top.top()), pos2(top.right() - 24.0, top.bottom()));
        c.set_left((c.left() - (close_cell.width() - 16.0) / 2.0).max(top.left()));
        (c, Align2::RIGHT_CENTER)
    } else {
        let c = Rect::from_min_max(pos2(top.left() + 24.0, top.top()), pos2((top_row.cursor() + (close_cell.width() - 16.0) / 2.0).min(top.right()), top.bottom()));
        (c, Align2::LEFT_CENTER)
    };
    t::t_elided(ui.painter(), Rect::from_min_max(pos2(heading_cell.left(), top.top()), pos2(heading_cell.right(), top.bottom())), heading_a, &heading, 15.0, theme.text);
    if icon_button::show(ui, cache, theme, close_cell, &IconButton::new("closeBtn").tip("Close")) {
        out.close = true;
    }

    // .gcontent: left 24 in (desktop), right at the window's edge, from the title bar to the bottom. The rows are
    // drawn 24 in from the right (the reference's page width is flick.width - 24) and the bar sits at the edge.
    let flick = Rect::from_min_max(pos2(main.left(), top.bottom()), pos2(main.right(), main.bottom()));
    let body = Rect::from_min_max(pos2(main.left() + 24.0, top.bottom() + 4.0), pos2(main.right() - 24.0, main.bottom() - 10.0));
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(body);

    if !win.query.trim().is_empty() {
        // the search: every page that has a matching row, under that page's name (SettingsWindow.qml:126-141)
        let q = win.query.trim().to_lowercase();
        let mut plans: Vec<(&'static str, &'static [Row], Vec<(Entry, f32)>, &'static str)> = Vec::new();
        for (id, cat, _) in CATS {
            if cat.is_empty() {
                continue;
            }
            let Some(rows) = rows_for(id) else { continue };
            let p = plan(ui, rows, &q, body.width(), id, &win.st);
            if !p.is_empty() {
                plans.push((title(id), rows, p, id));
            }
        }
        let total: f32 = plans.iter().map(|(_, _, p, _)| plan_height(p) + 30.0).sum();
        wheel(ui, body, &mut win.st, total, cx.settings.scroll_factor());
        let mut y = body.top() - win.st.scroll;
        if plans.is_empty() {
            if crate::i18n::rtl() {
                t::t(ui.painter(), pos2(body.right(), y + 20.0), Align2::RIGHT_CENTER, crate::i18n::tr("Nothing found."), 13.0, theme.muted);
            } else {
                t::t(ui.painter(), pos2(body.left(), y + 20.0), Align2::LEFT_CENTER, crate::i18n::tr("Nothing found."), 13.0, theme.muted);
            }
        }
        for (name, rows, p, page) in &plans {
            if y + 30.0 > body.top() && y < body.bottom() {
                if crate::i18n::rtl() {
                    t::t(ui.painter(), pos2(body.right(), y + 18.0), Align2::RIGHT_CENTER, crate::i18n::tr(name), 12.0, theme.accent);
                } else {
                    t::t(ui.painter(), pos2(body.left(), y + 18.0), Align2::LEFT_CENTER, &name.to_uppercase(), 12.0, theme.accent);
                }
            }
            y += 30.0;
            // the plan is drawn at the cursor, not at the top of the page
            let mut st = PanelState { slider_edit: win.st.slider_edit.take(), ext_total: 0.0, crop_link_v: win.st.crop_link_v, crop_link_h: win.st.crop_link_h, select_open: win.st.select_open, scroll: 0.0, info_open: win.st.info_open, streams: win.st.streams.clone(), last_streams: win.st.last_streams, listening: win.st.listening, edit: win.st.edit, edit_text: win.st.edit_text.clone(), groups: win.st.groups, osub: std::mem::take(&mut win.st.osub), default_note: win.st.default_note.clone() };
            let area = Rect::from_min_max(pos2(body.left(), y), pos2(body.right(), y + plan_height(p)));
            draw_plan(ui, cache, theme, area, flick, 0.0, plan_height(p), rows, p, page, &mut st, cx, &mut out);
            win.st.select_open = st.select_open;
            win.st.osub = st.osub;
            win.st.default_note = st.default_note.clone();
            win.st.info_open = st.info_open;
            win.st.listening = st.listening;
            win.st.edit = st.edit;
            win.st.edit_text = st.edit_text;
            win.st.slider_edit = st.slider_edit;
            y += plan_height(p);
        }
    } else if win.page == "library" {
        draw_library(ui, cache, theme, screen, body, cx, win, &mut out);
    } else if win.page == "extensions" {
        draw_extensions(ui, cache, theme, body, flick, cx, &mut out, &mut win.st);
    } else if win.page == "about" {
        // AboutPage.qml is one Column inside the page's Flickable: the head scrolls with the rows, so it goes up and
        // out with them. Drawn pinned, the rows came up over it and the two drew across each other.
        let rows = ABOUT;
        let p = plan(ui, rows, "", body.width(), "about", &win.st);
        let total = 86.0 + plan_height(&p);
        wheel(ui, body, &mut win.st, total, cx.settings.scroll_factor());
        let head = Rect::from_min_max(pos2(body.left(), body.top() - win.st.scroll), body.max);
        draw_about_head(ui, cache, theme, head, cx);
        draw_plan(ui, cache, theme, body, flick, 86.0, total, rows, &p, "about", &mut win.st, cx, &mut out);
    } else if let Some(rows) = rows_for(win.page) {
        let page = win.page;
        let p = plan(ui, rows, "", body.width(), page, &win.st);
        wheel(ui, body, &mut win.st, plan_height(&p), cx.settings.scroll_factor());
        draw_plan(ui, cache, theme, body, flick, 0.0, plan_height(&p), rows, &p, page, &mut win.st, cx, &mut out);
    }
    ui.set_clip_rect(old_clip);
    // SettingsWindow.qml is a DialogBox: a press on the scrim closes it. While the Remove confirmation is up, that
    // confirmation owns the outside presses instead (below), so the window itself stays.
    if _blocker.clicked() && win.confirm_remove.is_none() {
        out.close = true;
    }
    out
}

/// LibraryPage.qml: the media folders, with Open and Remove on each and Add folder / Rescan under them.
/// ExtensionsPage.qml (#163): the installed extensions, one card each — its name and version, what it adds, a
/// switch and Remove — the empty state, the two buttons under it, and the catalog's section.
#[allow(clippy::too_many_arguments)]
fn draw_extensions(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, body: Rect, flick: Rect, cx: &mut Ctx, out: &mut Outcome, st: &mut PanelState) {
    // the page draws as it does today until ADDONS_PORTED says its Arabic is ready: every translated line goes
    // through this helper and the layout through rtl, so one constant turns the whole page over
    let tr = |s: &'static str| if crate::i18n::ADDONS_PORTED { crate::i18n::tr(s) } else { s };
    let w = body.width();
    // ExtensionsPage.qml is inside the page's Flickable like every other page (SettingsWindow.qml:110-117), so the
    // wheel scrolls it and the bar stands at the flickable's edge. This page draws top to bottom in one pass, so its
    // height is not known before the drawing the way plan() knows the other pages': the wheel is read here against
    // the height the last frame measured (st.ext_total), which is why the first frame cannot scroll yet.
    wheel(ui, body, st, st.ext_total, cx.settings.scroll_factor());
    let mut y = body.top() + 16.0 - st.scroll;
    let rtl = crate::i18n::ADDONS_PORTED && crate::i18n::rtl();
    // a section heading takes the page's own side, as a mirrored Column would put it
    let (hx, ha) = if rtl { (body.right(), Align2::RIGHT_CENTER) } else { (body.left(), Align2::LEFT_CENTER) };
    t::t(ui.painter(), pos2(hx, y), ha, tr("Installed"), 15.0, theme.text);
    y += 26.0;
    let exts: Vec<crate::extensions::Ext> = cx.extensions.to_vec();
    if exts.is_empty() {
        // ExtensionsPage.qml .empty-ext: the puzzle, then the two lines
        if let Some(tex) = cache.icon(ui.ctx(), "puzzle", theme.muted, 40.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(body.center().x - 20.0, y + 24.0), vec2(40.0, 40.0)));
        }
        t::t(ui.painter(), pos2(body.center().x, y + 82.0), Align2::CENTER_CENTER, tr("No extensions installed."), 13.0, theme.muted);
        t::t(ui.painter(), pos2(body.center().x, y + 102.0), Align2::CENTER_CENTER, tr("Install one below, or drop a .velaext file here."), 12.0, theme.muted);
        y += 130.0;
    }
    for e in &exts {
        // the card's height: the two lines of the head, the description when there is one, and the types
        let head = 18.0;
        let desc_h = if e.description.is_empty() { 0.0 } else { wrapped_h(ui, &e.description, 12.0, w - 24.0 - 120.0) + 3.0 };
        // A type this port has nothing to consume: the extension installs and is listed, and the card says so instead of
        // leaving it to be discovered. Fonts feed the subtitle font list and SoundFonts feed MIDI, and this port has
        // neither consumer yet - the same discipline as a dead row, applied to a card.
        let unused: Vec<&str> = e
            .types
            .iter()
            .filter(|t| matches!(t.as_str(), "fonts" | "soundfonts"))
            .map(|t| match t.as_str() { "fonts" => "Fonts", _ => "SoundFonts" })
            .collect();
        let unused_h = if unused.is_empty() { 0.0 } else { 16.0 };
        let h = head + desc_h + unused_h + 14.0 + 20.0;
        let card = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), h));
        ui.painter().rect_filled(card, RADIUS, theme.track);
        // the description's column keeps clear of the side row, which stands on the card's left in yPlayerRTL: the
        // reference's Column is 12 in from the left and the side row is anchored right, and mirroring swaps which
        // edge each keeps away from
        let (col_x, col_w) = if rtl {
            let x = card.left() + 10.0 + 30.0 + 6.0 + 66.0 + 12.0;
            (x, card.right() - 12.0 - x)
        } else {
            (card.left() + 12.0, w - 24.0 - 116.0)
        };
        let mut cy = card.top() + 10.0;
        // ExtensionsPage.qml's Column starts at the card's left and the side row is anchored to its right; mirrored,
        // the text column starts at the card's right and the side row sits on its left
        let (cx0, ca) = if rtl { (card.right() - 12.0, Align2::RIGHT_CENTER) } else { (card.left() + 12.0, Align2::LEFT_CENTER) };
        let name = t::t(ui.painter(), pos2(cx0, cy + 8.0), ca, &e.name, 13.0, if e.enabled { theme.text } else { theme.muted });
        let x = if rtl { name.left() - 8.0 } else { card.left() + 12.0 + name.width() + 8.0 };
        let ver = if e.author.is_empty() { e.version.clone() } else { format!("{} · {}", e.version, e.author) };
        let _ = t::t(ui.painter(), pos2(x, cy + 8.0), ca, &ver, 12.0, theme.muted);
        cy += head;
        if !e.description.is_empty() {
            wrapped(ui, pos2(col_x, cy), &e.description, 12.0, col_w, theme.text2);
            cy += desc_h;
        }
        let types: Vec<String> = e.types.iter().map(|t| type_label(t)).collect();
        t::t(ui.painter(), pos2(cx0, cy + 6.0), ca, &types.join(" · "), 11.0, theme.dim);
        if !unused.is_empty() {
            // the reference has no such line (this port has no consumer for these types yet), so its wording is ours
            // and goes through the table like every other drawn line
            let line = tr("{}: this port does not use {} yet.")
                .replacen("{}", &unused.join(" و"), 1)
                .replacen("{}", tr(if unused.len() == 1 { "that type" } else { "those types" }), 1);
            t::t(ui.painter(), pos2(cx0, cy + 22.0), ca, &line, 11.0, theme.muted);
        }
        // the side: the switch, then Remove
        let trash_x = if rtl { card.left() + 10.0 } else { card.right() - 40.0 };
        let trash = Rect::from_min_size(pos2(trash_x, card.center().y - 15.0), vec2(30.0, 30.0));
        if icon_button::show(ui, cache, theme, trash, &IconButton::new("trash").tip(tr("Remove"))) {
            out.ext_remove = Some(e.id.clone());
        }
        // controls/Toggle.qml: 66x30 on the track colour under a 1px line, radius 7; ON has the accent-dark pill and
        // its "ON" behind a 24x22 knob at the right, OFF a #444444 knob at the left and "OFF" in the muted colour
        // the reference's side Row is [Update][Toggle][trash] anchored right; mirrored, trash stands at the card's
        // left and the switch to its right
        let tg_x = if rtl { trash.right() + 6.0 } else { trash.left() - 6.0 - 66.0 };
        let tg = Rect::from_min_size(pos2(tg_x, card.center().y - 15.0), vec2(66.0, 30.0));
        // the switch itself is controls/Toggle.qml's drawing, the same function the settings rows use
        let hit = toggle_at(ui, theme, tg, e.enabled, true);
        if hit {
            out.ext_toggle = Some((e.id.clone(), !e.enabled));
        }
        y += h + 6.0;
    }
    y += 6.0;
    // Install from file… (a ghost button) and Find more extensions
    // the reference's Row is anchored left; mirrored, it is anchored right and its order reverses, so "Find more
    // extensions" stands at the page's right edge and "Install from file…" to its left
    let more_x = if rtl { body.right() - 160.0 } else { body.left() + 130.0 + 8.0 };
    let install = Rect::from_min_size(pos2(if rtl { more_x - 8.0 - 130.0 } else { body.left() }, y), vec2(130.0, 32.0));
    let install_resp = ui.interact(install, egui::Id::new("ext-install-file"), Sense::click());
    ui.painter().rect_filled(install, RADIUS, if install_resp.hovered() { theme.panel2 } else { theme.panel });
    ui.painter().rect_stroke(install, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    t::t(ui.painter(), install.center(), Align2::CENTER_CENTER, tr("Install from file…"), 13.0, theme.text);
    let install_hit = install_resp.clicked();
    let _ = install_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if install_hit {
        out.ext_install_file = true;
    }
    let more = Rect::from_min_size(pos2(more_x, y), vec2(160.0, 32.0));
    let more_resp = ui.interact(more, egui::Id::new("ext-more"), Sense::click());
    ui.painter().rect_filled(more, RADIUS, if more_resp.hovered() { theme.panel2 } else { theme.panel });
    ui.painter().rect_stroke(more, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    t::t(ui.painter(), more.center(), Align2::CENTER_CENTER, tr("Find more extensions"), 13.0, theme.text);
    let more_hit = more_resp.clicked();
    let _ = more_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if more_hit {
        out.ext_browse = true;
    }
    y += 40.0;
    // ExtensionsPage.qml: the message of the last install, in the accent colour or in the danger colour
    if let Some((msg, bad)) = &cx.ext_message {
        wrapped(ui, pos2(body.left(), y), crate::i18n::tr(msg), 12.0, w, if *bad { theme.danger } else { theme.accent });
        y += 22.0;
    }
    y += 4.0;
    t::t(ui.painter(), pos2(hx, y), ha, tr("Get extensions"), 15.0, theme.text);
    y += 26.0;
    // ExtensionsPage.qml: "Loading…", or the error with Try again
    if cx.catalog_state == "loading" {
        t::t(ui.painter(), pos2(hx, y), ha, tr("Loading…"), 12.0, theme.muted);
        y += 24.0;
    } else if !cx.catalog_state.is_empty() && cx.catalog_state != "ok" {
        let r = t::t(ui.painter(), pos2(hx, y), ha, &cx.catalog_state, 12.0, theme.danger);
        let retry = Rect::from_min_size(pos2(if rtl { r.left() - 8.0 - 90.0 } else { body.left() + r.width() + 8.0 }, y - 16.0), vec2(90.0, 32.0));
        let rr = ui.interact(retry, egui::Id::new("ext-catalog-retry"), Sense::click());
        ui.painter().rect_filled(retry, RADIUS, if rr.hovered() { theme.panel2 } else { theme.panel });
        ui.painter().rect_stroke(retry, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
        t::t(ui.painter(), retry.center(), Align2::CENTER_CENTER, tr("Try again"), 13.0, theme.text);
        let hit = rr.clicked();
        let _ = rr.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit {
            out.ext_catalog_retry = true;
        }
        y += 30.0;
    }
    // the catalog's rows: a card each, its name and version, and Install / Update / Installed on the right
    for c in cx.catalog {
        let have = exts.iter().find(|e| e.id == c.id);
        let newer = have.map(|h| crate::extensions::compare_versions(&c.version, &h.version) > 0).unwrap_or(false);
        let head = 18.0;
        // the card is drawn from the page's left edge, so its own edges are body.left() and body.left() + w here
        let (col_x, col_w) = if rtl {
            let x = body.left() + 10.0 + 84.0 + 12.0;
            (x, body.left() + w - 12.0 - x)
        } else {
            (body.left() + 12.0, w - 24.0 - 130.0)
        };
        let desc_h = if c.description.is_empty() { 0.0 } else { wrapped_h(ui, &c.description, 12.0, col_w) + 3.0 };
        // Her finding 4 (2026-12-23): an entry the index publishes no checksum for is still installed, because
        // refusing it would stop the add-ons index working at all - but the absence is said here, on the row,
        // before the install runs, not only in the log.
        let nocheck = c.sha256.is_empty();
        let chk_h = if nocheck { 17.0 } else { 0.0 };
        let h = head + desc_h + chk_h + 14.0 + 20.0;
        let card = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), h));
        ui.painter().rect_filled(card, RADIUS, theme.panel2);
        let mut cy = card.top() + 10.0;
        let (cx0, ca) = if rtl { (card.right() - 12.0, Align2::RIGHT_CENTER) } else { (card.left() + 12.0, Align2::LEFT_CENTER) };
        let name = t::t(ui.painter(), pos2(cx0, cy + 8.0), ca, &c.name, 13.0, theme.text);
        let x = if rtl { name.left() - 8.0 } else { card.left() + 12.0 + name.width() + 8.0 };
        let mut sub = c.version.clone();
        if !c.author.is_empty() {
            sub = format!("{sub} · {}", c.author);
        }
        if c.size > 0 {
            sub = format!("{sub} · {}", size_fmt(c.size));
        }
        let _ = t::t(ui.painter(), pos2(x, cy + 8.0), ca, &sub, 12.0, theme.muted);
        cy += head;
        if !c.description.is_empty() {
            wrapped(ui, pos2(col_x, cy), &c.description, 12.0, col_w, theme.text2);
            cy += desc_h;
        }
        if nocheck {
            wrapped(ui, pos2(col_x, cy + 3.0), tr("No checksum is published for this extension"), 11.0, col_w, theme.muted);
            cy += chk_h;
        }
        let types: Vec<String> = c.types.iter().map(|t| type_label(t)).collect();
        t::t(ui.painter(), pos2(cx0, cy + 6.0), ca, &types.join(" · "), 11.0, theme.dim);
        // the button: "Installing…", Install, Update or Installed
        let label = tr(if cx.catalog_downloading == c.id {
            "Installing…"
        } else if have.is_none() {
            "Install"
        } else if newer {
            "Update"
        } else {
            "Installed"
        });
        let primary = have.is_none() || newer;
        let bw = 84.0;
        let btn = Rect::from_min_size(pos2(if rtl { card.left() + 10.0 } else { card.right() - 10.0 - bw }, card.center().y - 16.0), vec2(bw, 32.0));
        let enabled = cx.catalog_downloading.is_empty() && primary;
        let resp = ui.interact(btn, egui::Id::new(("ext-cat", c.id.clone())), Sense::click());
        let base = if primary { theme.accent } else { theme.panel };
        let col = if !enabled { base.gamma_multiply(0.4) } else if resp.hovered() && primary { theme.accent2() } else { base };
        ui.painter().rect_filled(btn, RADIUS, col);
        if !primary {
            ui.painter().rect_stroke(btn, RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
        }
        t::t(ui.painter(), btn.center(), Align2::CENTER_CENTER, label, 13.0, if primary { theme.accent_text } else { theme.text }.gamma_multiply(if enabled { 1.0 } else { 0.4 }));
        let hit = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit && enabled {
            out.ext_install = Some(c.id.clone());
        }
        y += h + 6.0;
    }
    y += 6.0;
    let note = tr("Extensions add colour themes, SoundFonts for MIDI, fonts for subtitles and radio or TV stations. They hold no programs, only that data. Anyone can make one: see \u{201c}Find more extensions\u{201d}.");
    wrapped(ui, pos2(body.left(), y), note, 12.0, w, theme.muted);
    // SettingsWindow.qml:114-117: contentHeight is the page's implicit height + 34, and the bar sits at the
    // flickable's edge. At the bottom of that range the last line lands 18 above the body's edge, so the note under
    // the catalog is reachable - it was cut off by the window's edge with no way to scroll to it (0.8.362).
    // y already carries the scroll, so the height is measured from the page's own top and the scroll added back:
    // without it the total shrinks as the page scrolls, the wheel's clamp falls with it and the page jitters in place
    let total = (y - (body.top() + 16.0) + st.scroll) + wrapped_h(ui, note, 12.0, w) + 34.0;
    st.ext_total = total;
    page_bar(ui, theme, flick, body, total, st.scroll);
}

/// Lib.js:17 sizeFmt(): bytes as KB, MB or GB
fn size_fmt(b: u64) -> String {
    if b == 0 {
        return "—".to_string();
    }
    let b = b as f64;
    if b < 1048576.0 {
        format!("{} KB", ((b / 1024.0).round() as i64).max(1))
    } else if b < 1073741824.0 {
        let v = b / 1048576.0;
        if b < 10485760.0 {
            format!("{v:.1} MB")
        } else {
            format!("{v:.0} MB")
        }
    } else {
        format!("{:.2} GB", b / 1073741824.0)
    }
}

/// ExtensionsPage.qml typeLabel(): what a type is called on the card
fn type_label(t: &str) -> String {
    let name = match t {
        "themes" => "Themes",
        "soundfonts" => "SoundFonts",
        "fonts" => "Fonts",
        "stations" => "Stations",
        "channels" => "Channel lists",
        other => other,
    };
    if !crate::i18n::ADDONS_PORTED {
        return name.to_string();
    }
    crate::i18n::tr(name).to_string()
}

/// LibraryPage.qml's folder list: one row of the media folders - the folder icon, the path elided to the space between
/// the two buttons, and the Open and Remove icon buttons. It was inline in `draw_library` until 0.8.343, which is how a
/// page function ends up ninety lines long and how a second caller would have copied it.
enum FolderRow {
    None,
    Open(String),
    Remove(String),
}

fn folder_row(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, r: Rect, path: &str) -> FolderRow {
    let rtl = crate::i18n::rtl();
    let mut out = FolderRow::None;
    ui.painter().rect_filled(r, RADIUS, theme.track);
    let icon_x = if rtl { r.right() - 24.0 } else { r.left() + 8.0 };
    if let Some(tex) = cache.icon(ui.ctx(), "folder", theme.text2, 16.0) {
        crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(icon_x, r.center().y - 8.0), vec2(16.0, 16.0)));
    }
    let (pr, pa) = if rtl {
        (Rect::from_min_max(pos2(r.left() + 100.0, r.top()), pos2(r.right() - 34.0, r.bottom())), Align2::RIGHT_CENTER)
    } else {
        (Rect::from_min_max(pos2(r.left() + 34.0, r.top()), pos2(r.right() - 100.0, r.bottom())), Align2::LEFT_CENTER)
    };
    t::t_elided(ui.painter(), pr, pa, path, 13.0, theme.text2);
    let (open_x, trash_x) = if rtl { (r.left() + 54.0, r.left() + 16.0) } else { (r.right() - 84.0, r.right() - 50.0) };
    if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(open_x, r.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("open").tip("Open")) {
        out = FolderRow::Open(path.to_string());
    }
    if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(trash_x, r.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("trash").tip("Remove")) {
        out = FolderRow::Remove(path.to_string());
    }
    out
}

fn draw_library(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, body: Rect, cx: &mut Ctx, win: &mut SettingsWindow, out: &mut Outcome) {
    let mut y = body.top() + 20.0;
    let w = body.width();
    // LibraryPage.qml draws this page from its left edge; in Arabic the title and the note belong to the right one
    let rtl = crate::i18n::rtl();
    let (tx, ta) = if rtl { (pos2(body.right(), y), Align2::RIGHT_CENTER) } else { (pos2(body.left(), y), Align2::LEFT_CENTER) };
    t::t(ui.painter(), tx, ta, crate::i18n::tr("Media folders"), 15.0, theme.text);
    y += 26.0;
    if cx.folders.is_empty() {
        wrapped(ui, pos2(body.left(), y), crate::i18n::tr("No media folders yet. Add a folder to see your videos and music in the library automatically."), 12.0, w, theme.muted);
        y += 34.0;
    }
    for folder in cx.folders {
        match folder_row(ui, cache, theme, Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 36.0)), &folder.to_string_lossy()) {
            FolderRow::Open(p) => out.open_folder = Some(p),
            // Main.qml:354-357 confirm(): with the dialogs turned off the action runs at once
            FolderRow::Remove(p) => {
                if cx.settings.get_bool("confirmDialogs", true) {
                    win.confirm_remove = Some(p);
                } else {
                    out.remove_folder = Some(p);
                }
            }
            FolderRow::None => {}
        }
        y += 40.0;
    }
    y += 10.0;
    // Add folder (primary) and Rescan (ghost)
    let add = Rect::from_min_size(pos2(if rtl { body.right() - 110.0 } else { body.left() }, y), vec2(110.0, 32.0));
    if crate::controls::button::button_at(ui, theme, add, "Add folder", true, true) {
        out.add_folder = true;
    }
    // LibraryPage.qml:35 draws this one as `Button { text: "Rescan"; kind: "ghost" }`, the same Button.qml kind as Browse,
    // Open and Change, so it is `ghost_button` - the component - and not a third drawing of a button. Ghost means what
    // Button.qml says it means: no fill and no border until the pointer is over it, then panel2; the word in text2; and
    // a width that is the word plus Button.qml's own 32, not the 90 this used to reserve.
    let rescan_w = ghost_w(ui, "Rescan", false);
    let rescan = Rect::from_min_size(pos2(if rtl { add.left() - 8.0 - rescan_w } else { add.right() + 8.0 }, y), vec2(rescan_w, 32.0));
    if ghost_button(ui, theme, rescan, "Rescan") {
        out.rescan = true;
    }

    // the Remove confirmation: Main.qml:354-357's confirm() opens dialogs/Ask.qml in its "confirm" mode, so this is the
    // same dialog every other question in the app uses, not a panel drawn here. Before 0.8.342 this was a hand-drawn
    // 460x170 box with its own Cancel and its own red Remove, which is a second dialog the reference does not have.
    if let Some(folder) = win.confirm_remove.clone() {
        let mut ask = crate::ui::ask::Ask {
            open: true,
            mode: crate::ui::ask::Mode::Confirm,
            title: crate::i18n::tr("Remove folder?").to_string(),
            text: crate::i18n::tr("The files themselves will not be deleted.").to_string(),
            ok_label: crate::i18n::tr("Remove").to_string(),
            cancel_label: crate::i18n::tr("Cancel").to_string(),
            ..Default::default()
        };
        match crate::ui::ask::show(ui, cache, theme, screen, &mut ask) {
            crate::ui::ask::Out::Confirm => {
                out.remove_folder = Some(folder);
                win.confirm_remove = None;
            }
            crate::ui::ask::Out::Close => win.confirm_remove = None,
            _ => {}
        }
    }
}

/// AboutPage.qml's head: the app's name, its version and the platform with libVLC's own version.
fn draw_about_head(ui: &Ui, cache: &mut IconCache, theme: &Theme, body: Rect, cx: &mut Ctx) {
    // AboutPage.qml:13-20: the head is a Row - the app's own icon at 64, then a Column with the name and the version
    // line centred on it. The Row starts at the page's left; mirrored, it starts at the page's right, so the icon sits
    // at the right edge and the name and the version line to its left, both read from the right.
    let rtl = crate::i18n::rtl();
    let icon = Rect::from_min_size(
        pos2(if rtl { body.right() - 64.0 } else { body.left() }, body.top() + 18.0),
        vec2(64.0, 64.0),
    );
    crate::icon::draw(ui.painter(), cache.app_icon(ui.ctx(), 64.0), icon);
    let lh_name = line_h(ui, 22.0);
    let lh_ver = line_h(ui, 13.0);
    let col_top = icon.center().y - (lh_name + 2.0 + lh_ver) / 2.0;
    let (hx, ha) = if rtl {
        (icon.left() - 16.0, Align2::RIGHT_CENTER)
    } else {
        (icon.right() + 16.0, Align2::LEFT_CENTER)
    };
    t::t(ui.painter(), pos2(hx, col_top + lh_name / 2.0), ha, crate::i18n::tr("yPlayer"), 22.0, theme.text);
    // AboutPage.qml:16: the version line is the app's version, the platform, Qt and libVLC's own version. The platform
    // comes from the build (`cfg!`), never a typed constant; libVLC's version comes from the library itself at the
    // moment the page draws - the player is only created when something first plays, so asking the player alone would
    // read "not loaded" every time About is opened before a file is.
    let platform = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "this system"
    };
    let vlc = cx
        .player
        .as_deref()
        .map(|p| p.libvlc_version())
        .or_else(crate::vlc_player::VlcPlayer::loaded_version)
        .unwrap_or_else(|| "not loaded".to_string());
    let line = crate::i18n::tr("Version {} · {} · Rust · libVLC {}")
        .replacen("{}", env!("CARGO_PKG_VERSION"), 1)
        .replacen("{}", platform, 1)
        .replacen("{}", &vlc, 1);
    t::t(ui.painter(), pos2(hx, col_top + lh_name + 2.0 + lh_ver / 2.0), ha, &line, 13.0, theme.muted);
}

/// QuickPanel.qml:211: the subtitle delay's own track - `min: -max; max: Math.max(60, Math.ceil(Math.abs(delay)))`,
/// step 0.05 (QuickPanel.qml:211) - so a delay past a minute can still be set from it, and taken back
pub fn delay_range(delay: f32) -> (f32, f32) {
    let m = 60.0f32.max(delay.abs().ceil());
    (-m, m)
}

#[cfg(test)]
mod delay_tests {
    use super::delay_range;

    #[test]
    fn the_delay_track_grows_with_the_delay() {
        // inside a minute: the reference's own -60..60
        assert_eq!(delay_range(0.0), (-60.0, 60.0));
        assert_eq!(delay_range(12.5), (-60.0, 60.0));
        assert_eq!(delay_range(-59.9), (-60.0, 60.0));
        // past it: ceil of the delay, both ends
        assert_eq!(delay_range(60.4), (-61.0, 61.0));
        assert_eq!(delay_range(72.4), (-73.0, 73.0));
        assert_eq!(delay_range(-95.2), (-96.0, 96.0));
    }
}
