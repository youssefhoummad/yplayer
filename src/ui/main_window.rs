// Main.qml - the main window: title bar, rail, and the main area.
//
// Chunk 1 (this file today): the window, the reference's title bar (36px) and its rail (52px). The main
// area is the empty panel; the library (Browser/SidePanel, chunk 3) and the player (chunk 2) come next.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::{self, IconCache};
use crate::library::Library;
use crate::log;
use crate::settings::Settings;
use crate::theme::{Theme, FONT_SIZE};
use crate::ui::pip;
use crate::ui::rail;
use crate::ui::browser::{self, BrowserState};
use crate::ui::channels_view;
use crate::ui::control_bar;
use crate::ui::playback::Playback;
use crate::ui::home;
use crate::ui::menu;
use crate::ui::player_view;
use crate::ui::stage::Stage;
use crate::ui::side_panel;
use crate::vlc_player::VlcPlayer;
use crate::window_frame;

const TITLE_H: f32 = 36.0; // Main.qml: titlebar height 36

pub struct Nav {
    pub view: String,      // home, videos, music, network, tv, playlists, recent
    pub side_mode: String, // "view", or "queue"
    /// Lib.js c.pl: the playlist the Playlists view has open; None is the list of playlists
    pub pl: Option<Pl>,
}

/// Lib.js's `c.pl`: the built-in "All media" list, or one of the user's playlists by index
#[derive(Clone, Copy, PartialEq)]
pub enum Pl {
    All,
    One(usize),
}

/// Which menu `menu_at` is drawing. Every opener names one, so no opener can leave another opener's kind behind -
/// the bug that drew the card menu under the title bar's "..." (the chain that builds the items reads the kinds in a
/// fixed order, so a stale one wins).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    /// `openMediaItems()` - the media menu, which is also what an unnamed menu falls back to
    Media,
    Title,
    Side,
    Player,
    Channels,
    Channel,
    BrowserMore,
    Entry,
    /// the entry menu as a card draws it (`entry_items`' `card` argument)
    EntryCard,
    /// Main.qml:246-256: a folder row in the side panel has its own four rows
    Folder,
    Playlist,
    Quality,
}

pub struct MainWindow {
    pub settings: Settings,
    pub theme: Theme,
    /// the settings that name the theme as they were when it was built ("theme|accent"), so a change is noticed
    theme_key: String,
    pub icons: IconCache,
    pub nav: Nav,
    pub side_hidden: bool,
    /// Rail.qml:17 and Main.qml:1083 animate the rail's and the side panel's widths - `Behavior on width {
    /// NumberAnimation { duration: 180 } }` for the rail and 200 for the panel, both on QML's default easing, which
    /// is linear. The current widths are held here and stepped every frame; the views are laid out from them, so the
    /// content contracts and expands with the rail inside the same animation, as it does in the reference.
    rail_w: f32,
    rail_from: f32,
    rail_to: f32,
    rail_t0: f64,
    side_w: f32,
    side_from: f32,
    side_to: f32,
    side_t0: f64,
    pub player: Option<VlcPlayer>,
    pub texture: Option<egui::TextureHandle>,
    pub in_player: bool,
    /// PipWindow.qml: the picture in a small window of its own
    pub pip: pip::Pip,
    pub pb: Playback,
    // #131: libVLC starts on a worker thread, the window shows meanwhile; the file waits for it
    pub starting: Option<std::sync::mpsc::Receiver<Option<VlcPlayer>>>,
    /// (the file, where to begin in it): the place a resumed file starts at has to wait with the file, or the
    /// worker thread's late start opens it from the beginning (Playback.qml:74 passes resumeAt to player.open)
    pub wanted: Option<(String, i64)>,
    pub library: Library,
    pub browser: BrowserState,
    pub back: Vec<String>,
    pub fwd: Vec<String>,
    // System::mark in the reference: how long from the click to the first picture (her oldest complaint)
    pub opened_at: Option<std::time::Instant>,
    pub stage: Stage,
    /// PlayerView.qml's mouseAction: what the right or middle button asked for, run once the frame is drawn
    pub pending_action: Option<&'static str>,
    /// set by the picture's "Back to this window" button while picture-in-picture is open
    pub pip_back: bool,
    /// the test hooks of `update()` fire once, not on every frame
    test_action_done: bool,
    /// the subtitle sync that runs, if one does (Subtitles.qml `syncer`)
    pub subsync: Option<crate::subsync::Job>,
    /// Channels.cpp: the TV channel lists, their groups and favourites
    /// the key of the event being handled, so the 2x hold knows which key to wait the release of
    pub key_code: u32,
    /// Main.qml onActiveChanged: the last focus state, so the 2x hold ends on the change
    pub was_focused: bool,
    pub channels: crate::channels::Channels,
    /// Extensions.cpp: what is installed under <data>/extensions
    pub extensions: crate::extensions::Extensions,
    /// ExtensionsPage.qml `message` / `failed`
    pub ext_message: Option<(String, bool)>,
    /// the Extensions page was opened (its catalog is fetched once each time)
    pub ext_page: bool,
    /// Main.qml: syncExtensions() ran once at startup
    pub ext_synced: bool,
    /// ChannelsView.qml's Flickable: how far the channel grid is scrolled
    pub channels_scroll: f32,
    /// the channels page's own state: the list picker and the search field
    pub channels_ui: crate::ui::channels_view::ChannelsUi,
    /// the TV channels' list picker: its box, and what its popup offers (Select.qml's popup, drawn over everything)
    pick_rect: Option<Rect>,
    pick_choices: Vec<(String, String)>,
    /// the TV channels page's more menu (ChannelsView.qml moreMenu())
    /// Main.qml:416 `hideUi` — Ctrl+\ : only the picture
    hide_ui: bool,
    /// the channel a right click on a tile opened the menu for (ChannelsView.qml channelMenu())
    channel_url: String,
    // library.cpp asks libVLC for each file's length; that runs on a thread of its own
    pub probes: Option<crate::probe::Probes>,
    pub last_report: f64,
    pub sized: bool,
    // the title-bar menu (Main.qml openMediaItems) and the file dialogs it opens
    pub menu_at: Option<egui::Pos2>,
    /// which menu `menu_at` is drawing. One kind only, so an opener cannot leave another opener's kind behind
    pub menu_kind: MenuKind,
    /// Engine.qml:63-79 (#167): the heights a stream's own playlist offers, read once per link, and the height chosen
    /// in the quality badge (0 is Auto). Both live for the session only, as the reference keeps them.
    pub quality_list: std::collections::HashMap<String, Vec<u32>>,
    pub stream_q: std::collections::HashMap<String, u32>,
    /// the playlist read runs on its own thread, like the reference's XMLHttpRequest: the menu opens when it answers
    quality_rx: Option<std::sync::mpsc::Receiver<(String, Vec<u32>)>>,
    quality_at: Option<egui::Pos2>,
    /// Engine.qml:34: the fast-seek setting is a player property, so it is put on the player when it changes
    fast_seek_applied: Option<bool>,
    /// the audio effects as they were last applied, and the wait before the reopen that applies them (#4)
    fx_applied: Option<String>,
    /// Onboarding.qml: the first-run wizard, shown until `onboarded` is set
    onboarding: crate::ui::onboarding::Onboarding,
    /// the file a recording is being written to, while one is (`toggle_record`); None when nothing is recording
    rec_file: Option<String>,
    /// PlayerView.qml:176-188 (#rec): when the recording in hand started, for the badge's clock; None when none runs
    rec_started: Option<f64>,
    /// Main.qml:322-323: whether the folder picker that is open adds the folder's files or keeps the folder
    folder_pick_adds_library: bool,
    /// Main.qml:795-799 runs once: the version check that opens "What's new" after an update
    version_checked: bool,
    /// Main.qml:794 runs once: the onboarding decision at start
    onboard_started: bool,
    fx_wait: u32,
    fx_reopen: bool,
    quality_items_for: Option<(String, Vec<u32>)>,
    pub dialog: Option<std::sync::mpsc::Receiver<DialogResult>>,
    // the file that is playing (Main.qml `current`): "l" goes back to it
    pub current: Option<String>,
    /// #154: Main.qml:603's `pb.info.hdr` for the file that plays - "pq", "hlg" or "" - read from the probe when the
    /// file opens, so the stage knows whether to map HDR to SDR
    pub cur_hdr: String,
    // which menu is open: the title bar's (Main.qml titleMenu), the media menu, or the side panel's (sideMenu)
    /// Browser.qml:71 `more`: the library toolbar's More menu (Main.qml:185-193)
    // PlayerView.qml:276: the right-click player menu, and which of its submenus is open
    /// Main.qml entryMenu(): the side panel's row menu, and the row it was opened on
    /// Main.qml:236-250: the playlist menu, and which playlist it is for (Some(None) is "All media")
    pub menu_playlist: Option<Option<usize>>,
    /// Playback.qml's ctl.queueList: the list playItem was given, used until the next file opens
    pub queue_list: Option<Vec<crate::library::Item>>,
    /// what the open Ask is for: ("rename", i) or ("delete", i) on a playlist, empty for Add to playlist
    pub ask_target: Option<(&'static str, usize)>,
    /// dialogs/AddChannels.qml: the link or file of a channel list, and its optional name
    pub add_channels: crate::ui::add_channels::AddChannels,
    /// the channel list the open prompt renames (ChannelsView.qml:50 passes the id)
    pub rename_list_id: String,
    pub entry_target: Option<std::path::PathBuf>,
    pub entry_watched: bool,
    /// #49 Main.qml:126-128 `sel` and `selAnchor`: the selected sources, and where a Shift range starts
    pub sel: std::collections::HashSet<String>,
    pub sel_anchor: Option<String>,
    /// whether the open entry menu belongs to a card (Main.qml's `isCard`), which is where Select / Deselect goes
    /// the order the grid shows, so a Shift range covers the items between two cards and not the library's own order
    pub vis_order: Vec<String>,
    pub menu_sub: Option<usize>,
    // how far the side panel's list is scrolled
    pub side_scroll: f32,
    // Settings → the reference's settings window (Main.qml openSettings)
    pub settings_window: crate::ui::settings_window::SettingsWindow,
    /// dialogs/NewPlaylist.qml: the "New playlist" dialog and what is typed in it
    pub new_playlist: crate::ui::new_playlist::NewPlaylist,
    /// dialogs/SearchSubs.qml: the OpenSubtitles dialog
    pub search_subs: crate::ui::search_subs::SearchSubs,
    /// dialogs/Network.qml: "Open network stream" and what is typed in it
    pub network: crate::ui::network::Network,
    /// dialogs/WhatsNew.qml (#71)
    pub whatsnew: crate::ui::whatsnew::WhatsNew,
    /// Engine.qml `en.extra`: the media a stream plays with (Network.qml's "Play another media synchronously"),
    /// by the stream's link, passed on as libVLC's `:input-slave`
    pub net_extra: std::collections::HashMap<String, String>,
    /// the Browse button of Network.qml's synchronous path: the file picker's own thread
    pub net_pick: Option<std::sync::mpsc::Receiver<Vec<std::path::PathBuf>>>,
    /// dialogs/MediaInfo.qml, over everything
    pub media_info: crate::ui::media_info::MediaInfo,
    pub shortcuts: crate::ui::shortcuts::Shortcuts,
    pub bookmarks: crate::ui::bookmarks::Bookmarks,
    /// Main.qml statsOn (#171): the statistics panel in the player
    pub stats: crate::ui::stats_panel::StatsPanel,
    /// Subtitles.qml `lyrics` / `synced`: the song's lines, from the .lrc next to it
    pub lyrics: Option<(bool, Vec<(Option<f64>, String)>)>,
    /// Subtitles.qml `lyricsOn`: the lyrics screen instead of the cover (Y)
    pub lyrics_on: bool,
    /// a line of the lyrics that was clicked: the seek happens once the player's borrow is over
    pub lyric_seek: Option<f64>,
    /// player/PixelCat.qml: the cat of the idle player and the trick it is playing
    // the pixel cat (src/ui/pixel_cat.rs) is dormant: her decision of 23 December 2026 («حيد القطة») takes it out of
    // the player panel, the mini player and the preview box. The module stays in the tree, unused, so bringing it back
    // is one call per place and nothing has to be rebuilt from the QML.
    /// what the pointer was asked to be, last time it was written to the log; and whether a key asked for a sample
    cursor_logged: Option<egui::CursorIcon>,
    cursor_sample: bool,
    /// YPLAYER_FPS: the drawn frames and their cost, once a second (a measurement aid, not a setting)
    fps_since: f64,
    fps_frames: u32,
    fps_ms: f64,
    fps_delivered: u64,
    /// library.cpp coverColors(): the cover a gradient was worked out for, and its two colours
    pub ab_colors: Option<(std::path::PathBuf, egui::Color32, egui::Color32)>,
    /// Playback.qml:332 `ab`: the A-B range in milliseconds, or nothing. One key cycles like VLC: set A, then B (the
    /// loop starts), then off (#42).
    pub ab_a: Option<i64>,
    pub ab_b: Option<i64>,
    /// dialogs/Convert.qml: the compress-or-convert dialog and the job it runs
    pub convert: crate::ui::convert::Convert,
    /// dialogs/Ask.qml in its "choose" mode: "Add to playlist"
    pub ask: crate::ui::ask::Ask,
    pub last_position_save: f64,
    /// files this run already tried to take a picture of, so a file with no thumbnail is asked about once
    thumb_tried: std::collections::HashSet<String>,
    /// a picture the player is writing for a card right now: the file it belongs to, where it is being written and
    /// the length the probe read, kept until the file is on the disk so the card can show it
    thumb_pending: Option<(String, std::path::PathBuf, f64)>,
    // Main.qml #osd: a short message over the top of the window, gone after a moment
    pub osd: Option<(String, f64)>,
    /// #172: files waiting for the player to let go of them, the next try, and the last one moved (for Undo)
    pub trash_queue: Vec<(String, u32)>,
    pub trash_next: f64,
    pub trashed: Option<(String, String)>,
    /// Main.qml:1157-1161: when the bar went up, so it comes down ten seconds later
    pub trashed_at: Option<f64>,
    // Main.qml fsTop/fsBottom: in full screen the bars slide in while the mouse is near an edge
    pub fs_top: bool,
    pub fs_bottom: bool,
    pub title_off: f32,
    pub controls_off: f32,
    // the state the player was last seen in (Playback.qml onEnded / onFailed / onStateChanged)
    pub last_state: i32,
    /// vlcplayer.cpp m_playing / m_loading: the two the interface is told about, in that order
    pub last_playing: bool,
    pub last_loading: bool,
    // #119: a held skip key seeks at most every 250 ms
    pub seek_goal: Option<f64>,
    pub last_jump: f64,
    /// the frame's own clock (egui's time), for the OSD and the seek throttle
    pub now: f64,
    /// Card.qml:121 (#168): the card the pointer rests on, since when, and where - its facts label is drawn once the
    /// mouse has stopped there for 800ms
    pub card_hover: Option<(std::path::PathBuf, f64, Rect)>,
    /// frames.cpp (#114, #seekPreview): the song's bars, the storyboard of the file that plays, and the exact frame
    pub wave: crate::ui::frames::Wave,
    pub board: crate::ui::frames::Board,
    pub exact: crate::ui::frames::Exact,
    /// the pictures on the cards, loaded from the files ffmpeg wrote
    pub thumbs: crate::ui::thumbs::Thumbs,
    /// Main.qml sideOverride: the rail and the panel brought back by hand while a file plays
    pub side_override: bool,
    /// Main.qml fsForLibrary: the library left full screen, and the player puts it back
    pub fs_for_library: bool,
    /// Playback.qml resumeOffer: the saved place the bar offers (seconds), and when it appeared
    pub resume_offer: Option<f64>,
    pub resume_offer_at: f64,
    /// this frame's context, for the window commands a key or a click asks for
    pub ctx: egui::Context,
    /// QuickPanel.qml: the quick settings over the player, and QueuePanel.qml: the queue beside it
    /// Main.qml title / fitWindow: the window's own title, and whether this file has fitted the window yet
    /// the subtitles of what plays (Subtitles.qml: the cues) and the thread that reads them
    pub subs: Vec<crate::subtitles::Cue>,
    /// Subtitles.qml:15 `tracks`: the subtitle files added to what plays - the embedded tracks stay with the player,
    /// these are the files, and `subs_active` says which one shows (-1: off)
    pub subs_tracks: Vec<(String, std::path::PathBuf)>,
    pub subs_active: i32,
    pub subs_rx: Option<std::sync::mpsc::Receiver<Vec<crate::subtitles::Cue>>>,
    /// Subtitles.qml delay: seconds, positive means the cues show later (G / H)
    pub sub_delay: f64,
    /// Subtitles.qml speed / dur: the quick panel's Subtitle speed and Duration factor, session values like the delay
    pub sub_speed: f64,
    pub sub_dur: f64,
    /// ReadAloud.qml:18 `lastText`: the line the reader was last given, so a line is spoken once and not every frame
    pub read_last: String,
    /// Subtitles.qml:74 setup(): the preferred subtitle language has been looked for in this file's tracks
    pub sub_lang_done: bool,
    /// Main.qml hideCursorT: when the full-screen bars and the cursor go (hideCursorDelay)
    /// when each bar hides once the pointer has left its edge: two timers, as the reference has `fsTop` and
    /// `fsBottom` separately (#168)
    pub fs_top_hide_at: f64,
    pub fs_bottom_hide_at: f64,
    /// when full screen was entered, for the bars' 400 ms guard (#168)
    pub fs_since: Option<f64>,
    /// the live subtitle reader (livesubs.cpp, #132) while it runs
    pub live: Option<crate::livesubs::Live>,
    /// the line the reader has for the moment (drawn over the picture, like a subtitle)
    pub live_text: String,
    /// the seek test hook fired once
    live_seeked: bool,
    pub window_title: String,
    pub fit_done: bool,
    pub quick: crate::ui::quick_panel::QuickPanel,
    /// where the quick panel stands this frame, when it is open: the picture's own press handler (#98) must not
    /// close it for a press that lands on the panel, which in the reference is a popup above the picture
    pub quick_rect: egui::Rect,
    pub queue_panel: crate::ui::queue_panel::QueuePanel,
    /// SpeedPopup.qml (#168): the speed choices above the control bar's speed cell
    pub speed_popup: crate::ui::speed_popup::Popup,
    /// where the speed cell was drawn this frame, so the popup opens above it
    pub speed_at: Option<egui::Rect>,
    /// Main.qml:551 `timerAt(was ? 250 : 0, ...)`: when a 1:1 from full screen or maximised asks for its size
    pub original_due: Option<f64>,
    /// Engine.qml:103 `lastOpts`: deinterlace, sound only, power saving and hardware decoding as they were last
    /// frame, so a change to any of them reopens what plays with the new options
    pub opts_seen: Option<[String; 4]>,
    // vlcplayer.cpp checkPicture() (#171): the picture that stopped, and a stream that waits for data
    pub guard: crate::decoder_guard::Guard,
    /// Playback.qml `pb.stopped`: how many times the picture was opened again for this file (two at most)
    pub stopped_count: u32,
    /// Subtitles.qml `softPicture()`: the file that must be decoded on the processor from now on
    pub soft_for: Option<String>,
    /// `player.stalled`: the spinner shows for a stream that waits for data too
    pub stalled: bool,
    /// the file the guard was opened for, so it starts over when another one plays
    pub guard_src: Option<String>,
    /// the test hook's one meow (YPLAYER_CAT_MEOW), played once at start
    pub meow_done: bool,
    /// player/PixelCat.qml: the cat of the idle player, the mini player and the preview box, and the trick it plays
    pub cat: crate::ui::pixel_cat::PixelCat,
}

/// What a dialog came back with, from its own thread: the event loop is never blocked by it.
pub enum DialogResult {
    Files(Vec<std::path::PathBuf>),
    /// NewPlaylist.qml's drop zone: the files chosen for the new playlist
    PlaylistFiles(Vec<std::path::PathBuf>),
    /// NewPlaylist.qml's cover tile
    PlaylistCover(Option<std::path::PathBuf>),
    Folder(Option<std::path::PathBuf>),
    /// ChannelsView.qml addList(): the .m3u list to read
    Channels(Vec<std::path::PathBuf>),
    /// ExtensionsPage.qml fileDlg: the .velaext (or extension.json) to install
    Extension(Option<std::path::PathBuf>),
    /// Main.qml:675 subDlg: the subtitle file to add to what plays
    SubtitleFile(Option<std::path::PathBuf>),
    /// SubtitlesPage.qml:136-144 fontDlg: the font files to add (FileDialog.OpenFiles)
    FontFiles(Vec<std::path::PathBuf>),
    /// Main.qml:326 importDlg: the playlist files to import
    ImportPlaylist(Vec<std::path::PathBuf>),
    /// Main.qml:328 exportDlg: where to write the playlist (name, sources, file)
    ExportPlaylist(String, Vec<String>, Option<std::path::PathBuf>),
    /// Main.qml:330 coverDlg: the picture for this playlist
    PlaylistCoverImage(usize, Option<std::path::PathBuf>),
}

impl MainWindow {
    pub fn new(settings: Settings, theme: Theme, open_path: Option<String>) -> Self {
        let wanted = settings.get_str("startView", "videos");
        let view = if rail::ITEMS.iter().any(|i| i.id == wanted && i.id != "add") { wanted } else { "videos".to_string() };
        let side_hidden = settings.get_bool("sideHidden", false);
        // Browser.qml: the grid / list toggle keeps its choice like the other view settings (Main.qml:187)
        let browser_list = settings.get_bool("browserList", false);
        let pb = Playback::new(&settings);
        // PipWindow.qml: where the small window was left (Settings `pipRect`), read once here
        let mut pip = pip::Pip::default();
        let saved_pip = settings.get_str("pipRect", "");
        if !saved_pip.is_empty() {
            let n: Vec<f32> = saved_pip.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            if n.len() == 4 && n[2] >= pip::MIN_W && n[3] >= pip::MIN_H {
                pip.set_saved(Some(egui::Rect::from_min_size(egui::pos2(n[0], n[1]), egui::vec2(n[2], n[3]))));
            }
        }
        let mut window = Self {
            settings,
            theme,
            theme_key: String::new(),
            icons: IconCache::new(),
            nav: Nav { view, side_mode: "view".into(), pl: None },
            rail_w: rail::WIDTH,
            rail_from: rail::WIDTH,
            rail_to: rail::WIDTH,
            rail_t0: 0.0,
            side_w: 0.0,
            side_from: 0.0,
            side_to: 0.0,
            side_t0: 0.0,
            side_hidden,
            player: None,
            texture: None,
            in_player: false,
            pip,
            pb,
            starting: None,
            wanted: None,
            library: Library::new(),
            browser: BrowserState { query: String::new(), sel: crate::ui::text_model::Sel::default(), edit_menu: None, list: browser_list, sorted_desc: false, sort_key: "name", query_focused: false, scroll: 0.0, search_open: false, sel_anim: 0.0, sel_keep: Vec::new(), sel_keep_count: 0, drag: None, drop_mark: None },
            back: Vec::new(),
            fwd: Vec::new(),
            opened_at: None,
            stage: Stage::default(),
            pending_action: None,
            pip_back: false,
            test_action_done: false,
            subsync: None,
            key_code: 0,
            was_focused: true,
            channels: crate::channels::Channels::load(),
            extensions: crate::extensions::Extensions::load(),
            ext_message: None,
            ext_page: false,
            ext_synced: false,
            channels_scroll: 0.0,
            channels_ui: Default::default(),
            pick_rect: None,
            pick_choices: Vec::new(),
            hide_ui: false,
            channel_url: String::new(),
            probes: None,
            last_report: 0.0,
            sized: false,
            menu_at: None,
            menu_kind: MenuKind::Media,
            quality_list: std::collections::HashMap::new(),
            stream_q: std::collections::HashMap::new(),
            quality_rx: None,
            quality_at: None,
            fast_seek_applied: None,
            fx_applied: None,
            onboarding: crate::ui::onboarding::Onboarding::default(),
            rec_file: None,
            rec_started: None,
            folder_pick_adds_library: true,
            version_checked: false,
            onboard_started: false,
            fx_wait: 0,
            fx_reopen: false,
            quality_items_for: None,
            subs_tracks: Vec::new(),
            subs_active: -1,
            sel: std::collections::HashSet::new(),
            sel_anchor: None,
            vis_order: Vec::new(),
            menu_playlist: None,
            queue_list: None,
            ask_target: None,
            add_channels: Default::default(),
            rename_list_id: String::new(),
            entry_target: None,
            entry_watched: false,
            card_hover: None,
            wave: crate::ui::frames::Wave::default(),
            board: crate::ui::frames::Board::default(),
            exact: crate::ui::frames::Exact::default(),
            menu_sub: None,
            side_scroll: 0.0,
            dialog: None,
            current: None,
            cur_hdr: String::new(),
            settings_window: crate::ui::settings_window::SettingsWindow::default(),
            new_playlist: crate::ui::new_playlist::NewPlaylist::default(),
            search_subs: crate::ui::search_subs::SearchSubs::default(),
            network: crate::ui::network::Network::default(),
            whatsnew: Default::default(),
            net_extra: Default::default(),
            net_pick: None,
            media_info: Default::default(),
            shortcuts: Default::default(),
            bookmarks: Default::default(),
            stats: Default::default(),
            lyrics: None,
            lyrics_on: false,
            lyric_seek: None,
            cursor_logged: None,
            cursor_sample: false,
            fps_since: 0.0,
            fps_frames: 0,
            fps_ms: 0.0,
            fps_delivered: 0,
            ab_colors: None,
            ab_a: None,
            ab_b: None,
            convert: Default::default(),
            ask: crate::ui::ask::Ask::default(),
            last_position_save: 0.0,
            thumb_tried: std::collections::HashSet::new(),
            thumb_pending: None,
            osd: None,
            trash_queue: Vec::new(),
            trash_next: 0.0,
            trashed: None,
            trashed_at: None,
            fs_top: false,
            fs_bottom: false,
            title_off: 0.0,
            controls_off: 0.0,
            last_state: 5,
            last_playing: false,
            last_loading: false,
            seek_goal: None,
            last_jump: 0.0,
            now: 0.0,
            thumbs: crate::ui::thumbs::Thumbs::default(),
            side_override: false,
            fs_for_library: false,
            resume_offer: None,
            resume_offer_at: 0.0,
            ctx: egui::Context::default(),
            subs: Vec::new(),
            subs_rx: None,
            sub_delay: 0.0,
            sub_speed: 1.0,
            sub_dur: 0.0,
            read_last: String::new(),
            sub_lang_done: false,
            fs_top_hide_at: 0.0,
            fs_bottom_hide_at: 0.0,
            fs_since: None,
            live: None,
            live_text: String::new(),
            live_seeked: false,
            window_title: String::new(),
            fit_done: false,
            quick: crate::ui::quick_panel::QuickPanel::default(),
            quick_rect: egui::Rect::NOTHING,
            queue_panel: crate::ui::queue_panel::QueuePanel::default(),
            speed_popup: crate::ui::speed_popup::Popup::default(),
            speed_at: None,
            original_due: None,
            opts_seen: None,
            guard: Default::default(),
            stopped_count: 0,
            soft_for: None,
            stalled: false,
            guard_src: None,
            meow_done: false,
            cat: Default::default(),
        };
        let folders: Vec<std::path::PathBuf> = settings_list(&window.settings);
        window.library.set_folders(folders);
        window.library.scan();
        // ChannelsView.qml:16: the channel lists the enabled extensions bring, before the view first draws
        let want = window.extensions.channels_with_ext();
        window.channels.sync_extensions(&want);
        log::line(&format!(
            "library: folders {:?}, {} items",
            window.library.folders,
            window.library.len()
        ));
        // InterfacePage.qml:14 "Clean up titles" (cleanTitles), on unless it was turned off
        window.library.set_clean_names(window.settings.get_bool("cleanTitles", true));
        window.library.load_library();
        window.library.load_probe_cache();
        window.start_probe();
        if let Some(path) = open_path {
            // Main.qml:783: a file on the command line goes through addSources first - `if (opened.length)
            // Qt.callLater(() => { en.addSrcOpts(System.startOptions()); queueList = null; addSources(opened); })` -
            // so it joins the library and then the first of it plays (Main.qml:271-277: library.addSources(srcs, true,
            // keepLists), then playItem(added[0])). Playing it without adding it left the library empty.
            let given = crate::library::Library::expand_media(&[std::path::PathBuf::from(&path)]);
            let given = if given.is_empty() { vec![std::path::PathBuf::from(&path)] } else { given };
            // addSources' own default: keepLists when one of the sources is a playlist file
            let keep_lists = given.iter().any(|p| crate::library::is_playlist(p));
            // what addSources plays: its first returned source - a playlist file gives its first entry
            let play = given.iter().find(|p| !crate::library::is_subtitle(p)).and_then(|p| {
                if crate::library::is_playlist(p) && p.is_file() {
                    crate::library::read_playlist(p).and_then(|pl| pl.srcs.first().map(std::path::PathBuf::from))
                } else {
                    Some(p.clone())
                }
            });
            window.queue_list = None;
            let (_, messages) = window.library.add_sources_full(&given, true, keep_lists);
            for m in &messages {
                log::line(&format!("startup: {m}"));
            }
            window.start_probe();
            window.open_in_player(&play.map(|p| p.to_string_lossy().to_string()).unwrap_or(path));
        }
        window
    }

    /// Reads the length of every item that has none yet, on a thread of its own, through libVLC.
    /// library.cpp: every file the cache does not answer for goes to the probe pool (ffmpeg), newest first
    pub fn start_probe(&mut self) {
        crate::watchdog::mark(9);
        self.library.apply_cached_probes();
        crate::watchdog::mark(10);
        if self.probes.is_none() {
            // Settings → Interface → thumbnails (default on): without it no picture is made, as in the reference
            let thumbs = if self.settings.get_bool("thumbs", true) {
                Some(crate::settings::data_dir().join("thumbs"))
            } else {
                None
            };
            self.probes = Some(crate::probe::Probes::start(thumbs));
        }
        // PerformancePage.qml:22-24 `thumbs`: whether the picture is made at all. `showThumbs` (InterfacePage.qml:27)
        // is whether it is drawn on the card, which is a different question and is not read here.
        let thumbs_on = self.settings.get_bool("thumbs", true);
        let pending: Vec<std::path::PathBuf> = self
            .library
            .items
            .iter()
            .filter(|i| i.kind != crate::library::Kind::Folder)
            .filter(|i| match self.library.cached_info(&i.path) {
                // library.cpp:479: the cached result is used when its picture is still there
                Some(info) => match &info.thumb {
                    Some(path) => !std::path::Path::new(path).exists(),
                    None => thumbs_on,
                },
                None => true,
            })
            .map(|i| i.path.clone())
            .collect();
        if let Some(probes) = self.probes.as_ref() {
            for path in pending {
                probes.push(path.to_string_lossy().to_string());
            }
        }
        crate::watchdog::done(0);
    }

    fn poll_probe(&mut self) {
        crate::watchdog::mark(11);
        // InterfacePage.qml:27 `showThumbs`: whether an existing picture is drawn (Card.qml:20/45), read every tick so
        // the toggle takes effect at once, as the reference's binding does
        crate::ui::card::SHOW_THUMBS.store(
            self.settings.get_bool("showThumbs", true),
            std::sync::atomic::Ordering::Relaxed,
        );
        let Some(probes) = self.probes.as_ref() else { crate::watchdog::done(0); return };
        let mut got = Vec::new();
        while let Ok((path, key, info)) = probes.results.try_recv() {
            got.push((path, key, info));
        }
        if got.is_empty() {
            return;
        }
        for (path, key, info) in got {
            if info.is_empty() {
                // library.cpp:538-547: FFmpeg could not open it. A file you opened yourself says so, with its name;
                // a file found by a scan says nothing. The reference also drops it from the library unless it is the
                // one playing.
                log::line(&format!("probe: nothing readable in {path}"));
                let remote = path.contains("://");
                let have_ffmpeg = {
                    let f = crate::probe::ffmpeg();
                    f.is_file()
                        || std::env::var_os("PATH")
                            .map(|p| {
                                std::env::split_paths(&p)
                                    .any(|d| d.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" }).is_file())
                            })
                            .unwrap_or(false)
                };
                if have_ffmpeg && !remote {
                    let named = self
                        .library
                        .items
                        .iter()
                        .find(|i| i.path == std::path::PathBuf::from(&path) && i.manual)
                        .map(|i| i.name.clone());
                    if let Some(name) = named {
                        log::line(&format!("library: cannot play this file: {name}"));
                        self.osd = Some((crate::i18n::tr("Cannot play this file: %1").replace("%1", &name), self.now));
                    }
                    // library.cpp:545-546: and then it leaves the library, unless it is the one playing - which is
                    // why a file deleted on disk stops being listed instead of staying there as a ghost
                    if self.library.remove_unplayable(&path) {
                        log::line(&format!("library: {path} is gone, removed from the library"));
                    }
                }
                continue;
            }
            log::line(&format!(
                "probe: {path} - {} {:.1}s {}x{} {} artist={:?} album={:?}",
                info.format, info.duration, info.width, info.height,
                info.vcodec.clone().unwrap_or_default(), info.artist, info.album
            ));
            crate::watchdog::mark(12);
            self.library.apply_probe(&path, key, info);
            crate::watchdog::done(0);
        }
        self.library.save_probe_cache();
    }

    /// The playlist that is open, when it is one of the user's own (Lib.js: nav.pl is an index, "all" is All media)
    fn open_playlist_index(&self) -> Option<usize> {
        match self.nav.pl {
            Some(Pl::One(i)) if self.nav.view == "playlists" => Some(i),
            _ => None,
        }
    }

    /// The entry's place in that playlist, for the menu's Move up / Move down rows (Main.qml:229-230)
    /// Main.qml:226: the file's extension and whether the FFmpeg list holds it, for the entry menu's row
    fn entry_ffmpeg(&self) -> Option<(String, bool)> {
        let p = self.entry_target.as_ref()?;
        let ext = std::path::Path::new(p).extension()?.to_string_lossy().to_lowercase();
        if ext.is_empty() || matches!(ext.as_str(), "mid" | "midi") {
            return None;
        }
        let on = crate::ui::main_window::by_ffmpeg(&self.settings, &p.to_string_lossy());
        Some((ext, on))
    }

    fn entry_playlist_pos(&self) -> Option<(usize, usize)> {
        let pl = self.open_playlist_index()?;
        let target = self.entry_target.as_ref()?.to_string_lossy().to_string();
        let p = self.library.playlists.get(pl)?;
        Some((p.srcs.iter().position(|x| *x == target)?, p.srcs.len()))
    }

    /// Main.qml doAct("files"): the picker for files to add and play
    /// dialogs/Network.qml `onOpened`: `System.clipboardLinks()` fills the box when it is empty, the text selected so
    /// typing replaces it, and the field takes the focus.
    fn open_network(&mut self) {
        if self.network.open {
            return;
        }
        let mut urls = String::new();
        // system.cpp:336 `clipboardLinks()`: the clipboard fills the box only when every line on it is a link
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(t) = cb.get_text() {
                if let Some(links) = crate::links::clipboard_links(&t) {
                    urls = links;
                }
            }
        }
        self.network = crate::ui::network::Network { open: true, urls: urls.clone(), focus: 1, select_all: !urls.is_empty(), ..Default::default() };
    }

    fn ask_files(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Media", &["mp4", "mkv", "avi", "mov", "webm", "m4v", "wmv", "flv", "ts", "mpg", "mpeg", "ogv", "mp3", "flac", "ogg", "m4a", "aac", "wav", "opus"])
                .add_filter("All files", &["*"])
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(DialogResult::Files(picked));
        });
        self.dialog = Some(rx);
    }

    /// Main.qml:326 importDlg: the playlist files to read, with the reference's own filter
    fn ask_import_playlist(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title(crate::i18n::tr("Import playlist…"))
                .add_filter("Playlists", &["m3u", "m3u8", "xspf", "pls"])
                .add_filter("All files", &["*"])
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(DialogResult::ImportPlaylist(picked));
        });
        self.dialog = Some(rx);
    }

    /// Main.qml:675 subDlg (addSubtitleFile): "Add subtitle file", the reference's own filters, opened in the
    /// folder of the file that plays. QuickPanel.qml:207's "Load file" button and Main.qml's "Add file…" both come here.
    /// SubtitlesPage.qml:136-144: `FileDialog { fileMode: FileDialog.OpenFiles; nameFilters: ["Fonts (*.ttf *.otf
    /// *.woff *.woff2)"] }`, then `subs.addFonts(...)`: the files are copied into the app, the list is kept in
    /// `customFonts`, and the first one added becomes the subtitle face. A file that is not a font gives the
    /// reference's "Not a valid font file: %1".
    fn ask_font_files(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Fonts", &["ttf", "otf", "woff", "woff2"])
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(DialogResult::FontFiles(picked));
        });
        self.dialog = Some(rx);
    }

    fn ask_subtitle_file(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let Some(cur) = self.current.clone() else {
            // Main.qml:685: `if (!current) return osd(qsTr("Play something first"))`
            self.osd = Some((crate::i18n::tr("Play something first").to_string(), self.now));
            return;
        };
        let dir = std::path::Path::new(&cur).parent().map(|p| p.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new()
                .set_title("Add subtitle file")
                .add_filter("Subtitles", &["srt", "vtt", "ass", "ssa", "sub", "lrc"])
                .add_filter("All files", &["*"]);
            // Main.qml:685 subDlg.currentFolder: the folder of what plays. Passed as the dialog's starting
            // directory, but rfd's GTK backend builds a GtkFileChooserNative (rfd 0.15.4, backend/gtk3), and
            // set_current_folder is not honoured on a native chooser - the dialog opens at its own default
            // (Recent). Logged in docs/differences.md; kept because it is the reference's intent and other
            // backends do honour it.
            if let Some(dir) = dir {
                d = d.set_directory(dir);
            }
            let picked = d.pick_file();
            let _ = tx.send(DialogResult::SubtitleFile(picked));
        });
        self.dialog = Some(rx);
    }

    /// Subtitles.qml addFile(path, true): the picked file becomes the subtitle of what plays. The reference runs it
    /// through its bundled ffmpeg to WebVTT; this port's reader takes the file as it is.
    fn load_subtitle_file(&mut self, path: &std::path::Path) {
        // Subtitles.qml:83-87 addFile(path, true): the picked file joins the track list and becomes the one that shows
        log::line(&format!("load subtitle: {}", path.display()));
        self.add_subs_file(path.to_path_buf(), true);
    }

    /// Main.qml:328 exportDlg (SaveFile) and :330 coverDlg, through the same native dialogs as Import playlist…
    fn ask_export_playlist(&mut self, name: String, srcs: Vec<String>) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title("Export playlist…")
                .add_filter("XSPF", &["xspf"])
                .add_filter("M3U8", &["m3u8"])
                .set_file_name(format!("{}.xspf", name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_")))
                .save_file();
            let _ = tx.send(DialogResult::ExportPlaylist(name, srcs, picked));
        });
        self.dialog = Some(rx);
    }

    fn ask_playlist_cover_for(&mut self, index: usize) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .set_title("Cover image")
                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                .pick_file();
            let _ = tx.send(DialogResult::PlaylistCoverImage(index, picked));
        });
        self.dialog = Some(rx);
    }

    /// AddChannels.qml's Browse button: the file picker behind it. The dialog itself - the link field, the name and
    /// the Add button - is `ui/add_channels.rs`.
    fn ask_channels(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Channel list", &["m3u", "m3u8", "txt"])
                .add_filter("All files", &["*"])
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(DialogResult::Channels(picked));
        });
        self.dialog = Some(rx);
    }

    /// Main.qml:304-308 addToPlaylist: with no playlists yet the reference asks for a new one and adds to it,
    /// otherwise it asks which one
    /// #49 Main.qml:139-152 selActions(list), run for the whole selection in the grid's own order
    fn run_sel_action(&mut self, act: menu::Action) {
        let list: Vec<String> = self.library.items.iter().map(|i| i.path.to_string_lossy().to_string()).filter(|s| self.sel.contains(s)).collect();
        if list.is_empty() {
            return;
        }
        match act {
            menu::Action::SelPlay => {
                self.sel.clear();
                self.sel_anchor = None;
                self.play_item(&list[0]);
            }
            // Main.qml:150 (#176): the selection in a window of its own
            menu::Action::NewWindow => self.play_in_new_window(&list),
            menu::Action::SelAddToPlaylist => self.add_to_playlist(list),
            menu::Action::SelToggleWatched => {
                // library.setWatched(srcs, !allWatched): one label for the whole set
                let all = list.iter().all(|s| self.library.watched.contains(s));
                self.library.set_watched(&list, !all);
            }
            // Main.qml:149 (#125): take a piece of text out of the names of the selection, suggested as the
            // beginning the names share up to a separator ("Artist - Album - ")
            menu::Action::SelRemoveFromNames => self.names_prompt(list),
            // Main.qml:155: the names back to the files' own
            menu::Action::SelOriginalNames => {
                self.library.reset_names(&list);
                self.library.save_library();
                crate::log::line(&format!("names: {} item(s) back to their own names", list.len()));
            }
            menu::Action::SelRemove => {
                if let Some(cur) = self.current.clone() {
                    if list.iter().any(|s| s == &cur) {
                        self.stop_playback();
                    }
                }
                self.library.remove_sources(&list);
                for s in &list {
                    self.sel.remove(s);
                }
            }
            _ => {}
        }
    }

    /// Main.qml:163-170 removeFromNames(): the dialog's suggested text is the beginning every name shares, cut back
    /// to the last separator so that "Artist - Album - " is offered and not "Artist - Album - Song".
    fn names_prompt(&mut self, list: Vec<String>) {
        let names: Vec<String> = list
            .iter()
            .map(|s| self.library.items.iter().find(|i| i.path.to_string_lossy() == *s).map(|i| i.name.clone()).unwrap_or_default())
            .collect();
        let mut prefix = names.first().cloned().unwrap_or_default();
        for n in names.iter().skip(1) {
            let k = prefix.chars().zip(n.chars()).take_while(|(a, b)| a == b).count();
            prefix.truncate(k);
        }
        if names.len() > 1 && !prefix.ends_with([' ', '-', '_', '.']) {
            if let Some(at) = prefix.rfind([' ', '-', '_', '.']) {
                prefix.truncate(at + 1);
            } else {
                prefix.clear();
            }
        }
        let n = list.len();
        let body = crate::i18n::count(
            n,
            "This text is taken out of the names of the %1 selected items. Only the names in yPlayer change, not the files.",
            "هذا النص يُحذف من أسماء العناصر المحددة. تتغير الأسماء داخل yPlayer فقط، لا الملفات.",
            "هذا النص يُحذف من اسم العنصر المحدد. يتغير الاسم داخل yPlayer فقط، لا الملف.",
            "هذا النص يُحذف من اسمَي العنصرين المحددين. يتغير الاسم داخل yPlayer فقط، لا الملفات.",
            "هذا النص يُحذف من أسماء %1 عناصر محددة. تتغير الأسماء داخل yPlayer فقط، لا الملفات.",
            "هذا النص يُحذف من أسماء %1 عنصرًا محددًا. تتغير الأسماء داخل yPlayer فقط، لا الملفات.",
        );
        self.ask = crate::ui::ask::Ask {
            open: true,
            title: crate::i18n::tr("Remove text from names").to_string(),
            mode: crate::ui::ask::Mode::Prompt,
            value: prefix,
            focus: true,
            select_all: true,
            text: body,
            ok_label: crate::i18n::tr("Remove").to_string(),
            ..Default::default()
        };
        self.ask_target = Some(("names", 0));
        self.ask.srcs = list;
    }

    fn add_to_playlist(&mut self, srcs: Vec<String>) {
        if self.library.playlists.is_empty() {
            self.new_playlist = crate::ui::new_playlist::NewPlaylist {
                open: true,
                files: srcs.iter().map(std::path::PathBuf::from).collect(),
                ..Default::default()
            };
            return;
        }
        self.ask = crate::ui::ask::Ask {
            open: true,
            title: "Add to playlist".to_string(),
            ok_label: "Add".to_string(),
            options: self.library.playlists.iter().map(|p| p.name.clone()).collect(),
            pick: 0,
            select_open: false,
            srcs,
            ..Default::default()
        };
        self.ask_target = None;
    }

    /// NewPlaylist.qml's drop zone: the files that will go into the new playlist
    fn ask_playlist_files(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .add_filter("Media", &["mp4", "mkv", "avi", "mov", "webm", "m4v", "wmv", "flv", "ts", "mpg", "mpeg", "ogv", "mp3", "flac", "ogg", "m4a", "aac", "wav", "opus"])
                .add_filter("All files", &["*"])
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(DialogResult::PlaylistFiles(picked));
        });
        self.dialog = Some(rx);
    }

    /// NewPlaylist.qml's cover tile
    fn ask_playlist_cover(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file();
            let _ = tx.send(DialogResult::PlaylistCover(picked));
        });
        self.dialog = Some(rx);
    }

    /// Main.qml doAct("folder") / doAct("addfolder"): a folder to open, or one to watch.
    fn ask_folder(&mut self, add_to_library: bool) {
        if self.dialog.is_some() {
            return;
        }
        // Main.qml:322-323: two different dialogs on the same picker - "Open folder" adds the folder's files and
        // plays nothing, "Add media folder" keeps the folder for the library to scan
        self.folder_pick_adds_library = add_to_library;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new().pick_folder();
            let _ = tx.send(DialogResult::Folder(picked));
        });
        self.dialog = Some(rx);
    }

    /// ExtensionsPage.qml: `FileDialog { nameFilters: ["Vela Player extensions (*.velaext extension.json)"] }`
    fn pick_extension(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .add_filter("yPlayer extensions", &["velaext", "json"])
                .pick_file();
            let _ = tx.send(DialogResult::Extension(picked));
        });
        self.dialog = Some(rx);
    }

    /// Main.qml:642-654 syncExtensions(): the stations the enabled extensions add go into the library under their
    /// own names, and the ones an extension that was switched off or removed brought go again. `extStations` keeps
    /// which urls came from which extension, so a station added by hand is never taken away.
    fn sync_extensions(&mut self) {
        let mut want: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for x in self.extensions.installed.iter().filter(|x| x.enabled) {
            let mut list: Vec<(String, String)> = Vec::new();
            for st in x.contributes.get("stations").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let url = st.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let name = st.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !url.is_empty() {
                    list.push((url, name));
                }
            }
            if !list.is_empty() {
                want.push((x.id.clone(), list));
            }
        }
        let had: serde_json::Value = serde_json::from_str(&self.settings.get_str("extStations", "{}")).unwrap_or(serde_json::json!({}));
        let mut next = serde_json::Map::new();
        // the urls of an extension that is gone (or that dropped a station) leave the library
        if let Some(o) = had.as_object() {
            for (id, urls) in o {
                let keep: Vec<String> = want.iter().find(|(w, _)| w == id).map(|(_, l)| l.iter().map(|(u, _)| u.clone()).collect()).unwrap_or_default();
                let gone: Vec<String> = urls
                    .as_array()
                    .map(|a| a.iter().filter_map(|u| u.as_str()).filter(|u| !keep.iter().any(|k| k == u)).map(|u| u.to_string()).collect())
                    .unwrap_or_default();
                if !gone.is_empty() {
                    self.library.remove_sources(&gone);
                }
            }
        }
        for (id, list) in &want {
            let old: Vec<String> = had
                .get(id)
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|u| u.as_str()).map(|u| u.to_string()).collect())
                .unwrap_or_default();
            let fresh: Vec<String> = list.iter().map(|(u, _)| u.clone()).filter(|u| !old.iter().any(|o| o == u)).collect();
            if !fresh.is_empty() {
                let paths: Vec<std::path::PathBuf> = fresh.iter().map(std::path::PathBuf::from).collect();
                self.library.add_sources(&paths);
                for (u, n) in list.iter().filter(|(u, _)| fresh.iter().any(|f| f == u)) {
                    if !n.is_empty() {
                        self.library.rename_source(u, n);
                    }
                }
                log::line(&format!("extensions: {} station(s) from {id} added", fresh.len()));
            }
            next.insert(id.clone(), serde_json::json!(list.iter().map(|(u, _)| u.clone()).collect::<Vec<_>>()));
        }
        let next = serde_json::Value::Object(next);
        if next != had {
            self.settings.set_str("extStations", &next.to_string());
        }
        // Theme.qml reads the extension themes as a binding, so switching one off takes its colours away at once.
        // The theme here is a value built when a setting changes, so it is built again here: installed, switched or
        // removed, the colours follow without a restart.
        self.theme = Theme::new(&self.settings, &self.extensions.installed);
    }

    /// ExtensionsPage.qml: `installPath(file)` — the answer said in the page's message, in red when it failed
    fn install_extension(&mut self, path: &std::path::Path) {
        match self.extensions.install_file(path) {
            Ok(r) => {
                let msg = if r.updated {
                    crate::i18n::tr("%1 updated to %2").replace("%1", &r.name).replace("%2", &r.version)
                } else {
                    crate::i18n::tr("%1 installed").replace("%1", &r.name)
                };
                log::line(&format!("extensions: {} {} from {}", r.id, if r.updated { "updated" } else { "installed" }, path.display()));
                self.ext_message = Some((msg, false));
                self.sync_extensions();
            }
            Err(e) => {
                log::line(&format!("extensions: {} failed: {e}", path.display()));
                self.ext_message = Some((e, true));
            }
        }
    }

    fn poll_dialog(&mut self) {
        let Some(rx) = self.dialog.as_ref() else { return };
        match rx.try_recv() {
            Ok(DialogResult::Extension(picked)) => {
                self.dialog = None;
                if let Some(p) = picked {
                    self.install_extension(&p);
                }
            }
            Ok(DialogResult::SubtitleFile(picked)) => {
                self.dialog = None;
                match picked {
                    Some(p) => self.load_subtitle_file(&p),
                    // a cancelled dialog leaves the subtitles exactly as they were
                    None => log::line("load subtitle: cancelled, the subtitles are unchanged"),
                }
            }
            Ok(DialogResult::FontFiles(paths)) => {
                if !paths.is_empty() {
                    let added = crate::fonts::add_files(&paths);
                    if added.is_empty() {
                        // SubtitlesPage.qml:141: `Not a valid font file: %1` with the file's own name
                        let name = paths[0].file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                        self.osd = Some((crate::i18n::fill("Not a valid font file: {}", &[&name]), self.now));
                    } else {
                        let mut list = crate::fonts::custom();
                        list.extend(added.iter().cloned());
                        crate::fonts::set_custom(&list);
                        let raw: Vec<String> = list.iter().map(|(n, f)| format!("{n}\t{f}")).collect();
                        self.settings.set_str_list("customFonts", &raw);
                        if let Some((name, _)) = added.first() {
                            self.settings.set_str("subFont", name);
                        }
                        self.settings.save();
                    }
                }
            }
            Ok(DialogResult::Files(paths)) => {
                self.dialog = None;
                log::line(&format!("open files: {} picked", paths.len()));
                let media = crate::library::Library::expand_media(&paths);
                if !media.is_empty() {
                    self.library.add_sources(&media);
                    self.start_probe();
                    self.open_in_player(&media[0].to_string_lossy());
                }
            }
            Ok(DialogResult::PlaylistFiles(paths)) => {
                for p in paths {
                    if !self.new_playlist.files.contains(&p) {
                        self.new_playlist.files.push(p);
                    }
                }
            }
            Ok(DialogResult::PlaylistCover(picked)) => {
                // NewPlaylist.qml:62 `onAccepted: dlg.cover = dlg.library.readImage(selectedFile)` - the picture
                // itself as a data: URI, not the path it came from. A path stopped showing the moment the file moved,
                // and the tile drew nothing at all because nothing ever read it.
                if let Some(p) = picked {
                    let data = crate::library::Library::read_image(&p);
                    if !data.is_empty() {
                        self.new_playlist.cover = data;
                    }
                }
            }
            Ok(DialogResult::ImportPlaylist(paths)) => {
                self.dialog = None;
                log::line(&format!("import playlist: {} file(s) picked", paths.len()));
                let (added, messages) = self.library.import_playlists(&paths);
                for m in &messages {
                    log::line(&format!("import playlist: {m}"));
                }
                if let Some(m) = messages.last() {
                    self.osd = Some((m.clone(), self.now));
                }
                self.start_probe();
                // Main.qml:326: if a playlist was added, open it (view "playlists", pl: the one before the import)
                if let Some(i) = added {
                    self.nav.view = "playlists".to_string();
                    self.nav.pl = Some(Pl::One(i));
                    self.browser.scroll = 0.0;
                }
            }
            Ok(DialogResult::ExportPlaylist(name, srcs, Some(file))) => {
                self.dialog = None;
                let file_s = file.to_string_lossy().to_string();
                let ok = self.library.export_playlist(&name, &srcs, &file_s);
                crate::log::line(&format!("export playlist: {name:?} -> {file_s} ({})", if ok { "written" } else { "failed" }));
                self.osd = Some((crate::i18n::tr(if ok { "Playlist exported" } else { "Could not write the playlist" }).to_string(), self.now));
            }
            Ok(DialogResult::ExportPlaylist(_, _, None)) => self.dialog = None,
            Ok(DialogResult::PlaylistCoverImage(i, picked)) => {
                self.dialog = None;
                if let Some(path) = picked {
                    let data = crate::library::Library::read_image(&path);
                    if !data.is_empty() {
                        self.library.set_playlist_cover(i, &data);
                        crate::log::line(&format!("playlist cover: {i} set from {path:?}"));
                    }
                }
            }
            Ok(DialogResult::Channels(paths)) => {
                self.dialog = None;
                if self.add_channels.open {
                    // AddChannels.qml's Browse: the chosen file goes into the field, Add still has to be pressed
                    if let Some(p) = paths.first() {
                        self.add_channels.source = p.to_string_lossy().to_string();
                        self.add_channels.focus = 1;
                    }
                } else {
                    for p in paths {
                        let ok = self.channels.add_file(&p);
                        log::line(&format!("channels: {} {} ({} channels)", p.display(), if ok { "added" } else { "not a channel list" }, self.channels.total()));
                    }
                }
            }
            Ok(DialogResult::Folder(folder)) => {
                self.dialog = None;
                if let Some(folder) = folder {
                    if !self.folder_pick_adds_library {
                        // Main.qml:271-278 addSources(srcs, false): the folder's files join the library and nothing
                        // plays, so the line says how many came in
                        log::line(&format!("open folder: {folder:?}"));
                        let before = self.library.items.len();
                        let _ = self.library.add_sources_full(&[folder.clone()], true, false);
                        self.library.save_library();
                        let added = self.library.items.len().saturating_sub(before);
                        let line = crate::i18n::added(added);
                        self.osd = Some((line.clone(), self.now));
                        log::line(&format!("osd: {line}"));
                        return;
                    }
                    log::line(&format!("folder: {folder:?}"));
                    let mut folders: Vec<String> = self.settings.get_str_list("mediaFolders");
                    let text = folder.to_string_lossy().to_string();
                    if !folders.iter().any(|f| f == &text) {
                        folders.push(text);
                        self.settings.set_str_list("mediaFolders", &folders);
                    }
                    self.library.set_folders(folders.into_iter().map(std::path::PathBuf::from).collect());
                    self.library.scan();
                    self.start_probe();
                    // Main.qml:318-321 addFolder(): the folder is kept and the line says so
                    self.osd = Some((crate::i18n::tr("Media folder added").to_string(), self.now));
                    log::line(&format!("osd: {}", crate::i18n::tr("Media folder added")));
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.dialog = None,
        }
    }

    /// Subtitles.qml:83-87 addFile(): a subtitle file joins the track list; `choose` makes it the one that shows
    pub fn add_subs_file(&mut self, path: std::path::PathBuf, choose: bool) {
        // Subtitles.qml:82-84 `if (/\.lrc$/i.test(file)) { if (!useLyricsFile(file)) osd(qsTr("No lyrics found")); return; }`
        // - a lyric file is lyrics, never a subtitle track, and one that cannot be read says so
        if path.extension().map(|e| e.eq_ignore_ascii_case("lrc")).unwrap_or(false) {
            let ok = crate::subtitles::read_lrc(&path).map(|text| crate::subtitles::parse_lrc(&text)).filter(|(_, lines)| !lines.is_empty());
            match ok {
                Some((synced, lines)) => {
                    crate::log::line(&format!("lyrics: {} line(s) from {}", lines.len(), path.display()));
                    self.lyrics = Some((synced, lines));
                    self.lyrics_on = true;
                }
                None => {
                    self.osd = Some((crate::i18n::tr("No lyrics found").to_string(), self.now));
                    crate::log::line(&format!("osd: {}", crate::i18n::tr("No lyrics found")));
                }
            }
            return;
        }
        let label = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.subs_tracks.push((label, path));
        if choose {
            self.select_subs_track((self.subs_tracks.len() - 1) as i32);
        }
    }

    /// Main.qml:94-99 (#176) newWindowEntry() with system.cpp:193-200 `playInNewWindow()`: the files go to a copy of
    /// the program started with `--new-window`, and what this window plays goes on. When the copy cannot start the
    /// file plays here instead, which is what the reference does when the call answers false.
    fn play_in_new_window(&mut self, list: &[String]) {
        let files: Vec<String> = list.iter().take(50).cloned().collect();
        if files.is_empty() {
            return;
        }
        self.sel.clear();
        self.sel_anchor = None;
        let started = std::env::current_exe().ok().map(|exe| {
            let mut c = std::process::Command::new(exe);
            c.arg("--new-window");
            for f in &files {
                c.arg(f);
            }
            c.spawn().is_ok()
        });
        match started {
            Some(true) => crate::log::line(&format!("new window: {} file(s) started", files.len())),
            _ => {
                crate::log::line("new window: could not start a copy, playing here");
                self.play_item(&files[0]);
            }
        }
    }

    /// Subtitles.qml:96-108 select(i): an image-based track is drawn by libVLC itself, and only into pictures
    /// decoded on the processor (#174), so the file opens again there first and the track is set on the player that
    /// reopen made. A bitmap track libVLC does not list cannot be drawn at all, and that is the reference's
    /// "Image-based subtitles are not supported" line.
    pub fn pick_spu_track(&mut self, id: i32) {
        let bitmap = self.player.as_ref().map(|p| p.spu_bitmap_ids().contains(&id)).unwrap_or(false);
        if bitmap {
            let listed = self.player.as_ref().map(|p| p.spu_tracks().iter().any(|(i, _)| *i == id)).unwrap_or(false);
            let label = self
                .player
                .as_ref()
                .and_then(|p| p.spu_tracks().into_iter().find(|(i, _)| *i == id).map(|(_, n)| n))
                .unwrap_or_default();
            if let Some(src) = self.current.clone() {
                if self.hw_on(&src) {
                    self.soft_for = Some(src.clone());
                    self.reopen_current(true);
                    crate::log::line(&format!("subtitles: image-based track {id} ({label}), {src} reopened on the processor"));
                }
            }
            if listed {
                let mut now = -1;
                if let Some(p) = self.player.as_mut() {
                    p.set_spu(id);
                    p.set_spu_delay(self.sub_delay);
                    now = p.spu_track();
                }
                crate::log::line(&format!("subtitles: image-based track {id} set, spu_track() reads {now}"));
                let line = crate::i18n::tr("Subtitles: %1").replace("%1", &label);
                self.osd = Some((line.clone(), self.now));
                crate::log::line(&format!("osd: {line}"));
            } else {
                let line = crate::i18n::tr("Image-based subtitles are not supported").to_string();
                self.osd = Some((line.clone(), self.now));
                crate::log::line(&format!("osd: {line}"));
            }
        } else if let Some(p) = self.player.as_mut() {
            p.set_spu(id);
        }
        // Subtitles.qml:88-95: one track is active at a time - the video's own track leaves no file track showing
        self.select_subs_track(-1);
    }

    /// Subtitles.qml:88-95 select(): -1 is "Subtitles off"; a file track loads its cues
    pub fn select_subs_track(&mut self, i: i32) {
        if i < 0 || self.subs_tracks.get(i as usize).is_none() {
            self.subs_active = -1;
            self.subs.clear();
            self.subs_rx = None;
            return;
        }
        self.subs_active = i;
        let path = self.subs_tracks[i as usize].1.clone();
        self.subs.clear();
        let enc = self.settings.get_str("subEncoding", "auto");
        // Subtitles.qml:106-108: the cues are read off the frame, and the line says so while they are
        self.osd = Some((crate::i18n::tr("Loading subtitles…").to_string(), self.now));
        crate::log::line(&format!("osd: {} ({})", crate::i18n::tr("Loading subtitles…"), path.display()));
        self.subs_rx = Some(crate::subtitles::load_async(path, enc));
    }

    /// Plays a file: one libVLC instance for the app's lifetime, opened as the reference opens it.
    pub fn open_in_player(&mut self, path: &str) {
        self.fit_done = false;
        // Playback.qml playItem(): the list a menu gave is the queue for this file only
        self.queue_list = None;
        // Subtitles.qml setup(): the .srt next to the video loads by itself (Settings → Subtitles → subAuto)
        self.subs.clear();
        self.subs_rx = None;
        self.sub_lang_done = false;
        self.subs_tracks.clear();
        self.subs_active = -1;
        if self.settings.get_bool("subAuto", true) {
            // Subtitles.qml:69-73: every subtitle file next to the video becomes a track, and the first of them shows
            let sib: Vec<std::path::PathBuf> = crate::subtitles::siblings(std::path::Path::new(path))
                .into_iter()
                .filter(|f| !f.extension().map(|e| e.eq_ignore_ascii_case("lrc")).unwrap_or(false))
                .collect();
            let first = sib.len();
            for f in sib {
                self.add_subs_file(f, false);
            }
            if first > 0 {
                self.select_subs_track((self.subs_tracks.len() - first) as i32);
            }
        }
        // Subtitles.qml setup(): a .lrc next to an audio file becomes its lyrics (Settings → Subtitles → lrcAuto),
        // and the lyrics screen shows them when lyricsView is on
        self.lyrics = None;
        self.lyrics_on = false;
        // the file's own kind, not a library row's: a file opened from the command line is a file, and nothing about
        // "is this audio" should depend on whether the library happens to hold it (library.rs:1375 decides the same
        // way when it builds a row, so the two agree)
        let is_audio = crate::library::is_audio(std::path::Path::new(path));
        if is_audio && self.settings.get_bool("lrcAuto", true) {
            if let Some(lrc) = crate::subtitles::sibling_lrc(std::path::Path::new(path)) {
                if let Some(text) = crate::subtitles::read_lrc(&lrc) {
                    let (synced, lines) = crate::subtitles::parse_lrc(&text);
                    crate::log::line(&format!("lyrics: {} line(s), {} from {}", lines.len(), if synced { "synced" } else { "unsynced" }, lrc.display()));
                    self.lyrics_on = self.settings.get_bool("lyricsView", true);
                    self.lyrics = Some((synced, lines));
                }
            }
        }
        // playItem(): the place in the file that is playing is saved before the next one opens
        self.save_position();
        self.show_player();
        self.current = Some(path.to_string());
        // #154: Main.qml:603 reads pb.info.hdr - the probe's answer for this file, when it has one
        self.cur_hdr = self.library.cached_info(std::path::Path::new(path)).map(|i| i.hdr).unwrap_or_default();
        // library.cpp addRecent(): what plays goes to the front of Recent, and a scan never drops it. Playback.qml:68:
        // only while "Remember recently played" is on (PrivacyPage.qml:11), and never for a channel
        if self.settings.get_bool("rememberRecent", true) {
            self.library.add_recent(std::path::Path::new(path));
        }
        self.library.playing = Some(std::path::PathBuf::from(path));
        self.library.save_library();
        self.opened_at = Some(std::time::Instant::now());
        log::line(&format!("open: {path}"));
        // Playback.qml:52-58: the saved place, unless it is the last five seconds of the file; "always" resumes,
        // "never" starts from the beginning, and "ask" starts over and offers the place (the bar is not built yet)
        let saved = match self.library.position(path) {
            Some(pos) if self.settings.get_bool("resume", true) => {
                let dur = self.library.duration_of(std::path::Path::new(path)) as f64 / 1000.0;
                if pos < (if dur > 0.0 { dur } else { 1e9 }) - 5.0 {
                    pos
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        let mode = self.settings.get_str("resumeMode", "always");
        let start_ms = if mode == "always" { (saved * 1000.0) as i64 } else { 0 };
        // Playback.qml:58-60: "ask" starts from the beginning and offers the place in a bar for ten seconds
        self.resume_offer = if mode == "ask" && saved > 0.0 { Some(saved) } else { None };
        self.resume_offer_at = self.now;
        if start_ms > 0 {
            log::line(&format!("resume at {:.0}s", saved));
            self.osd = Some((crate::i18n::tr("Resuming from %1").replace("%1", &crate::library::short_fmt(start_ms)), self.now));
        }
        if let Some(player) = self.player.as_mut() {
            // the length the library knows (ms), which the FFmpeg stream cannot know itself
            let known = self.library.durations.get(std::path::Path::new(path)).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
            let sq = self.stream_q.get(path).copied().unwrap_or(0);
            let soft = self.soft_for.as_deref() == Some(path);
            let mut options = open_options_len(&self.settings, path, known, sq, soft);
            // Engine.qml: `en.extra[src]` becomes the media's own input slave
            if let Some(x) = self.net_extra.get(path) {
                options.push(format!(":input-slave={x}"));
            }
            player.open(path, start_ms, &options);
            // open() leaves the player loading and not playing: the first poll is not a change
            self.last_playing = false;
            self.last_loading = true;
            self.last_state = 0;
            return;
        }
        // #131: libVLC starts on a worker thread, the window shows meanwhile
        self.wanted = Some((path.to_string(), start_ms));
        let (tx, rx) = std::sync::mpsc::channel();
        // Engine.qml:44: the user's own VLC options go to libVLC at the start, so they apply from this start on
        let start_args = extra_args(&self.settings);
        std::thread::spawn(move || {
            let _ = tx.send(VlcPlayer::new_with_args(start_args));
        });
        self.starting = Some(rx);
    }

    /// When libVLC has started, the file that was asked for opens.
    fn poll_start(&mut self) {
        let started = match self.starting.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(player)) => Some(player),
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => Some(None),
            _ => None,
        };
        if let Some(player) = started {
            self.starting = None;
            self.player = player;
            if self.player.is_none() {
                log::line("libVLC: NOT FOUND (set YPLAYER_VLC to the folder holding libvlc.dll)");
                self.wanted = None;
                return;
            }
            if let Some(player) = self.player.as_ref() {
                log::line(&format!("libVLC: {} ready", player.libvlc_version()));
            }
            // Playback.qml binds the bar's volume and the speed to the player: a new instance gets them at once
            if let Some(player) = self.player.as_mut() {
                player.set_volume(self.pb.libvlc_volume());
                log::line(&format!("volume: bar {:.2} x boost {}% = libVLC {}", self.pb.volume, self.pb.gain, self.pb.libvlc_volume()));
                player.set_muted(self.pb.muted);
                player.set_rate(self.pb.rate as f64);
                // Engine.qml on versionChanged: the stored equalizer goes on the new instance too (0.8.107)
                // Engine.qml:24: the surround setting on the instance too
                let _ = player.set_stereo(!self.settings.get_bool("surround", true));
                // Engine.qml:27 applyAll(): `player.setFastSeek(!!Settings.values.fastSeek)`
                let fs = self.settings.get_bool("fastSeek", false);
                player.set_fast_seek(fs);
                self.fast_seek_applied = Some(fs);
                let preset = self.settings.get_str("eqPreset", "flat");
                if self.settings.get_bool("eqOn", false) {
                    if let Some(bands) = crate::ui::settings_window::eq_bands(&preset) {
                        player.set_equalizer(Some(bands));
                    }
                }
            }
            if let Some((path, start_ms)) = self.wanted.take() {
                if let Some(player) = self.player.as_mut() {
                    // Engine.qml:128-129: the same media options as every later open
                    let mut options = crate::ui::main_window::open_options(&self.settings, &path);
                    if let Some(x) = self.net_extra.get(&path) {
                        options.push(format!(":input-slave={x}"));
                    }
                    player.open(&path, start_ms, &options);
                    self.last_playing = false;
                    self.last_loading = true;
                    self.last_state = 0;
                    if !player.error.is_empty() {
                        eprintln!("yPlayer: {}", player.error);
                    }
                }
            }
        }
    }

    /// The page's title, as the folder crumb in the title bar shows it (Main.qml: win.pg.title)
    /// Main.qml `current.name`: the item's own name, or the file's
    /// the playing item is a song (Main.qml:571: picture-in-picture is not offered for one)
    fn current_is_audio(&self) -> bool {
        let cur = self.current.clone().unwrap_or_default();
        let path = std::path::PathBuf::from(&cur);
        // a file the library knows answers with the library's own type
        if let Some(i) = self.library.items.iter().find(|i| i.path == path) {
            return i.kind == crate::library::Kind::Audio;
        }
        // a file opened straight from a dialog or the command line is not in the library yet, so its own name decides -
        // the reference's `current.type === "audio"` is Library::typeOf, which reads the extension (library.cpp)
        crate::library::is_audio(&path)
    }

    /// Main.qml:570-578 togglePip(): open the small window, or put it away remembering where it was
    fn toggle_pip(&mut self, ctx: &egui::Context) {
        // Main.qml:596-599: nothing with a picture in it is playing, so there is no small window to open
        if self.current.is_none() || self.current_is_audio() {
            self.osd = Some((crate::i18n::tr("Picture-in-picture not available").to_string(), self.now));
            log::line(&format!("osd: {}", crate::i18n::tr("Picture-in-picture not available")));
            return;
        }
        if self.pip.open {
            self.close_pip(ctx);
        } else {
            self.pip.open = true;
            self.ctx.request_repaint();
        }
    }

    fn close_pip(&mut self, ctx: &egui::Context) {
        self.pip.open = false;
        if let Some(r) = self.pip.saved() {
            self.settings.set_str("pipRect", &format!("{},{},{},{}", r.min.x.round() as i32, r.min.y.round() as i32, r.width().round() as i32, r.height().round() as i32));
        }
        ctx.send_viewport_cmd_to(pip::id(), egui::ViewportCommand::Close);
    }

    /// PipWindow.qml's window and its controls, every frame it is open. The picture is the frame the main window is
    /// showing: the same texture, so the player is not restarted and the main window keeps playing.
    /// Subtitles.qml:200-215 - what the sync says while it listens, and the delay it finds once it has
    fn subsync_tick(&mut self, ctx: &egui::Context) {
        let Some(job) = self.subsync.as_ref() else { return };
        let pct = job.percent();
        let running = job.running();
        let answer = job.take();
        if let Some(out) = answer {
            self.subsync = None;
            if let Some(e) = out.error {
                self.osd = Some((e, self.now));
                return;
            }
            match out.delay {
                Some(d) => {
                    // Subtitles.qml:203-205: made for another frame rate - the cues are multiplied first
                    if (out.rate - 1.0).abs() > 1e-9 {
                        let r = out.rate;
                        for c in self.subs.iter_mut() {
                            c.s *= r;
                            c.e *= r;
                        }
                    }
                    // Subtitles.qml:206 `sb.delay = d`: the session delay, which is where the subtitles are read
                    // from (Subtitles.qml:232 `t = player.time / 1000 - delay`). The reference does not send it to
                    // libVLC on this path, and neither does this.
                    self.sub_delay = d;
                    let shown = format!("{}{:.2}", if d > 0.0 { "+" } else { "" }, d);
                    self.osd = Some((crate::i18n::tr("Subtitles synced: %1 s").replace("%1", &shown), self.now));
                }
                None => {
                    let key = if out.talk {
                        "These subtitles don't seem to belong to this version of the video"
                    } else {
                        "Couldn't find where the subtitles belong: too little speech here"
                    };
                    self.osd = Some((crate::i18n::tr(key).to_string(), self.now));
                }
            }
            return;
        }
        if running {
            if pct > 0 {
                self.osd = Some((crate::i18n::tr("Syncing subtitles: %1%").replace("%1", &pct.to_string()), self.now));
            }
            ctx.request_repaint();
        }
    }

    fn pip_tick(&mut self, ctx: &egui::Context) {
        // the picture's "Back to this window" button (PlayerView.qml:172): the press is read while the player is
        // borrowed, so it is acted on here, where nothing else is
        if self.pip_back {
            self.pip_back = false;
            self.close_pip(ctx);
            return;
        }
        if !self.pip.open {
            return;
        }
        let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
        let title = if self.current.is_some() && self.settings.get_bool("titleName", true) { self.current_name() } else { crate::i18n::tr("yPlayer").to_string() };
        // PipWindow.qml: `iconColor: "#ffffff"`, `iconSize: 19`
        let col = egui::Color32::WHITE;
        let mut glyphs = [None; pip::G_COUNT];
        glyphs[pip::G_BACK] = self.icons.icon(ctx, "pip", col, 19.0);
        glyphs[pip::G_CLOSE] = self.icons.icon(ctx, "x", col, 19.0);
        glyphs[pip::G_PLAY] = self.icons.icon(ctx, "play", col, 19.0);
        glyphs[pip::G_PAUSE] = self.icons.icon(ctx, "pause", col, 19.0);
        glyphs[pip::G_REPLAY] = self.icons.icon(ctx, "replay", col, 19.0);
        glyphs[pip::G_FORWARD] = self.icons.icon(ctx, "forward", col, 19.0);
        glyphs[pip::G_VOL_MUTE] = self.icons.icon(ctx, "vol_mute", col, 19.0);
        glyphs[pip::G_VOL_HIGH] = self.icons.icon(ctx, "vol_high", col, 19.0);
        glyphs[pip::G_VOL_LOW] = self.icons.icon(ctx, "vol_low", col, 19.0);
        glyphs[pip::G_FULLSCREEN] = self.icons.icon(ctx, "fullscreen", col, 19.0);
        // `pb.curDur()`, `pb.barTime()`, `pb.volume`, `player.muted`, `Settings.values.jump`
        let (dur, time) = match self.player.as_ref() {
            Some(p) => {
                let len = p.length() as f64 / 1000.0;
                let d = if len > 0.0 { len } else { self.library.durations.get(std::path::Path::new(self.current.as_deref().unwrap_or(""))).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0) };
                (d, (p.time() as f64 / 1000.0).max(0.0))
            }
            None => (0.0, 0.0),
        };
        let jump = self.settings.get_str("jump", "10").parse::<f64>().unwrap_or(10.0);
        let accent = self.theme.accent;
        self.pip.set_state(dur, time, self.pb.volume, self.pb.muted, jump, accent);
        // the small window has its own repaint clock: the main window's frames do not reach it, so without this its
        // picture stays on the frame it last drew while the video plays on
        ctx.request_repaint_of(pip::id());
        self.pip.show(ctx, self.texture.as_ref(), playing, &title, glyphs);
        if let Some((x, y, w, h)) = self.pip.take_resize() {
            ctx.send_viewport_cmd_to(pip::id(), egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
            ctx.send_viewport_cmd_to(pip::id(), egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        }
        for cmd in self.pip.take() {
            match cmd {
                pip::Cmd::Back => {
                    self.close_pip(ctx);
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
                }
                pip::Cmd::Close => self.close_pip(ctx),
                pip::Cmd::TogglePlay => self.toggle_play(ctx),
                // PipWindow.qml:108 `ui.pb.seekBar(at(x) * ui.dur)` - a place in the file
                pip::Cmd::Seek(f) => {
                    let t = (f as f64 * dur).max(0.0);
                    self.seek_to(t);
                }
                // PipWindow.qml:110 `ui.pb.jumpBy(±ui.secs, …)`
                pip::Cmd::Jump(d) => self.jump_by(d),
                pip::Cmd::ToggleMute => {
                    self.pb.muted = !self.pb.muted;
                    if let Some(p) = self.player.as_mut() {
                        p.set_muted(self.pb.muted);
                    }
                }
                // PipWindow.qml:118: close, raise the app, show the player, go full screen
                pip::Cmd::Fullscreen => {
                    self.close_pip(ctx);
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
                    self.show_player();
                    if !crate::window_frame::fullscreen(ctx) {
                        crate::window_frame::toggle_fullscreen(ctx);
                    }
                }
            }
        }
    }

    fn current_name(&self) -> String {
        match self.current.as_ref() {
            Some(c) => {
                let path = std::path::PathBuf::from(c);
                self.library
                    .items
                    .iter()
                    .find(|i| i.path == path)
                    .map(|i| i.name.clone())
                    .or_else(|| path.file_name().map(|n| n.to_string_lossy().to_string()))
                    .unwrap_or_else(|| c.clone())
            }
            None => format!("yPlayer {}", env!("CARGO_PKG_VERSION")),
        }
    }

    /// Lib.js page(): `title` is the view's own name, except that an open playlist names the page. One string, so
    /// the title bar, the side panel's head and the crumb cannot disagree.
    fn page_title(&self) -> String {
        if self.nav.view == "playlists" {
            if let Some(pl) = self.nav.pl {
                let name = match pl {
                    Pl::All => crate::i18n::tr("All media").to_string(),
                    Pl::One(i) => self.library.playlists.get(i).map(|p| p.name.clone()).unwrap_or_default(),
                };
                if !name.is_empty() {
                    return name;
                }
            }
        }
        // Lib.js:152 `v === 'music' && c.musicLabel ? tr('Audio') : tr(TITLES[v])`
        if self.nav.view == "music" && self.settings.get_bool("audioLabel", false) {
            return crate::i18n::tr("Audio").to_string();
        }
        crate::i18n::tr(rail::ITEMS.iter().find(|i| i.id == self.nav.view).map(|i| i.label).unwrap_or("Videos")).to_string()
    }

    /// Lib.js page(): `crumbs` - the view, then the open playlist's name, then the search. Each entry carries whether
    /// it can be clicked; the last one is where the person already is (Browser.qml:33-45).
    fn crumbs(&self) -> Vec<(String, bool)> {
        // Lib.js:152 `out.crumbs.push({ label: title, … })` - the page's own title, not the rail row's label (they
        // differ for Music once "Call the music section Audio" is on, where the title is "Audio")
        let title = self.page_title();
        // Browser.qml:33-45: the view's own crumb is clickable whenever the person is deeper than it - an open
        // playlist, a search, or any folder inside it.
        let deeper = self.nav.pl.is_some()
            || !self.browser.query.is_empty()
            || !self.library.folder_chain(&self.nav.view).is_empty();
        let mut out = vec![(title, deeper)];
        // Lib.js:155-163: browsing Videos or Music adds the root (when there is more than one) and every folder under
        // it. This was missing: the crumb stopped at the view's name wherever the folder went
        if (self.nav.view == "videos" || self.nav.view == "music") && self.browser.query.is_empty() {
            let chain = self.library.folder_chain(&self.nav.view);
            for (i, name) in chain.iter().enumerate() {
                let last = i + 1 == chain.len();
                out.push((name.clone(), !last));
            }
        }
        if self.nav.view == "playlists" && self.nav.pl.is_some() {
            out.push((self.page_title(), false));
        }
        if !self.browser.query.is_empty() {
            out.push((crate::i18n::tr("Search: \"{q}\"").replace("{q}", &self.browser.query), false));
        }
        out
    }

    fn title_bar(&mut self, ui: &Ui, full: Rect, top: f32) {
        let theme = self.theme.clone();
        // Main.qml:909-914: in full screen the bar slides out above the window and back in near the top edge
        if top + TITLE_H <= full.top() + 0.5 {
            return;
        }
        let rect = Rect::from_min_size(pos2(full.left(), top), vec2(full.width(), TITLE_H));
        ui.painter().rect_filled(rect, 0.0, theme.bg);
        // the 1px line under it (Theme.edge)
        ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() - 1.0), vec2(rect.width(), 1.0)), 0.0, theme.edge);

        // the title bar moves the window, and a double click maximises it
        let bar = ui.interact(rect, egui::Id::new("titlebar"), Sense::click_and_drag());
        if bar.drag_started() {
            window_frame::start_drag(ui.ctx());
        }
        if bar.double_clicked() {
            window_frame::toggle_maximize(ui.ctx());
        }

        let cy = rect.center().y;
        // Main.qml:909-949: the bar is three clusters — the logo, the menu, the sidebar toggle and the folder on
        // the left; the app's name and version in the middle; the four window buttons on the right. They
        // are handed their slots by layout::Row, so neither end is a hand count and the middle is laid out in
        // exactly the span the two ends leave free.
        // yPlayerRTL: the leading cluster starts from the window's right edge
        let mut left = crate::ui::layout::Dir::leading(rect.left() + 10.0, rect.right() - 10.0, 4.0);

        // the logo: the sail in the accent colour, 18x18
        let logo_slot = left.take(18.0, 18.0, cy);
        // the app's own mark: her icon (the 20 frame in the 18 px slot) once the mark is accepted, the reference's
        // logo until then
        #[cfg(feature = "icon")]
        let logo = self.icons.app_icon(ui.ctx(), 18.0);
        #[cfg(not(feature = "icon"))]
        let logo = self.icons.logo(ui.ctx(), &theme, 18.0);
        icon::draw(ui.painter(), logo, logo_slot);

        // menuBtn: the title menu (Main.qml titleMenu). The menu itself is chunk 4.
        let menu_slot = left.take(28.0, 28.0, cy);
        if icon_button::show(ui, &mut self.icons, &theme, menu_slot, &IconButton::new("menuBtn").on(self.menu_at.is_some()).tip("Menu")) {
            // the menu opens under the button, as the reference's titleMenu does
            self.open_menu(MenuKind::Title, pos2(menu_slot.left(), cy + 18.0));
        }

        // the separator, then the sidebar toggle
        let sep_slot = left.take(1.0, 16.0, cy);
        ui.painter().rect_filled(sep_slot, 0.0, theme.line);
        let side_slot = left.take(28.0, 28.0, cy);
        if icon_button::show(ui, &mut self.icons, &theme, side_slot, &IconButton::new("sideToggle").tip("Sidebar (Q)")) {
            self.side_toggle();
        }
        // where the leading cluster ends; the folder and its title take the next slot of it
        let rtl = crate::i18n::rtl();
        let mut x = left.cursor();

        // the folder: a crumb icon and the page's title (#86, #90). #167/#168: in the player it takes you back to
        // that section, and the click covers the icon too (Main.qml:937-949)
        let crumb = if rtl {
            Rect::from_min_size(pos2(x - 4.0 - 16.0, cy - 8.0), vec2(16.0, 16.0))
        } else {
            Rect::from_min_size(pos2(x + 4.0, cy - 8.0), vec2(16.0, 16.0))
        };
        // Main.qml:938: the folder in the title bar can be turned off (Settings → Interface → titleFolder)
        // Main.qml:938: `visible: !win.compact && win.width >= 640 && Settings.values.titleFolder !== false` - a
        // narrow window has no folder in the title bar at all
        let title_text = if rect.width() >= 640.0 && self.settings.get_bool("titleFolder", true) { self.page_title() } else { String::new() };
        let title_max = if rtl {
            (x - 4.0 - 16.0 - 6.0 - (rect.left() + 4.0 * 44.0 + 24.0)).max(0.0)
        } else {
            (rect.right() - 4.0 * 44.0 - 24.0 - (x + 4.0 + 16.0 + 6.0)).max(0.0)
        };
        // Main.qml:960-984 jobsPill: a conversion that runs, with how far it is; a click brings its dialog back
        if self.convert.job.busy() {
            let done = self.convert.job.progress.clamp(0.0, 1.0);
            let label = format!("Converting · {}%", (done * 100.0).round() as i32);
            let gal = ui.painter().layout_no_wrap(label, crate::controls::t::font(12.0), theme.text);
            let w = 20.0 + 14.0 + 6.0 + gal.size().x;
            let pill_x = if rtl { rect.left() + 4.0 * 44.0 + 8.0 } else { rect.right() - 4.0 * 44.0 - 8.0 - w };
            let pill = Rect::from_min_size(pos2(pill_x, cy - 12.0), vec2(w, 24.0));
            let r = ui.interact(pill, egui::Id::new("jobs-pill"), Sense::click());
            let hovered = r.hovered();
            let clicked = r.clicked();
            let _ = r.on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect_filled(pill, 12.0, if hovered { theme.panel3 } else { theme.panel2 });
            let track = Rect::from_min_size(pos2(pill.left(), pill.bottom() - 2.0), vec2(pill.width(), 2.0));
            ui.painter().rect_filled(crate::ui::layout::fill(track, done), 0.0, theme.accent);
            if let Some(tex) = self.icons.icon(ui.ctx(), "download", theme.accent, 14.0) {
                crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(pill.left() + 10.0, pill.center().y - 7.0), vec2(14.0, 14.0)));
            }
            ui.painter().galley(pos2(pill.left() + 30.0, pill.center().y - gal.size().y / 2.0), gal, theme.text);
            if clicked {
                self.convert.open = true;
            }
        }
        // the folder's own name is the user's text too, so the galley that decides its width is the shaped one
        let galley = ui.painter().layout_no_wrap(crate::shape::shape(&title_text).into_owned(), t::font(FONT_SIZE), theme.muted);
        let galley = if galley.size().x > title_max {
            ui.painter().layout(title_text.clone(), t::font(FONT_SIZE), theme.muted, title_max)
        } else {
            galley
        };
        let folder_area = if rtl {
            Rect::from_min_max(
                pos2(crumb.left() - 6.0 - galley.size().x - 4.0, cy - 12.0),
                pos2(crumb.right() + 24.0, cy + 12.0),
            )
        } else {
            Rect::from_min_max(
                pos2(crumb.left() - 24.0, cy - 12.0),
                pos2(crumb.right() + 6.0 + galley.size().x + 4.0, cy + 12.0),
            )
        };
        let folder_resp = ui.interact(folder_area, egui::Id::new("titleFolder"), if self.in_player { Sense::click() } else { Sense::hover() });
        let hot = self.in_player && folder_resp.hovered();
        // her report, 23 December 2026 («المؤشر يد كل مكان»): this asked for the hand on every frame while the player
        // was open, wherever the pointer was, and because the title bar is drawn after the window's resize edges the
        // hand won the frame there too. Only the crumb that is actually under the pointer gets it.
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if !title_text.is_empty() {
            if let Some(tex) = self.icons.icon(ui.ctx(), "crumbs", theme.muted, 16.0) {
                icon::draw(ui.painter(), tex, crumb);
            }
        }
        let text_x = if rtl { crumb.left() - 6.0 } else { crumb.right() + 6.0 };
        let text_anchor = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        t::t(ui.painter(), pos2(text_x, cy), text_anchor, &title_text, FONT_SIZE, if hot { theme.text } else { theme.muted });
        // the leading cluster ends after the folder's title, so the centre cluster knows where it may start
        x = if rtl { (text_x - galley.size().x).min(x) } else { (text_x + galley.size().x).max(x) };
        let folder_clicked = folder_resp.clicked();
        if self.in_player {
            // Main.qml: the folder's tip is qsTr("Open") and the folder's own title beside it - the title is a path,
            // which stays as it is written and takes the direction of the sentence around it
            if hot {
                crate::controls::tip::show(ui, &theme, folder_area, &format!("{} {title_text}", crate::i18n::tr("Open")));
            } else {
                crate::controls::tip::clear(ui, folder_area);
            }
        }
        if folder_clicked && self.in_player {
            self.show_browser();
        }

        // the centre: the app's name (or the file that plays) and the version, so two builds are told apart. It is laid
        // out inside the span the two ends leave free, not over the whole window: the version goes first when that
        // span is too narrow, and the name is what is left. The design credit is not here - the reference's title bar
        // carries only the name (Main.qml:952-956), and the credit lives in About (AboutPage.qml:45), where it was.
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        // Main.qml:20: the centre carries the playing file's name while something plays (Settings → Interface can
        // keep the app's name instead: titleName), and the app's name otherwise.
        let name = if self.current.is_some() && self.settings.get_bool("titleName", true) { self.current_name() } else { crate::i18n::tr("yPlayer").to_string() };
        // the title bar lays the name out itself, so it shapes it itself: an Arabic file name in the chrome is
        // still an Arabic file name, and this path does not go through t::t
        let name_galley = ui.painter().layout_no_wrap(crate::shape::shape(&name).into_owned(), t::font(FONT_SIZE), theme.text2);
        let ver_galley = ui.painter().layout_no_wrap(version.clone(), t::font(FONT_SIZE), theme.dim);
        let gap = 12.0;
        // the right cluster: four 44px window buttons from the right edge, in the grid's slots, so the centre
        // reads the edge the cluster really has instead of assuming four buttons of 44
        let btn = 44.0;
        // yPlayerRTL: the window's four buttons sit at the left edge, in the same order from it
        let mut right = crate::ui::layout::Dir::trailing(rect.left(), rect.right(), 0.0);
        // Main.qml:991: picture-in-picture is the window buttons' first member, and only while a video plays
        // (`win.inPlayer && current && current.type !== "audio" && Settings.values.titlePip !== false`)
        // yPlayer: the user asked for the picture-in-picture button to leave the title bar. The reference's own
        // switch (Settings → Interface → titlePip) is kept as it is; the menu row (Main.qml:1251/1298) and the I
        // key (Playback.qml:426) still open it.
        let show_pip = false;
        let pip_slot = if show_pip { right.take(btn, TITLE_H, cy) } else { Rect::NOTHING };
        let close_slot = right.take(btn, TITLE_H, cy);
        let fs_slot = right.take(btn, TITLE_H, cy);
        let max_slot = right.take(btn, TITLE_H, cy);
        let min_slot = right.take(btn, TITLE_H, cy);
        let right_start = right.cursor();
        let (span_lo, span_hi) = if x <= right_start { (x + 12.0, right_start - 12.0) } else { (right_start + 12.0, x - 12.0) };
        let span = Rect::from_min_max(pos2(span_lo, rect.top()), pos2(span_hi, rect.bottom()));
        let mut parts: Vec<(std::sync::Arc<egui::Galley>, Color32)> = vec![(name_galley, theme.text2), (ver_galley, theme.dim)];
        while !parts.is_empty() {
            let total: f32 = parts.iter().map(|(g, _)| g.size().x).sum::<f32>() + gap * (parts.len() - 1) as f32;
            if total <= span.width() {
                let mut cx = span.center().x - total / 2.0;
                for (g, col) in &parts {
                    ui.painter().galley(pos2(cx, cy - g.size().y / 2.0), g.clone(), *col);
                    cx += g.size().x + gap;
                }
                break;
            }
            // the version gives way first, then the name
            parts.pop();
        }

        // the window buttons, 44x36: close, full screen, maximise (restore), minimise, each in its slot
        // Main.qml:992-997: each window button is a plain 44x36 Rectangle - `color: hot ? (closeBtn ? "#c42b1c" :
        // Theme.panel2) : "transparent"` - so its hover background is square, with no corner radius at all. It is not
        // an IconButton.qml (`.ibtn`, radius Theme.radius); the port draws these four through the icon button and gave
        // them its rounded hover fill until 0.8.359 (her report, 25 December 2026: «حيد الزوايا المستديرة لزر الغلق»).
        let close_hover = Color32::from_rgb(0xc4, 0x2b, 0x1c);
        if show_pip && icon_button::show(ui, &mut self.icons, &theme, pip_slot, &IconButton::new("pip").tip("Picture-in-picture").radius(0.0)) {
            self.toggle_pip(ui.ctx());
        }
        if icon_button::show(ui, &mut self.icons, &theme, close_slot, &IconButton::new("closeBtn").tip("Close").hover_bg(close_hover).hover_icon(Color32::WHITE).radius(0.0)) {
            window_frame::close(ui.ctx());
        }
        let fullscreen = window_frame::fullscreen(ui.ctx());
        if icon_button::show(ui, &mut self.icons, &theme, fs_slot, &IconButton::new(if fullscreen { "fsExit" } else { "fsBtn2" }).tip(if fullscreen { "Exit full screen (F)" } else { "Full screen (F)" }).radius(0.0)) {
            window_frame::toggle_fullscreen(ui.ctx());
        }
        let maximized = window_frame::maximized(ui.ctx());
        if icon_button::show(ui, &mut self.icons, &theme, max_slot, &IconButton::new(if maximized { "restore" } else { "maxBtn" }).tip(if maximized { "Restore" } else { "Maximize" }).radius(0.0)) {
            window_frame::toggle_maximize(ui.ctx());
        }
        if icon_button::show(ui, &mut self.icons, &theme, min_slot, &IconButton::new("minBtn").tip("Minimize").radius(0.0)) {
            window_frame::minimize(ui.ctx());
        }
    }

    fn body(&mut self, ui: &Ui, full: Rect) {
        let theme = self.theme.clone();
        let fullscreen = window_frame::fullscreen(ui.ctx());
        // Main.qml:1059-1060: the body sits between the title bar and the control bar; in full screen it takes the
        // whole window, and the two bars slide in over it from the edges
        let controls_h = control_bar::height(full.width());
        let body = if fullscreen || self.hide_ui {
            full
        } else {
            Rect::from_min_max(pos2(full.left(), full.top() + TITLE_H), pos2(full.right(), full.bottom() - controls_h))
        };
        if body.height() > 0.0 {
            self.body_content(ui, &theme, body);
            self.mini_player(ui, &theme, body);
        }
        // the control bar: always there, in every view (Main.qml:1292 ControlBar visible: !hideUi && !phone)
        let bar = Rect::from_min_size(pos2(full.left(), full.bottom() - controls_h + self.controls_off), vec2(full.width(), controls_h));
        if !self.hide_ui && bar.bottom() > full.top() + 1.0 {
            let show_queue = self.queue_panel.open && self.in_player;
            // ControlBar.qml:65: `choosable = !!cur && cur.remote && (web || /^https?:\/\/[^?#]*\.m3u8/i)` - the pill's
            // tip (:56) and its click (:65) are the same condition, so it is worked out once here
            let choosable = self
                .current
                .as_ref()
                .map(|c| crate::library::is_remote(c) && is_m3u8(c))
                .unwrap_or(false);
            // SeekBar.qml:17-46, 102-166: the song's bars, and the preview card's frames
            let cur_src = self.current.clone().unwrap_or_default();
            let cur_audio = self
                .library
                .items
                .iter()
                .find(|i| i.path == std::path::PathBuf::from(&cur_src))
                .map_or(false, |i| i.kind == crate::library::Kind::Audio);
            let marks: Vec<(f64, String)> = self
                .library
                .probe_cache
                .get(&cur_src)
                .map(|(_, i)| i.chapters.iter().map(|c| (c.start, c.title.clone())).collect())
                .unwrap_or_default();
            let wave_bars = self.wave.bars(&cur_src).map(|b| b.to_vec());
            let mut seek_extra = crate::ui::seek_bar::Extra {
                cat: &mut self.cat,
                wave: wave_bars.as_deref(),
                preview_on: self.settings.get_bool("seekPreview", false),
                src: &cur_src,
                audio: cur_audio,
                board: &self.board,
                exact: &mut self.exact,
                thumbs: &mut self.thumbs,
                marks: &marks,
                chapters: &marks,
                bookmarks: self.library.bookmarks.get(&cur_src).map(|v| v.as_slice()).unwrap_or(&[]),
                ab: (self.ab_a.map(|v| v as f64 / 1000.0), self.ab_b.map(|v| v as f64 / 1000.0)),
            };
            let out = control_bar::show(ui, &mut self.icons, &theme, bar, self.player.as_mut(), &mut self.pb, &mut self.settings, show_queue, choosable, Some(&mut seek_extra), self.speed_popup.open);
            // ControlBar.qml:130: the volume bar's release (and a click on it) says the new level in the OSD
            if self.pb.vol_osd {
                self.pb.vol_osd = false;
                self.vol_osd();
            }
            if out.toggle_play {
                self.toggle_play(ui.ctx());
            }
            // ControlBar.qml #168 speedB: a click opens the choices, the wheel steps a tenth, a middle or right
            // click sets 1×. `choose()` ignores the click that closed the popup, for 200ms.
            if let Some(d) = out.speed_step {
                self.step_speed(d);
            }
            if out.speed_one {
                self.set_speed(1.0);
            }
            // her decision, 26 December 2026: the speed cell's long press is 2x on, 2x off
            if out.speed_toggle {
                let two = (self.pb.rate - 2.0).abs() < 0.0005;
                self.set_speed(if two { 1.0 } else { 2.0 });
            }
            if out.speed_open {
                if self.speed_popup.open {
                    // `choose()`: a second click on the button closes the choices it opened
                    self.speed_popup.open = false;
                    self.speed_popup.closed_at = self.now;
                } else if self.now - self.speed_popup.closed_at > 0.2 {
                    self.speed_popup.open = true;
                    self.speed_popup.opened_at = self.now;
                }
            }
            if let Some(at) = out.speed_at {
                self.speed_at = Some(at);
            }
            // ControlBar.qml: the buttons of the panels (audio and subtitles open the quick panel on their tab)
            if out.audio {
                self.quick.toggle(Some("audio"));
                // Main.qml toggleQueue: the quick panel and the queue are not open together
                if self.quick.open {
                    self.queue_panel.open = false;
                }
            }
            if out.subtitles {
                self.quick.toggle(Some("subs"));
                if self.quick.open {
                    self.queue_panel.open = false;
                }
            }
            if out.quality {
                // ControlBar.qml:63-83 openMenu(): `choosable = !!cur && cur.remote && (web || /^https?:\/\/[^?#]*\.m3u8/i)`
                // (the port has no yt-dlp web links, so the m3u8 test is the whole condition here), and a badge that is
                // not choosable says the picture's size instead of opening anything.
                let (vw, vh) = self.player.as_ref().map(|p| p.video_size()).unwrap_or((0, 0));
                let src = self.current.clone().unwrap_or_default();
                // ControlBar.qml:67 `&& !Settings.values.audioOnly`: with the picture left out the pill says nothing
                let choosable = crate::library::is_remote(&src) && is_m3u8(&src) && !self.settings.get_bool("audioOnly", false);
                if !choosable {
                    self.osd = Some((crate::i18n::tr("Video: %1 × %2").replace("%1", &vw.to_string()).replace("%2", &vh.to_string()), self.now));
                } else if let Some(hs) = self.quality_list.get(&src).cloned() {
                    // read before: the menu opens at once (Engine.qml:71 `qualityList[src] !== undefined`)
                    self.quality_at = out.quality_at;
                    self.open_quality_menu(&src, hs);
                } else {
                    // Engine.qml:69-79: the master playlist is read once, then the menu opens with what it listed
                    self.quality_at = out.quality_at;
                    self.quality_rx = Some(read_qualities(src));
                }
            }
            if out.settings {
                // ControlBar.qml setBtn: root.ctl.quick.toggle() - the quick panel, on the tab it last had
                self.quick.toggle(None);
                if self.quick.open {
                    self.queue_panel.open = false;
                }
            }
            if out.queue {
                if !self.in_player {
                    self.in_player = true;
                }
                self.queue_panel.open = !self.queue_panel.open;
                if self.queue_panel.open {
                    self.quick.open = false;
                }
            }
            if let Some(skip) = out.prev {
                // ControlBar.qml:24: in skip mode the button moves seconds, otherwise it steps back a file
                if skip > 0.0 {
                    self.jump_by(-(skip as f64));
                } else {
                    self.step(-1, false);
                }
            }
            if let Some(skip) = out.next {
                if skip > 0.0 {
                    self.jump_by(skip as f64);
                } else {
                    self.step(1, false);
                }
            }
            if out.library {
                self.in_player = !self.in_player;
            }
        }
    }

    /// Main.qml:1114-1118: MiniPlayer visible: !inPlayer && current && Settings.miniPlayer !== false && !phone
    fn mini_player(&mut self, ui: &Ui, theme: &Theme, body: Rect) {
        let Some(src) = self.current.clone() else { return };
        if self.in_player || !self.settings.get_bool("miniPlayer", true) {
            return;
        }
        // the picture keeps coming while the card is on screen (the reference's own video sink)
        let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
        if playing {
            let frame = self.player.as_mut().and_then(|p| p.frame());
            if let Some(frame) = frame {
                self.set_frame_texture(ui.ctx(), frame);
            }
        }
        let (time, length) = match self.player.as_ref() {
            Some(p) => (p.time() as f64 / 1000.0, p.length() as f64 / 1000.0),
            None => (0.0, 0.0),
        };
        let item = self.library.items.iter().find(|i| i.path == std::path::PathBuf::from(&src)).cloned();
        let name = item.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| {
            std::path::Path::new(&src).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        });
        let audio = item.as_ref().map(|i| i.kind == crate::library::Kind::Audio).unwrap_or(false);
        let cover = item.as_ref().and_then(|i| i.thumb.clone());
        let out = crate::ui::mini_player::show(
            ui,
            &mut self.icons,
            theme,
            body,
            &name,
            playing,
            time,
            length,
            audio,
            cover,
            self.texture.as_ref(),
            &mut self.thumbs,
            &mut self.cat,
        );
        if out.back_to_player {
            self.show_player();
        }
        if out.toggle_play {
            self.toggle_play(ui.ctx());
        }
        if out.close {
            self.stop_playback();
        }
    }

    /// The newest picture from libVLC, into the texture the cards and the stage draw.
    fn set_frame_texture(&mut self, ctx: &egui::Context, frame: crate::vlc_player::Frame) {
        // the picture arrives already converted (src/vlc_player.rs `display()`): the UI thread only hands it to the
        // texture, so nothing per pixel happens here any more
        let (w, h) = (frame.width as usize, frame.height as usize);
        let image = egui::ColorImage::new([w, h], frame.pixels);
        match &mut self.texture {
            Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
            None => self.texture = Some(ctx.load_texture("video", image, egui::TextureOptions::LINEAR)),
        }
    }

    /// Main.qml:1176-1181: "Continue from 12:34?" with Resume and a close mark, for ten seconds.
    /// Returns Some(true) when Resume was clicked, Some(false) for the close mark.
    fn resume_bar(&mut self, ui: &Ui, theme: &Theme, rect: Rect) -> Option<bool> {
        let at = self.resume_offer?;
        if self.now - self.resume_offer_at > 10.0 {
            self.resume_offer = None;
            return None;
        }
        let label = format!("Continue from {}?", crate::library::short_fmt((at * 1000.0) as i64));
        let galley = ui.painter().layout_no_wrap(label, t::font(13.0), Color32::WHITE);
        let resume_w = 78.0;
        let w = galley.size().x + 24.0 + resume_w + 30.0;
        let h = 44.0;
        let bar = Rect::from_min_size(pos2(rect.center().x - w / 2.0, rect.top() + 16.0), vec2(w, h));
        ui.painter().rect_filled(bar, 22.0, Color32::from_black_alpha(0xe6));
        ui.painter().galley(pos2(bar.left() + 12.0, bar.center().y - galley.size().y / 2.0), galley.clone(), Color32::WHITE);
        let button = Rect::from_min_size(pos2(bar.left() + 12.0 + galley.size().x + 10.0, bar.center().y - 13.0), vec2(resume_w, 26.0));
        let resp = ui.interact(button, egui::Id::new("resumeBtn"), Sense::click());
        ui.painter().rect_filled(button, 5.0, if resp.hovered() { theme.accent2() } else { theme.accent });
        t::t(ui.painter(), button.center(), Align2::CENTER_CENTER, crate::i18n::tr("Resume"), 12.0, theme.accent_text);
        let resume = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let close = Rect::from_center_size(pos2(button.right() + 20.0, bar.center().y), vec2(24.0, 24.0));
        let xr = ui.interact(close, egui::Id::new("resumeClose"), Sense::click());
        t::t(ui.painter(), close.center(), Align2::CENTER_CENTER, "×", 15.0, if xr.hovered() { theme.text } else { theme.muted });
        let closed = xr.clicked();
        let _ = xr.on_hover_cursor(egui::CursorIcon::PointingHand);
        if resume {
            Some(true)
        } else if closed {
            Some(false)
        } else {
            None
        }
    }

    /// Main.qml:431 focusVideo: while a file plays the rail and the library panel step aside
    /// (Settings → Interface → autoHideSide, on by default), unless they were brought back by hand.
    fn focus_video(&self) -> bool {
        self.settings.get_bool("autoHideSide", true) && self.in_player && self.current.is_some() && !self.side_override
    }

    /// Main.qml:1024-1029 sideToggle()
    fn side_toggle(&mut self) {
        if self.focus_video() {
            self.side_override = true;
            return;
        }
        if self.side_override && self.in_player {
            self.side_override = false;
            return;
        }
        self.side_hidden = !self.side_hidden;
        self.settings.set_bool("sideHidden", self.side_hidden);
    }

/// One width of an animation: `cur` steps towards `target` over `secs`, linearly, from wherever it was when the
/// target last changed. Returns the width to lay out with, and whether it is still moving.
fn anim_step(cur: &mut f32, from: &mut f32, to: &mut f32, t0: &mut f64, target: f32, secs: f64, now: f64) -> (f32, bool) {
    if (target - *to).abs() > 0.01 {
        // the target moved: the animation starts again from where the width is now
        *from = *cur;
        *to = target;
        *t0 = now;
    }
    let t = if secs > 0.0 { ((now - *t0) / secs).clamp(0.0, 1.0) as f32 } else { 1.0 };
    *cur = *from + (*to - *from) * t;
    // a temporary trace of the animation, so a frame is not the only proof: one line per frame while it moves
    if std::env::var("YPLAYER_ANIM_LOG").is_ok() && t < 1.0 {
        crate::log::line(&format!("anim: t={t:.3} w={:.1} from={:.1} to={:.1}", *cur, *from, *to));
    }
    (*cur, t < 1.0)
}

    /// What is inside the body: the rail, the side panel and the view (library or player).
    fn body_content(&mut self, ui: &Ui, theme: &Theme, body: Rect) {
        if let Some(t) = self.lyric_seek.take() {
            self.seek_to(t);
        }
        // body.bare: in full screen while playing, and while a file plays with autoHideSide on
        let bare = (crate::window_frame::fullscreen(&self.ctx) && self.in_player) || self.hide_ui || self.focus_video();
        // Rail.qml:12: "Sidebar with labels" widens the rail to 200 and the library panel hides while it is expanded
        // (Main.qml:1082 `|| Settings.values.navExpanded` in the SidePanel's width)
        let expanded = !bare && self.settings.get_bool("navExpanded", false);
        // Rail.qml:17: the rail's width is a NumberAnimation of 180ms on QML's default easing, linear; Main.qml:1083
        // does the same for the side panel over 200ms. `animate` steps both towards their target and asks for the
        // next frame while they move, and every rect below is taken from the stepped width, so the views contract
        // and expand inside the animation rather than jumping at its end.
        let now = ui.ctx().input(|i| i.time);
        let rail_target = if bare { 0.0 } else if expanded { rail::WIDTH_EXPANDED } else { rail::WIDTH };
        let (rail_w, rail_moving) = Self::anim_step(&mut self.rail_w, &mut self.rail_from, &mut self.rail_to, &mut self.rail_t0, rail_target, 0.180, now);
        let side_target = if !bare && !self.in_player && !self.side_hidden && self.nav.view != "tv" && !expanded { side_panel::WIDTH } else { 0.0 };
        let (side_w, side_moving) = Self::anim_step(&mut self.side_w, &mut self.side_from, &mut self.side_to, &mut self.side_t0, side_target, 0.200, now);
        if rail_moving || side_moving {
            ui.ctx().request_repaint();
        }
        // yPlayerRTL: the rail sits on the window's right edge instead of its left
        let rail_rect = if crate::i18n::rtl() {
            Rect::from_min_size(pos2(body.right() - rail_w, body.top()), vec2(rail_w, body.height()))
        } else {
            Rect::from_min_size(body.min, vec2(rail_w, body.height()))
        };
        if !bare {
            let audio_label = self.settings.get_bool("audioLabel", false);
            if let Some((id, row)) = rail::show(ui, &mut self.icons, theme, rail_rect, &self.nav.view, expanded, audio_label) {
            if id == "add" {
                // Rail.qml:62-65: "Add item" opens the media menu at the row's leading edge - its right in a
                // left-to-right window and its left in an Arabic one, where the rail is on the right
                let at = if crate::i18n::rtl() {
                    pos2(row.left() - 4.0, row.top())
                } else {
                    pos2(row.right() + 4.0, row.top())
                };
                self.open_menu(MenuKind::Media, at);
                } else if id != self.nav.view {
                    self.back.push(self.nav.view.clone());
                    self.fwd.clear();
                    self.nav.view = id.to_string();
                    self.nav.side_mode = "view".to_string();
                }
                if id == "playlists" {
                    // the rail's Playlists row always lands on the list of playlists, not on the one last opened
                    self.nav.pl = None;
                }
            }
        }
        // the side panel (250px) and the main area: the library, or the player
        // Main.qml:1080: the TV channels bring their own column, so the library panel is not drawn beside them
        let show_side = !bare && !self.in_player && !self.side_hidden && self.nav.view != "tv" && !expanded;
        // yPlayerRTL: with the rail on the right edge the side panel and the main area grow from the left one, so
        // both are measured from the rail's other side instead of its right
        let (side, mut main) = if crate::i18n::rtl() {
            // Her call (0.8.280): the library panel stays on the RIGHT, beside the rail, as it was before 0.8.275
            // moved it. The rail is on the right edge in Arabic, so the panel sits at its left and the grid at the
            // panel's left; only the Quickpanel docks to the left edge.
            (
                Rect::from_min_size(pos2(rail_rect.left() - side_w, body.top()), vec2(side_w, body.height())),
                Rect::from_min_max(pos2(body.left(), body.top()), pos2(rail_rect.left() - side_w, body.bottom())),
            )
        } else {
            (
                Rect::from_min_size(pos2(rail_rect.right(), body.top()), vec2(side_w, body.height())),
                Rect::from_min_max(pos2(rail_rect.right() + side_w, body.top()), body.max),
            )
        };
        // Main.qml:1113 (#110): with "Queue beside the video" the player moves aside for the queue, 24 between them;
        // off (and always in fullscreen) the queue lies over the video
        if self.in_player && self.queue_panel.open && !window_frame::fullscreen(ui.ctx()) && self.settings.get_bool("queueBeside", false) {
            main = Rect::from_min_max(main.min, pos2(main.right() - crate::ui::queue_panel::WIDTH - 24.0, main.bottom()));
        }

        // SidePanel.qml marks the row whose src is ctl.current, and Playback.qml's stop() sets ctl.current = null.
        // Taking it from the player's own source left the last-played file marked after a stop.
        let playing: Option<std::path::PathBuf> = self.current.clone().map(std::path::PathBuf::from);
        // Lib.js side(): the playlists page always shows the same rows - the two actions, "All media", then the
        // playlists - whatever playlist is open, under the page's own title and the playlists' count. Every other
        // page shows its entries.
        let query = self.browser.query.clone();
        let (title, count) = if self.nav.view == "playlists" {
            (self.page_title(), self.library.playlists.len())
        } else {
            (self.page_title(), 0)
        };
        // (copied out of the library: the drawing below also opens files, which needs the library free)
        // Lib.js:135: the Playlists view with one open lists that playlist's sources, in the playlist's order;
        // "All media" is the whole library in the view's own sort
        let items: Vec<crate::library::Item> = match (self.nav.view.as_str(), self.nav.pl) {
            ("playlists", Some(Pl::One(i))) => {
                let srcs = self.library.playlists.get(i).map(|p| p.srcs.clone()).unwrap_or_default();
                srcs.iter().filter_map(|s| self.library.items.iter().find(|it| it.path.to_string_lossy() == *s).cloned()).collect()
            }
            ("playlists", Some(Pl::All)) => self.library.view("videos", &query),
            _ => self.library.view(&self.nav.view, &query),
        };
        let playlists_snapshot: Vec<(String, String)> = self.library.playlists.iter().map(|p| (p.name.clone(), p.cover.clone())).collect();
        let count = if self.nav.view == "playlists" { count } else { items.len() };
        let open_playlist = match self.nav.pl {
            Some(Pl::All) => Some(None),
            Some(Pl::One(i)) => Some(Some(i)),
            None => None,
        };
        // Main.qml:41 `sideMode: "view" // or "queue"` and :54 `Lib.side(..., nav.sideMode === "queue" ? pb.queue() : null)`:
        // in queue mode the panel lists what plays next instead of the view's entries, under its own title and count.
        let queue_snapshot: Vec<crate::library::Item> = if self.nav.side_mode == "queue" { self.queue() } else { Vec::new() };
        let (title, count) = if self.nav.side_mode == "queue" {
            (crate::i18n::tr("Queue").to_string(), queue_snapshot.len())
        } else {
            (title, count)
        };
        let side_rows: Vec<side_panel::Row> = if self.nav.side_mode == "queue" {
            queue_snapshot.iter().map(side_panel::Row::Item).collect()
        } else if self.nav.view == "playlists" {
            let mut v = vec![
                side_panel::Row::Action { act: "newpl", icon: "plus", name: "Create playlist" },
                side_panel::Row::Action { act: "importpl", icon: "download", name: "Import playlist…" },
                side_panel::Row::Playlist { index: None, name: "All media".to_string(), cover: String::new() },
            ];
            for (i, (name, cover)) in playlists_snapshot.iter().enumerate() {
                v.push(side_panel::Row::Playlist { index: Some(i), name: name.clone(), cover: cover.clone() });
            }
            v
        } else {
            items.iter().map(side_panel::Row::Item).collect()
        };
        let rows: Vec<&crate::library::Item> = items.iter().collect();
        if show_side {
            let side_out = side_panel::show(ui, &mut self.icons, theme, side, &title, &side_rows, count, open_playlist, playing.as_deref(), self.browser.sorted_desc, &mut self.side_scroll, &mut self.thumbs, self.settings.scroll_factor());
            if let Some(hit) = side_out.hit {
                match hit {
                    side_panel::Hit::Folder(folder) => self.open_dir(&folder),
                    side_panel::Hit::Play(path) => self.play_item(&path.to_string_lossy()),
                    // entryClicked: a playlist row opens that playlist, an action row does what it says
                    side_panel::Hit::Playlist(index) => {
                        self.back.push(self.nav.view.clone());
                        self.fwd.clear();
                        self.nav.view = "playlists".to_string();
                        self.nav.pl = Some(match index {
                            Some(i) => Pl::One(i),
                            None => Pl::All,
                        });
                        self.browser.scroll = 0.0;
                    }
                    side_panel::Hit::Action(act) => match act {
                        "newpl" => {
                            self.new_playlist = crate::ui::new_playlist::NewPlaylist { open: true, ..Default::default() };
                        }
                        _ => {
                            // importpl: the same file dialog the card opens (Main.qml:295 importDlg.open())
                            self.ask_import_playlist();
                        }
                    },
                }
            }
            if let Some((index, at)) = side_out.playlist_menu {
                self.open_menu(MenuKind::Playlist, at);
                self.menu_playlist = Some(index);
            }
            if let Some((path, at)) = side_out.entry_menu {
                // Main.qml:212 entryMenu(item): the row's own menu at the pointer
                self.entry_watched = self.library.watched.contains(&path.to_string_lossy().to_string());
                self.entry_target = Some(path);
                self.open_menu(MenuKind::Entry, at);
            }
            if side_out.back {
                self.go_back();
            }
            if side_out.sort {
                self.toggle_sort();
            }
            if let Some(at) = side_out.menu_at {
                self.open_menu(MenuKind::Side, at);
            }
        }
        if self.in_player && self.player.is_none() {
            static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::line("view: in_player with no libVLC yet - the player view waits");
            }
        }
        if self.in_player {
            if let Some(player) = self.player.as_mut() {
                let mut right_click = None;
                // PlayerView.qml:219-227: the song's cover in the middle of the idle player, for audio with a cover
                let idle_art: Option<String> = if self.lyrics_on {
                    None
                } else {
                    self.current
                        .as_ref()
                        .and_then(|s| self.library.items.iter().find(|i| i.path == std::path::PathBuf::from(s)))
                        .filter(|i| i.kind == crate::library::Kind::Audio)
                        .and_then(|i| i.thumb.clone())
                };
                let cover_pct = self.settings.get_str("coverSize", "40").parse::<f32>().unwrap_or(40.0);
                // PlayerView.qml `abColors`: the cover's two colours, for the gradient background (library.cpp:691)
                let ab_colors = if self.settings.get_str("audioBg", "blur") == "gradient" {
                    match idle_art.as_deref() {
                        Some(art) => {
                            let stale = self.ab_colors.as_ref().map_or(true, |(p, _, _)| p != std::path::Path::new(art));
                            if stale {
                                self.ab_colors = crate::ui::thumbs::cover_colors(art).map(|(a, b)| (std::path::PathBuf::from(art), a, b));
                            }
                            self.ab_colors.as_ref().map(|(_, a, b)| (*a, *b))
                        }
                        None => None,
                    }
                } else {
                    None
                };
                let is_audio = self
                    .current
                    .as_ref()
                    .and_then(|s| self.library.items.iter().find(|i| i.path == std::path::PathBuf::from(s)))
                    .map_or(false, |i| i.kind == crate::library::Kind::Audio);
                let fresh = player_view::show(ui, player, &mut self.texture, theme, main, &mut self.icons, &mut self.pb.volume, &mut self.pb.muted, &mut self.stage, &self.settings, &self.subs, self.sub_delay, self.sub_speed, self.sub_dur, &mut right_click, &mut self.pending_action, &self.cur_hdr, idle_art.as_deref(), cover_pct, &mut self.thumbs, is_audio, self.lyrics_on, ab_colors, &mut self.quick.open, self.pip.open, &mut self.pip_back, self.quick_rect, self.pb.fast, self.pb.rate as f64, self.stalled, &mut self.cat, self.opened_at.is_some(), &self.live_text);
                // PlayerView.qml:176-188 (#rec): the badge while a recording runs - 12 in from the view's top-left
                // corner, 24 high, radius 12, #bb000000, a 9px dot in #e5393a that blinks 1 / 0.2 every 500 ms, and
                // "REC mm:ss" in 12px white with tabular figures. Drawn here rather than inside the view so the view's
                // own arguments stay as they are.
                if let Some(started) = self.rec_started {
                    let secs = (self.now - started).max(0.0) as u64;
                    let label = format!("{} {:02}:{:02}", crate::i18n::tr("REC"), secs / 60, secs % 60);
                    let px = 12.0;
                    let w = crate::ui::layout::measure(ui, &label, px) + 9.0 + 6.0 + 18.0;
                    let plate = egui::Rect::from_min_size(main.min + egui::vec2(12.0, 12.0), egui::vec2(w, 24.0));
                    ui.painter().rect_filled(plate, 12.0, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 187));
                    let dot = egui::Rect::from_center_size(
                        egui::pos2(plate.left() + 9.0 + 4.5, plate.center().y),
                        egui::vec2(9.0, 9.0),
                    );
                    let blink = if (self.now * 2.0) as u64 % 2 == 0 { 1.0 } else { 0.2 };
                    ui.painter().circle_filled(dot.center(), 4.5, egui::Color32::from_rgba_unmultiplied(0xe5, 0x39, 0x3a, (blink * 255.0) as u8));
                    crate::controls::t::t(ui.painter(), egui::pos2(dot.right() + 6.0, plate.center().y), egui::Align2::LEFT_CENTER, &label, px, egui::Color32::WHITE);
                }
                if let Some(at) = right_click {
                    crate::log::line(&format!("menu: right click on the picture, speed {}x", self.pb.rate));
                    self.menu_at = Some(at);
                    // the player is borrowed here, so the opener cannot be called; with one kind field there is
                    // nothing left for a direct write to get wrong
                    self.menu_kind = MenuKind::Player;
                    self.menu_sub = None;
                }
                // player/LyricsView.qml (#lyrics): the song's lines over its blurred cover, the current line bright
                // and in the middle, a click on a line jumping there. Y goes back to the cover.
                // vlcplayer.cpp:481-484 setKnownLength(): the FFmpeg stream has no length, so the library's goes to it
                if let Some(ms) = self.current.as_ref().and_then(|s| self.library.durations.get(std::path::Path::new(s))) {
                    player.set_known_length(*ms as f64 / 1000.0);
                }
                let at = player.time() as f64 / 1000.0;
                // LyricsView.qml: the corner switch (#lyrSwitch) is drawn whenever the song has lyrics and
                // Settings → Subtitles → lyrics view is on (`canLyrics`); the lines themselves only with lyricsOn.
                if self.lyrics.is_some() && self.settings.get_bool("lyricsView", true) {
                    let cover = self
                        .current
                        .as_ref()
                        .and_then(|s| self.library.items.iter().find(|i| i.path == std::path::PathBuf::from(s)).and_then(|i| i.thumb.clone()));
                    let pct = self.settings.get_str("lyricsSize", "100").parse::<f32>().unwrap_or(100.0);
                    let out = crate::ui::lyrics_view::show(ui, theme, main, self.lyrics.as_ref(), cover.as_deref(), &mut self.thumbs, &mut self.icons, pct, at, self.lyrics_on);
                    if let Some(t) = out.seek {
                        self.lyric_seek = Some(t);
                    }
                    if out.toggle {
                        self.lyrics_on = !self.lyrics_on;
                        log::line(&format!("lyrics: screen {}", if self.lyrics_on { "on" } else { "off" }));
                    }
                }
                // PlayerView.qml:293-294: the 450 ms hold on the picture, and its release. Applied after the
                // player borrow ends, below.
                if fresh {
                    if let Some(at) = self.opened_at.take() {
                        log::line(&format!("first picture after {} ms ({})", at.elapsed().as_millis(), player.source));
                    }
                }
                let taken = self.resume_bar(ui, theme, main);
                if taken == Some(true) {
                    if let Some(t) = self.resume_offer.take() {
                        self.seek_to(t);
                        self.osd = Some((crate::i18n::tr("Resuming from %1").replace("%1", &crate::library::short_fmt((t * 1000.0) as i64)), self.now));
                    }
                } else if taken == Some(false) {
                    self.resume_offer = None;
                }
                return;
            }
        }
        // ChannelsView.qml: the TV channels, over the whole body (Main.qml:1100-1108)
        if self.nav.view == "tv" && !self.in_player {
            let playing = self.current.clone();
            let out = channels_view::show(
                ui,
                &mut self.icons,
                theme,
                main,
                &self.channels,
                playing.as_deref(),
                !self.back.is_empty(),
                !self.fwd.is_empty(),
                self.settings.get_bool("tvLogos", true),
                &mut self.channels_scroll,
                &mut self.channels_ui,
                self.settings.scroll_factor(),
            );
            self.pick_rect = out.pick;
            self.pick_choices = out.choices;
            if let Some((url, at)) = out.channel_menu {
                // ChannelsView.qml: `root.channelMenu(row, p.x, p.y)` — the menu opens where the pointer was
                self.channel_url = url;
                self.open_menu(MenuKind::Channel, at);
            }
            if let Some(btn) = out.more {
                // ChannelsView.qml: `const p = more.mapToItem(null, more.width, more.height); root.moreMenu(p.x - 260, p.y + 4)`
                self.open_menu(MenuKind::Channels, pos2(btn.right() + 4.0, btn.bottom() + 4.0));
            }
            if self.channels.query != self.channels_ui.search {
                self.channels.query = self.channels_ui.search.clone();
                self.channels_scroll = 0.0;
            }
            if let Some(id) = out.list {
                // Channels.cpp:249 setList(): a list that was never read or is a day old is read again
                self.channels.set_list(id);
                self.channels_scroll = 0.0;
            }
            if let Some(g) = out.group {
                self.channels.group = g;
                self.channels_scroll = 0.0;
            }
            if let Some(url) = out.favourite {
                self.channels.toggle_favourite(&url);
            }
            if let Some(url) = out.play {
                self.open_in_player(&url);
            }
            if out.try_again {
                let id = self.channels.list.clone();
                let ok = self.channels.refresh();
                crate::log::line(&format!("channels: list {id} read again: {ok}"));
            }
            if out.add_list {
                // ChannelsView.qml:30/79/203 addList(): the reference opens dialogs/AddChannels.qml itself - a link
                // field with a Browse button beside it, and an optional name. The port used to go straight to a file
                // picker here, which skipped the dialog the reference puts in front of it.
                self.add_channels.open_now();
            }
            if out.open_extensions {
                // ChannelsView.qml:204 "Open Extensions": the same page the list's own menu opens
                self.settings_window.open = true;
                self.settings_window.page = "extensions";
                self.settings_window.query.clear();
                self.settings_window.st.scroll = 0.0;
            }
            if out.back {
                self.go_back();
            }
            if out.forward {
                if let Some(next) = self.fwd.pop() {
                    self.back.push(self.nav.view.clone());
                    self.nav.view = next;
                }
            }
            return;
        }
        // Lib.js home(): "Continue watching" and "Recently added" instead of the plain grid
        if self.nav.view == "home" && self.browser.query.is_empty() && !rows.is_empty() {
            let out = home::show(
                ui,
                &mut self.icons,
                theme,
                main,
                &rows,
                &self.library.positions,
                &self.library.watched,
                &self.library.durations,
                &mut self.thumbs,
            );
            if let Some(path) = out.clicked {
                self.play_item(&path.to_string_lossy());
            }
            // a right click on a Home card opens the item's own menu there, through the same path the library's cards
            // take - not a second menu of Home's own (Main.qml:212 entryMenu)
            if let Some((path, at)) = out.menu {
                self.open_menu(MenuKind::EntryCard, at);
                self.entry_watched = self.library.watched.contains(&path.to_string_lossy().to_string());
                self.entry_target = Some(path);
            }
            return;
        }
        // Main.qml:128 `selectedItems: vis.filter(...)`: the order the grid shows, kept for Shift ranges and Play
        self.vis_order = rows.iter().map(|i| i.path.to_string_lossy().to_string()).collect();
        let sel_now = self.sel.clone();
        // Browser.qml:184: the bar's buttons are the bulk actions, in the menu's order, without its separator
        let sel_btns: Vec<(String, &'static str, bool)> = if sel_now.is_empty() {
            Vec::new()
        } else {
            menu::sel_actions(
                sel_now.len(),
                self.open_playlist_index().is_some(),
                sel_now.iter().any(|s| self.library.has_own_name(s)),
            )
                .into_iter()
                .filter(|i| !i.sep && !i.header)
                .map(|i| (i.label.clone(), i.icon, i.danger))
                .collect()
        };
        // Lib.js page(): the chain the crumb draws, and the same subject the title bar and the side head read
        let crumbs = self.crumbs();
        let outcome = browser::show(
            ui,
            &mut self.icons,
            theme,
            main,
            &crumbs,
            &rows,
            playing.as_deref(),
            &self.library.durations,
            &self.library.positions,
            &mut self.browser,
            !self.back.is_empty(),
            !self.fwd.is_empty(),
            &mut self.thumbs,
            &self.nav.view,
            &self.library.watched,
            // app/src/settings.js:10 - dimWatched is on by default in the reference
            self.settings.get_bool("dimWatched", true),
            &sel_now,
            &sel_btns,
            &self.library.playlists,
            self.nav.pl.is_some(),
            self.settings.scroll_factor(),
        );
        // Browser.qml: the grid / list toggle keeps its choice like the other view settings (Main.qml:187)
        if self.browser.list != self.settings.get_bool("browserList", false) {
            self.settings.set_bool("browserList", self.browser.list);
            self.settings.save();
        }
        // Card.qml:121-123 (#168): "Show details when pointing at a file" - the label waits 800ms on the card
        self.card_hover = match outcome.hover_card.clone() {
            Some((path, rect)) => match self.card_hover.take() {
                Some((p, since, _)) if p == path => Some((p, since, rect)),
                _ => Some((path, self.now, rect)),
            },
            None => None,
        };
        if outcome.new_playlist {
            self.new_playlist = crate::ui::new_playlist::NewPlaylist { open: true, ..Default::default() };
        }
        // Browser.qml:184-193: the selection bar's own buttons
        if outcome.sel_all {
            for s in self.vis_order.clone() {
                self.sel.insert(s);
            }
        }
        if outcome.sel_clear {
            self.sel.clear();
            self.sel_anchor = None;
        }
        if let Some(i) = outcome.sel_action {
            // the bar lists the bulk actions in the menu's order: Play, Add to a playlist, Mark as watched, Remove
            let act = match i {
                0 => Some(menu::Action::SelPlay),
                1 => Some(menu::Action::SelAddToPlaylist),
                2 => Some(menu::Action::SelToggleWatched),
                3 => Some(menu::Action::SelRemove),
                _ => None,
            };
            if let Some(act) = act {
                self.run_sel_action(act);
            }
        }
        // #49 Main.qml:129-136 selectClick(it, range)
        if let Some((path, range)) = outcome.sel_toggle.clone() {
            let src = path.to_string_lossy().to_string();
            let a = self.sel_anchor.as_ref().and_then(|s| self.vis_order.iter().position(|x| x == s));
            let b = self.vis_order.iter().position(|x| x == &src);
            if range {
                if let (Some(a), Some(b)) = (a, b) {
                    for k in a.min(b)..=a.max(b) {
                        if let Some(s) = self.vis_order.get(k) {
                            self.sel.insert(s.clone());
                        }
                    }
                }
            } else {
                if !self.sel.remove(&src) {
                    self.sel.insert(src.clone());
                }
                self.sel_anchor = Some(src);
            }
        }
        // Card.qml:151-153 onDropped: moveItem(source, target, after)
        if let Some((src, target, after)) = outcome.move_item.clone() {
            if let Some(pl) = self.open_playlist_index() {
                self.library.move_playlist_item(pl, &src, &target, after);
                self.library.save_library();
                log::line(&format!("playlist {pl}: {src} -> {target} ({})", if after { "after" } else { "before" }));
            }
        }
        if let Some((path, at)) = outcome.entry_menu.clone() {
            // Main.qml:246-256: a folder is not an item - its menu is Open, Play all, Shuffle play, Show in folder
            let is_folder = self.library.items.iter().any(|i| i.path == path && i.kind == crate::library::Kind::Folder);
            if is_folder {
                self.open_menu(MenuKind::Folder, at);
                self.entry_target = Some(path);
            } else {
                // Card.qml: a right click on a media card opens that item's own menu at the pointer (Main.qml:212)
                self.open_menu(MenuKind::EntryCard, at);
                self.entry_watched = self.library.watched.contains(&path.to_string_lossy().to_string());
                self.entry_target = Some(path);
            }
        }
        if let Some((which, at)) = outcome.playlist_menu {
            // Main.qml:212-250 entryMenu(playlist): the card's own menu at the pointer
            self.open_menu(MenuKind::Playlist, at);
            self.menu_playlist = Some(if which == usize::MAX { None } else { Some(which) });
        }
        if let Some(which) = outcome.playlist {
            // a playlist card opens that playlist: Lib.js's nav { pl: ... }
            self.back.push(self.nav.view.clone());
            self.fwd.clear();
            self.nav.view = "playlists".to_string();
            self.nav.pl = Some(if which == usize::MAX { Pl::All } else { Pl::One(which) });
            self.browser.scroll = 0.0;
        }
        if let Some(at) = outcome.more_menu {
            // Browser.qml:71 -> Main.qml:185 moreMenu()
            self.open_menu(MenuKind::BrowserMore, at);
        }
        if let Some(key) = outcome.sort_by {
            // the same column again reverses it, a new column starts ascending (Browser.qml ctl.sortBy)
            if self.browser.sort_key == key {
                self.browser.sorted_desc = !self.browser.sorted_desc;
            } else {
                self.browser.sort_key = key;
                self.browser.sorted_desc = false;
            }
            log::line(&format!("sort by {} ({})", key, if self.browser.sorted_desc { "descending" } else { "ascending" }));
        }
        if self.browser.sorted_desc != self.library.sorted_desc || self.library.sort_key_name() != self.browser.sort_key {
            self.library.sorted_desc = self.browser.sorted_desc;
            self.library.set_sort_key(self.browser.sort_key);
            self.library.sort();
        }
        if outcome.rescan {
            self.library.scan();
            self.start_probe();
        }
        if outcome.back {
            self.go_back();
        }
        if outcome.forward {
            if let Some(next) = self.fwd.pop() {
                self.back.push(self.nav.view.clone());
                self.nav.view = next;
            }
        }
        if outcome.import_playlist {
            self.ask_import_playlist();
        }
        if outcome.open_files {
            self.ask_files();
        }
        if outcome.add_folder {
            self.ask_folder(true);
        }
        if outcome.network {
            log::line("network stream: no address was given (nothing happens)");
        }
        if let Some(folder) = outcome.opened_folder {
            self.open_dir(&folder);
        }
        // Browser.qml:41 `root.ctl.crumb(modelData.nav)`: an ancestor takes the page back to where it names
        // Main.qml:96 shufflePlay(): the page's own items, one entry per source, shuffled once by Fisher-Yates, and
        // the first of that order plays with the whole order as the queue (Playback.qml:50 ctl.queueList = list)
        if outcome.shuffle {
            let mut seen = std::collections::HashSet::new();
            let mut list: Vec<crate::library::Item> = self
                .vis_order
                .iter()
                .filter(|p| !p.is_empty() && seen.insert((*p).clone()))
                .filter_map(|p| self.library.items.iter().find(|i| i.path.to_string_lossy() == *p).cloned())
                .collect();
            if list.is_empty() {
                self.osd = Some((crate::i18n::tr("Nothing to shuffle").to_string(), self.now));
            } else {
                let mut seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1)
                    | 1;
                let mut n = list.len();
                while n > 1 {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    let j = (seed % n as u64) as usize;
                    list.swap(n - 1, j);
                    n -= 1;
                }
                let label = crate::i18n::count_label(list.len());
                let first = list[0].path.to_string_lossy().to_string();
                self.play_item(&first);
                self.queue_list = Some(list);
                self.osd = Some((crate::i18n::tr("Shuffle: %1").replace("%1", &label), self.now));
            }
        }
        if let Some(i) = outcome.crumb_to {
            if i == 0 {
                self.nav.pl = None;
                self.browser.query.clear();
                self.browser.search_open = false;
                // Browser.qml:33-45: the view's own crumb goes back to the view's root, out of whatever folder is open.
                if self.nav.view == "videos" || self.nav.view == "music" {
                    self.library.dir = None;
                }
                crate::log::line("crumb: back to the view");
            } else if self.nav.view == "videos" || self.nav.view == "music" {
                // Browser.qml:33-45: a crumb that is not the last one goes back to the folder it names.
                let dirs = self.library.folder_chain_dirs(&self.nav.view);
                if let Some(d) = dirs.get(i - 1) {
                    self.library.dir = Some(d.clone());
                    self.browser.query.clear();
                    self.browser.search_open = false;
                    crate::log::line("crumb: back into the folder");
                }
            }
        }
        if let Some(path) = outcome.clicked {
            self.play_item(&path.to_string_lossy());
        }
        // Card.qml:121-123 (#168): the facts label, once the mouse has rested on a card for 800ms. It is drawn here,
        // after everything else, so it is not cut by the grid's own clip (Qt's ToolTip is a popup over the window).
        if !self.in_player && self.settings.get_bool("cardInfo", true) {
            if let Some((path, since, rect)) = self.card_hover.clone() {
                // the label appears on a timer, and this interface only draws when something happens: a frame is asked
                // for until the mouse has rested long enough
                if self.now - since < 0.9 {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
                }
                if self.now - since >= 0.8 {
                    if let Some(text) = self.card_facts(&path) {
                        crate::ui::card::tip(ui, theme, rect, &text);
                    }
                }
            }
        }
    }

    /// Card.qml:22-30 `facts`: the whole title, then how long and big the file is and its date, "  ·  " apart. The
    /// reference asks System.fileFacts for the size and date in the background (system.cpp:232); they are read here
    /// when the label is about to be drawn, which is the same moment.
    fn card_facts(&self, path: &std::path::Path) -> Option<String> {
        let item = self.library.items.iter().find(|i| i.path == path)?;
        let src = path.to_string_lossy().to_string();
        let mut parts: Vec<String> = Vec::new();
        let dur = self.library.durations.get(path).copied().unwrap_or(0);
        if dur > 0 {
            parts.push(crate::library::short_fmt(dur));
        }
        let height = self.library.probe_cache.get(&src).map(|(_, i)| i.height).unwrap_or(0);
        if height > 0 {
            parts.push(format!("{height}p"));
        }
        if item.size > 0 {
            parts.push(crate::library::size_fmt(item.size));
        }
        if let Ok(meta) = std::fs::metadata(path) {
            if let Ok(t) = meta.modified() {
                if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                    parts.push(day_month_year((d.as_secs() / 86400) as i64));
                }
            }
        }
        let mut text = item.name.clone();
        if !parts.is_empty() {
            text.push('\n');
            text.push_str(&parts.join("  \u{b7}  "));
        }
        Some(text)
    }

    /// Lib.js browse(): going into a folder is the view's directory changing; every file under it is already in
    /// the library, because library.cpp expand() read the watched folders to the bottom at scan time.
    fn open_dir(&mut self, folder: &std::path::Path) {
        log::line(&format!("enter folder {folder:?}"));
        self.library.dir = Some(folder.to_path_buf());
        self.browser.scroll = 0.0;
    }

    /// Browser.qml goBack(): up one folder while there is one above, then back to the view that came before.
    fn go_back(&mut self) {
        if let Some(dir) = self.library.dir.clone() {
            let ds = crate::library::pstr(&dir);
            let at_root = self
                .library
                .folders
                .iter()
                .find(|r| crate::library::under(&ds, &crate::library::pstr(r)))
                .map(|r| crate::library::pstr(r).to_lowercase() == ds.to_lowercase())
                .unwrap_or(true);
            if !at_root {
                if let Some(up) = dir.parent() {
                    self.library.dir = Some(up.to_path_buf());
                    self.browser.scroll = 0.0;
                    return;
                }
            }
        }
        if let Some(previous) = self.back.pop() {
            self.fwd.push(self.nav.view.clone());
            self.nav.view = previous;
        }
    }

    /// Playback.qml playItem(): the place in the file that is playing is saved first, then the new one opens.
    /// ControlBar.qml:71-82 openMenu(): the heights are in, so the menu is placed above the badge. An empty list is
    /// the reference's one-quality line; a badge that is not choosable never gets here.
    /// The one place a menu is opened: set the kind, clear every other kind, forget the submenu. Every opener calls
    /// this instead of writing the flags itself, so a kind can never be left standing by an opener that forgot it.
    /// `at` is an ANCHOR, never a rectangle and never a width: the panel places itself from it (menu::panel takes
    /// `at` as the panel's right edge in Arabic and its left edge otherwise, and uses its own measured width). A caller
    /// that subtracts a width from it moves the panel twice - the rail's + did exactly that and opened 260 px away.
    fn open_menu(&mut self, kind: MenuKind, at: egui::Pos2) {
        self.menu_kind = kind;
        self.menu_sub = None;
        // where it draws is not the caller's to remember separately: a menu with a kind and no position is a menu
        // that opens nowhere (the rail's "Add item" lost exactly that line in 0.8.311)
        self.menu_at = Some(at);
    }

    fn open_quality_menu(&mut self, src: &str, hs: Vec<u32>) {
        if hs.is_empty() {
            let (vw, vh) = self.player.as_ref().map(|p| p.video_size()).unwrap_or((0, 0));
            self.osd = Some((crate::i18n::tr("This stream has one quality: %1 × %2").replace("%1", &vw.to_string()).replace("%2", &vh.to_string()), self.now));
            return;
        }
        let at = self.quality_at.unwrap_or(egui::pos2(400.0, 700.0));
        // `menu(items, p.x - 40, p.y - 12 - 34 * items.length)`, the items being the header, Auto and one per height
        let menu_at = egui::pos2(at.x - 40.0, at.y - 12.0 - 34.0 * (hs.len() as f32 + 2.0));
        self.quality_items_for = Some((src.to_string(), hs));
        self.open_menu(MenuKind::Quality, menu_at);
    }

    /// Engine.qml:103 `onChanged(p)`: a change to deinterlacing, sound only, power saving or hardware decoding
    /// reopens what plays with the new options, from where it is (`ctl.player.reopen(options(ctl.current.src))`)
    fn opts_watch(&mut self) {
        let now = [
            self.settings.get_str("deinterlace", "auto"),
            format!("{}", self.settings.get_bool("audioOnly", false)),
            format!("{}", self.settings.get_bool("powerSave", false)),
            self.settings.get_str("hwDecode", "auto"),
        ];
        let changed = match &self.opts_seen {
            Some(prev) => prev != &now,
            None => false,
        };
        self.opts_seen = Some(now);
        if !changed {
            return;
        }
        let Some(src) = self.current.clone() else { return };
        let ended = self.player.as_ref().map(|p| p.state() == 6).unwrap_or(false);
        let start = if ended { 0 } else { self.player.as_ref().map(|p| p.time()).unwrap_or(0) };
        let known = self.library.durations.get(std::path::Path::new(&src)).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
        let sq = self.stream_q.get(&src).copied().unwrap_or(0);
        let soft = self.soft_for.as_deref() == Some(src.as_str());
        let options = open_options_len(&self.settings, &src, known, sq, soft);
        if let Some(p) = self.player.as_mut() {
            p.open(&src, start, &options);
        }
        crate::log::line(&format!("engine: options changed, {src} reopened at {start} ms"));
    }

    /// Engine.qml:81-87 setStreamQuality(): the height is remembered and the same media opened again from where it is
    /// (vlcplayer.cpp:459-464 reopen(): `open(m_src, m_state == 6 ? 0 : time(), options)`).
    fn set_stream_quality(&mut self, src: &str, h: u32) {
        if h > 0 {
            self.stream_q.insert(src.to_string(), h);
        } else {
            self.stream_q.remove(src);
        }
        crate::log::line(&format!("quality: {src} -> {}", if h > 0 { format!("{h}p") } else { "Auto".to_string() }));
        let ended = self.player.as_ref().map(|p| p.state() == 6).unwrap_or(false);
        let start = if ended { 0 } else { self.player.as_ref().map(|p| p.time()).unwrap_or(0) };
        let known = self.library.durations.get(std::path::Path::new(src)).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
        let sq = self.stream_q.get(src).copied().unwrap_or(0);
        let soft = self.soft_for.as_deref() == Some(src);
        let options = open_options_len(&self.settings, src, known, sq, soft);
        if let Some(p) = self.player.as_mut() {
            p.open(src, start, &options);
        }
        self.osd = Some((crate::i18n::tr("Quality: %1p").replace("%1", &h.to_string()), self.now));
    }

    fn play_item(&mut self, path: &str) {
        self.open_in_player(path);
        // Main.qml:118 (#110): "Play only the file you choose" queues that one file and nothing after it; off, the
        // queue is the list it was chosen from, which queue() works out from the view that is showing. Set after
        // open_in_player, which clears the queue for the file it opens.
        if self.settings.get_bool("playOne", false) {
            let item = self.library.items.iter().find(|i| i.path == std::path::PathBuf::from(path)).cloned();
            self.queue_list = item.map(|i| vec![i]);
        }
    }

    /// Main.qml's KeyFilter handler and Playback.qml's actions: the same keys, the same order, the same effects.
    /// What the reference has an action for but this port has no effect for stays unbound (nothing invented).
    /// The ask's target, taken only when it is the one this branch asks for.
    ///
    /// `if let Some(("x", i)) = self.ask_target.take()` looks like a test and is a take: the confirm arm's
    /// convert-stop probe consumed the ("delete", i) armed by the playlist menu, so the delete branch found nothing
    /// and the dialog closed with the playlist still there (her report, 2026-12-25). Every probe goes through here.
    fn take_ask_target(&mut self, kind: &str) -> Option<usize> {
        match self.ask_target {
            Some((k, i)) if k == kind => {
                self.ask_target = None;
                Some(i)
            }
            _ => None,
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        // PlayerView.qml mouseAction(): the right or middle button's action, run through the same path as a key
        if let Some(action) = self.pending_action.take() {
            if action == "quit" {
                crate::window_frame::close(ctx);
            } else {
                self.run_action(ctx, action, false);
            }
        }
        // a text field has focus: the reference's KeyFilter is off while one is (the search box)
        if self.ask.open {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                // the ask's own Escape: for askStop's prompt that is "Keep going in the background"
                if self.take_ask_target("convert-stop").is_some() {
                    self.convert.open = false;
                    self.osd = Some((crate::i18n::tr("Still working in the background: %1").replace("%1", &self.convert.name), self.now));
                    crate::log::line("askStop: keep going in the background");
                }
                self.ask.open = false;
            }
            return;
        }
        if self.new_playlist.open {
            // DialogBox.qml takes `focus: true`, so nothing behind it sees the keys: a space in the name must
            // not reach the player (it did: typing "Road trip" started a file under the dialog)
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.new_playlist.open = false;
            }
            return;
        }
        if self.search_subs.open {
            // DialogBox.qml takes `focus: true`: the OpenSubtitles dialog's fields get the keys, and the player's
            // shortcuts do not fire underneath them (typing a title also ran n -> next, Space -> playPause and
            // l -> library, so the file changed while the title was being typed).
            return;
        }
        if self.add_channels.open {
            // DialogBox.qml takes `focus: true`, so nothing behind it sees the keys. The dialog's own Escape is in
            // its show(); here the window just keeps its hands off. Typing a link used to run the player's shortcuts
            // as well ("nope" was n -> next, o, p -> prev, e, and the last file started under the dialog).
            return;
        }
        if self.settings_window.open {
            // ControlsPage.qml's catcher: while a Change button listens, the next key press is the action's new
            // key - Esc cancels, Backspace or Delete removes the key, and the media keys stay with the action
            if let Some(id) = self.settings_window.st.listening {
                // KeyFilter::name's last branch: a printable character the key table does not name is the character
                // itself, so an Arabic-layout comma or question mark binds and shows as what was typed
                let typed = ctx.input(|i| {
                    i.events.iter().find_map(|e| match e {
                        egui::Event::Text(t) if t.chars().count() == 1 => t.chars().next(),
                        _ => None,
                    })
                });
                for event in ctx.input(|i| i.events.clone()) {
                    let egui::Event::Key { key, pressed, repeat, modifiers, .. } = event else { continue };
                    if !pressed || repeat {
                        continue;
                    }
                    self.settings_window.st.listening = None;
                    if key == egui::Key::Escape {
                        break;
                    }
                    if key == egui::Key::Backspace || key == egui::Key::Delete {
                        crate::keys::set_keys(&mut self.settings, id, Vec::new());
                        self.settings.save();
                        log::line(&format!("keys: {id} now has no key"));
                        break;
                    }
                    let name = match crate::keys::name_of(key, modifiers) {
                        Some(n) => n,
                        None => match typed {
                            Some(c) if !c.is_control() => {
                                let mut n = String::new();
                                if modifiers.ctrl { n.push_str("Ctrl+"); }
                                if modifiers.alt { n.push_str("Alt+"); }
                                n.push(c);
                                n
                            }
                            _ => break,
                        },
                    };
                    let media: Vec<String> = crate::keys::keys_for(&self.settings, id).into_iter().filter(|k| k.starts_with("Media") && *k != name).collect();
                    let mut list = vec![name.clone()];
                    list.extend(media);
                    crate::keys::set_keys(&mut self.settings, id, list);
                    self.settings.save();
                    log::line(&format!("keys: {id} is now {name}"));
                    break;
                }
                return;
            }
            // the window has its own keys (Escape closes it); the player's do not fire underneath it. A text field
            // with the caret takes Escape first: it leaves the field, as the reference's KeyFilter does
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.settings_window.st.edit.is_some() {
                    self.settings_window.st.edit = None;
                } else {
                    self.settings_window.close();
                }
            }
            return;
        }
        // a bookmark's name being typed takes the keys, as a Qt TextField with focus does
        // a dialog's text field has the focus: the reference's KeyFilter is off while one is, so the keys that would
        // otherwise be the player's (p, l, s …) go into the field instead
        let typing = self.browser.query_focused || self.bookmarks.editing.is_some() || self.network.open || self.ask.open || self.new_playlist.open;
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            let egui::Event::Key { key, pressed, repeat, modifiers, .. } = event else { continue };
            self.key_code = key as u32;
            let Some(name) = crate::keys::name_of(key, modifiers) else { continue };
            if !pressed {
                // Playback.qml:426 keyUp(code): the key that started the hold ends it
                if self.pb.fast && self.pb.fast_key == key as u32 {
                    self.fast_end("key released");
                }
                continue;
            }
            if typing && name != "Escape" {
                continue;
            }
            // ContextMenu.qml:65-74: a menu that is open takes these keys - its Popup holds the focus in the
            // reference, so the player's own bindings for them do not also fire while it stands
            if self.menu_at.is_some()
                && matches!(name.as_str(), "ArrowDown" | "ArrowUp" | "ArrowLeft" | "ArrowRight" | "Enter" | "Return" | "Space")
            {
                continue;
            }
            // Main.qml:1411: Ctrl+\ — only the picture; the same key brings the interface back
            if name == "Ctrl+\\" {
                self.toggle_hide_ui();
                continue;
            }
            // #49 Main.qml:1395-1405: while the library is on screen and something is selected, Ctrl+A selects
            // everything, Escape lets go and Delete runs the last bulk action (Remove). A dialog or a menu takes its
            // own keys first, which is the reference's `win.dialogs > 0` guard.
            let browsing = self.current.is_none() && self.menu_at.is_none() && !self.settings_window.open;
            // Ctrl+A needs no selection to start one; the other two need something to let go of
            if browsing && name == "Ctrl+a" {
                for s in self.vis_order.clone() {
                    self.sel.insert(s);
                }
                continue;
            }
            if browsing && !self.sel.is_empty() {
                if name == "Escape" {
                    self.sel.clear();
                    self.sel_anchor = None;
                    continue;
                }
                if name == "Delete" {
                    self.run_sel_action(menu::Action::SelRemove);
                    continue;
                }
            }
            // Engine.qml:184-188 dvdKey(): inside a disc's menu the arrows and Enter work its buttons, before any other
            // binding. Main.qml:1418 sends every key without a modifier there first.
            if self.current.is_some() && !name.contains('+') {
                let mode = match name.as_str() {
                    "Enter" | "Return" => Some(0u32),
                    "ArrowUp" => Some(1),
                    "ArrowDown" => Some(2),
                    "ArrowLeft" => Some(3),
                    "ArrowRight" => Some(4),
                    _ => None,
                };
                if let Some(m) = mode {
                    let active = self.player.as_ref().map(|p| p.dvd_menu_active()).unwrap_or(false);
                    if active {
                        if let Some(p) = self.player.as_mut() {
                            p.navigate(m);
                        }
                        log::line(&format!("dvd: key {name} -> navigate {m}"));
                        continue;
                    }
                }
            }
            if let Some(action) = crate::keys::action_for(&self.settings, &name) {
                self.cursor_sample = true;
                log::line(&format!("key {name} -> {action}"));
                self.run_action(ctx, action, repeat);
                continue;
            }
            self.cursor_sample = true;
            log::line(&format!("key {name}"));
            if let Some(rest) = name.strip_prefix("Ctrl+") {
                match rest {
                    // Ctrl+1 – Ctrl+6: home / videos / music / network / playlists / recent
                    "1" => self.show_view("home"),
                    "2" => self.show_view("videos"),
                    "3" => self.show_view("music"),
                    "4" => self.show_view("network"),
                    "5" => self.show_view("playlists"),
                    "6" => self.show_view("recent"),
                    "O" | "o" => self.ask_files(),
                    "F" | "f" => self.ask_folder(false),
                    // Main.qml:182/285: "Open network stream…" (Ctrl+N) opens dialogs/Network.qml
                    "N" | "n" => self.open_network(),
                    "Q" | "q" => crate::window_frame::close(ctx),
                    "P" | "p" => {
                        self.settings_window.open = true;
                        self.settings_window.page = "general";
                        self.settings_window.query.clear();
                        self.settings_window.query_focused = false;
                        self.settings_window.st = Default::default();
                    }
                    _ => {}
                }
                continue;
            }
            if name.len() == 1 && name.chars().all(|c| c.is_ascii_digit()) {
                // 0 – 9: 0 – 90% of the length, cut to the last half second like every other seek
                let length = self.duration_secs();
                if length > 0.0 {
                    let pct: f64 = name.parse().unwrap_or(0.0);
                    self.seek_to(length * pct / 10.0);
                }
                continue;
            }
            match name.as_str() {
                // Main.qml:1416: F1 opens the keyboard shortcuts, wherever the focus is
                "F1" => {
                    if !self.shortcuts.open {
                        self.shortcuts.build(&self.settings);
                        self.shortcuts.open = true;
                    }
                }
                "F11" => crate::window_frame::toggle_fullscreen(ctx),
                "Escape" => {
                    if self.bookmarks.open {
                        self.bookmarks.open = false;
                    } else if self.shortcuts.open {
                        self.shortcuts.open = false;
                    } else if self.settings_window.open {
                        self.settings_window.close();
                    } else if self.quick.open {
                        // Main.qml:1417: Escape closes the quick settings before anything else the Escape chain
                        // would do, and takes the key with it
                        self.quick.open = false;
                    } else if self.menu_at.is_some() {
                        // ContextMenu.qml:25 `closePolicy: parentMenu ? C.Popup.NoAutoClose : C.Popup.CloseOnEscape
                        // | C.Popup.CloseOnPressOutside`, and its header: "Escape or a click elsewhere closes all of
                        // them". The popup has the keyboard, so the key closes the menu and its submenu chain (a
                        // submenu is NoAutoClose; Escape closes the root, whose onClosed runs closeSub) and does not
                        // go on to full screen or the player. A dialog that was opened over the menu is a newer
                        // popup and takes the key first, which is why this sits after the dialogs. (0.8.360)
                        self.menu_at = None;
                        self.menu_sub = None;
                    } else if self.hide_ui {
                        // Main.qml:1419-1423: the interface comes back first, then full screen goes, then the player
                        self.toggle_hide_ui();
                    } else if crate::window_frame::fullscreen(ctx) {
                        crate::window_frame::toggle_fullscreen(ctx);
                    } else if self.in_player {
                        self.show_browser();
                    }
                }
                _ => {}
            }
        }
    }

    fn run_action(&mut self, ctx: &egui::Context, action: &str, repeat: bool) {
        // Settings → jump (Playback.qml jumpBy): 10 s by default
        let jump: f64 = self.settings.get_str("jump", "10").parse().unwrap_or(10.0);
        match action {
            // Bookmarks.qml (#120): Ctrl+B puts one at the current place, Ctrl+Shift+B opens the list
            "bookmark" => {
                if let Some(src) = self.current.clone() {
                    let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                    let mut l = self.library.bookmarks_of(&src);
                    l.push((at, String::new()));
                    l.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                    self.library.set_bookmarks(&src, l);
                }
            }
            "bookmarks" => self.bookmarks.open = true,
            // Bookmarks.qml's Note: Shift+N and Shift+P jump to the next and previous chapter or bookmark
            "nextChapter" | "prevChapter" => {
                if let Some(src) = self.current.clone() {
                    let mut at: Vec<f64> = self.library.probe_cache.get(&src).map(|(_, i)| i.chapters.iter().map(|c| c.start).collect()).unwrap_or_default();
                    at.extend(self.library.bookmarks_of(&src).into_iter().map(|(t, _)| t));
                    at.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let now = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                    let target = if action == "nextChapter" {
                        at.iter().find(|t| **t > now + 0.5).copied()
                    } else {
                        at.iter().rev().find(|t| **t < now - 0.5).copied()
                    };
                    if let (Some(t), Some(p)) = (target, self.player.as_mut()) {
                        p.seek((t * 1000.0) as i64);
                    }
                }
            }
            "playPause" => self.toggle_play(ctx),
            "stop" => {
                // Playback.qml:137-142 stop(): the place saved, the file let go, back to the library
                self.save_position();
                if let Some(player) = self.player.as_mut() {
                    player.stop();
                }
                self.current = None;
                self.library.playing = None;
                self.show_browser();
            }
            "fastHold" => {
                if !repeat {
                    // Playback.qml:421: fastStart(code) — the key that is held, so its release ends it
                    self.fast_start(self.key_code);
                }
            }
            "snapshot" => self.snapshot(),
            // Playback.qml:400 (#138): T turns the reading on and off and says so
            "liveSubs" => {
                // livesubs.cpp (#132): the switch starts and stops the reader on what is playing now
                if let Some(mut l) = self.live.take() {
                    l.stop();
                    self.live_text.clear();
                } else {
                    let model = self.settings.get_str("liveModel", "");
                    let model = if model.is_empty() { crate::livesubs::default_model() } else { model };
                    let lang = self.settings.get_str("liveLang", "auto");
                    let tr = self.settings.get_bool("liveTranslate", false);
                    let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                    let src = self.player.as_ref().map(|p| p.source.clone()).unwrap_or_default();
                    if src.is_empty() {
                        crate::log::line("live subs: nothing is playing");
                    } else if let Some(l) = crate::livesubs::Live::start(&src, at, &model, &lang, tr) {
                        self.live = Some(l);
                        self.osd = Some((crate::i18n::tr("Live subtitles on").to_string(), self.now));
                    } else {
                        self.osd = Some((crate::i18n::tr("No model file: choose one in Settings → Subtitles").to_string(), self.now));
                    }
                }
            }
            "readAloud" => {
                let on = !self.settings.get_bool("readAloud", false);
                self.settings.set_bool("readAloud", on);
                // Main.qml:664-669: with no engine the loader fails and the reference says so
                let available = crate::tts::shared().lock().map(|t| t.available()).unwrap_or(false);
                let line = if !on {
                    "Reading aloud off"
                } else if !available {
                    "Reading aloud is not available on this system"
                } else {
                    "Reading subtitles aloud"
                };
                self.osd = Some((crate::i18n::tr(line).to_string(), self.now));
            }
            // Engine.qml:183 showDvdMenu(): the reference's own OSD lines, "No DVD is playing" or "DVD menu"
            "dvdMenu" => self.show_dvd_menu(),
            // Engine.qml:151-167 toggleRecord(): R starts and stops libVLC's own record of the input's streams
            "record" => self.toggle_record(ctx),
            // Playback.qml:361-362: next is step(1); prev goes back to the start of a file that is past 3 s
            "next" => self.step(1, false),
            "prev" => {
                let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                if at > 3.0 {
                    self.seek_to(0.0);
                } else {
                    self.step(-1, false);
                }
            }
            "seekFwd" => self.jump_by(jump),
            // Subtitles.qml nudge(): the delay moves 0.1 s and says where it is
            // Playback.qml:403-404 `["subMinus", "Subtitle delay −", ["g"], () => ctl.sb.nudge(-0.1)]` and
            // `["subPlus", "Subtitle delay +", ["h"], () => ctl.sb.nudge(0.1)]`: the reference's own two actions carry
            // the effect. The port had them on two actions of its own (subDelayDown/subDelayUp), leaving the
            // reference's rows dead and its own pair sharing a key with auto-sync.
            "subMinus" | "subPlus" => {
                let d = if action == "subPlus" { 0.1 } else { -0.1 };
                self.sub_delay = ((self.sub_delay + d) * 100.0).round() / 100.0;
                if let Some(p) = self.player.as_mut() {
                    p.set_spu_delay(self.sub_delay);
                }
                self.osd = Some((crate::i18n::tr("Subtitle delay %1 s").replace("%1", &format!("{:.1}", self.sub_delay)), self.now));
            }
            // Subtitles.qml:200-215 autoSync(): stop one that runs, else listen to the film and lay the cues over
            // what it hears. The delay it finds goes to the session delay, which is where the subtitles are read from.
            "subSync" => {
                if let Some(j) = self.subsync.as_ref().filter(|j| j.running()) {
                    j.stop();
                    self.subsync = None;
                    self.osd = Some((crate::i18n::tr("Subtitle sync stopped").to_string(), self.now));
                } else if self.current.is_none() {
                    self.osd = Some((crate::i18n::tr("Play something first").to_string(), self.now));
                } else if self.subs.is_empty() {
                    self.osd = Some((crate::i18n::tr("Choose a subtitle file first").to_string(), self.now));
                } else {
                    let cues: Vec<(f64, f64)> = self.subs.iter().map(|c| (c.s, c.e)).collect();
                    let (at, len) = match self.player.as_ref() {
                        Some(p) => (p.time() as f64 / 1000.0, p.length() as f64 / 1000.0),
                        None => (0.0, 0.0),
                    };
                    let speed = self.pb.rate as f64;
                    self.subsync = Some(crate::subsync::start(self.current.clone().unwrap_or_default(), at, len, cues, speed));
                    self.osd = Some((crate::i18n::tr("Syncing subtitles: listening…").to_string(), self.now));
                }
            }
            // Playback.qml:354 nudgeAudio(): 10 ms a press, clamped to the slider's own range, the setting written and
            // the sound told at once
            "audioEarlier" | "audioLater" => {
                let d = if action == "audioLater" { 10.0 } else { -10.0 };
                let now: f32 = self.settings.get_str("audioDelay", "0").parse().unwrap_or(0.0);
                let v = (now + d).clamp(-1000.0, 1000.0);
                self.settings.set_str("audioDelay", &crate::ui::settings_window::fmt_num(v));
                if let Some(p) = self.player.as_mut() {
                    p.set_audio_delay(v as f64);
                }
                self.osd = Some((crate::i18n::tr("Audio delay %1%2 ms").replace("%1", if v > 0.0 { "+" } else { "" }).replace("%2", &format!("{v}")), self.now));
            }
            "seekBack" => self.jump_by(-jump),
            "seekFwdShort" => self.jump_by(3.0),
            "seekBackShort" => self.jump_by(-3.0),
            "seekFwdMin" => self.jump_by(60.0),
            "seekBackMin" => self.jump_by(-60.0),
            "seekFwd5Min" => self.jump_by(300.0),
            "seekBack5Min" => self.jump_by(-300.0),
            // Playback.qml:388-390: every volume key saves the level (`setVol` -> `Settings.set("volume", …)`) and
            // says the new level in the OSD (`volOsd()`), and the mute key says "Muted" or the level back
            "volUp" => {
                self.pb.muted = false;
                self.pb.volume = (self.pb.volume + 0.05).clamp(0.0, self.pb.vol_top());
                self.settings.set_str("volume", &format!("{:.2}", self.pb.volume));
                if let Some(player) = self.player.as_mut() {
                    player.set_muted(false);
                    player.set_volume(self.pb.libvlc_volume());
                }
                self.vol_osd();
            }
            "volDown" => {
                self.pb.volume = (self.pb.volume - 0.05).clamp(0.0, self.pb.vol_top());
                self.settings.set_str("volume", &format!("{:.2}", self.pb.volume));
                if let Some(player) = self.player.as_mut() {
                    player.set_volume(self.pb.libvlc_volume());
                }
                self.vol_osd();
            }
            // Playback.qml:436 (#143): the picture-in-picture key, "i" by default
            "pip" => self.toggle_pip(ctx),
            "mute" => {
                self.pb.muted = !self.pb.muted;
                if let Some(player) = self.player.as_mut() {
                    player.set_muted(self.pb.muted);
                }
                // Playback.qml:273 toggleMute(): the bar's own level here, not the boosted one
                let text = if self.pb.muted {
                    crate::i18n::tr("Muted").to_string()
                } else {
                    crate::i18n::tr("Volume %1%").replace("%1", &format!("{}", (self.pb.volume * 100.0).round() as i32))
                };
                self.osd = Some((text, self.now));
            }
            "abRepeat" => self.ab_cycle(),
            "fullscreen" => crate::window_frame::toggle_fullscreen(ctx),
            "library" => {
                // Main.qml toggleLibrary(): back to the library, or to the item that is playing
                if self.in_player {
                    self.show_browser();
                } else if self.current.is_some() {
                    self.show_player();
                }
            }
            "sidebar" => self.side_toggle(),
            // Main.qml refresh() -> library.scan(): the files are read again and each one whose probe is stale is
            // probed again, which is how a file deleted on disk leaves the list (library.cpp:541-547)
            "rescan" => {
                self.library.scan();
                self.start_probe();
                // Main.qml:193 rescan(): the scan starts and the line says so
                self.osd = Some((crate::i18n::tr("Rescanning the library…").to_string(), self.now));
                log::line(&format!("osd: {}", crate::i18n::tr("Rescanning the library…")));
            }
            "slower" => self.set_speed(self.pb.rate - 0.25),
            "faster" => self.set_speed(self.pb.rate + 0.25),
            "normalSpeed" => self.set_speed(1.0),
            // Subtitles.qml toggleLyrics(): the lyrics screen and the cover take turns (Y)
            "lyrics" => {
                // Subtitles.qml:142 `function toggleLyrics() { if (!lyrics) return osd(qsTr("No lyrics")) }`
                if self.lyrics.is_some() {
                    self.lyrics_on = !self.lyrics_on;
                    crate::log::line(&format!("lyrics: screen {}", if self.lyrics_on { "on" } else { "off" }));
                } else {
                    self.osd = Some((crate::i18n::tr("No lyrics").to_string(), self.now));
                    crate::log::line(&format!("osd: {}", crate::i18n::tr("No lyrics")));
                }
            }
            _ => {} // an action this port has no effect for yet: unbound, and said so in the report
        }
    }

    /// VlcPlayer::setRate (vlcplayer.cpp:508): clamped to 0.25…4, the same value left alone, and the rate is what
    /// the picture runs at — not what the setting says
    fn set_rate(&mut self, rate: f32) {
        let r = rate.clamp(0.25, 4.0);
        if (r - self.pb.rate).abs() < f32::EPSILON {
            return;
        }
        self.pb.rate = r;
        if let Some(player) = self.player.as_mut() {
            player.set_rate(r as f64);
        }
    }

    /// Playback.qml:266 setSpeed(): two decimals, the setting saved, and the OSD that says which speed it is
    fn set_speed(&mut self, rate: f32) {
        let r = ((rate.clamp(0.25, 4.0)) * 100.0).round() / 100.0;
        self.settings.set_str("speed", &crate::ui::settings_window::fmt_num(r));
        self.osd = Some((crate::i18n::tr("Speed %1×").replace("%1", &format!("{r}")), self.now));
        self.set_rate(r);
        crate::log::line(&format!("speed {r}x"));
    }

    /// Playback.qml:267 stepSpeed(): a tenth at a time, to the nearest twentieth (`Math.round((speed + d * 0.1) *
    /// 20) / 20`), from the speed the setting holds
    fn step_speed(&mut self, d: f32) {
        let speed: f32 = self.settings.get_str("speed", "1").parse().unwrap_or(1.0);
        self.set_speed(((speed + d * 0.1) * 20.0).round() / 20.0);
    }

    /// SpeedPopup.qml's slider: `onMoved: v => Settings.set("speed", v)` - the setting and the rate, with no OSD
    /// (the reference's slider says nothing, unlike setSpeed)
    fn slider_speed(&mut self, v: f32) {
        let r = ((v.clamp(0.25, 4.0)) * 100.0).round() / 100.0;
        self.settings.set_str("speed", &crate::ui::settings_window::fmt_num(r));
        self.set_rate(r);
        crate::log::line(&format!("speed slider {r}x"));
    }

    /// Playback.qml:268 fastStart(): only while something plays and nothing is held already
    fn fast_start(&mut self, key: u32) {
        let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
        if self.pb.fast || self.current.is_none() || !playing {
            crate::log::line(&format!("fast: not started (fast {}, current {}, playing {playing})", self.pb.fast, self.current.is_some()));
            return;
        }
        self.pb.fast_key = key;
        self.pb.fast = true;
        self.pb.fast_since = Some(std::time::Instant::now());
        // Playback.qml:265: rate = fast ? Math.max(2, speed) : speed
        let speed: f32 = self.settings.get_str("speed", "1").parse().unwrap_or(1.0);
        self.set_rate(speed.max(2.0));
        crate::log::line(&format!("fast: {}x while held", speed.max(2.0)));
    }

    /// Playback.qml:271 fastEnd(): back to the setting's speed, and after a real stretch (#74) a seek to the same
    /// moment, which lines the sound up with the picture again on some formats
    fn fast_end(&mut self, why: &str) {
        if !self.pb.fast {
            return;
        }
        self.pb.fast = false;
        let held = self.pb.fast_since.take().map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
        let speed: f32 = self.settings.get_str("speed", "1").parse().unwrap_or(1.0);
        self.set_rate(speed);
        if held > 400 {
            if let Some(player) = self.player.as_mut() {
                if player.playing() {
                    let t = player.time();
                    player.seek(t);
                }
            }
        }
        crate::log::line(&format!("fast: ended after {held} ms, back to {speed}x ({why})"));
    }

    /// Main.qml toggleSort(): name <-> date added, always ascending again
    fn toggle_sort(&mut self) {
        let next = if self.browser.sort_key == "name" { "added" } else { "name" };
        self.browser.sort_key = next;
        self.browser.sorted_desc = false;
        self.library.set_sort_key(next);
        self.library.sorted_desc = false;
        self.library.sort();
        log::line(&format!("sort by {} (ascending)", next));
    }

    fn show_view(&mut self, view: &str) {
        if rail::ITEMS.iter().any(|i| i.id == view) {
            self.back.push(self.nav.view.clone());
            self.nav.view = view.to_string();
            self.browser.query.clear();
            self.in_player = false;
            log::line(&format!("key: view {view}"));
        }
    }

    /// pb.stop(): the place saved, the file let go, the library (Playback.qml:137-142). The control bar's stop
    /// button, the picture menu's Stop row and removeItems() all end here, as they all do in the reference.
    fn stop_playback(&mut self) {
        self.save_position();
        if let Some(player) = self.player.as_mut() {
            player.stop();
        }
        self.current = None;
        self.library.playing = None;
        self.texture = None;
        self.show_browser();
    }

    fn show_browser(&mut self) {
        self.save_position();
        // Main.qml:521-524 showBrowser(): leaving the player leaves full screen, and coming back restores it
        if self.in_player && crate::window_frame::fullscreen(&self.ctx) {
            self.fs_for_library = true;
            crate::window_frame::set_fullscreen(&self.ctx, false);
        }
        self.in_player = false;
        self.side_override = false;
        log::line("key: back to the library");
    }

    /// Main.qml:517-520 showPlayer(): back to full screen when the library had taken it away
    fn show_player(&mut self) {
        if self.fs_for_library && !crate::window_frame::fullscreen(&self.ctx) {
            self.fs_for_library = false;
            crate::window_frame::set_fullscreen(&self.ctx, true);
        }
        self.in_player = true;
    }

    /// Playback.qml:269-272 volOsd(): the level that leaves the app (`outLevel`, the boost and the ceiling in it),
    /// and "(maximum)" once the ceiling is what you hear. It is the reference's own text, in the reference's own OSD.
    fn vol_osd(&mut self) {
        let pct = (self.pb.out_level() * 100.0).round() as i32;
        let capped = self.pb.max_out < 2.0 && self.pb.out_level() >= self.pb.max_out - 0.001;
        let text = if capped {
            crate::i18n::tr("Volume %1% (maximum)").replace("%1", &pct.to_string())
        } else {
            crate::i18n::tr("Volume %1%").replace("%1", &pct.to_string())
        };
        self.osd = Some((text, self.now));
    }

    /// Main.qml:527 toggleHideUi(): only the picture, and the OSD says how to get the interface back
    fn toggle_hide_ui(&mut self) {
        self.hide_ui = !self.hide_ui;
        if self.hide_ui {
            self.show_player();
            self.quick.open = false;
            self.queue_panel.open = false;
        }
        let text = crate::i18n::tr(if self.hide_ui {
            "Interface hidden \u{2013} press Ctrl+\\ to show it again"
        } else {
            "Interface visible"
        });
        self.osd = Some((text.to_string(), self.now));
        crate::log::line(&format!("interface hidden: {}", self.hide_ui));
    }

    /// A picture the player wrote, once it is on the disk: the card shows it from this launch, and the probe cache
    /// carries it so the next launch finds it without asking anything for it.
    fn thumb_written(&mut self) {
        let Some((src, file, duration)) = self.thumb_pending.clone() else { return };
        if self.current.as_deref() != Some(src.as_str()) {
            // the file changed under it: the frame that arrives now is another file's
            self.thumb_pending = None;
            return;
        }
        let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if size == 0 {
            return;
        }
        self.thumb_pending = None;
        let shown = file.to_string_lossy().to_string();
        self.library.set_thumb(&src, &shown, duration);
        log::line(&format!("thumb: {src} shows {} ({size} bytes), no ffmpeg needed", file.display()));
    }

    /// No ffmpeg means no thumbnail, and the card then shows only its name. The player is holding the picture already,
    /// so the first frame of a file that plays is written where make_thumb() would have written it.
    fn thumb_from_player(&mut self) {
        if !self.settings.get_bool("thumbs", true) {
            return;
        }
        let Some(src) = self.current.clone() else { return };
        if self.thumb_tried.contains(&src) {
            return;
        }
        let path = std::path::PathBuf::from(&src);
        let has_picture = self.library.items.iter().find(|i| i.path == path).map(|i| i.thumb.is_some()).unwrap_or(true);
        if has_picture {
            return;
        }
        self.thumb_tried.insert(src.clone());
        let dir = crate::settings::data_dir().join("thumbs");
        let _ = std::fs::create_dir_all(&dir);
        // the same name make_thumb() builds: a hash of the path, the file's own time and "/3", so a later ffmpeg run
        // finds this file and leaves it alone
        let mtime = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let key = format!("{src}{mtime}/3");
        let file = dir.join(crate::probe::fnv_hex(key.as_bytes())).with_extension("png");
        let duration = self.duration_secs();
        let Some(player) = self.player.as_ref() else { return };
        // the frame libVLC presents next is the picture: libvlc_video_take_snapshot answers false on the memory vout
        // this player sets up (her log of 24 December 2026: `thumb: try ... (false)` 89 ms after the open), so the
        // snapshot call is not what makes the picture any more
        player.want_snapshot(file.clone());
        log::line(&format!("thumb: waiting for the first presented frame of {src} -> {}", file.display()));
        self.thumb_pending = Some((src, file, duration));
    }

    /// Playback.qml:216-223 savePos(): the place in the file, and the watched mark once it is nearly at the end.
    /// The reference keeps both in library.json (library.cpp:580 setPosition, :576 setWatched).
    fn save_position(&mut self) {
        let started = std::time::Instant::now();
        if self.resume_offer.is_some() {
            return; // #79: the offered place stays saved until it is taken or turned down
        }
        let (Some(player), Some(path)) = (self.player.as_ref(), self.current.clone()) else { return };
        let dur = self.duration_secs();
        let t = player.time() as f64 / 1000.0;
        if dur <= 0.0 {
            return;
        }
        if t > dur * 0.95 {
            self.library.set_watched(std::slice::from_ref(&path), true);
        }
        let keep = self.settings.get_bool("resume", true) && t > 5.0 && t < dur - 5.0;
        self.library.set_position(&path, if keep { t.floor() } else { 0.0 });
        // instrumented: this runs every five seconds while a file plays, so a slow write shows up as a stall
        let ms = started.elapsed().as_millis();
        if ms >= 30 {
            crate::log::line(&format!("savePos: {ms} ms"));
        }
    }

    /// Playback.qml:31 curDur(): libVLC's length, or what the probe read for the file
    fn duration_secs(&self) -> f64 {
        let from_player = self.player.as_ref().map(|p| p.length()).unwrap_or(0) as f64 / 1000.0;
        if from_player > 0.0 {
            return from_player;
        }
        match self.current.as_ref() {
            Some(src) => self.library.duration_of(std::path::Path::new(src)) as f64 / 1000.0,
            None => 0.0,
        }
    }

    /// Playback.qml:167 seekTo(): never past the last half second, where libVLC has nothing left to show
    fn seek_to(&mut self, t: f64) {
        let d = self.duration_secs();
        let t = t.max(0.0);
        let t = if d > 0.0 { t.min(d - 0.5) } else { t };
        if let Some(player) = self.player.as_mut() {
            player.seek((t * 1000.0) as i64);
        }
    }

    /// Playback.qml:333-339 abCycle(): the "a" key. Set A, then B (the loop starts), then off.
    fn ab_cycle(&mut self) {
        let Some(now) = self.player.as_ref().map(|p| p.time()) else { return };
        crate::log::line(&format!("ab: cycle at {now} ms, a={:?} b={:?}", self.ab_a, self.ab_b));
        if self.ab_a.is_none() || self.ab_b.is_some() {
            if self.ab_b.is_some() {
                self.ab_clear(false);
                return;
            }
            self.ab_a = Some(now);
            self.osd = Some((crate::i18n::tr("A-B repeat: A set at %1").replace("%1", &crate::ui::bookmarks::clock(now as f64 / 1000.0)), self.now));
        } else if now <= self.ab_a.unwrap_or(0) + 300 {
            self.osd = Some((crate::i18n::tr("Point B must come after point A").to_string(), self.now));
        } else {
            let a = self.ab_a.unwrap_or(0);
            self.ab_b = Some(now);
            self.seek_to(a as f64 / 1000.0);
            self.osd = Some((crate::i18n::tr("A-B repeat: %1 - %2").replace("%1", &crate::ui::bookmarks::clock(a as f64 / 1000.0)).replace("%2", &crate::ui::bookmarks::clock(now as f64 / 1000.0)), self.now));
        }
    }

    /// Playback.qml:340-346 abSet(): the menu's own two rows.
    fn ab_set(&mut self, which: &str) {
        let Some(now) = self.player.as_ref().map(|p| p.time()) else { return };
        if which == "a" {
            let b = match self.ab_b {
                Some(b) if b > now + 300 => Some(b),
                _ => None,
            };
            self.ab_a = Some(now);
            self.ab_b = b;
        } else {
            let a = self.ab_a.unwrap_or(0);
            if now <= a + 300 {
                self.osd = Some((crate::i18n::tr("Point B must come after point A").to_string(), self.now));
                return;
            }
            self.ab_a = Some(a);
            self.ab_b = Some(now);
            self.seek_to(a as f64 / 1000.0);
        }
        let text = match (self.ab_a, self.ab_b) {
            (Some(a), Some(b)) => crate::i18n::tr("A-B repeat: %1 - %2")
                .replace("%1", &crate::ui::bookmarks::clock(a as f64 / 1000.0))
                .replace("%2", &crate::ui::bookmarks::clock(b as f64 / 1000.0)),
            (Some(a), None) => crate::i18n::tr("A-B repeat: A set at %1").replace("%1", &crate::ui::bookmarks::clock(a as f64 / 1000.0)),
            _ => crate::i18n::tr("A-B repeat off").to_string(),
        };
        self.osd = Some((text, self.now));
    }

    /// Playback.qml:347 abClear().
    fn ab_clear(&mut self, quiet: bool) {
        let was = self.ab_a.is_some();
        self.ab_a = None;
        self.ab_b = None;
        if was && !quiet {
            self.osd = Some((crate::i18n::tr("A-B repeat off").to_string(), self.now));
        }
    }

    /// Playback.qml:348-349 abLoop: a timer there, the frame here - while B is set and the file plays, the picture
    /// goes back to A the moment it reaches B.
    fn ab_tick(&mut self) {
        let (Some(a), Some(b)) = (self.ab_a, self.ab_b) else { return };
        let Some(now) = self.player.as_ref().map(|p| p.time()) else { return };
        let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
        if playing && now >= b {
            crate::log::line(&format!("ab: {now} ms reached B ({b} ms), back to A ({a} ms)"));
            self.seek_to(a as f64 / 1000.0);
        }
    }

    /// Playback.qml:169-177 jumpBy(): a held key seeks at most every 250 ms; the steps in between add up
    fn jump_by(&mut self, delta: f64) {
        if self.current.is_none() {
            return;
        }
        let d = self.duration_secs();
        let from = self.seek_goal.unwrap_or_else(|| self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0));
        let t = (from + delta).max(0.0);
        let t = if d > 0.0 { t.min(d - 0.5) } else { t };
        if self.now - self.last_jump < 0.25 || self.seek_goal.is_some() {
            self.seek_goal = Some(t);
        } else {
            self.last_jump = self.now;
            self.seek_to(t);
        }
    }

    /// Playback.qml:169 jumpLater: the place a held key is waiting for, applied once the 250 ms are up
    fn flush_seek_goal(&mut self) {
        if let Some(t) = self.seek_goal {
            if self.now - self.last_jump >= 0.25 {
                self.seek_goal = None;
                self.last_jump = self.now;
                self.seek_to(t);
            }
        }
    }

    /// Playback.qml:132-136 togglePlay(): with nothing playing it starts the first file of the view (or asks for one)
    fn toggle_play(&mut self, ctx: &egui::Context) {
        if self.current.is_none() {
            let query = self.browser.query.clone();
            let view = self.library.flat_view(&self.nav.view, &query);
            let first = view.first().cloned().or_else(|| self.library.items.first().cloned());
            match first {
                Some(item) => self.open_in_player(&item.path.to_string_lossy()),
                None => self.ask_files(),
            }
            return;
        }
        if let Some(player) = self.player.as_mut() {
            if player.playing() {
                player.pause();
            } else {
                player.play();
            }
        }
        let _ = ctx;
    }

    /// Playback.qml:154-162 step(): the next or previous file of the view, honouring shuffle and repeat
    /// Engine.qml:151-167 toggleRecord(): the reference's refusals in its own order, the recording folder from
    /// `recDir` with Library::recordingsDir() as the fallback, and the two OSD lines it shows.
    fn toggle_record(&mut self, ctx: &egui::Context) {
        let _ = ctx;
        let dir = self.record_dir();
        // Recording without libVLC's `record` variable: setting it on a playing input takes libVLC 3.0.16 down with it
        // (SIGSEGV, reproduced twice - docs/differences.md). The file is written by a sout chain instead, added by
        // opening the same media again where it stands: `#duplicate` keeps the picture on the screen and copies the
        // streams into a file, so nothing is re-encoded - the same codec, size and bitrate as the file that plays.
        // What the reference gets from VLC's own record module, this port gets from the chain VLC's record uses.
        if let Some(file) = self.rec_file.take() {
            let pos = self.player.as_ref().map(|p| p.time()).unwrap_or(0);
            if let Some(src) = self.current.clone() {
                let options = open_options(&self.settings, &src);
                if let Some(p) = self.player.as_mut() {
                    p.open(&src, pos, &options);
                }
            }
            log::line(&format!("record: stopped, wrote {file}"));
            self.rec_started = None;
            self.osd = Some((crate::i18n::tr("Recording saved to %1").replace("%1", &dir), self.now));
            return;
        }
        if let Some(src) = self.current.clone() {
            let _ = std::fs::create_dir_all(&dir);
            let file = self.recording_path(&dir, &src);
            // the container: mp4 carries what films are made of (H.264, HEVC, AAC, MP3) without touching a stream, and
            // wav is the one that carries PCM. The muxer only writes the streams it is given - nothing is re-encoded,
            // so the codec, the size and the bitrate of the recording are the file's own (measured: 320x240 H.264 at
            // 383,454 bps against the source's 383,613, AAC at 96,177 against 96,258).
            let mux = if src.to_ascii_lowercase().ends_with(".wav") { "wav" } else { "mp4" };
            let mut options = open_options(&self.settings, &src);
            options.push(format!(":sout=#std{{access=file,mux={mux},dst={file}}}"));
            options.push(":sout-keep".to_string());
            let pos = self.player.as_ref().map(|p| p.time()).unwrap_or(0);
            if let Some(p) = self.player.as_mut() {
                p.open(&src, pos, &options);
            }
            log::line(&format!("record: started, writing {file} from {pos} ms"));
            self.rec_file = Some(file);
            self.rec_started = Some(self.now);
            self.osd = Some((crate::i18n::tr("Recording started").to_string(), self.now));
            return;
        }
        let recording = self.player.as_ref().map(|p| p.recording).unwrap_or(false);
        if recording {
            if let Some(p) = self.player.as_mut() { p.record(false, ""); }
            self.osd = Some((crate::i18n::tr("Recording saved to %1").replace("%1", &dir), self.now));
            return;
        }
        if self.current.is_none() {
            self.osd = Some((crate::i18n::tr("Play something first").to_string(), self.now));
            return;
        }
        // Record refuses everything, and the refusal ends the function: nothing below it touches libVLC, creates the
        // folder, sets a record path or starts a sout. Two measured reasons (docs/differences.md): a video input takes
        // libVLC's process down as the record sout adds the streams, and a sound file records fine until the media ends,
        // where the app's main loop stops - the window goes black, nothing responds, the process stays alive. A feature
        // she can reach by pressing R on a song and letting it end is worse than a row that refuses.
        //
        // The start path this replaced (create the folder, set_record_path, record(true), then toggle_play when the
        // player was not already running) is the reference's Engine.qml:151-167 shape and is what comes back once the
        // end-of-media block is found and fixed - see the Recording section of docs/differences.md for its timeline.
        // a throwaway Windows build (--features rec-experiment) leaves Record open so she can try an audio and a video
        // recording on her own libVLC and send the log; the normal build keeps the refusal below
        #[cfg(feature = "rec-experiment")]
        {
            let _ = std::fs::create_dir_all(&dir);
            let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
            let mut ok = false;
            if let Some(p) = self.player.as_mut() {
                p.set_record_path(&dir);
                ok = p.record(true, &dir);
            }
            crate::log::line(&format!("record-experiment: start dir={} playing={} ok={}", dir, playing, ok));
            if ok {
                self.osd = Some((crate::i18n::tr("Recording started").to_string(), self.now));
                if !playing {
                    crate::log::line("record-experiment: nothing was playing, so libVLC had no input to record");
                }
            } else {
                self.osd = Some((crate::i18n::tr("Recording not possible").to_string(), self.now));
            }
            return;
        }
        #[cfg(not(feature = "rec-experiment"))]
        let _ = ctx;
        #[cfg(not(feature = "rec-experiment"))]
        crate::log::line("record: refused, recording is not stable on this libVLC yet (see docs/differences.md)");
        self.osd = Some((crate::i18n::tr("Recording not possible").to_string(), self.now));
    }

    /// Engine.qml:183 `showDvdMenu() { if (!player.isDvd) return ctl.osd(qsTr("No DVD is playing")); player.dvdMenu();
    /// ctl.osd(qsTr("DVD menu")); }` - the reference's two lines, in its order.
    fn show_dvd_menu(&mut self) {
        let is_dvd = self.player.as_ref().map(|p| p.is_dvd()).unwrap_or(false);
        if !is_dvd {
            self.osd = Some((crate::i18n::tr("No DVD is playing").to_string(), self.now));
            return;
        }
        if let Some(p) = self.player.as_mut() {
            p.dvd_menu();
        }
        self.osd = Some((crate::i18n::tr("DVD menu").to_string(), self.now));
    }

    /// Where a recording goes: the recording folder, named after the file that plays, numbered when the name is
    /// already taken ("clip.ts", "clip 2.ts").
    fn recording_path(&self, dir: &str, src: &str) -> String {
        let stem = std::path::Path::new(src).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "recording".to_string());
        let mut n = 1;
        loop {
            let ext = if src.to_ascii_lowercase().ends_with(".wav") { "wav" } else { "mp4" };
            let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} {n}.{ext}") };
            let path = std::path::Path::new(dir).join(name);
            if !path.exists() {
                return path.to_string_lossy().to_string();
            }
            n += 1;
        }
    }

    fn record_dir(&self) -> String {
        let set = self.settings.get_str("recDir", "");
        if set.is_empty() { crate::settings::recordings_dir() } else { set }
    }

    /// Playback.qml:336-345 snapshot(): the last picture, saved as PNG or JPG in the snapshot folder, with the file's
    /// own name and the place it plays at ("clip 0-05.png"). Nothing to take when nothing plays or it is sound only.
    fn snapshot(&mut self) {
        let Some(src) = self.current.clone() else {
            self.osd = Some((crate::i18n::tr("Nothing to take a snapshot of").to_string(), self.now));
            return;
        };
        let audio = self.library.items.iter().any(|i| i.path.to_string_lossy() == src && i.kind == crate::library::Kind::Audio);
        if audio {
            self.osd = Some((crate::i18n::tr("Nothing to take a snapshot of").to_string(), self.now));
            return;
        }
        let dir = {
            let set = self.settings.get_str("snapshotDir", "");
            if set.is_empty() { crate::settings::snapshots_dir() } else { set }
        };
        let _ = std::fs::create_dir_all(&dir);
        let ext = if self.settings.get_str("snapshotFormat", "png") == "jpg" { "jpg" } else { "png" };
        let stem: String = std::path::Path::new(&src)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "snapshot".to_string())
            .chars()
            .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
            .collect();
        let at = self.player.as_ref().map(|p| p.time()).unwrap_or(0);
        let stamp = crate::library::short_fmt(at).replace(':', "-");
        let file = format!("{dir}/{stem} {stamp}.{ext}");
        let ok = match self.player.as_ref().and_then(|p| p.last_frame()) {
            Some(frame) => save_picture(&frame, &file),
            None => false,
        };
        log::line(&format!("snapshot: {file} {}", if ok { "saved" } else { "failed" }));
        self.osd = Some((crate::i18n::tr(if ok { "Snapshot saved" } else { "Snapshot failed" }).to_string(), self.now));
    }

    fn step(&mut self, dir: i32, auto: bool) {
        let queue = self.queue();
        if queue.is_empty() {
            return;
        }
        let repeat = self.settings.get_str("repeat", "off");
        if self.settings.get_bool("shuffle", false) && queue.len() > 1 {
            // a different file every time (nothing invented: Playback.qml:156)
            let n = (self.now * 1000.0) as usize % queue.len();
            let mut pick = n;
            if let Some(cur) = &self.current {
                if queue[pick].path == std::path::PathBuf::from(cur) {
                    pick = (pick + 1) % queue.len();
                }
            }
            let path = queue[pick].path.to_string_lossy().to_string();
            self.open_in_player(&path);
            return;
        }
        let cur = self.current.clone().map(std::path::PathBuf::from);
        let mut pos = queue
            .iter()
            .position(|i| Some(&i.path) == cur.as_ref())
            .map(|p| p as i32)
            .unwrap_or(-1)
            + dir;
        let n = queue.len() as i32;
        if pos >= n {
            if repeat == "all" {
                pos = 0;
            } else {
                if !auto {
                    self.osd = Some((crate::i18n::tr("End of the list").to_string(), self.now));
                }
                return;
            }
        }
        if pos < 0 {
            pos = if repeat == "all" { n - 1 } else { 0 };
        }
        let path = queue[pos as usize].path.to_string_lossy().to_string();
        self.open_in_player(&path);
    }

    /// Playback.qml:145-153 queue(): what plays next - the view, or the files beside the one playing
    fn queue(&self) -> Vec<crate::library::Item> {
        if let Some(list) = self.queue_list.as_ref() {
            return list.clone();
        }
        let query = self.browser.query.clone();
        let vis = self.library.flat_view(&self.nav.view, &query);
        if let Some(cur) = self.current.as_ref() {
            let cur_path = std::path::PathBuf::from(cur);
            if vis.iter().any(|i| i.path == cur_path) {
                return vis;
            }
            let dir = cur_path.parent().map(|p| p.to_path_buf());
            let kind = self.library.items.iter().find(|i| i.path == cur_path).map(|i| i.kind);
            if let (Some(dir), Some(kind)) = (dir, kind) {
                let mut next: Vec<crate::library::Item> =
                    self.library.items.iter().filter(|i| i.path.parent() == Some(dir.as_path()) && i.kind == kind).cloned().collect();
                next.sort_by(|a, b| crate::library::nat_cmp(&a.name, &b.name));
                if !next.is_empty() {
                    return next;
                }
            }
        }
        self.library.items.clone()
    }

    /// Playback.qml:223-241 onEnded(): the place cleared, the watched mark, repeat one, or on to the next file
    fn on_ended(&mut self) {
        let Some(path) = self.current.clone() else { return };
        self.library.set_position(&path, 0.0);
        self.library.set_watched(std::slice::from_ref(&path), true);
        if self.settings.get_str("repeat", "off") == "one" {
            self.seek_to(0.0);
            if let Some(player) = self.player.as_mut() {
                player.play();
            }
            return;
        }
        if self.settings.get_bool("autoNext", true) || self.settings.get_str("repeat", "off") == "all" {
            self.step(1, true);
        }
        // Playback.qml:248 onEnded (#172): a file played to its end goes to the trash, with the player's own file
        // let go of first (nothing after it: stopped, so the player lets go of the file)
        if self.settings.get_bool("trashAfter", false) && crate::trash::can_trash(&path) {
            if self.current.as_deref() == Some(path.as_str()) {
                self.stop_playback();
            }
            self.trash_later(&path);
        }
    }

    /// Main.qml:548-566 originalSize(): the window takes the picture's own size plus the chrome around it; a picture
    /// bigger than the screen is not a window that does not fit, it is a message
    fn original_size(&mut self, ctx: &egui::Context) {
        let Some(player) = self.player.as_ref() else { return };
        let (vw, vh) = player.video_size();
        // (u32: `<= 0` was always false, so a 0x0 picture walked past the guard)
        if vw == 0 || vh == 0 {
            return;
        }
        // Main.qml:548-551: `fullscreen` and `maximised` windows first go back to normal, and the size is asked for
        // 250 ms later (`timerAt(was ? 250 : 0, ...)`) - the window manager needs the frame before it will take a size
        let fs = crate::window_frame::fullscreen(ctx);
        let maxed = crate::window_frame::maximized(ctx);
        if fs || maxed {
            if fs {
                crate::window_frame::set_fullscreen(ctx, false);
            }
            if maxed {
                crate::window_frame::toggle_maximize(ctx);
            }
            crate::log::line(&format!("originalSize: left {} first", if fs { "full screen" } else { "maximised" }));
            self.original_due = Some(self.now + 0.25);
            return;
        }
        // Main.qml:552-553: a quarter-turned picture asks for its own sides swapped, and the device's pixel ratio
        // divides both (the reference's `dpr`; this port draws one window pixel per point)
        let rot: i64 = self.settings.get_str("vf.rotate", "0").parse().unwrap_or(0);
        // the message names the file's own size, as the reference's `s.width × s.height` does; only the window takes
        // the swapped pair
        let (ow, oh) = (vw, vh);
        let (vw, vh) = if rot % 180 == 90 { (vh, vw) } else { (vw, vh) };
        let chrome_h = TITLE_H + control_bar::height(vw as f32);
        let (mw, mh) = ctx.input(|i| i.viewport().monitor_size.map(|m| (m.x, m.y)).unwrap_or((0.0, 0.0)));
        let (sw, sh) = if mw > 0.0 && mh > 0.0 {
            (mw, mh)
        } else {
            let r = ctx.screen_rect();
            (r.width(), r.height())
        };
        let w = vw as f32;
        let h = vh as f32 + chrome_h;
        if w > sw || h > sh {
            self.osd = Some((
                crate::i18n::tr("The video (%1 × %2) is bigger than the screen").replace("%1", &ow.to_string()).replace("%2", &oh.to_string()),
                self.now,
            ));
            crate::log::line(&format!("originalSize: video {ow}x{oh} does not fit {sw}x{sh}"));
            return;
        }
        // Main.qml:560-563: the window keeps its centre and stays inside the desktop
        let win = ctx.input(|i| i.viewport().outer_rect).unwrap_or(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h)));
        let (cx, cy) = (win.center().x, win.center().y);
        let x = (cx - w / 2.0).min(sw - w).max(0.0);
        let y = (cy - h / 2.0).min(sh - h).max(0.0);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x.round(), y.round())));
        crate::log::line(&format!("originalSize: video {ow}x{oh} -> window {w}x{h} at {x:.0},{y:.0}"));
        self.osd = Some((crate::i18n::tr("%1  ·  %2 × %3").replace("%1", crate::i18n::tr("Original size")).replace("%2", &ow.to_string()).replace("%3", &oh.to_string()), self.now));
    }

    /// Playback.qml:195 trashCurrent(): the menu's row - stop it, then into the trash
    fn trash_current(&mut self) {
        let Some(src) = self.current.clone() else { return };
        if !crate::trash::can_trash(&src) {
            let n = crate::trash::name();
            self.osd = Some((crate::i18n::tr("Only files on this computer can go to the %1").replace("%1", n), self.now));
            return;
        }
        self.stop_playback();
        self.trash_later(&src);
    }

    /// Playback.qml:193 trashLater(): the player may still hold the file, so the call waits for it
    fn trash_later(&mut self, src: &str) {
        self.trash_queue.retain(|(s, _)| s != src);
        self.trash_queue.push((src.to_string(), 0));
        self.trash_next = self.now;
    }

    /// Playback.qml:198-215 trashTimer: every 400 ms, up to 12 tries, then the message; a file that cannot go to the
    /// trash stays where it is - nothing here deletes anything
    fn trash_tick(&mut self) {
        if self.trash_queue.is_empty() || self.now < self.trash_next {
            return;
        }
        self.trash_next = self.now + 0.4;
        let queue = std::mem::take(&mut self.trash_queue);
        let mut left: Vec<(String, u32)> = Vec::new();
        for (src, tries) in queue {
            // playing it again (Repeat all with one file): it stays
            if self.current.as_deref() == Some(src.as_str()) && self.player.as_ref().map(|p| p.state() == 3).unwrap_or(false) {
                continue;
            }
            let name = std::path::Path::new(&src).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| src.clone());
            match crate::trash::move_to_trash(&src) {
                Ok(()) => {
                    self.library.remove_sources(&[src.clone()]);
                    self.trashed = Some((src.clone(), name));
                    self.trashed_at = Some(self.now);
                    crate::log::line(&format!("trashed {src}"));
                }
                Err(e) => {
                    if tries + 1 < 12 {
                        left.push((src, tries + 1));
                    } else {
                        crate::log::line(&format!("trash: {src}: {e}"));
                        let n = crate::trash::name();
                        self.osd = Some((crate::i18n::tr("Could not move %1 to the %2").replace("%1", &name).replace("%2", n), self.now));
                    }
                }
            }
        }
        self.trash_queue = left;
    }

    /// VlcPlayer::poll() (vlcplayer.cpp:590-618): the state libVLC reports, and what the interface does with it
    /// (Playback.qml:223-241: onEnded, onFailed, onStateChanged).
    fn poll_player_state(&mut self) {
        let state = match self.player.as_ref() {
            Some(player) => player.state(),
            None => return,
        };
        // vlcplayer.cpp:606-610: stateChanged is emitted when playing or loading changes, not on every libVLC state
        let playing = state == 3;
        let loading = state == 1 || state == 2;
        if playing != self.last_playing || loading != self.last_loading {
            self.last_playing = playing;
            self.last_loading = loading;
            // Playback.qml:222 the saver runs while the player plays: its five seconds start when playing does
            if playing {
                self.last_position_save = self.now;
            }
            // Playback.qml:239 onStateChanged: not playing, but something is open
            if !playing && self.current.is_some() {
                self.save_position();
            }
        }
        if state == self.last_state {
            return;
        }
        self.last_state = state;
        if state == 6 {
            log::line("libVLC: ended");
            self.on_ended();
        } else if state == 7 {
            log::line("libVLC: cannot play this file");
            // Playback.qml:238 onFailed(): a channel says why it may be off the air, anything else says it cannot be
            // played. The name-carrying message ("Cannot play this file: %1") is library.cpp:544's, shown when the
            // probe of a hand-opened file fails, not this one.
            let channel = self.current.as_ref().and_then(|cur| {
                self.channels
                    .lists
                    .iter()
                    .flat_map(|l| l.channels.iter())
                    .find(|c| &c.url == cur)
                    .map(|c| c.name.clone())
            });
            self.osd = Some((
                match channel {
                    Some(name) => crate::i18n::fill("{} can't be played now. It may be off the air, or not available in your country.", &[&name]),
                    None => crate::i18n::tr("Cannot play this file").to_string(),
                },
                self.now,
            ));
        }
    }
    /// ReadAloud.qml, once a frame: the line that shows is the line that is read, a new line stops the one before,
    /// pausing stops the voice, and while a line is read the film's own sound goes down to readDuck per cent
    /// (:43-64). The reference drives this from `sb.now`'s change signal; here the line is the same one the picture
    /// draws (player_view.rs:571), so the two can never disagree.
    fn reader_tick(&mut self) {
        let on = self.settings.get_bool("readAloud", false);
        let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
        let mut duck = 1.0f32;
        let mut failed: Option<String> = None;
        {
            let Ok(mut tts) = crate::tts::shared().lock() else { return };
            if !on || !tts.available() {
                // Main.qml:664-669: the item is unloaded when it is off, and unloading stops the voice
                tts.stop();
                self.read_last.clear();
            } else {
                let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                let shown = crate::subtitles::lines_at(&self.subs, at, self.sub_delay, self.sub_dur, self.sub_speed)
                    .map(|lines| crate::tts::Tts::plain(&lines.join(" ")))
                    .unwrap_or_default();
                // :50-55: a line is spoken when it is new, and only while the film plays
                if shown != self.read_last {
                    self.read_last = shown.clone();
                    if !shown.is_empty() && playing {
                        let rate = self.settings.get_str("readRate", "0").parse::<f32>().unwrap_or(0.0);
                        let volume = self.settings.get_str("readVolume", "100").parse::<f32>().unwrap_or(100.0);
                        let voice = self.settings.get_str("readVoice", "");
                        tts.configure(rate, volume, &voice);
                        // ReadAloud.qml:29: a refused line goes to the OSD as "Read aloud: %1"
                        if let Some(err) = tts.say(&shown) {
                            crate::log::line(&format!("tts: {err}"));
                            failed = Some(err);
                        }
                    }
                }
                // :57-60: pausing stops the voice
                if !playing {
                    tts.stop();
                }
                let read_duck = self.settings.get_str("readDuck", "40").parse::<f32>().unwrap_or(40.0);
                duck = crate::tts::Tts::duck(tts.speaking(), read_duck);
            }
        }
        if let Some(err) = failed {
            self.osd = Some((crate::i18n::fill("Read aloud: {}", &[&err]), self.now));
        }
        // Playback.qml:260 + the volume binding at :249: the player's own volume carries the duck
        if (self.pb.duck - duck).abs() > 0.001 {
            self.pb.duck = duck;
            if let Some(player) = self.player.as_mut() {
                player.set_volume(self.pb.libvlc_volume());
            }
        }
    }

    /// vlcplayer.cpp checkPicture() (#171): once every 200 ms, how many pictures libVLC decoded, and whether the
    /// picture stopped - then Playback.qml's onPictureStopped(), which opens the file again (the second time decoded
    /// on the processor), and the stream's `stalled` for the spinner.
    /// PixelCat.qml:42's meow, played through libVLC on a player of its own. The cat itself is not drawn anywhere
    /// today (her decision of 23 December 2026 takes it out of the player panel, the mini player and the preview box),
    /// so nothing on screen can ask for it: this is where a cat's `take_meow()` plays it, and YPLAYER_CAT_MEOW asks for
    /// one at start so the sound can be measured.
    fn meow_tick(&mut self) {
        if self.meow_done || std::env::var("YPLAYER_CAT_MEOW").is_err() {
            return;
        }
        // (the player is made when the window is: until then there is nothing to play the sound on, and the hook waits)
        if self.player.is_none() {
            return;
        }
        self.meow_done = true;
        // (testing: the mute key's own state, so the silent case can be measured on a real run)
        if std::env::var("YPLAYER_TEST_MUTE").is_ok() {
            self.pb.muted = true;
        }
        let (volume, muted) = (self.pb.volume, self.pb.muted);
        if !crate::ui::pixel_cat::PixelCat::meow_sounds("meow", muted, volume) {
            crate::log::line(&format!("meow: silent (muted {muted}, volume {volume:.2})"));
            return;
        }
        let Some(path) = crate::ui::pixel_cat::meow_file() else { return };
        // PixelCat.qml:12: `volume: Math.min(1, cat.volume) * 0.5`
        let level = volume.min(1.0) * 0.5;
        if let Some(p) = self.player.as_ref() {
            p.play_effect(path.to_string_lossy().as_ref(), level);
        }
    }

    fn decoder_tick(&mut self) {
        let Some(player) = self.player.as_ref() else { return };
        let Some(src) = self.current.clone() else { return };
        let (hw_used, died) = crate::vlc_player::decoder_counts();
        let now = crate::vsync::now_ns() / 1_000_000;
        if self.guard_src.as_deref() != Some(src.as_str()) {
            // VlcPlayer::open(): the file starts from nothing
            let one_thread = cfg!(target_os = "windows") && self.settings.get_str("hwDecode", "auto") != "off";
            self.guard.opened(now, hw_used, died, one_thread);
            self.guard_src = Some(src.clone());
            self.stopped_count = 0;
        }
        // (testing, as the reference's VlcPlayer::testFreeze: after YPLAYER_TEST_FREEZE seconds of playing the decoder
        // never gives another new picture, so the guard's timing can be measured on a real run)
        if let Ok(secs) = std::env::var("YPLAYER_TEST_FREEZE") {
            if let Ok(secs) = secs.parse::<i64>() {
                let opened = crate::vsync::now_ns() / 1_000_000 - now;
                let _ = opened;
                if player.time() > secs * 1000 {
                    self.guard.test_frozen = true;
                }
            }
        }
        let st = player.stats();
        let sample = crate::decoder_guard::Sample {
            now,
            decoded: st.decoded as i32,
            frames: st.from_vlc as i32,
            time: player.time(),
            length: player.length(),
            playing: player.state() == 3,
            stream: src.starts_with("http://") || src.starts_with("https://"),
            died,
            hw_used,
            width: st.frame.0 as i32,
            height: st.frame.1 as i32,
        };
        if std::env::var("YPLAYER_TEST_FREEZE").is_ok() && now % 1000 < 200 {
            crate::log::line(&format!(
                "guard: decoded {} frames {} time {} ms playing {} died {} hw {} stalled {}",
                sample.decoded, sample.frames, sample.time, sample.playing, sample.died, sample.hw_used, self.guard.stalled()
            ));
        }
        let out = self.guard.step(&sample);
        self.stalled = self.guard.stalled();
        // (testing: the spinner's stalled state on a film that plays, so the spinner can be photographed)
        if std::env::var("YPLAYER_TEST_STALLED").is_ok() {
            self.stalled = true;
        }
        match out {
            crate::decoder_guard::Out::Nothing => {}
            crate::decoder_guard::Out::Stopped(card) => {
                let (still, went) = self.guard.last();
                crate::log::line(&format!("decoder: the guard fired after {still} ms without a picture, the time went {went} ms, card {card}"));
                self.picture_stopped(card)
            }
            crate::decoder_guard::Out::ReopenThreads => {
                // Engine.qml:130-134: the card can't decode this video, so all the processor's threads may have it
                crate::log::line("decoder: the graphics card can't decode this video: opened again with all the processor's threads");
                self.reopen_current(false);
            }
        }
    }

    /// Playback.qml:83-93 onPictureStopped(): opened again where it was; the second time decoded on the processor;
    /// then left alone. (A channel, a link through yt-dlp that has no address of its own, a song and sound-only are
    /// not opened again: the picture is not what stopped.)
    fn picture_stopped(&mut self, card: bool) {
        let Some(src) = self.current.clone() else { return };
        let is_channel = self.channels.lists.iter().any(|l| l.channels.iter().any(|c| c.url == src));
        let remote = src.starts_with("http://") || src.starts_with("https://");
        let audio = self.library.items.iter().find(|i| i.path == std::path::PathBuf::from(&src)).map(|i| i.kind == crate::library::Kind::Audio).unwrap_or(false);
        self.stopped_count += 1;
        // (the reference also opens a link again when it has an address of its own from yt-dlp; this port has no such
        // address, so every link is treated as one that cannot be opened again)
        if (!card && (is_channel || remote)) || audio || self.settings.get_bool("audioOnly", false) || self.stopped_count > 2 {
            return;
        }
        if self.stopped_count == 2 && !self.hw_on(&src) {
            return;
        }
        crate::log::line(&format!(
            "decoder: {}: opened again{}",
            if card { "the graphics card's decoder gave up" } else { "no new picture while the sound goes on" },
            if self.stopped_count == 2 { " with decoding on the processor" } else { "" }
        ));
        if self.stopped_count == 1 {
            self.reopen_current(false);
            return;
        }
        // Subtitles.qml:89 softPicture(): this file on the processor from now on
        self.soft_for = Some(src.clone());
        self.reopen_current(true);
        self.osd = Some((crate::i18n::tr("The picture had stopped. Vela now decodes this video on the processor.").to_string(), self.now));
    }

    /// Engine.qml `hwOn(src)`: decoding on the graphics card is on for this file
    fn hw_on(&self, src: &str) -> bool {
        self.settings.get_str("hwDecode", "auto") != "off"
            && !crate::dvd::is_disc(src)
            && self.soft_for.as_deref() != Some(src)
    }

    /// Engine.qml:103 `ctl.player.reopen(options(ctl.current.src))`: the same file again, from where it is
    fn reopen_current(&mut self, _soft: bool) {
        let Some(src) = self.current.clone() else { return };
        let ended = self.player.as_ref().map(|p| p.state() == 6).unwrap_or(false);
        let start = if ended { 0 } else { self.player.as_ref().map(|p| p.time()).unwrap_or(0) };
        let known = self.library.durations.get(std::path::Path::new(&src)).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
        let sq = self.stream_q.get(&src).copied().unwrap_or(0);
        let soft = self.soft_for.as_deref() == Some(src.as_str());
        let options = open_options_len(&self.settings, &src, known, sq, soft);
        if let Some(p) = self.player.as_mut() {
            p.open(&src, start, &options);
        }
    }



}
impl eframe::App for MainWindow {
    /// Main.qml:1337: the machine is released when the window closes, as it is when playback stops.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::keep_awake::keep_awake(0);
        // The program is going: the probe and subtitle children read this to stop waiting, the conversion's own
        // FFmpeg is killed, and the trial encode too. Before this, QUITTING was never set and a conversion could
        // outlive the window (her finding, 2026-12-23).
        crate::probe::QUITTING.store(true, std::sync::atomic::Ordering::Relaxed);
        self.convert.est.stop();
        self.convert.job.cancel();
        self.player = None;
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Main.qml:795-799 (#71): "after an update, what changed (once per version; a new install gets the onboarding
        // instead)". `before` is the version that was installed last time; a version it cannot know (3.0.3 and older
        // did not keep one) is taken as that, and a fresh install has none, so it gets no dialog.
        // Main.qml:794: `if (!Settings.values.onboarded && !shotPath && !autoPlay) showOnboarding()`
        if !self.onboard_started {
            self.onboard_started = true;
            if !self.settings.get_bool("onboarded", false) {
                // Onboarding.qml's `folder`: the first media folder, else the OS Movies folder, already in the field
                if self.onboarding.folder.is_empty() {
                    self.onboarding.folder = self
                        .settings
                        .get_str_list("mediaFolders")
                        .into_iter()
                        .next()
                        .unwrap_or_else(crate::settings::movies_dir);
                }
                self.onboarding.open = true;
                log::line("onboarding: opened (not onboarded yet)");
            }
            if let Ok(v) = std::env::var("YPLAYER_ONBOARD_STEP") {
                if let Ok(n) = v.parse::<usize>() {
                    self.onboarding.open = true;
                    self.onboarding.step = n.min(crate::ui::onboarding::STEPS - 1);
                }
            }
        }
        if !self.version_checked {
            self.version_checked = true;
            // The dialog's version is the port's own (0.9.x), because CHANGELOG.md holds the port's releases: this
            // used to compare against `lastVersion`, which is kept in the reference's numbering (3.2.x) for
            // `minVela`, so every entry was "older" than it and the dialog opened empty. Two numbering systems, two
            // keys: `lastVersion` stays the reference's, `changelogVersion` is this one.
            let now = env!("CARGO_PKG_VERSION").to_string();
            let onboarded = self.settings.get_bool("onboarded", false);
            let stored = self.settings.get_str("changelogVersion", "");
            let before = if !stored.is_empty() {
                stored
            } else if onboarded {
                // an install that has never stored one gets the entry this build added, not the whole file
                crate::ui::whatsnew::previous_port_version()
            } else {
                String::new()
            };
            if !before.is_empty() && before != now {
                self.whatsnew = crate::ui::whatsnew::WhatsNew { open: true, since: before.clone(), scroll: 0.0 };
                log::line(&format!("whats new: opened once, since {before}"));
            } else {
                log::line(&format!("whats new: not opened (last version {before:?}, this one {now})"));
            }
            self.settings.set_str("changelogVersion", &now);
            self.settings.set_str("lastVersion", crate::REFERENCE_VERSION);
        }
        let draw_t0 = std::time::Instant::now();
        // TEMPORARY test hooks (not part of the program's own behaviour, nothing reads them unless they are set):
        // YPLAYER_OPEN_FILE=<path> opens that file in the player at start-up, and YPLAYER_SET_ROTATION /
        // YPLAYER_SET_ZOOM / YPLAYER_SET_UPSCALE force the picture's transform and the sharp upscaling, so a frame of
        // a turned picture can be taken on a machine with no window manager to click with.
        // TEMPORARY test hook (nothing reads it unless it is set): YPLAYER_RECORD_AT=<seconds> presses R that many
        // seconds after the window opens, and YPLAYER_RECORD_STOP_AT=<seconds> presses it again, so a recording can be
        // started and stopped on a box with no window manager to click with.
        {
            use std::sync::atomic::{AtomicBool, Ordering};
            static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            static STARTED: AtomicBool = AtomicBool::new(false);
            static STOPPED: AtomicBool = AtomicBool::new(false);
            let t0 = *T0.get_or_init(std::time::Instant::now);
            let el = t0.elapsed().as_secs_f32();
            // TEMPORARY test hooks for the names prompt: YPLAYER_SEL_ALL=1 selects everything in the grid,
            // YPLAYER_RENAME_PROMPT=<text> opens the prompt with that text, YPLAYER_RENAME=<text> answers it
            {
                static SEL: AtomicBool = AtomicBool::new(false);
                if std::env::var("YPLAYER_SEL_ALL").is_ok() && el >= 3.0 && !SEL.swap(true, Ordering::Relaxed) {
                    self.sel = self.library.items.iter().filter(|i| i.kind != crate::library::Kind::Folder).map(|i| i.path.to_string_lossy().to_string()).collect();
                    crate::log::line(&format!("sel-hook: {} item(s) selected", self.sel.len()));
                }
                // TEMPORARY test hook: YPLAYER_SEL_ACTION=names|original runs the selection's own menu action, so a
                // frame can show what the row does without a window manager to click the menu with
                static SA: AtomicBool = AtomicBool::new(false);
                if let Ok(what) = std::env::var("YPLAYER_SEL_ACTION") {
                    if el >= 3.6 && !SA.swap(true, Ordering::Relaxed) {
                        let act = if what == "original" { menu::Action::SelOriginalNames } else { menu::Action::SelRemoveFromNames };
                        self.run_sel_action(act);
                        crate::log::line(&format!("sel-hook: ran {what}"));
                    }
                }
                static RP: AtomicBool = AtomicBool::new(false);
                if let Ok(text) = std::env::var("YPLAYER_RENAME_PROMPT") {
                    if el >= 3.6 && !RP.swap(true, Ordering::Relaxed) {
                        let list: Vec<String> = self.library.items.iter().map(|i| i.path.to_string_lossy().to_string()).filter(|s| self.sel.contains(s)).collect();
                        let n = list.len();
                        let body = crate::i18n::count(
                            n,
                            "This text is taken out of the names of the %1 selected items. Only the names in yPlayer change, not the files.",
                            "هذا النص يُحذف من أسماء العناصر المحددة. تتغير الأسماء داخل yPlayer فقط، لا الملفات.",
                            "هذا النص يُحذف من اسم العنصر المحدد. يتغير الاسم داخل yPlayer فقط، لا الملف.",
                            "هذا النص يُحذف من اسمَي العنصرين المحددين. يتغير الاسم داخل yPlayer فقط، لا الملفات.",
                            "هذا النص يُحذف من أسماء %1 عناصر محددة. تتغير الأسماء داخل yPlayer فقط، لا الملفات.",
                            "هذا النص يُحذف من أسماء %1 عنصرًا محددًا. تتغير الأسماء داخل yPlayer فقط، لا الملفات.",
                        );
                        self.ask = crate::ui::ask::Ask {
                            open: true,
                            title: crate::i18n::tr("Remove text from names").to_string(),
                            mode: crate::ui::ask::Mode::Prompt,
                            value: text.clone(),
                            focus: true,
                            select_all: true,
                            text: body,
                            ok_label: crate::i18n::tr("Remove").to_string(),
                            ..Default::default()
                        };
                        self.ask_target = Some(("names", 0));
                        self.ask.srcs = list;
                        crate::log::line("rename-hook: the prompt is open");
                    }
                }
                static RN: AtomicBool = AtomicBool::new(false);
                if let Ok(text) = std::env::var("YPLAYER_RENAME") {
                    if el >= 3.6 && !RN.swap(true, Ordering::Relaxed) {
                        let list: Vec<String> = self.library.items.iter().map(|i| i.path.to_string_lossy().to_string()).filter(|s| self.sel.contains(s)).collect();
                        let n = self.library.remove_from_names(&list, &text);
                        let line = if n > 0 {
                            crate::i18n::count(n, "%1 names changed", "لم يتغيّر اسم", "تغيّر اسم واحد", "تغيّر اسمان", "تغيّرت %1 أسماء", "تغيّر %1 اسمًا")
                        } else {
                            crate::i18n::tr("No name contains this text").to_string()
                        };
                        crate::log::line(&format!("names-hook: {text:?} -> {line}"));
                        self.osd = Some((line, self.now));
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_OPEN_FOLDER=<path> takes the branch the "Open folder" dialog takes
            {
                static OPENF: AtomicBool = AtomicBool::new(false);
                if let Ok(dir) = std::env::var("YPLAYER_OPEN_FOLDER") {
                    if el >= 2.0 && !OPENF.swap(true, Ordering::Relaxed) {
                        let before = self.library.items.len();
                        let _ = self.library.add_sources_full(&[std::path::PathBuf::from(&dir)], true, false);
                        self.library.save_library();
                        let added = self.library.items.len().saturating_sub(before);
                        let line = crate::i18n::added(added);
                        self.osd = Some((line.clone(), self.now));
                        crate::log::line(&format!("open-folder-hook: {dir} -> {line}"));
                    }
                }
            }
            // TEMPORARY test hooks for #176: YPLAYER_ITEM_MENU=1 opens the first card's own menu, and
            // YPLAYER_BROWSER_AT=<seconds> goes back to the library while the file plays (the small card's frame)
            {
                static IMENU: AtomicBool = AtomicBool::new(false);
                if std::env::var("YPLAYER_ITEM_MENU").is_ok() && el >= 2.5 && !IMENU.swap(true, Ordering::Relaxed) {
                    if let Some(i) = self.library.items.iter().find(|i| i.kind != crate::library::Kind::Folder) {
                        let p = i.path.clone();
                        self.entry_target = Some(p.clone());
                        self.open_menu(MenuKind::EntryCard, egui::pos2(320.0, 220.0));
                        crate::log::line(&format!("item-menu-hook: opened the menu for {}", p.to_string_lossy()));
                    }
                }
                static BR: AtomicBool = AtomicBool::new(false);
                if let Ok(v) = std::env::var("YPLAYER_BROWSER_AT") {
                    let at = v.parse::<f32>().unwrap_or(4.0);
                    if el >= at && !BR.swap(true, Ordering::Relaxed) {
                        crate::log::line(&format!("browser-hook: back to the library at {el:.1}s"));
                        self.show_browser();
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_FOLDER_MENU=<path> opens the folder row's own menu, which cannot be
            // reached without a right click
            {
                static FMENU: AtomicBool = AtomicBool::new(false);
                if let Ok(dir) = std::env::var("YPLAYER_FOLDER_MENU") {
                    if el >= 2.0 && !FMENU.swap(true, Ordering::Relaxed) {
                        self.entry_target = Some(std::path::PathBuf::from(&dir));
                        self.open_menu(MenuKind::Folder, egui::pos2(300.0, 200.0));
                        crate::log::line(&format!("folder-menu-hook: opened the menu for {dir}"));
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_FOLDER_PLAYALL=<path> runs the folder menu's Play all on that folder
            {
                static FPLAY: AtomicBool = AtomicBool::new(false);
                if let Ok(dir) = std::env::var("YPLAYER_FOLDER_PLAYALL") {
                    if el >= 2.0 && !FPLAY.swap(true, Ordering::Relaxed) {
                        self.entry_target = Some(std::path::PathBuf::from(&dir));
                        let d = dir.clone();
                        let mut list: Vec<crate::library::Item> = self
                            .library
                            .items
                            .iter()
                            .filter(|i| i.kind != crate::library::Kind::Folder)
                            .filter(|i| i.kind != crate::library::Kind::Audio)
                            .filter(|i| crate::library::under(&i.path.to_string_lossy(), &d))
                            .cloned()
                            .collect();
                        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                        crate::log::line(&format!("folder-menu-hook: play all under {d} -> {} item(s)", list.len()));
                        if !list.is_empty() {
                            let first = list[0].path.to_string_lossy().to_string();
                            self.play_item(&first);
                            self.queue_list = Some(list);
                        }
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_SPU=<text> picks the video's own subtitle track whose name contains that
            // text, so an image-based track can be chosen on a box with no window manager to click with
            {
                static SPU: AtomicBool = AtomicBool::new(false);
                if let Ok(want) = std::env::var("YPLAYER_SPU") {
                    if el >= 4.0 && !SPU.swap(true, Ordering::Relaxed) {
                        let pick = self.player.as_ref().and_then(|p| {
                            p.spu_tracks().into_iter().find(|(_, n)| n.to_lowercase().contains(&want.to_lowercase()))
                        });
                        match pick {
                            Some((id, name)) => {
                                crate::log::line(&format!("spu-hook: {name} (id {id})"));
                                self.pick_spu_track(id);
                            }
                            None => crate::log::line(&format!("spu-hook: no track contains {want:?}")),
                        }
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_ADD_FOLDER=<path> takes the branch the native folder dialog takes, since a
            // dialog cannot be clicked on a box with no window manager
            {
                static FOLDER_DONE: AtomicBool = AtomicBool::new(false);
                if let Ok(dir) = std::env::var("YPLAYER_ADD_FOLDER") {
                    if el >= 2.0 && !FOLDER_DONE.swap(true, Ordering::Relaxed) {
                        let mut folders: Vec<String> = self.settings.get_str_list("mediaFolders");
                        if !folders.iter().any(|f| f == &dir) {
                            folders.push(dir.clone());
                            self.settings.set_str_list("mediaFolders", &folders);
                        }
                        self.library.set_folders(folders.into_iter().map(std::path::PathBuf::from).collect());
                        self.library.scan();
                        self.start_probe();
                        self.osd = Some((crate::i18n::tr("Media folder added").to_string(), self.now));
                        log::line(&format!("osd: {} (folder {dir})", crate::i18n::tr("Media folder added")));
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_PIP=1 presses the small-window button once, at YPLAYER_PIP_AT seconds
            {
                static PIP_DONE: AtomicBool = AtomicBool::new(false);
                if std::env::var("YPLAYER_PIP").is_ok() {
                    let at = std::env::var("YPLAYER_PIP_AT").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(2.0);
                    if el >= at && !PIP_DONE.swap(true, Ordering::Relaxed) {
                        crate::log::line(&format!("pip-hook: pressing the button at {el:.1}s"));
                        self.toggle_pip(ctx);
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_PIP_FS_AT=<seconds> presses the small window's full-screen button then
            {
                static PFS: AtomicBool = AtomicBool::new(false);
                if let Ok(v) = std::env::var("YPLAYER_PIP_FS_AT") {
                    let at = v.parse::<f32>().unwrap_or(6.0);
                    if el >= at && !PFS.swap(true, Ordering::Relaxed) {
                        crate::log::line(&format!("pip-fs-hook: pressing full screen at {el:.1}s"));
                        self.pip.push(pip::Cmd::Fullscreen);
                    }
                }
            }
            // TEMPORARY test hook: YPLAYER_DO=<action> runs that action once, at YPLAYER_DO_AT seconds
            {
                static DONE: AtomicBool = AtomicBool::new(false);
                if let Ok(name) = std::env::var("YPLAYER_DO") {
                    let at = std::env::var("YPLAYER_DO_AT").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(2.0);
                    if el >= at && !DONE.swap(true, Ordering::Relaxed) {
                        crate::log::line(&format!("do-hook: running {name} at {el:.1}s"));
                        self.run_action(ctx, &name, false);
                    }
                }
            }
            if let Ok(v) = std::env::var("YPLAYER_RECORD_AT") {
                if let Ok(at) = v.parse::<f32>() {
                    if el >= at && !STARTED.swap(true, Ordering::Relaxed) {
                        crate::log::line(&format!("record-hook: pressing R at {el:.1}s"));
                        self.toggle_record(ctx);
                    }
                }
            }
            if let Ok(v) = std::env::var("YPLAYER_RECORD_STOP_AT") {
                if let Ok(at) = v.parse::<f32>() {
                    if el >= at && !STOPPED.swap(true, Ordering::Relaxed) {
                        crate::log::line(&format!("record-hook: pressing R again at {el:.1}s"));
                        self.toggle_record(ctx);
                    }
                }
            }
        }
        if !self.test_action_done {
            let mut done = false;
            if let Ok(v) = std::env::var("YPLAYER_SET_ROTATION") {
                self.settings.set_str("vf.rotate", &v);
                done = true;
            }
            if let Ok(v) = std::env::var("YPLAYER_SET_ZOOM") {
                self.settings.set_str("vf.zoom", &v);
                done = true;
            }
            if let Ok(v) = std::env::var("YPLAYER_SET_UPSCALE") {
                self.settings.set_bool("vf.upscale", v == "1" || v == "true");
                done = true;
            }
            if let Ok(f) = std::env::var("YPLAYER_OPEN_FILE") {
                self.open_in_player(&f);
                crate::log::line(&format!("hook: opened {f}, in_player={} player={}", self.in_player, self.player.is_some()));
                done = true;
            }
            if done {
                self.test_action_done = true;
                ctx.request_repaint();
            }
        }
        // TEMPORARY test hook: YPLAYER_OPEN_SETTINGS=<page> opens the settings window on that page once, so a frame
        // of a page can be taken without a window manager to click with. Not part of the program's own behaviour.
        if let Ok(page) = std::env::var("YPLAYER_OPEN_SETTINGS") {
            if !self.settings_window.open {
                self.settings_window.open = true;
                self.settings_window.page = match page.as_str() {
                    "subtitles" => "subtitles",
                    "controls" => "controls",
                    "audio" => "audio",
                    "video" => "video",
                    "performance" => "performance",
                    "extensions" => "extensions",
                    _ => "general",
                };
                self.settings_window.query.clear();
                self.settings_window.query_focused = false;
                self.settings_window.st = Default::default();
            }
            // TEMPORARY test hook, with the one above: YPLAYER_SETTINGS_SCROLL=<px> puts the page where a frame can
            // show a section below the fold, since nothing can be scrolled without a window manager.
            if let Ok(v) = std::env::var("YPLAYER_SETTINGS_SCROLL") {
                if let Ok(px) = v.parse::<f32>() {
                    self.settings_window.st.scroll = px;
                }
            }
            // the same: YPLAYER_SETTINGS_INFO=<label> opens that row's explanation, which is where a row with no
            // engine keeps its reason (the reference puts it behind the ⓘ)
            // the same: YPLAYER_SETTINGS_SELECT=<key> opens that select's list, which is how a frame shows the
            // options a page offers without a click
            if let Ok(v) = std::env::var("YPLAYER_SETTINGS_SELECT") {
                self.settings_window.st.select_open = Some(Box::leak(v.into_boxed_str()));
            }
            if let Ok(v) = std::env::var("YPLAYER_SETTINGS_INFO") {
                self.settings_window.st.info_open = Some(Box::leak(v.into_boxed_str()));
            }
        }
        // TEMPORARY test hook, with the ones above: a subtitle file loaded the way a downloaded one is
        // (`Out::Loaded`), so the picture with the subtitle on it can be framed.
        {
            use std::sync::atomic::{AtomicBool, Ordering};
            static SUB: AtomicBool = AtomicBool::new(false);
            if !SUB.swap(true, Ordering::Relaxed) {
                if let Ok(p) = std::env::var("YPLAYER_SUB_FILE") {
                    self.load_subtitle_file(std::path::Path::new(&p));
                }
            }
        }
        // TEMPORARY test hooks for the online subtitle search, with the ones above: the dialog opened with a query
        // and searched, and one result downloaded, so a real search and a real download can be framed with no
        // window manager to type and click with. They call what the dialog's own buttons call.
        {
            use std::sync::atomic::{AtomicBool, Ordering};
            static SEARCH: AtomicBool = AtomicBool::new(false);
            static LOGGED: AtomicBool = AtomicBool::new(false);
            static DONE: AtomicBool = AtomicBool::new(false);
            if !SEARCH.swap(true, Ordering::Relaxed) {
                if let Ok(q) = std::env::var("YPLAYER_OS_SEARCH") {
                    let mut d = crate::ui::search_subs::SearchSubs::default();
                    d.open = true;
                    d.title = q;
                    d.langs = crate::ui::search_subs::langs_for(&self.settings.get_str("subLang", ""));
                    d.status = crate::ui::search_subs::status_on_open();
                    d.src = self.current.clone().unwrap_or_default();
                    self.search_subs = d;
                    crate::ui::search_subs::run(&mut self.search_subs);
                }
            }
            if std::env::var("YPLAYER_OS_SEARCH").is_ok() && !LOGGED.swap(true, Ordering::Relaxed) {
                if !self.search_subs.results.is_empty() {
                    for r in &self.search_subs.results {
                        log::line(&format!("os result: id={} lang={} downloads={} fits={} name={}", r.file_id, r.lang, r.downloads, r.fits, r.name));
                    }
                } else {
                    LOGGED.store(false, Ordering::Relaxed);
                }
            }
            if !DONE.load(Ordering::Relaxed) {
                if let Ok(id) = std::env::var("YPLAYER_OS_DOWNLOAD") {
                    if let Ok(id) = id.trim().parse::<u64>() {
                        if let Some(i) = self.search_subs.results.iter().position(|r| r.file_id == id) {
                            crate::ui::search_subs::start_download(&mut self.search_subs, i);
                            DONE.store(true, Ordering::Relaxed);
                        }
                    }
                }
            }
        }
        // TEMPORARY test hooks, with the ones above: an extension installed from a file, switched, and removed from
        // the environment, so each step's effect can be framed with no window manager to click with. They call the
        // same functions the page's buttons do.
        {
            use std::sync::atomic::{AtomicBool, Ordering};
            static INSTALL: AtomicBool = AtomicBool::new(false);
            static TOGGLE: AtomicBool = AtomicBool::new(false);
            static REMOVE: AtomicBool = AtomicBool::new(false);
            if !INSTALL.swap(true, Ordering::Relaxed) {
                if let Ok(p) = std::env::var("YPLAYER_EXT_INSTALL") {
                    self.install_extension(std::path::Path::new(&p));
                }
            }
            if !TOGGLE.swap(true, Ordering::Relaxed) {
                if let Ok(id) = std::env::var("YPLAYER_EXT_TOGGLE") {
                    let on = self.extensions.installed.iter().find(|e| e.id == id).map(|e| !e.enabled).unwrap_or(false);
                    self.extensions.set_enabled(&id, on);
                    log::line(&format!("extensions: {id} {}", if on { "on" } else { "off" }));
                    self.sync_extensions();
                }
            }
            static CAT: AtomicBool = AtomicBool::new(false);
            if !CAT.load(Ordering::Relaxed) {
                // the catalog is fetched when the page opens, so the install waits for its entry to be there
                if let Ok(id) = std::env::var("YPLAYER_EXT_CATALOG") {
                    let (_, entries, _, _) = crate::extensions::catalog();
                    if entries.iter().any(|e| e.id == id) {
                        crate::extensions::install_from_catalog(ctx, &id);
                        CAT.store(true, Ordering::Relaxed);
                    }
                }
            }
            if !REMOVE.swap(true, Ordering::Relaxed) {
                if let Ok(id) = std::env::var("YPLAYER_EXT_REMOVE") {
                    if self.extensions.remove(&id) {
                        log::line(&format!("extensions: {id} removed"));
                        self.sync_extensions();
                    }
                }
            }
        }
        // Engine.qml:34-37 wants a change to the compressor, the spatial audio or the widening heard at once. The
        // reference sets the audio output's variables for that; in this port any write on that object takes the
        // process down (docs/differences.md, #4), so the change is carried out the safe way: the file is reopened at
        // the place it is at, with the new options. A second of sound, and no crash.
        {
            let (_, _, fx_sig) = audio_fx_live(&self.settings);
            if self.fx_applied.is_none() {
                // the first frame records what the file was opened with: nothing to redo
                self.fx_applied = Some(fx_sig);
            } else if self.fx_applied.as_deref() != Some(fx_sig.as_str()) {
                if self.fx_wait == 0 {
                    self.fx_wait = 60;
                } else {
                    self.fx_wait -= 1;
                    if self.fx_wait == 0 {
                        self.fx_applied = Some(fx_sig);
                        self.fx_reopen = true;
                    }
                }
            }
        }
        // TEMPORARY test hook: YPLAYER_MENU_AT=<seconds> opens the title menu, for a frame of a menu's border.
        if let Ok(v) = std::env::var("YPLAYER_MENU_AT") {
            if let Ok(at) = v.parse::<f64>() {
                static MDONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if self.now > at && !MDONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    self.open_menu(MenuKind::Title, egui::pos2(240.0, 70.0));
                    crate::log::line("hook: title menu opened");
                }
            }
        }
        // TEMPORARY test hook: YPLAYER_QUEUE_OPEN_AT=<seconds> opens the queue panel, so a frame of the OSD over it
        // can be taken on a machine with no window manager to click with.
        if let Ok(v) = std::env::var("YPLAYER_QUEUE_OPEN_AT") {
            if let Ok(at) = v.parse::<f64>() {
                static QDONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if self.now > at && !QDONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    self.queue_panel.open = true;
                    crate::log::line("hook: queue panel opened");
                }
            }
        }
        // TEMPORARY test hook: YPLAYER_OSD_AT=<seconds> shows an OSD line at that moment.
        if let Ok(v) = std::env::var("YPLAYER_OSD_AT") {
            if let Ok(at) = v.parse::<f64>() {
                static ODONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if self.now > at && !ODONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    self.osd = Some((crate::i18n::tr("Playlist exported").to_string(), self.now));
                    crate::log::line("hook: osd shown");
                }
            }
        }
        // TEMPORARY test hook: YPLAYER_FX_AOUT=1 writes the compressor's six values on the running audio output
        // object (the way the reference's applyFx does), so the difference from the media-option path can be measured.
        if std::env::var("YPLAYER_FX_AOUT").is_ok() && self.now > 4.0 {
            // the test writes the values every half second for three seconds: a filter created after the first write
            // still gets them, and whether the level follows tells which moment matters
            static LAST: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
            let slot = ((self.now - 4.0) / 0.5) as i32;
            if slot <= 6 && LAST.swap(slot, std::sync::atomic::Ordering::Relaxed) != slot {
                if let Some(player) = self.player.as_ref() {
                    let n = player.set_fx_vars_on_aout(&[
                        ("compressor-threshold", -30.0),
                        ("compressor-ratio", 4.0),
                        ("compressor-knee", 5.0),
                        ("compressor-attack", 25.0),
                        ("compressor-release", 100.0),
                        ("compressor-makeup-gain", 12.0),
                    ]);
                    crate::log::line(&format!("hook: fx-aout wrote {n} values"));
                }
            }
        }
        // TEMPORARY test hook, with the others: YPLAYER_SET_SURROUND=0|1 sets the surround setting a few seconds in,
        // on a playing output, so the stereo switch can be measured without a window manager to click with.
        if let Ok(v) = std::env::var("YPLAYER_SET_SURROUND") {
            let want = v != "0";
            if self.now > 4.0 && self.settings.get_bool("surround", true) != want {
                self.settings.set_bool("surround", want);
                if let Some(player) = self.player.as_mut() {
                    let ok = player.set_stereo(!want);
                    crate::log::line(&format!("hook: surround={want} -> set_stereo({}) = {ok}", !want));
                }
            }
        }
        // TEMPORARY test hook, with the others: YPLAYER_FX_FLIP=1 turns the compressor on a few seconds in, so the
        // reopen path can be watched on a machine where nothing can be clicked.
        if std::env::var("YPLAYER_FX_FLIP").is_ok() && self.now > 3.0 && !self.settings.get_bool("compOn", false) {
            self.settings.set_bool("compOn", true);
            crate::log::line("hook: compOn turned on");
        }
        if self.fx_reopen {
            self.fx_reopen = false;
            if let Some(player) = self.player.as_ref() {
                let path = player.source.clone();
                let at = player.time();
                if !path.is_empty() {
                    let known = self.library.durations.get(std::path::Path::new(&path)).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
                    let sq = self.stream_q.get(&path).copied().unwrap_or(0);
                    let soft = self.soft_for.as_deref() == Some(path.as_str());
                    let mut options = open_options_len(&self.settings, &path, known, sq, soft);
                    if let Some(x) = self.net_extra.get(&path) {
                        options.push(format!(":input-slave={x}"));
                    }
                    if let Some(player) = self.player.as_mut() {
                        player.open(&path, at, &options);
                        self.last_playing = false;
                        self.last_loading = true;
                        self.last_state = 0;
                    }
                    crate::log::line(&format!("audio fx: reopened {path} at {} ms with the new effects", at));
                }
            }
        }
        // TEMPORARY test hook, with the others: YPLAYER_LIVE_SUBS=<file> starts the live reader on that file at
        // start-up, with the model in YPLAYER_WHISPER_MODEL, so the engine can be run where nothing can be clicked.
        if let Ok(f) = std::env::var("YPLAYER_LIVE_SUBS") {
            if self.live.is_none() {
                let model = std::env::var("YPLAYER_WHISPER_MODEL").unwrap_or_default();
                let lang = std::env::var("YPLAYER_WHISPER_LANG").unwrap_or_else(|_| "auto".to_string());
                self.live = crate::livesubs::Live::start(&f, 0.0, &model, &lang, false);
            }
        }
        // TEMPORARY test hooks, with the others: YPLAYER_PAUSE_AT=<s> pauses there, YPLAYER_SEEK_AT=<s> seeks
        // there, so the live reader can be watched on a machine where nothing can be clicked.
        if let Ok(v) = std::env::var("YPLAYER_PAUSE_AT") {
            if let (Ok(at), Some(p)) = (v.parse::<f64>(), self.player.as_mut()) {
                if p.time() as f64 / 1000.0 >= at && p.playing() {
                    p.set_paused(true);
                    crate::log::line(&format!("hook: paused at {at:.1}s"));
                }
            }
        }
        if let Ok(v) = std::env::var("YPLAYER_SEEK_AT") {
            if let (Ok(at), Some(p)) = (v.parse::<f64>(), self.player.as_mut()) {
                if p.time() as f64 / 1000.0 >= at && !self.live_seeked {
                    self.live_seeked = true;
                    p.seek(((at + 15.0) * 1000.0) as i64);
                    if let Some(l) = self.live.as_ref() {
                        l.seek(at + 15.0);
                    }
                    crate::log::line(&format!("hook: seeked to {:.1}s", at + 15.0));
                }
            }
        }
        if let Some(l) = self.live.as_ref() {
            let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
            l.set_position(at);
            if let Some(t) = l.text_at(at) {
                self.live_text = t;
            }
        }
        // TEMPORARY test hook, with the others: YPLAYER_FULLSCREEN=1 enters full screen at start-up, retried until it
        // takes, so the bars' behaviour while the window grows can be photographed on a machine with no window manager.
        if std::env::var("YPLAYER_FULLSCREEN").is_ok() && !crate::window_frame::fullscreen(ctx) && self.now < 6.0 {
            crate::window_frame::set_fullscreen(ctx, true);
        }
        self.subsync_tick(ctx);
        // diagnostic (0.8.313): the interface's own rhythm. One line when more than 50 ms passed since the last
        // update began, so a stall of the whole thread can be told from a picture that is merely being deferred
        {
            use std::sync::{Mutex, OnceLock};
            static LAST: OnceLock<Mutex<std::time::Instant>> = OnceLock::new();
            let m = LAST.get_or_init(|| Mutex::new(std::time::Instant::now()));
            if let Ok(mut g) = m.lock() {
                let gap = g.elapsed().as_secs_f64() * 1000.0;
                if gap > 50.0 {
                    log::line(&format!("gap: {gap:.1} ms between updates"));
                }
                *g = std::time::Instant::now();
            }
        }
        self.ctx = ctx.clone();
        self.now = ctx.input(|i| i.time);
        self.ab_tick();
        self.trash_tick();
        self.reader_tick();
        self.opts_watch();
        if let Some(t) = self.original_due {
            if self.now >= t {
                self.original_due = None;
                self.original_size(ctx);
            }
        }
        // Playback.qml:70,119-121: the storyboard of a video (for the timeline's preview) and the waveform of a song
        {
            let cur = self.current.clone().unwrap_or_default();
            let is_audio = self
                .library
                .items
                .iter()
                .find(|i| i.path == std::path::PathBuf::from(&cur))
                .map_or(false, |i| i.kind == crate::library::Kind::Audio);
            let dur = self.library.durations.get(&std::path::PathBuf::from(&cur)).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
            let remote = crate::library::is_remote(&cur);
            if self.in_player && is_audio && !remote && self.settings.get_bool("waveform", true) && dur > 0.0 {
                self.wave.want(&cur, dur);
            } else {
                self.wave.want("", 0.0);
            }
            if self.in_player && !is_audio && !remote && self.settings.get_bool("seekPreview", false) && dur > 0.0 {
                let big = self
                    .library
                    .probe_cache
                    .get(&cur)
                    .map(|(_, i)| i.width as i64 * i.height as i64 > 2560 * 1440)
                    .unwrap_or(false);
                self.board.want(&cur, dur, big);
            } else {
                self.board.want("", 0.0, false);
            }
            let mut fresh = self.wave.poll();
            fresh |= self.board.poll();
            fresh |= self.exact.poll();
            // the audio bar moves while a song plays, so the tick has to keep coming for it even after the
            // waveform and the storyboard are finished (her warning, 2026-12-23)
            let audio_running = is_audio && self.player.as_ref().map(|p| p.state() == 3).unwrap_or(false);
            if fresh || self.wave.busy() || !self.board.done() || audio_running {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
        // Main.qml:751 (#148): the size and place kept for the next start, written when they change. A maximised
        // window keeps the size it had, so its rect is not what is recorded - only the flag is.
        {
            let (rect, maxed) = ctx.input(|i| (i.viewport().inner_rect.or(i.viewport().outer_rect), i.viewport().maximized.unwrap_or(false)));
            if let Some(r) = rect {
                let maximized = maxed;
                let key = if maximized { String::new() } else { format!("{},{},{},{}", r.min.x.round() as i32, r.min.y.round() as i32, r.width().round() as i32, r.height().round() as i32) };
                let mut dirty = false;
                if !maximized && self.settings.get_str("winRect", "") != key {
                    self.settings.set_str("winRect", &key);
                    dirty = true;
                }
                if self.settings.get_bool("winMaximized", false) != maximized {
                    self.settings.set_bool("winMaximized", maximized);
                    dirty = true;
                }
                if dirty {
                    self.settings.save();
                }
            }
        }
        // Theme.qml's colours are bound to Settings.values, so the reference re-colours the whole interface the moment
        // the theme or the accent changes. Here the theme is a value: it is built again when the setting that names it
        // changes, in the same frame the change was made (0.8.112)
        let key = format!("{}|{}", self.settings.get_str("theme", "dark"), self.settings.get_str("accent", "#f28c1b"));
        if self.theme_key != key {
            if !self.theme_key.is_empty() {
                self.theme = Theme::new(&self.settings, &self.extensions.installed);
                crate::log::line(&format!("theme applied live: {}", key));
            }
            self.theme_key = key;
        }
        // Main.qml:1431 onClosing: pb.savePos() - the place is written before the window goes
        if ctx.input(|i| i.viewport().close_requested()) {
            // vlcplayer.cpp:565: the recording is stopped before the window goes, so the file is finished
            if self.player.as_ref().map(|p| p.recording).unwrap_or(false) {
                if let Some(p) = self.player.as_mut() {
                    p.record(false, "");
                }
                crate::log::line("record: stopped by the window closing");
            }
            // Convert.qml:31 beforeClose -> askStop(): a job still running asks before the window goes
            if self.convert.job.busy() {
                self.ask = crate::ui::ask::Ask {
                    open: true,
                    title: "Stop converting?".to_string(),
                    mode: crate::ui::ask::Mode::Confirm,
                    text: format!("{} is still being made.", self.convert.name),
                    ok_label: "Stop".to_string(),
                    cancel_label: "Keep going in the background".to_string(),
                    ..Default::default()
                };
                self.ask_target = Some(("convert-stop", 0));
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else {
                self.save_position();
                self.settings.save();
            }
        }
        // PlayerView.qml:293-294: the hold on the picture (its 450 ms) and its release, applied here where the
        // player is not borrowed
        if self.stage.fast_start {
            self.stage.fast_start = false;
            self.fast_start(0);
        }
        if self.stage.fast_end {
            self.stage.fast_end = false;
            if self.pb.fast_key == 0 {
                self.fast_end("stage released");
            }
        }
        // while the 2x is on a frame has to keep coming, or the release would only be seen much later
        if self.pb.fast {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        // Main.qml:1430 onActiveChanged: the window losing focus ends the 2x hold — on the change, not while it
        // stays unfocused (a window that never had the focus would otherwise end it the frame it starts)
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if self.was_focused && !focused && self.pb.fast {
            self.fast_end("window unfocused");
        }
        self.was_focused = focused;
        // PipWindow.qml: the small window, when it is open
        self.pip_tick(ctx);
        self.decoder_tick();
        self.meow_tick();
        // ExtensionsPage.qml Component.onCompleted: `if (catalogState === "" || catalogState !== "ok") fetchCatalog()`
        // — once each time the page is opened
        if self.settings_window.open && self.settings_window.page == "extensions" {
            if !self.ext_page {
                self.ext_page = true;
                let (state, _, down, _) = crate::extensions::catalog();
                if state != "ok" && state != "loading" && down.is_empty() {
                    crate::extensions::fetch_catalog(ctx);
                }
            }
        } else {
            self.ext_page = false;
        }
        // ExtensionsPage.qml Connections onDone(): the answer of a catalog install, in the page's message
        {
            let (_, _, _, done) = crate::extensions::catalog();
            if let Some((ok, id, error)) = done {
                crate::extensions::clear_done();
                self.extensions = crate::extensions::Extensions::load();
                if ok {
                    let name = self.extensions.installed.iter().find(|e| e.id == id).map(|e| e.name.clone()).unwrap_or(id.clone());
                    log::line(&format!("extensions: {id} installed from the catalog"));
                    self.ext_message = Some((crate::i18n::tr("%1 installed").replace("%1", &name), false));
                    self.sync_extensions();
                } else {
                    log::line(&format!("extensions: {id} from the catalog failed: {error}"));
                    self.ext_message = Some((error, true));
                }
            }
        }
        if !self.ext_synced {
            self.ext_synced = true;
            self.sync_extensions();
        }
        self.poll_start();
        self.poll_probe();
        self.poll_dialog();
        self.poll_player_state();
        // The port reads libVLC's state by asking for it (VlcPlayer::poll(), vlcplayer.cpp:590-618) instead of taking
        // its events the way Qt does, so something has to keep asking. A picture asks for its own frame, but when the
        // pictures stop - the last one before the end of a file - nothing does: the window sleeps, the state is never
        // read again, and onEnded (the trash, the next file, the count of what played) waits for the mouse. Her
        // finding, 2026-12-24. One frame every 200 ms while a media is open or something is waiting for the player.
        if self.current.is_some() || !self.trash_queue.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.flush_seek_goal();
        self.handle_keys(ctx);
        // the frameless window resizes from its own edges (WindowFrame.cpp answers WM_NCHITTEST for this)
        let screen = ctx.screen_rect();
        if !window_frame::fullscreen(ctx) && !window_frame::maximized(ctx) {
            if let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) {
                if let Some(direction) = window_frame::edge_at(screen, pointer, 5.0) {
                    ctx.set_cursor_icon(window_frame::cursor_for(direction));
                    if ctx.input(|i| i.pointer.primary_pressed()) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
                    }
                }
            }
        }
        // Main.qml:1320-1330 HoverHandler: in full screen the two bars come back while the mouse is near an edge
        let fullscreen = window_frame::fullscreen(ctx);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let size = ctx.screen_rect();
        // Settings → Interface → "Hide cursor and controls after" (hideCursorDelay, default 2.5 s): the bars stay
        // that long after the mouse leaves their edge (Main.qml:1327-1328)
        // only a finite number is a delay: "inf", "NaN" or a hand-edited 1e9 are clamped, a value that will not
        // parse falls back to the reference's 2.5 s
        let hide_after = self
            .settings
            .get_str("hideCursorDelay", "2.5")
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 3600.0))
            .unwrap_or(2.5);
        let (in_top, in_bottom) = match pointer {
            Some(p) => (p.y <= size.top() + 60.0, p.y >= size.bottom() - 90.0),
            None => (false, false),
        };
        // #168: entering full screen hides both bars at once, and the edge trigger is ignored until the window has
        // finished growing (400 ms; 1100 ms on macOS, as the reference's own commit does) - otherwise a pointer that
        // happens to sit near an edge re-shows them while the window is still growing, which is the flash.
        if fullscreen && self.fs_since.is_none() {
            self.fs_since = Some(self.now);
            self.fs_top_hide_at = self.now;
            self.fs_bottom_hide_at = self.now;
        } else if !fullscreen {
            self.fs_since = None;
        }
        let guard = if cfg!(target_os = "macos") { 1.1 } else { 0.4 };
        let since = self.fs_since.map(|t| self.now - t).unwrap_or(f64::INFINITY);
        let (top, bottom) = fs_bars(fullscreen, since, guard, in_top, in_bottom, hide_after, &mut self.fs_top_hide_at, &mut self.fs_bottom_hide_at, self.now);
        self.fs_top = top;
        self.fs_bottom = bottom;
        let past = self.now >= self.fs_top_hide_at.min(self.fs_bottom_hide_at);
        // Behavior on y { NumberAnimation { duration: 200 } }: the two bars slide, they do not jump
        let step = (ctx.input(|i| i.stable_dt) / 0.2).clamp(0.0, 1.0);
        let title_target = if fullscreen && !self.fs_top { -TITLE_H } else { 0.0 };
        let bar_h = control_bar::height(ctx.screen_rect().width());
        let controls_target = if fullscreen && !self.fs_bottom { bar_h } else { 0.0 };
        self.title_off += (title_target - self.title_off) * step;
        self.controls_off += (controls_target - self.controls_off) * step;
        if (self.title_off - title_target).abs() < 0.5 {
            self.title_off = title_target;
        }
        if (self.controls_off - controls_target).abs() < 0.5 {
            self.controls_off = controls_target;
        }
        if fullscreen {
            // Only while there is something to animate: the bars sliding, or the moment they hide still to come.
            // This used to redraw the whole interface at the screen's rate for as long as full screen was on, even
            // paused with nothing moving (her finding, 2026-12-23).
            let moving = (self.title_off - title_target).abs() >= 0.5 || (self.controls_off - controls_target).abs() >= 0.5;
            if moving {
                ctx.request_repaint();
            } else if !past && self.fs_top_hide_at.min(self.fs_bottom_hide_at) > self.now {
                let next = self.fs_top_hide_at.min(self.fs_bottom_hide_at) - self.now;
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(next));
            }
        }
        // Main.qml:20: the window's own title is the file that plays, unless Settings → Interface says otherwise
        let wanted_title = match (&self.current, self.settings.get_bool("titleName", true)) {
            (Some(_), true) => self.current_name(),
            _ => format!("yPlayer {}", env!("CARGO_PKG_VERSION")),
        };
        if self.window_title != wanted_title {
            self.window_title = wanted_title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(wanted_title));
        }
        // Main.qml:1327-1334: in full screen, with the bars away and something playing, the cursor goes too
        let hide_cursor = fullscreen
            && self.settings.get_bool("hideCursor", true)
            && self.player.as_ref().map(|p| p.playing()).unwrap_or(false)
            && !self.fs_top
            && !self.fs_bottom
            && self.title_off < -TITLE_H + 1.0;
        if hide_cursor {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        // Main.qml:530-548 fitWindow(): once per new file the window takes the video's shape, at most 70% of the
        // screen. The chrome is what the app draws around the picture: the title bar and the control bar.
        if self.settings.get_bool("fitWindow", false) && self.in_player && !self.fit_done {
            if let Some(player) = self.player.as_ref() {
                let (vw, vh) = player.video_size();
                if vw > 0 && vh > 0 {
                    let (w, h) = (vw as f32, vh as f32);
                    let chrome_h = TITLE_H + control_bar::height(ctx.screen_rect().width());
                    let (mw, mh) = ctx.input(|i| i.viewport().monitor_size.map(|m| (m.x, m.y)).unwrap_or((0.0, 0.0)));
                    let (sw, sh) = if mw > 0.0 && mh > 0.0 { (mw, mh) } else { let r = ctx.screen_rect(); (r.width(), r.height()) };
                    let s = ((sw * 0.7) / w).min((sh * 0.7 - chrome_h) / h).min((720.0 / w).max(1.0));
                    if s > 0.0 {
                        let nw = (w * s).round();
                        let nh = (h * s).round() + chrome_h;
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(nw, nh)));
                        log::line(&format!("fitWindow: video {vw}x{vh} -> window {nw}x{nh}"));
                    }
                    self.fit_done = true;
                }
            }
        }
        // Subtitles.qml:74 (setup): embedded subtitles in the preferred language are selected by themselves. The
        // reference reads the language from the probe; this port reads it back out of libVLC's own track
        // description ("Track 1 - [French]"), so it waits until libVLC has the file's tracks.
        if !self.sub_lang_done {
            if let Some(player) = self.player.as_mut() {
                let tracks = player.spu_tracks();
                if !tracks.is_empty() {
                    self.sub_lang_done = true;
                    let prefs: Vec<String> = crate::subtitles::lang_codes(&self.settings.get_str("subLang", ""))
                        .iter()
                        .map(|c| c.chars().take(2).collect::<String>())
                        .collect();
                    if !prefs.is_empty() {
                        let pick = tracks.iter().find(|(_, name)| {
                            let n = name.to_lowercase();
                            prefs.iter().any(|code| crate::subtitles::lang_name(code).map(|full| n.contains(&full.to_lowercase())).unwrap_or(false) || n.contains(&format!("[{code}")))
                        });
                        if let Some((id, name)) = pick {
                            player.set_spu(*id);
                            log::line(&format!("subtitles: preferred language -> track {id} ({name})"));
                        } else {
                            log::line("subtitles: no track in the preferred language");
                        }
                    }
                }
            }
        }
        // the subtitle file's cues, once the thread has read them
        if let Some(rx) = self.subs_rx.as_ref() {
            if let Ok(cues) = rx.try_recv() {
                self.subs = cues;
                self.subs_rx = None;
            }
        }
        // #140: the screen's refresh, as the interface sees it between two repaints
        let display_period = ctx.input(|i| i.stable_dt);
        if let Some(player) = self.player.as_mut() {
            player.set_display_period(display_period);
        }
        // Main.qml:1340 #drop: files and folders dropped anywhere on the window. `enabled: win.dialogs === 0` - a
        // dialog takes its own drops - and expandMedia() is library.cpp's expand(), which keeps a file dropped on
        // its own whatever its extension, so a subtitle file can arrive here.
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            log::line(&format!("dropped: {:?}", dropped));
            // ExtensionsPage.qml's DropArea takes a .velaext (or an extension.json) dropped on that page first
            if self.settings_window.open && self.settings_window.page == "extensions" {
                let mut took = false;
                for p in &dropped {
                    let n = p.to_string_lossy().to_lowercase();
                    if n.ends_with(".velaext") || n.ends_with("extension.json") {
                        self.install_extension(p);
                        took = true;
                    }
                }
                if took {
                    return;
                }
            }
            let all = crate::library::Library::expand(&dropped, 0);
            log::line(&format!("dropped -> {} file(s)", all.len()));
            if self.new_playlist.open {
                // NewPlaylist.qml:57 + :16 addFiles(): the zone takes them as they are, no duplicates
                for p in all {
                    if !self.new_playlist.files.contains(&p) {
                        self.new_playlist.files.push(p);
                    }
                }
            } else if !self.ask.open && self.dialog.is_none() && !all.is_empty() {
                if all.iter().all(|p| crate::library::is_subtitle(p)) {
                    // Main.qml:1343-1346: only subtitle or lyrics files - they go to what plays
                    if self.current.is_some() {
                        // Main.qml:1345 `all.forEach(f => sb.addFile(f, true))`: every dropped subtitle is added,
                        // the last one being the one that shows
                        for f in &all {
                            log::line(&format!("dropped subtitles: {}", f.display()));
                            self.add_subs_file(f.clone(), true);
                        }
                    } else {
                        self.osd = Some((crate::i18n::tr("Play a video first").to_string(), self.now));
                    }
                } else {
                    // win.addSources(all, true): library.cpp's addSources with manual: true and keepLists: false -
                    // a playlist file brings its entries, and a subtitle is not an item
                    // what the drop plays: addSources' first returned source - a playlist file gives its first entry
                    let play = all.iter().find(|p| !crate::library::is_subtitle(p)).and_then(|p| {
                        if crate::library::is_playlist(p) && p.is_file() {
                            crate::library::read_playlist(p).and_then(|pl| pl.srcs.first().map(std::path::PathBuf::from))
                        } else {
                            Some(p.clone())
                        }
                    });
                    // Main.qml:1351 `win.queueList = null; win.addSources(all, true)`: a drop clears the queue
                    self.queue_list = None;
                    let (_, messages) = self.library.add_sources_full(&all, true, false);
                    for m in &messages {
                        log::line(&format!("dropped: {m}"));
                    }
                    self.start_probe();
                    if let Some(first) = play {
                        self.open_in_player(&first.to_string_lossy());
                    }
                }
            }
        }
        // every click the app receives, with where it was: if clicks never reach this line, the window is not
        // taking input at all; if they do and nothing happens, the handler is the problem
        ctx.input(|i| {
            if i.pointer.any_click() {
                if let Some(p) = i.pointer.interact_pos() {
                    log::line(&format!("click at {:.0},{:.0} (button down: {})", p.x, p.y, i.pointer.primary_down()));
                }
            }
        });
        // the first frame: a window bigger than the screen puts its own buttons and its control bar out of reach
        if !self.sized {
            self.sized = true;
            // Main.qml: minimumWidth 360, minimumHeight 240 ("never a window of a few pixels")
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(360.0, 240.0)));
            if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                log::line(&format!("monitor {:.0}x{:.0}", monitor.x, monitor.y));
                let cap = egui::vec2(monitor.x * 0.92, monitor.y * 0.92);
                // the reference's start is 1600x1000; the user asked for a smaller window to open with. The size the
                // window came up at is what is clamped - which is the saved one when "Window at start" is As last time
                // (#148) - not a fixed number, or the saved size would be thrown away on the first frame.
                let want = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size())).unwrap_or(egui::vec2(1280.0, 800.0));
                if want.x > cap.x || want.y > cap.y {
                    let size = egui::vec2(want.x.min(cap.x), want.y.min(cap.y));
                    log::line(&format!("window clamped to {:.0}x{:.0} (screen smaller than the start size)", size.x, size.y));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                }
            } else {
                log::line("monitor size: unknown");
            }
        }
        // a picture for a file no thumbnail was made for: the player already has the frame, so it costs nothing to
        // keep it (her report, 24 December 2026 - with ffmpeg removed, new files showed no picture at all)
        if self.in_player && self.last_playing {
            self.thumb_from_player();
        }
        self.thumb_written();
        // the Automatic theme: Windows said the system's light/dark choice changed, so the theme is built again from
        // the system's answer (src/sys_theme.rs; the reference has no Automatic, so it is in the differences register)
        if self.settings.get_str("theme", "dark") == "auto" && crate::sys_theme::take_changed() {
            self.theme = Theme::new(&self.settings, &self.extensions.installed);
            log::line(&format!("theme: the system changed, following it ({})", if self.theme.light { "light" } else { "dark" }));
            ctx.request_repaint();
        }
        // the place in the file, every 5 s while it plays (Playback.qml:222: running: player && player.playing)
        let now = ctx.input(|i| i.time);
        if self.in_player && self.last_playing && now - self.last_position_save > 5.0 {
            self.last_position_save = now;
            self.save_position();
        }
        // once a second: the window, the scale factor and how many pictures came and went. This is this port's own
        // line, not the reference's, so it is off unless YPLAYER_TRACE is set - a line a second in the log reads as a
        // fault to anyone who opens the file
        if now - self.last_report > 1.0 && std::env::var_os("YPLAYER_TRACE").is_some() {
            self.last_report = now;
            let size = ctx.screen_rect().size();
            let ppp = ctx.pixels_per_point();
            let (delivered, shown, held, paced) = self.player.as_ref().map(|p| p.counters()).unwrap_or((0, 0, 0, 0));
            log::line(&format!(
                "window {:.0}x{:.0} at scale {:.2}; view {}; in_player {} current {}; pictures delivered {} shown {} held {} paced {}",
                size.x, size.y, ppp, self.nav.view, self.in_player, self.current.clone().unwrap_or_default(), delivered, shown, held, paced
            ));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(self.theme.bg)).show(ctx, |ui| {
            let full = ui.max_rect();
            // (the body first: Main.qml gives the title bar z 30, so in full screen it comes back over the picture)
            // TEMPORARY test hook (remove before packaging): YPLAYER_TEST_QUICK=1 opens the quick panel,
            // YPLAYER_TEST_DELAY=<seconds> sets the subtitle delay, so the slider's ends can be photographed.
            if std::env::var("YPLAYER_TEST_QUICK").is_ok() {
                self.quick.open = true;
            }
            if let Ok(v) = std::env::var("YPLAYER_TEST_DELAY") {
                if let Ok(d) = v.parse::<f64>() {
                    self.sub_delay = d;
                    if let Some(p) = self.player.as_mut() {
                        p.set_spu_delay(d);
                    }
                }
            }
            self.quick_rect = if self.quick.open && !self.hide_ui { quick_panel_rect(full) } else { egui::Rect::NOTHING };
            self.body(ui, full);
            // player/StatsPanel.qml: at 16,16 of the window, z 4 - the title bar (z 30) covers it in full screen
            if self.stats.open && self.in_player && self.current.is_some() && !self.hide_ui {
                // Main.qml:1113 - StatsPanel is a child of the content item, so its 16,16 is 16 in from the
                // content's top, which is already below the title bar
                let content = if window_frame::fullscreen(ui.ctx()) || self.hide_ui {
                    full
                } else {
                    Rect::from_min_max(pos2(full.left(), full.top() + TITLE_H), pos2(full.right(), full.bottom() - control_bar::height(full.width())))
                };
                self.stats.tick(self.player.as_ref());
                if self.stats.show(ui, &self.theme, content) {
                    self.stats.close();
                }
            }
            // QuickPanel.qml and QueuePanel.qml: over the body, 12px in from the right edge (z 7 and 6)
            let panels = Rect::from_min_max(pos2(full.left() + 12.0, full.top() + TITLE_H + 12.0), pos2(full.right() - 12.0, full.bottom() - control_bar::height(full.width()) - 12.0));
            let mut quick_rect = egui::Rect::NOTHING;
            // the picture's press handler (#98) reads it: a press on the panel must not close the panel
            if self.quick.open && !self.hide_ui {
                let quick = quick_panel_rect(full);
                quick_rect = quick;
                let exts = self.extensions.installed.clone();
                let (cat_state, cat, cat_down, _) = crate::extensions::catalog();
                let msg = self.ext_message.clone();
                let mut cx = crate::ui::settings_window::Ctx { settings: &mut self.settings, player: self.player.as_mut(), sub_delay: &mut self.sub_delay, sub_speed: &mut self.sub_speed, sub_dur: &mut self.sub_dur, folders: &[], extensions: &exts, ext_message: msg, catalog_state: cat_state, catalog: &cat, catalog_downloading: cat_down };
                let qout = crate::ui::quick_panel::show(ui, &mut self.icons, &self.theme, quick, &mut self.quick, &mut cx);
                if qout.load_subtitle {
                    self.ask_subtitle_file();
                }
                if qout.search_online {
                    // Main.qml:688 searchSubtitles(): the panel closes, then "Play something first" if nothing plays
                    self.quick.open = false;
                    match self.current.clone() {
                        None => self.osd = Some((crate::i18n::tr("Play something first").to_string(), self.now)),
                        Some(cur) => {
                            // SearchSubs.qml: the title field starts from subs.query(it.name)
                            let stem = std::path::Path::new(&cur).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            let mut d = crate::ui::search_subs::SearchSubs::default();
                            d.open = true;
                            d.title = stem;
                            d.langs = crate::ui::search_subs::langs_for(&self.settings.get_str("subLang", ""));
                            d.status = crate::ui::search_subs::status_on_open();
                            d.src = cur.clone();
                            self.search_subs = d;
                        }
                    }
                }
                if let Some(text) = qout.osd.clone() {
                    self.osd = Some((text, self.now));
                }
                if let Some(page) = qout.open_settings {
                    self.quick.open = false;
                    self.settings_window.page = page;
                    self.settings_window.query.clear();
                    self.settings_window.st = Default::default();
                    self.settings_window.open = true;
                }
            }
            // Main.qml:1303-1310 PointHandler: a press anywhere outside the quick settings closes them, and the press
            // still does what it does - the handler is passive, and the reference's own comment says the click is not
            // taken. Three presses are left alone: one inside the panel, one on the control bar's own buttons (the
            // last 200px of the bar, where the button that opens the panel sits, mirrored with the bar in Arabic),
            // and any press while a dialog is up (`win.dialogs === 0`). A right press closes it too, and still opens
            // the player's own menu on the row it landed on.
            if self.quick.open && !self.hide_ui {
                let press = ui.input(|i| if i.pointer.any_pressed() { i.pointer.latest_pos() } else { None });
                if let Some(p) = press {
                    let bar_h = crate::ui::control_bar::height(full.width());
                    let on_bar = p.y > full.bottom() - bar_h
                        && if crate::i18n::rtl() { p.x < full.left() + 200.0 } else { p.x > full.right() - 200.0 };
                    let dialogs = self.ask.open || self.dialog.is_some() || self.new_playlist.open;
                    if !on_bar && !dialogs && !quick_rect.contains(p) {
                        self.quick.open = false;
                    }
                }
            }
            if self.queue_panel.open && self.in_player && !self.hide_ui {
                // QueuePanel.qml docks to the window's right edge; in an Arabic window the docked side is the left,
                // so the queue opens there and leaves the right to the picture (her report, 24 December 2026)
                let queue_x = if crate::i18n::rtl() { panels.left() } else { panels.right() - crate::ui::queue_panel::WIDTH };
                let queue = crate::ui::layout::clamp_x(Rect::from_min_size(pos2(queue_x, panels.top()), vec2(crate::ui::queue_panel::WIDTH, panels.height())), panels);
                let items: Vec<(String, String, f64)> = self
                    .queue()
                    .iter()
                    .map(|i| (i.display_title().to_string(), i.path.to_string_lossy().to_string(), self.library.durations.get(&i.path).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0)))
                    .collect();
                let cur = self.current.clone();
                let qout = crate::ui::queue_panel::show(ui, &mut self.icons, &self.theme, queue, &items, cur.as_deref(), &mut self.settings, &mut self.queue_panel);
                if qout.hide {
                    self.queue_panel.open = false;
                }
                if let Some(path) = qout.play {
                    self.open_in_player(&path);
                }
                // QueuePanel.qml sort(): setQueue(Lib.sortItems(q, "name", sortDesc)); sortDesc = !sortDesc
                if qout.sort {
                    let mut l = self.queue();
                    let desc = self.queue_panel.sort_desc;
                    l.sort_by(|a, b| {
                        let o = crate::library::nat_cmp(&a.name, &b.name);
                        if desc { o.reverse() } else { o }
                    });
                    self.queue_list = Some(l);
                    self.queue_panel.sort_desc = !desc;
                }
                // clear(): only what plays now stays
                if qout.clear {
                    let cur = self.current.clone();
                    let l: Vec<_> = self.queue().into_iter().filter(|i| cur.as_deref() == Some(i.path.to_string_lossy().as_ref())).collect();
                    self.queue_list = Some(l);
                }
                // remove(src): the file itself stays in the library
                if let Some(src) = qout.remove.clone() {
                    let l: Vec<_> = self.queue().into_iter().filter(|i| i.path.to_string_lossy() != src).collect();
                    self.queue_list = Some(l);
                }
                // QueuePanel.qml move(from, to): splice the item out and back in at the new slot
                if let Some((from, to)) = qout.moved {
                    let mut l = self.queue();
                    if from < l.len() && to < l.len() {
                        let it = l.remove(from);
                        l.insert(to, it);
                        self.queue_list = Some(l);
                    }
                }
                // QueuePanel.qml: a right click on a queue row opens that item's own menu at the pointer
                if let Some((path, at)) = qout.entry_menu.clone() {
                    let pb = std::path::PathBuf::from(&path);
                    self.entry_watched = self.library.watched.contains(&path);
                    self.entry_target = Some(pb);
                    self.open_menu(MenuKind::Entry, at);
                }
                // the header's + is doAct("files")
                if qout.add_media {
                    self.ask_files();
                }
                if let Some(text) = qout.osd.clone() {
                    self.osd = Some((text, self.now));
                }
            } else {
                // QueuePanel.qml: onVisibleChanged runs showCurrent() every time the panel becomes visible. The
                // panel's "was open" flag is reset here, because show() is only reached while it is open, so its
                // own reset would never run and showCurrent() would only ever fire on the first open.
                self.queue_panel.was_open = false;
            }
            if !self.hide_ui {
                self.title_bar(ui, full, full.top() + self.title_off);
            }
            if self.media_info.open {
                if crate::ui::media_info::show(ui, &mut self.icons, &self.theme, full, &mut self.media_info) {
                    self.media_info.open = false;
                }
            }
            // Bookmarks.qml (#120): the file's chapters and the user's own bookmarks
            if self.bookmarks.open {
                let src = self.current.clone().unwrap_or_default();
                let chapters = self.library.probe_cache.get(&src).map(|(_, i)| i.chapters.clone()).unwrap_or_default();
                let marks = self.library.bookmarks_of(&src);
                let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                let (closed, act) = crate::ui::bookmarks::show(ui, &mut self.icons, &self.theme, full, &mut self.bookmarks, &chapters, &marks, at);
                if closed {
                    self.bookmarks.open = false;
                }
                match act {
                    Some(crate::ui::bookmarks::Act::Seek(t)) => {
                        if let Some(p) = self.player.as_mut() {
                            p.seek((t * 1000.0) as i64);
                        }
                    }
                    Some(crate::ui::bookmarks::Act::Remove(i)) => {
                        let mut l = marks.clone();
                        if i < l.len() {
                            l.remove(i);
                            self.library.set_bookmarks(&src, l);
                        }
                    }
                    Some(crate::ui::bookmarks::Act::Rename(i, name)) => {
                        let mut l = marks.clone();
                        if i < l.len() {
                            l[i].1 = name;
                            self.library.set_bookmarks(&src, l);
                        }
                    }
                    Some(crate::ui::bookmarks::Act::Add) => {
                        let mut l = marks.clone();
                        l.push((at, String::new()));
                        l.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                        self.library.set_bookmarks(&src, l);
                    }
                    None => {}
                }
            }
            // Shortcuts.qml: F1 opens it over whatever is showing (Main.qml:1416 handles the key itself)
            if self.shortcuts.open {
                if crate::ui::shortcuts::show(ui, &mut self.icons, &self.theme, full, &mut self.shortcuts) {
                    self.shortcuts.open = false;
                }
            }
            // the settings window, over everything (Main.qml openSettings)
            if self.settings_window.open {
                let screen = full;
                let folders: Vec<std::path::PathBuf> = settings_list(&self.settings);
                let exts = self.extensions.installed.clone();
                let (cat_state, cat, cat_down, _) = crate::extensions::catalog();
                let msg = self.ext_message.clone();
                let mut cx = crate::ui::settings_window::Ctx { settings: &mut self.settings, player: self.player.as_mut(), sub_delay: &mut self.sub_delay, sub_speed: &mut self.sub_speed, sub_dur: &mut self.sub_dur, folders: &folders, extensions: &exts, ext_message: msg, catalog_state: cat_state, catalog: &cat, catalog_downloading: cat_down };
                let out = crate::ui::settings_window::show(ui, &mut self.icons, &self.theme, screen, &mut self.settings_window, &mut cx);
                if out.close {
                    self.settings_window.close();
                }
                if let Some(text) = out.osd.clone() {
                    self.osd = Some((text, self.now));
                }
                // ExtensionsPage.qml: the switch, Remove, and Find more extensions
                if let Some((id, on)) = out.ext_toggle.clone() {
                    self.extensions.set_enabled(&id, on);
                    log::line(&format!("extensions: {id} {}", if on { "on" } else { "off" }));
                    self.sync_extensions();
                }
                if let Some(id) = out.ext_remove.clone() {
                    if self.extensions.remove(&id) {
                        log::line(&format!("extensions: {id} removed"));
                        self.sync_extensions();
                    }
                }
                if out.ext_install_file {
                    // ExtensionsPage.qml: `Button { text: "Install from file…"; onClicked: fileDlg.open() }`
                    self.pick_extension();
                }
                if out.ext_catalog_retry {
                    crate::extensions::fetch_catalog(ui.ctx());
                }
                if let Some(id) = out.ext_install.clone() {
                    crate::extensions::install_from_catalog(ui.ctx(), &id);
                }
                if out.ext_browse {
                    crate::open_path(crate::extensions::Extensions::browse_url());
                    log::line("extensions: more extensions opened in the browser");
                }
                if out.add_folder {
                    self.ask_folder(true);
                }
                if out.rescan {
                    self.library.scan();
                }
                if let Some(url) = out.open_stream.clone() {
                    // NetworkPage.qml:55: the row plays the stream, so the settings close and it opens in the player
                    self.settings_window.close();
                    self.open_in_player(&url);
                }
                if let Some(url) = out.open_url.clone() {
                    // AboutPage.qml's LinkButtons: Qt.openUrlExternally, i.e. the system's browser
                    crate::open_path(&url);
                }
                if out.network {
                    // NetworkPage.qml:36: the settings close and the dialog opens
                    self.settings_window.close();
                    self.open_network();
                }
                // Main.qml:359 resetVideoFilters(): `const vf = Settings.defaultValue("vf"); Settings.set("vf", vf)` -
                // every filter back to its default from defaults.json:93-119, then the reference's own message
                if out.reset_vf {
                    for (k, v) in [
                        ("vf.upscale", "false"),
                        ("vf.hue", "0"),
                        ("vf.brightness", "100"),
                        ("vf.contrast", "100"),
                        ("vf.saturate", "100"),
                        ("vf.gamma", "1"),
                        ("vf.sharpen", "0"),
                        ("vf.grain", "0"),
                        ("vf.negate", "false"),
                        ("vf.posterize", "false"),
                        ("vf.gray", "false"),
                        ("vf.sepia", "0"),
                        ("vf.crop.t", "0"),
                        ("vf.crop.b", "0"),
                        ("vf.crop.l", "0"),
                        ("vf.crop.r", "0"),
                        ("vf.rotate", "0"),
                        ("vf.zoom", "1"),
                        ("vf.mirror", "false"),
                    ] {
                        match v {
                            "true" | "false" => self.settings.set_bool(k, v == "true"),
                            _ => self.settings.set_str(k, v),
                        }
                    }
                    self.osd = Some((crate::i18n::tr("Video filters reset").to_string(), self.now));
                    log::line("video filters: reset to their defaults");
                }
                if out.live_download {
                    // livesubs.cpp download(): into <data>/whisper, .part then rename, SHA-1 checked
                    let id = self.settings.get_str("liveModelId", "base");
                    let progress = std::sync::Arc::new(std::sync::Mutex::new(crate::livesubs::Progress::default()));
                    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let (p2, c2, id2) = (progress.clone(), cancel.clone(), id.clone());
                    std::thread::spawn(move || {
                        match crate::livesubs::download(&id2, p2, c2) {
                            Ok(()) => {
                                let path = crate::livesubs::model_path(&id2);
                                crate::log::line(&format!("live subs: the model is ready at {}", path.display()));
                            }
                            Err(e) => crate::log::line(&format!("live subs: the download failed: {e}")),
                        }
                    });
                    crate::log::line(&format!("live subs: downloading the {id} model, the size is shown on the row"));
                    self.osd = Some((crate::i18n::tr("Downloading the model…").to_string(), self.now));
                }
                if out.live_pick {
                    // a model file the user already has, instead of the path box
                    if let Some(f) = rfd::FileDialog::new().add_filter("Whisper model", &["bin"]).pick_file() {
                        self.settings.set_str("liveModel", &f.to_string_lossy());
                        crate::log::line(&format!("live subs: model file chosen: {}", f.display()));
                    }
                }
                if out.add_font {
                    self.ask_font_files();
                }
                if out.pick_soundfont {
                    // AudioPage.qml:49: `FileDialog { nameFilters: ["SoundFont (*.sf2 *.sf3)"] }`
                    if let Some(f) = rfd::FileDialog::new().add_filter("SoundFont", &["sf2", "sf3"]).pick_file() {
                        self.settings.set_str("soundfont", &f.to_string_lossy());
                        log::line(&format!("soundfont: chosen {}", f.display()));
                    }
                }
                if let Some(name) = out.remove_font.clone() {
                    // SubtitlesPage.qml:127-129: the trash button drops the font, deletes its copy, and puts the
                    // subtitle face back to the default when that font was the one in use
                    let list = crate::fonts::remove(&name);
                    crate::fonts::set_custom(&list);
                    let raw: Vec<String> = list.iter().map(|(n, f)| format!("{n}\t{f}")).collect();
                    self.settings.set_str_list("customFonts", &raw);
                    if self.settings.get_str("subFont", "Segoe UI") == name {
                        self.settings.set_str("subFont", "Segoe UI");
                    }
                    self.settings.save();
                    self.osd = Some((crate::i18n::fill("Removed {}", &[&name]), self.now));
                }
                if out.whatsnew {
                    // dialogs/WhatsNew.qml with `since: ""`, the same dialog the "…" menu opens
                    self.whatsnew = crate::ui::whatsnew::WhatsNew { open: true, since: String::new(), scroll: 0.0 };
                }
                if out.clear_positions {
                    // PrivacyPage.qml: "All saved playback positions and watched marks will be cleared."
                    self.library.positions.clear();
                    self.library.watched.clear();
                    self.library.save_library();
                    log::line("settings: playback positions and watched marks cleared");
                }
                if out.clear_watched {
                    self.library.watched.clear();
                    self.library.save_library();
                    log::line("settings: watched marks cleared");
                }
                if let Some(key) = out.pick_folder {
                    // FolderRow.qml's FolderDialog: the folder chosen is written to the setting
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.settings.set_str(key, &dir.to_string_lossy());
                        self.settings.save();
                        log::line(&format!("settings: {key} = {}", dir.display()));
                    }
                }
                if let Some(path) = out.open_folder {
                    // LibraryPage.qml:24 → Library::openPath (library.cpp:769): the folder opens in the file manager
                    crate::open_path(&path);
                }
                if let Some(path) = out.remove_folder {
                    // Main.qml removeFolder: out of the settings, then the library reads the folders again
                    let mut folders: Vec<String> = self.settings.get_str_list("mediaFolders");
                    folders.retain(|f| f != &path);
                    self.settings.set_str_list("mediaFolders", &folders);
                    self.library.set_folders(folders.into_iter().map(std::path::PathBuf::from).collect());
                    self.library.dir = None;
                    self.library.scan();
                    log::line(&format!("settings: removed folder {path}"));
                }
                if out.changed {
                    // library.cpp:95-100 setCleanNames(): "Clean up titles" changes the names the library shows
                    self.library.set_clean_names(self.settings.get_bool("cleanTitles", true));
                    // Theme.qml is a singleton that follows the settings live: the theme is built again here
                    self.theme = Theme::new(&self.settings, &self.extensions.installed);
                    log::line("settings: changed");
                }
            }
            // dialogs/SearchSubs.qml, over everything (DialogBox: a centred panel on a dark scrim)
            if self.search_subs.open {
                match crate::ui::search_subs::show(ui, &mut self.icons, &self.theme, full, &mut self.search_subs) {
                    crate::ui::search_subs::Out::Close => self.search_subs.open = false,
                    crate::ui::search_subs::Out::Loaded(path, remaining) => {
                        // SearchSubs.qml onDownloaded: subLang is kept, the file becomes the subtitle, and the OSD
                        // says how many downloads are left today
                        let langs = self.search_subs.langs.trim().to_string();
                        if !langs.is_empty() && self.settings.get_str("subLang", "") != langs {
                            self.settings.set_str("subLang", &langs);
                        }
                        self.load_subtitle_file(&path);
                        if let Some(left) = remaining {
                            self.osd = Some((crate::i18n::tr("Subtitle loaded · %1 downloads left today").replace("%1", &left.to_string()), self.now));
                        }
                        self.search_subs.open = false;
                    }
                    crate::ui::search_subs::Out::None => {}
                }
            }
            // Onboarding.qml, over the window below the title bar, until it is finished
            if self.onboarding.open {
                let act = crate::ui::onboarding::show(
                    ui,
                    &mut self.icons,
                    &self.theme,
                    full,
                    &mut self.onboarding,
                    &self.settings.get_str("accent", "#f28c1b"),
                    &self.settings.get_str("theme", "dark"),
                    &self.settings.get_str("uiLang", crate::i18n::DEFAULT_LANG),
                );
                use crate::ui::onboarding::Act;
                match act {
                    Act::None => {}
                    Act::Next => self.onboarding.step = (self.onboarding.step + 1).min(crate::ui::onboarding::STEPS - 1),
                    Act::Back => self.onboarding.step = self.onboarding.step.saturating_sub(1),
                    Act::LanguageNext(code) => {
                        self.settings.set_str("uiLang", code);
                        crate::i18n::set_lang(code);
                        self.onboarding.step = (self.onboarding.step + 1).min(crate::ui::onboarding::STEPS - 1);
                    }
                    Act::Language(code) => {
                        self.settings.set_str("uiLang", code);
                        crate::i18n::set_lang(code);
                        log::line(&format!("onboarding: language {code}"));
                    }
                    Act::Theme(key) => {
                        // Onboarding.qml's third theme is "system"; this port's name for the system's own choice is
                        // "auto" (her decision of 24 December 2026)
                        let key = if key == "system" { "auto" } else { key };
                        self.settings.set_str("theme", key);
                        self.theme = Theme::new(&self.settings, &self.extensions.installed);
                    }
                    Act::Accent(hex) => {
                        self.settings.set_str("accent", hex);
                        self.theme = Theme::new(&self.settings, &self.extensions.installed);
                    }
                    Act::Browse => {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.onboarding.folder = dir.to_string_lossy().to_string();
                        }
                    }
                    Act::SkipFolder => self.onboarding.folder.clear(),
                    Act::SetDefault => {
                        let (_, note) = crate::default_player::set_default();
                        self.onboarding.default_result = note;
                    }
                    Act::Finish => {
                        // Onboarding.qml finish(): onboarded, then the folder is added
                        self.settings.set_bool("onboarded", true);
                        if !self.onboarding.folder.is_empty() {
                            let mut folders: Vec<String> = self.settings.get_str_list("mediaFolders");
                            if !folders.iter().any(|f| f == &self.onboarding.folder) {
                                folders.push(self.onboarding.folder.clone());
                                self.settings.set_str_list("mediaFolders", &folders);
                                self.library.set_folders(folders.into_iter().map(std::path::PathBuf::from).collect());
                                self.library.dir = None;
                                self.library.scan();
                            }
                        }
                        log::line(&format!("onboarding: finished, folder {:?}", self.onboarding.folder));
                        self.onboarding.open = false;
                    }
                }
                ctx.request_repaint();
            }
            // dialogs/NewPlaylist.qml, over everything (DialogBox: a centred panel on a dark scrim)
            if self.new_playlist.open {
                let out = crate::ui::new_playlist::show(ui, &mut self.icons, &self.theme, full, &mut self.new_playlist, &mut self.thumbs);
                match out {
                    crate::ui::new_playlist::Out::Close => self.new_playlist.open = false,
                    crate::ui::new_playlist::Out::PickFiles => self.ask_playlist_files(),
                    crate::ui::new_playlist::Out::PickCover => self.ask_playlist_cover(),
                    crate::ui::new_playlist::Out::Save => {
                        // NewPlaylist.qml:13 `name.text.trim() || qsTr("New playlist")` - the name, or the translated
                        // "New playlist" when the field is left empty. It was stored as the English words, so an
                        // Arabic interface got a playlist called "New playlist".
                        let name = if self.new_playlist.name.trim().is_empty() {
                            crate::i18n::tr("New playlist").to_string()
                        } else {
                            self.new_playlist.name.trim().to_string()
                        };
                        let srcs: Vec<String> = self.new_playlist.files.iter().map(|p| p.to_string_lossy().to_string()).collect();
                        self.library.create_playlist(&name, srcs, &self.new_playlist.cover);
                        self.library.save_library();
                        // Main.qml:302: navigate({ view: "playlists", pl: i })
                        self.nav.view = "playlists".to_string();
                        self.nav.pl = Some(Pl::One(self.library.playlists.len().saturating_sub(1)));
                        self.new_playlist.open = false;
                        self.osd = Some((crate::i18n::tr("Playlist \"%1\" created").replace("%1", &name), self.now));
                    }
                    crate::ui::new_playlist::Out::None => {}
                }
            }
            // dialogs/Network.qml, over everything
            if let Some(rx) = &self.net_pick {
                if let Ok(mut picked) = rx.try_recv() {
                    if let Some(p) = picked.pop() {
                        self.network.sync = p.to_string_lossy().to_string();
                        self.network.sync_on = true;
                    }
                    self.net_pick = None;
                }
            }
            if self.network.open {
                match crate::ui::network::show(ui, &mut self.icons, &self.theme, full, &mut self.network) {
                    crate::ui::network::Out::Close => self.network.open = false,
                    crate::ui::network::Out::Browse => {
                        if self.net_pick.is_none() {
                            let (tx, rx) = std::sync::mpsc::channel();
                            std::thread::spawn(move || {
                                let picked = rfd::FileDialog::new().set_title("Play another media synchronously").pick_files().unwrap_or_default();
                                let _ = tx.send(picked);
                            });
                            self.net_pick = Some(rx);
                        }
                    }
                    crate::ui::network::Out::Open => {
                        // Main.qml:285-291, the dialog's result taken the way the reference takes it
                        let urls = self.network.urls.clone();
                        let name = self.network.name.trim().to_string();
                        let extra = if self.network.sync_on { self.network.sync.trim().to_string() } else { String::new() };
                        let list: Vec<String> = urls
                            .split_whitespace()
                            .map(|s| s.trim().to_string())
                            // Main.qml:301 `System.isLink(u)` (#177: ftp, ftps, ftpes, sftp and smb too)
                            .filter(|u| crate::links::is_link(u))
                            .collect();
                        if list.is_empty() {
                            self.osd = Some((crate::i18n::tr("No valid URL entered").to_string(), self.now));
                        } else {
                            // Settings.set("networkHistory", list.concat(old.filter(not in list)).slice(0, 30))
                            let mut hist = self.settings.get_str_list("networkHistory");
                            let mut merged: Vec<String> = list.clone();
                            for u in hist.drain(..) {
                                if !merged.contains(&u) {
                                    merged.push(u);
                                }
                            }
                            merged.truncate(30);
                            self.settings.set_str_list("networkHistory", &merged);
                            if !name.is_empty() {
                                self.library.create_playlist(&name, list.clone(), "");
                                self.library.save_library();
                            }
                            if !extra.is_empty() {
                                // Engine.qml: `Object.assign({}, en.extra); list.forEach(u => x[u] = r.extra); en.extra = x`
                                for u in &list {
                                    self.net_extra.insert(u.clone(), extra.clone());
                                }
                            }
                            let paths: Vec<std::path::PathBuf> = list.iter().map(std::path::PathBuf::from).collect();
                            let _ = self.library.add_sources_full(&paths, true, false);
                            self.library.save_library();
                            // addSources() then plays the first of what it added
                            if let Some(u) = list.first() {
                                self.play_item(u);
                            }
                        }
                        self.network.open = false;
                    }
                    crate::ui::network::Out::None => {}
                }
            }
            // dialogs/WhatsNew.qml, over everything
            if self.whatsnew.open {
                if crate::ui::whatsnew::show(ui, &mut self.icons, &self.theme, full, &mut self.whatsnew) {
                    self.whatsnew.open = false;
                }
            }
            // dialogs/Ask.qml, over everything
            if self.add_channels.open {
                match crate::ui::add_channels::show(ui, &mut self.icons, &self.theme, full, &mut self.add_channels) {
                    crate::ui::add_channels::Out::Close => self.add_channels.open = false,
                    crate::ui::add_channels::Out::Browse => self.ask_channels(),
                    crate::ui::add_channels::Out::Add(where_, name) => {
                        // ChannelsView.qml:30-34: Channels.add(where, name) - and its two answers
                        self.add_channels.open = false;
                        let trimmed = where_.trim().to_string();
                        if trimmed.is_empty() {
                            return;
                        }
                        match self.channels.add(&trimmed, &name) {
                            Ok(id) => {
                                crate::log::line(&format!("channels: list {id} added ({trimmed})"));
                                self.osd = Some((crate::i18n::tr("Loading the channel list…").to_string(), self.now));
                            }
                            // Channels.cpp:201-204: a fresh list that cannot be read is not kept, and its error is
                            // what the dialog says (AddChannels.qml's error line)
                            Err(e) => {
                                crate::log::line(&format!("channels: add {trimmed} failed: {e}"));
                                self.osd = Some((crate::i18n::tr(&e).to_string(), self.now));
                            }
                        }
                    }
                    crate::ui::add_channels::Out::None => {}
                }
            }
            // the window repaints only on input: while a conversion runs, ask for the next frame (the reference's QML
            // redraws continuously, which is how its progress bar and the title bar's pill move)
            if self.convert.job.busy() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            // the job runs whether or not its dialog shows: "Run in background" only hides the dialog
            if self.convert.open || self.convert.job.busy() {
                self.convert.poll();
            }
            if self.convert.open {
                if crate::ui::convert::show(ui, &mut self.icons, &self.theme, full, &mut self.convert) {
                    self.convert.open = false;
                }
                // Convert.qml:88 ctl.osd(...): "Run in background" leaves a line over the window
            }
            // the dialog's own OSD line ("Run in background", or a background job that has ended)
            if let Some(n) = self.convert.note.take() {
                self.osd = Some((n, self.now));
            }
            if self.ask.open {
                let out = crate::ui::ask::show(ui, &mut self.icons, &self.theme, full, &mut self.ask);
                match out {
                    crate::ui::ask::Out::Close => {
                        // askStop's "Keep going in the background": hideToBackground()
                        if self.take_ask_target("convert-stop").is_some() {
                            self.convert.open = false;
                            self.osd = Some((crate::i18n::tr("Still working in the background: %1").replace("%1", &self.convert.name), self.now));
                        }
                        self.ask.open = false;
                    }
                    crate::ui::ask::Out::Ok(i) => {
                        let srcs = self.ask.srcs.clone();
                        self.library.add_to_playlist(i, &srcs);
                        self.library.save_library();
                        self.ask.open = false;
                        let name = self.library.playlists.get(i).map(|p| p.name.clone()).unwrap_or_default();
                        self.osd = Some((crate::i18n::tr("Added to %1").replace("%1", &name), self.now));
                    }
                    crate::ui::ask::Out::Text(v) => {
                        // Ask.qml mode "prompt": the rename applies only when something is left after trimming
                        if self.take_ask_target("names").is_some() {
                            // Main.qml:161: the count that changed, or the line that says none did
                            let text = v.trim().to_string();
                            if !text.is_empty() {
                                let srcs = self.ask.srcs.clone();
                                let n = self.library.remove_from_names(&srcs, &text);
                                let line = if n > 0 {
                                    crate::i18n::count(n, "%1 names changed", "لم يتغيّر اسم", "تغيّر اسم واحد", "تغيّر اسمان", "تغيّرت %1 أسماء", "تغيّر %1 اسمًا")
                                } else {
                                    crate::i18n::tr("No name contains this text").to_string()
                                };
                                crate::log::line(&format!("names: {text:?} -> {line}"));
                                self.osd = Some((line, self.now));
                            }
                        }
                        if self.take_ask_target("rename-list").is_some() {
                            let id = self.rename_list_id.clone();
                            if self.channels.rename(&id, &v) {
                                crate::log::line(&format!("channels: list {id} renamed to {:?}", v.trim()));
                            }
                        }
                        if let Some(i) = self.take_ask_target("rename") {
                            let name = v.trim().to_string();
                            if !name.is_empty() {
                                self.library.rename_playlist(i, &name);
                                crate::log::line(&format!("playlist {i} renamed to {name:?}"));
                            }
                        }
                        self.ask.open = false;
                    }
                    crate::ui::ask::Out::Confirm => {
                        // askStop's "Stop": job.cancel() only - the dialog stays, back to its idle state (the
                        // reference's ask belongs to the dialog, not to the window, so stopping does not close it)
                        if self.take_ask_target("convert-stop").is_some() {
                            self.convert.job.cancel();
                            self.ask.open = false;
                            crate::log::line("askStop: stopped");
                        }
                        // Main.qml:246: the open playlist closes first, the ones after it move up a place
                        if let Some(i) = self.take_ask_target("delete") {
                            let name = self.library.playlists.get(i).map(|p| p.name.clone()).unwrap_or_default();
                            match self.nav.pl {
                                Some(Pl::One(open)) if open == i => self.nav.pl = None,
                                Some(Pl::One(open)) if open > i => self.nav.pl = Some(Pl::One(open - 1)),
                                _ => {}
                            }
                            self.library.delete_playlist(i);
                            crate::log::line(&format!("playlist {i} ({name:?}) deleted"));
                        }
                        self.ask.open = false;
                    }
                    crate::ui::ask::Out::None => {}
                }
            }
            // Engine.qml:34 (Connections onChanged): the fast-seek setting is a player property, put on the player the
            // moment it changes rather than at the next file
            {
                let fs = self.settings.get_bool("fastSeek", false);
                if self.fast_seek_applied != Some(fs) {
                    if let Some(p) = self.player.as_mut() {
                        p.set_fast_seek(fs);
                        self.fast_seek_applied = Some(fs);
                    }
                }
            }
            // Engine.qml:69-79: the playlist read answers on its own thread; when it does, the menu opens where the
            // badge was (or the one-quality line is said, if the playlist listed no heights at all)
            if let Some(rx) = self.quality_rx.take() {
                match rx.try_recv() {
                    Ok((src, hs)) => {
                        self.quality_list.insert(src.clone(), hs.clone());
                        if self.current.as_deref() == Some(src.as_str()) {
                            self.open_quality_menu(&src, hs);
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.quality_rx = Some(rx),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                }
            }
            // the menu, over everything
            if let Some(at) = self.menu_at {
                let items = if self.menu_kind == MenuKind::Player {
                    let (audio_tracks, audio_track, spu_tracks, spu_track) = match self.player.as_ref() {
                        Some(p) => (p.audio_tracks(), p.audio_track(), p.spu_tracks(), p.spu_track()),
                        None => (Vec::new(), -1, Vec::new(), -1),
                    };
                    let ctx = menu::Ctx {
                        playing: self.player.as_ref().map(|p| p.playing()).unwrap_or(false),
                        recording: self.player.as_ref().map(|p| p.recording).unwrap_or(false),
                        has_media: self.player.is_some(),
                        dvd: self.player.as_ref().map(|p| p.is_dvd()).unwrap_or(false),
                        dvd_titles: self.player.as_ref().map(|p| p.titles()).unwrap_or_default(),
                        dvd_title: self
                            .player
                            .as_ref()
                            .map(|p| p.current_title())
                            .unwrap_or(-1),
                        trash_after: self.settings.get_bool("trashAfter", false),
                        rate: self.pb.rate,
                        repeat: self.settings.get_str("repeat", "off"),
                        shuffle: self.settings.get_bool("shuffle", false),
                        auto_next: self.settings.get_bool("autoNext", true),
                        jump: self.settings.get_str("jump", "10").parse::<i64>().unwrap_or(10),
                        muted: self.pb.muted,
                        hidden_ui: self.hide_ui,
                        fullscreen: crate::window_frame::fullscreen(&self.ctx),
                        audio_tracks,
                        audio_track,
                        spu_tracks,
                        spu_track,
                        subs_files: self.subs_tracks.iter().map(|(l, _)| l.clone()).collect(),
                        subs_active: self.subs_active,
                        // Subtitles.qml:197 canSync: a file track is active and it has cues to sync against
                        subs_can_sync: self.subs_active >= 0 && !self.subs.is_empty(),
                        aspect: self.settings.get_str("aspect", ""),
                        mirror: self.settings.get_bool("vf.mirror", false),
                        audio_only: self.settings.get_bool("audioOnly", false),
                        stats_on: self.stats.open,
                        has_lyrics: self.lyrics.is_some(),
                        lyrics_on: self.lyrics_on,
                        marks: self.current.as_ref().map(|s| self.library.bookmarks_of(s).len()).unwrap_or(0),
                        ab_a: self.ab_a,
                        ab_b: self.ab_b,
                        upscale: self.settings.get_bool("vf.upscale", false),
                    };
                    menu::player_items(&ctx)
                } else if self.menu_kind == MenuKind::Channel {
                    channel_items(&self.channels, &self.channel_url)
                } else if self.menu_kind == MenuKind::Channels {
                    channels_more_items(&self.channels, self.settings.get_bool("tvLogos", true))
                } else if self.menu_kind == MenuKind::Playlist { menu::playlist_items(matches!(self.menu_playlist, Some(None))) } else if self.menu_kind == MenuKind::Folder { menu::folder_items() } else if matches!(self.menu_kind, MenuKind::Entry | MenuKind::EntryCard) { menu::entry_items(self.entry_watched, self.entry_playlist_pos(), self.entry_ffmpeg(), self.sel.len(), self.entry_target.as_ref().map(|p| self.sel.contains(&p.to_string_lossy().to_string())).unwrap_or(false), self.menu_kind == MenuKind::EntryCard, self.entry_target.as_ref().map(|p| crate::library::is_remote(&p.to_string_lossy())).unwrap_or(false)) } else if self.menu_kind == MenuKind::Title { menu::title_items(self.stats.open, self.current.is_some(), self.current.as_ref().map(|p| crate::library::is_remote(p)).unwrap_or(false), self.player.as_ref().map(|p| p.recording).unwrap_or(false), self.current.as_ref().map(|p| crate::trash::can_trash(p)).unwrap_or(false)) } else if self.menu_kind == MenuKind::BrowserMore {
                    let pl_open = self.nav.view == "playlists" && self.nav.pl.is_some();
                    menu::browser_more_items(pl_open, self.browser.sort_key == "name")
                } else if self.menu_kind == MenuKind::Side { menu::side_items(&self.nav.side_mode, self.settings.get_bool("navExpanded", false)) } else if self.menu_kind == MenuKind::Quality {
                    let (src, hs) = self.quality_items_for.clone().unwrap_or_default();
                    let now = self.stream_q.get(&src).copied().unwrap_or(0);
                    menu::quality_items(&hs, now)
                } else { menu::media_items() };
                // A menu that has just appeared makes itself the one popup; another popup opened in the same frame
                // (a text field's) closes it instead. A menu merely being redrawn does not claim again, or it would
                // take the screen back from the field's menu every frame.
                let prev_at: Option<egui::Pos2> = ui.ctx().data(|d| d.get_temp(egui::Id::new("menu-prev-at")));
                // whether a menu was open on the last pass: a press that opens a menu in this pass must not also
                // close it (the press that opened the title menu is outside the menu's own rect)
                let prev_open: bool = ui.ctx().data(|d| d.get_temp(egui::Id::new("menu-prev-open"))).unwrap_or(false);
                let just_opened = !prev_open || prev_at != Some(at);
                if prev_at != Some(at) {
                    menu::claim(ui.ctx(), menu::OWNER_APP);
                }
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("menu-prev-at"), at));
                let (picked, close) = if menu::owns(ui.ctx(), menu::OWNER_APP) {
                    // ContextMenu.qml:65-74: the arrow keys move the chosen row and Return, Space or Right runs it
                    let keyed = menu::keys(ui.ctx(), &items, &mut self.menu_sub);
                    let (picked, close) = menu::show(ui, &mut self.icons, &self.theme, at, &items, &mut self.menu_sub);
                    match keyed {
                        Some(a) => (Some(a), true),
                        None => (picked, close),
                    }
                } else {
                    // another popup owns the screen, so this one closes without drawing
                    self.menu_at = None;
                    (None, true)
                };
                if let Some(action) = picked {
                    match action {
                        // the four EditMenu items are the text fields' own business, applied by text_model.rs
                        menu::Action::EditCut
                        | menu::Action::EditCopy
                        | menu::Action::EditPaste
                        | menu::Action::EditSelectAll => {}
                        // only the TV channels' list picker hands these out; it handles them where it draws its popup
                        menu::Action::Pick(_) => {}
                        // ChannelsView.qml channelMenu(): play, favourite or not, copy the address
                        menu::Action::PlayChannel => {
                            let url = self.channel_url.clone();
                            self.open_in_player(&url);
                        }
                        menu::Action::ToggleFavouriteChannel => {
                            let url = self.channel_url.clone();
                            self.channels.toggle_favourite(&url);
                        }
                        menu::Action::CopyChannelLink => {
                            ui.ctx().copy_text(self.channel_url.clone());
                            self.osd = Some((crate::i18n::tr("Link copied").to_string(), self.now));
                            crate::log::line("channels: link copied");
                        }
                        menu::Action::AddChannelList => {
                            // ChannelsView.qml:30 addList(): dialogs/AddChannels.qml
                            self.add_channels.open_now();
                        }
                        menu::Action::RenameChannelList => {
                            // ChannelsView.qml:50: Ask.qml in "prompt" mode with the list's own name
                            if let Some(l) = self.channels.current() {
                                let id = l.id.clone();
                                let name = l.name.clone();
                                self.ask = crate::ui::ask::Ask {
                                    open: true,
                                    title: "Rename this list".to_string(),
                                    mode: crate::ui::ask::Mode::Prompt,
                                    value: name,
                                    focus: true,
                                    select_all: true,
                                    ..Default::default()
                                };
                                self.ask_target = Some(("rename-list", 0));
                                self.rename_list_id = id;
                            }
                        }
                        // ChannelsView.qml:48: `Settings.set("tvLogos", Settings.values.tvLogos === false)`
                        menu::Action::OpenExtensions => {
                            self.settings_window.open = true;
                            self.settings_window.page = "extensions";
                            self.settings_window.query.clear();
                            self.settings_window.st.scroll = 0.0;
                        }
                        menu::Action::ToggleTvLogos => {
                            let now = !self.settings.get_bool("tvLogos", true);
                            self.settings.set_bool("tvLogos", now);
                            self.settings.save();
                            crate::log::line(&format!("channels: show logos {now}"));
                        }
                        menu::Action::RefreshChannelList => {
                            let ok = self.channels.refresh();
                            crate::log::line(&format!("channels: list {} read again: {ok}", self.channels.list));
                        }
                        menu::Action::RemoveChannelList => {
                            let gone = self.channels.list.clone();
                            self.channels.remove_current();
                            self.channels_scroll = 0.0;
                            crate::log::line(&format!("channels: list {gone} removed, now {}", self.channels.list));
                        }
                        menu::Action::OpenFiles => self.ask_files(),
                        menu::Action::OpenFolder => self.ask_folder(false),
                        menu::Action::AddMediaFolder => self.ask_folder(true),
                        // Main.qml:895: the "…" menu's network row opens the same dialog
                        // Main.qml:1266-1269: the title menu's rows that the port can back
                        menu::Action::NewPlaylist => {
                            if !self.new_playlist.open {
                                self.new_playlist = crate::ui::new_playlist::NewPlaylist { open: true, ..Default::default() };
                            }
                        }
                        // Main.qml:548-566 originalSize(): the window to the picture's own size, or the message
                        menu::Action::OriginalSize => {
                            let c = self.ctx.clone();
                            self.original_size(&c);
                        }
                        // Main.qml:1276 / Playback.qml:195 (#172)
                        menu::Action::MoveToTrash => self.trash_current(),
                        menu::Action::ToggleTrashAfter => {
                            let on = !self.settings.get_bool("trashAfter", false);
                            self.settings.set_bool("trashAfter", on);
                            log::line(&format!("trashAfter: {}", if on { "on" } else { "off" }));
                        }
                        menu::Action::Snapshot => self.snapshot(),
                        menu::Action::DvdMenu => self.show_dvd_menu(),
                        menu::Action::DvdTitle(i) => {
                            if let Some(p) = self.player.as_mut() {
                                p.set_title(i as i32);
                            }
                        }
                        menu::Action::Record => {
                            let c = self.ctx.clone();
                            self.toggle_record(&c);
                        }
                        // ControlBar.qml:78-81: the height is remembered and the media opened again from where it is
                        menu::Action::StreamQuality(h) => {
                            if let Some((src, _)) = self.quality_items_for.clone() {
                                self.set_stream_quality(&src, h);
                            }
                        }
                        // Main.qml:187-188: Rescan (F5) and Sort by name/date
                        menu::Action::BrowserRescan => {
                            self.library.scan();
                            // Main.qml:193: the same line the F5 path shows
                            self.osd = Some((crate::i18n::tr("Rescanning the library…").to_string(), self.now));
                            log::line(&format!("osd: {}", crate::i18n::tr("Rescanning the library…")));
                        }
                        menu::Action::BrowserSort => {
                            let key = if self.browser.sort_key == "name" { "date" } else { "name" };
                            if self.browser.sort_key == key {
                                self.browser.sorted_desc = !self.browser.sorted_desc;
                            } else {
                                self.browser.sort_key = key;
                                self.browser.sorted_desc = false;
                            }
                            self.library.sorted_desc = self.browser.sorted_desc;
                            self.library.set_sort_key(self.browser.sort_key);
                            self.library.sort();
                        }
                        menu::Action::Shortcuts => {
                            if !self.shortcuts.open {
                                self.shortcuts.build(&self.settings);
                                self.shortcuts.open = true;
                            }
                        }
                        menu::Action::WhatsNew => {
                            self.whatsnew = crate::ui::whatsnew::WhatsNew { open: true, since: String::new(), scroll: 0.0 };
                        }
                        menu::Action::NetworkStream => self.open_network(),
                        menu::Action::PlayItem => {
                            if let Some(p) = self.entry_target.clone() {
                                self.play_item(&p.to_string_lossy());
                            }
                        }
                        // Main.qml:227 (#176): one file in a window of its own
                        menu::Action::NewWindow => {
                            if let Some(p) = self.entry_target.clone() {
                                self.play_in_new_window(&[p.to_string_lossy().to_string()]);
                            }
                        }
                        // #49 Main.qml:139-152 selActions(): the rows that act on the whole selection
                        menu::Action::SubsFile(i) => {
                            // Subtitles.qml:88-95 select(i): the file track is the one that shows, so the video's
                            // own subtitle track is turned off
                            if let Some(p) = self.player.as_mut() {
                                p.set_spu(-1);
                            }
                            self.select_subs_track(i as i32);
                        }
                        menu::Action::SubsAddFile => self.ask_subtitle_file(),
                        menu::Action::SelPlay
                        | menu::Action::SelAddToPlaylist
                        | menu::Action::SelToggleWatched
                        | menu::Action::SelRemoveFromNames
                        | menu::Action::SelOriginalNames
                        | menu::Action::SelRemove => self.run_sel_action(action),
                        menu::Action::SelToggle => {
                            if let Some(p) = self.entry_target.clone() {
                                let src = p.to_string_lossy().to_string();
                                if !self.sel.remove(&src) {
                                    self.sel.insert(src.clone());
                                }
                                self.sel_anchor = Some(src);
                            }
                        }
                        menu::Action::AddToPlaylist => {
                            if let Some(p) = self.entry_target.clone().or_else(|| self.current.clone().map(std::path::PathBuf::from)) {
                                self.add_to_playlist(vec![p.to_string_lossy().to_string()]);
                            }
                        }
                        menu::Action::PlaylistMoveUp | menu::Action::PlaylistMoveDown => {
                            // Main.qml:229-230: movePlaylistItem(nav.pl, it.src, p.srcs[i - 1], false) / [i + 1], true
                            if let (Some(pl), Some(target)) = (self.open_playlist_index(), self.entry_target.clone()) {
                                let src = target.to_string_lossy().to_string();
                                let up = matches!(action, menu::Action::PlaylistMoveUp);
                                if let Some(p) = self.library.playlists.get(pl) {
                                    if let Some(i) = p.srcs.iter().position(|x| *x == src) {
                                        let other = if up { i.checked_sub(1) } else { p.srcs.get(i + 1).map(|_| i + 1) };
                                        if let Some(j) = other {
                                            let target_src = p.srcs[j].clone();
                                            self.library.move_playlist_item(pl, &src, &target_src, !up);
                                            self.library.save_library();
                                        }
                                    }
                                }
                            }
                        }
                        menu::Action::RemoveFromPlaylist => {
                            // Main.qml:232: library.removeFromPlaylist(nav.pl, [it.src])
                            if let (Some(pl), Some(target)) = (self.open_playlist_index(), self.entry_target.clone()) {
                                self.library.remove_from_playlist(pl, &[target.to_string_lossy().to_string()]);
                                self.library.save_library();
                            }
                        }
                        menu::Action::RemoveFromLibrary => {
                            // Main.qml:163 removeItems([src]): `if (current && srcs.indexOf(current.src) >= 0) pb.stop()`,
                            // then `library.remove(srcs)` (library.cpp: the item leaves the list, the file stays)
                            if let Some(p) = self.entry_target.clone() {
                                let src = p.to_string_lossy().to_string();
                                if self.current.as_deref() == Some(src.as_str()) {
                                    self.stop_playback();
                                }
                                self.library.remove_sources(&[src]);
                            }
                        }
                        // Main.qml:224: "Compress or convert…" — the dialog, with the file's own facts
                        menu::Action::Convert => {
                            // the title menu's row acts on what plays (Main.qml:1273 `convertDialog(current)`)
                            if let Some(p) = self.entry_target.clone().or_else(|| self.current.clone().map(std::path::PathBuf::from)) {
                                let src = p.to_string_lossy().to_string();
                                let item = self.library.items.iter().find(|i| i.path == p).cloned();
                                let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                                let dur = self.library.durations.get(&p).map(|ms| *ms as f64 / 1000.0).unwrap_or(0.0);
                                let height = item.as_ref().map(|_| 0).unwrap_or(0);
                                let audio = item.map(|i| i.kind == crate::library::Kind::Audio).unwrap_or(false);
                                let name = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or(src.clone());
                                self.convert.open_for(&src, &name, bytes, dur, height, audio);
                            }
                        }
                        // Engine.qml:99 setByFfmpeg(): the extension in or out of the list, then the same setting
                        menu::Action::ToggleByFfmpeg => {
                            if let Some(p) = self.entry_target.clone() {
                                let src = p.to_string_lossy().to_string();
                                if let Some(ext) = std::path::Path::new(&src).extension().map(|e| e.to_string_lossy().to_lowercase()) {
                                    let on = !crate::ui::main_window::by_ffmpeg(&self.settings, &src);
                                    crate::ui::main_window::set_by_ffmpeg(&mut self.settings, &ext, on);
                                    self.settings.save();
                                    log::line(&format!("ffmpeg: .{ext} files are {} played through FFmpeg", if on { "now" } else { "no longer" }));
                                }
                            }
                        }
                        menu::Action::ToggleWatched => {
                            // Main.qml:221 `library.setWatched([src], !library.watched[src])`
                            if let Some(p) = self.entry_target.clone() {
                                let src = p.to_string_lossy().to_string();
                                if self.entry_watched {
                                    self.library.watched.remove(&src);
                                } else {
                                    self.library.watched.insert(src);
                                }
                                self.library.save_library();
                            }
                        }
                        // Main.qml:246-256 sideMenu's folder branch
                        menu::Action::FolderOpen => {
                            if let Some(p) = self.entry_target.clone() {
                                self.open_dir(&p);
                            }
                        }
                        menu::Action::FolderPlayAll | menu::Action::FolderShuffle => {
                            // Main.qml:250-251: `library.items.filter(i => Lib.under(i.src, path) && i.type ===
                            // Lib.typeOf(nav.view))`, sorted, the first one plays and the list is the queue; Shuffle
                            // play takes the same list in a random order
                            let d = self.entry_target.clone().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                            let want_audio = self.nav.view == "music";
                            let mut list: Vec<crate::library::Item> = self
                                .library
                                .items
                                .iter()
                                .filter(|i| i.kind != crate::library::Kind::Folder)
                                .filter(|i| (i.kind == crate::library::Kind::Audio) == want_audio)
                                .filter(|i| crate::library::under(&i.path.to_string_lossy(), &d))
                                .cloned()
                                .collect();
                            list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                            if list.is_empty() {
                                self.osd = Some((crate::i18n::tr("No files in this folder").to_string(), self.now));
                            } else {
                                if matches!(action, menu::Action::FolderShuffle) {
                                    let mut seed = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.as_nanos() as u64)
                                        .unwrap_or(1)
                                        | 1;
                                    let mut n = list.len();
                                    while n > 1 {
                                        seed ^= seed << 13;
                                        seed ^= seed >> 7;
                                        seed ^= seed << 17;
                                        let j = (seed % n as u64) as usize;
                                        list.swap(n - 1, j);
                                        n -= 1;
                                    }
                                }
                                let first = list[0].path.to_string_lossy().to_string();
                                log::line(&format!("folder menu: playing {} item(s) under {d}, first {first}", list.len()));
                                self.play_item(&first);
                                self.queue_list = Some(list);
                            }
                        }
                        menu::Action::FolderReveal => {
                            if let Some(p) = self.entry_target.clone() {
                                crate::open_path(&p.to_string_lossy());
                            }
                        }
                        menu::Action::RevealFolder => {
                            // Main.qml:222 `library.reveal(it.src)`
                            if let Some(p) = self.entry_target.clone() {
                                crate::library::reveal(&p);
                            }
                        }
                        menu::Action::Bookmark => {
                            if let Some(src) = self.current.clone() {
                                let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                                let mut l = self.library.bookmarks_of(&src);
                                l.push((at, String::new()));
                                l.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                                self.library.set_bookmarks(&src, l);
                            }
                        }
                        menu::Action::Bookmarks => self.bookmarks.open = true,
                        // Main.qml playerMenu: `pb.jumpMark(1)` / `pb.jumpMark(-1)`, the same step the
                        // Shift+N / Shift+P keys run
                        menu::Action::JumpMarkNext => self.run_action(ui.ctx(), "nextChapter", false),
                        menu::Action::JumpMarkPrev => self.run_action(ui.ctx(), "prevChapter", false),
                        menu::Action::MediaInfo => {
                            // Main.qml:223 `dialog("dialogs/MediaInfo.qml", { it: library.item(it.src) })`; the title
                            // menu's row is mediaInfo(), which acts on `current`
                            if let Some(p) = self.entry_target.clone().or_else(|| self.current.clone().map(std::path::PathBuf::from)) {
                                let src = p.to_string_lossy().to_string();
                                let info = self.library.probe_cache.get(&src).map(|(_, i)| i.clone()).unwrap_or_default();
                                let size = self.library.items.iter().find(|i| i.path == p).map(|i| i.size).unwrap_or(0);
                                crate::log::line(&format!("media info: {src}"));
                                self.media_info = crate::ui::media_info::MediaInfo::from_item(&p, size, &info);
                            } else {
                                crate::log::line("media info: no entry target");
                            }
                        }
                        menu::Action::PlaylistPlay | menu::Action::PlaylistShuffle => {
                            // Main.qml:238-239: the playlist's own sources (All media: the whole library, sorted),
                            // the first one plays and the whole list is the queue; shuffle picks one at random
                            let target = self.menu_playlist.unwrap_or(None);
                            let srcs: Vec<String> = match target {
                                None => self.library.view("videos", "").iter().map(|i| i.path.to_string_lossy().to_string()).collect(),
                                Some(i) => self.library.playlists.get(i).map(|p| p.srcs.clone()).unwrap_or_default(),
                            };
                            let mut list: Vec<crate::library::Item> = srcs
                                .iter()
                                .filter_map(|s| self.library.items.iter().find(|it| it.path.to_string_lossy() == *s).cloned())
                                .collect();
                            if list.is_empty() {
                                self.osd = Some((crate::i18n::tr("Playlist is empty").to_string(), self.now));
                            } else {
                                let shuffle = matches!(action, menu::Action::PlaylistShuffle);
                                if shuffle {
                                    // Main.qml:96 shufflePlay(): Fisher-Yates over the list, then its first plays
                                    let mut seed = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.as_nanos() as u64)
                                        .unwrap_or(1)
                                        | 1;
                                    let mut n = list.len();
                                    while n > 1 {
                                        seed ^= seed << 13;
                                        seed ^= seed >> 7;
                                        seed ^= seed << 17;
                                        let j = (seed % n as u64) as usize;
                                        list.swap(n - 1, j);
                                        n -= 1;
                                    }
                                    let label = crate::i18n::count_label(list.len());
                                    self.osd = Some((crate::i18n::tr("Shuffle: %1").replace("%1", &label), self.now));
                                }
                                let first = list[0].path.to_string_lossy().to_string();
                                self.play_item(&first);
                                // Playback.qml:50 ctl.queueList = list
                                self.queue_list = Some(list);
                            }
                        }
                        menu::Action::PlaylistExport => {
                            // Main.qml:310-316 exportPlaylist(): nothing to write when the list is empty
                            let target = self.menu_playlist.unwrap_or(None);
                            let (name, srcs) = match target {
                                None => ("All media".to_string(), self.library.view("videos", "").iter().map(|i| i.path.to_string_lossy().to_string()).collect::<Vec<_>>()),
                                Some(i) => match self.library.playlists.get(i) {
                                    Some(p) => (p.name.clone(), p.srcs.clone()),
                                    None => (String::new(), Vec::new()),
                                },
                            };
                            if srcs.is_empty() {
                                self.osd = Some((crate::i18n::tr("Playlist is empty").to_string(), self.now));
                            } else {
                                self.ask_export_playlist(name, srcs);
                            }
                        }
                        menu::Action::PlaylistCover => {
                            if let Some(Some(i)) = self.menu_playlist {
                                self.ask_playlist_cover_for(i);
                            }
                        }
                        menu::Action::PlaylistRename => {
                            // Main.qml:243: Ask.qml in "prompt" mode, the name already in the field
                            if let Some(Some(i)) = self.menu_playlist {
                                if let Some(p) = self.library.playlists.get(i) {
                                    self.ask = crate::ui::ask::Ask {
                                        open: true,
                                        title: "Rename".to_string(),
                                        mode: crate::ui::ask::Mode::Prompt,
                                        value: p.name.clone(),
                                        focus: true,
                                        select_all: true,
                                        ..Default::default()
                                    };
                                    self.ask_target = Some(("rename", i));
                                }
                            }
                        }
                        menu::Action::PlaylistDelete => {
                            // Main.qml:246: Ask.qml in "confirm" mode, "Delete playlist?" over the name
                            if let Some(Some(i)) = self.menu_playlist {
                                if let Some(p) = self.library.playlists.get(i) {
                                    self.ask = crate::ui::ask::Ask {
                                        open: true,
                                        title: "Delete playlist?".to_string(),
                                        mode: crate::ui::ask::Mode::Confirm,
                                        text: p.name.clone(),
                                        ok_label: "Delete".to_string(),
                                        ..Default::default()
                                    };
                                    self.ask_target = Some(("delete", i));
                                }
                            }
                        }
                        menu::Action::Settings(page) => {
                            self.quick.open = false;
                            self.settings_window.open = true;
                            self.settings_window.page = page;
                            self.settings_window.query.clear();
                            self.settings_window.st = Default::default();
                        }
                        menu::Action::About => {
                            self.quick.open = false;
                            self.settings_window.open = true;
                            self.settings_window.page = "about";
                            self.settings_window.query.clear();
                            self.settings_window.st = Default::default();
                        }
                        menu::Action::Quit => {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        menu::Action::PlayPause => self.toggle_play(ui.ctx()),
                        menu::Action::HideUi => self.toggle_hide_ui(),
                        // Playback.qml:361-362, the same as the P and N keys: next is step(1); prev goes back to
                        // the start of a file that is past 3 s
                        menu::Action::Next => self.step(1, false),
                        menu::Action::Prev => {
                            let at = self.player.as_ref().map(|p| p.time() as f64 / 1000.0).unwrap_or(0.0);
                            if at > 3.0 {
                                self.seek_to(0.0);
                            } else {
                                self.step(-1, false);
                            }
                        }
                        menu::Action::Stop => self.stop_playback(),
                        // Main.qml:1248/1272: statsOn = !statsOn
                        menu::Action::ToggleStats => {
                            if self.stats.open {
                                self.stats.close();
                            } else {
                                self.stats.open = true;
                            }
                        }
                        // Subtitles.qml toggleLyrics(): the lyrics screen and the cover take turns (Y)
                        menu::Action::ToggleLyrics => {
                            if self.lyrics.is_some() {
                                self.lyrics_on = !self.lyrics_on;
                                log::line(&format!("lyrics: screen {}", if self.lyrics_on { "on" } else { "off" }));
                            }
                        }
                        menu::Action::ToggleList => self.browser.list = !self.browser.list,
                        menu::Action::ToggleUpscale => {
                            let on = !self.settings.get_bool("vf.upscale", false);
                            self.settings.set_bool("vf.upscale", on);
                            self.settings.save();
                            self.osd = Some((crate::i18n::tr(if on { "Sharp upscaling on" } else { "Sharp upscaling off" }).to_string(), self.now));
                        }
                        menu::Action::AbSetA => self.ab_set("a"),
                        menu::Action::AbSetB => self.ab_set("b"),
                        menu::Action::AbClear => self.ab_clear(false),
                        menu::Action::Fullscreen => crate::window_frame::toggle_fullscreen(ui.ctx()),
                        // Main.qml:1291 / 1338 (#143): the small window's row
                        menu::Action::Pip => self.toggle_pip(ui.ctx()),
                        menu::Action::Speed(r) => self.set_rate(r),
                        // Main.qml:1230: the Aspect ratio rows set their setting and nothing else
                        menu::Action::SetStr(k, v) => self.settings.set_str(k, v),
                        // Main.qml:1233-1234: Rotate 90° is the next quarter turn, Mirror flips its setting
                        menu::Action::Rotate90 => {
                            let r: i64 = self.settings.get_str("vf.rotate", "0").parse().unwrap_or(0);
                            self.settings.set_str("vf.rotate", &format!("{}", (r + 90) % 360));
                        }
                        menu::Action::ToggleSetting(k) => {
                            let v = self.settings.get_bool(k, false);
                            self.settings.set_bool(k, !v);
                        }
                        menu::Action::RepeatCycle => {
                            let next = match self.settings.get_str("repeat", "off").as_str() {
                                "off" => "one",
                                "one" => "all",
                                _ => "off",
                            };
                            self.settings.set_str("repeat", next);
                            let name = match next {
                                "one" => "Current",
                                "all" => "All",
                                _ => "Off",
                            };
                            self.osd = Some((crate::i18n::tr("Repeat: %1").replace("%1", &name), self.now));
                        }
                        menu::Action::Shuffle => {
                            let v = !self.settings.get_bool("shuffle", false);
                            self.settings.set_bool("shuffle", v);
                        }
                        menu::Action::AutoNext => {
                            let v = !self.settings.get_bool("autoNext", true);
                            self.settings.set_bool("autoNext", v);
                        }
                        menu::Action::JumpForward | menu::Action::JumpBack => {
                            let jump = self.settings.get_str("jump", "10").parse::<i64>().unwrap_or(10);
                            let step = if action == menu::Action::JumpForward { jump } else { -jump };
                            if let Some(p) = self.player.as_ref() {
                                let now = p.time() as f64 / 1000.0;
                                self.seek_to((now + step as f64).max(0.0));
                            }
                        }
                        menu::Action::QuickPanel(tab) => {
                            self.quick.open = true;
                            if !tab.is_empty() {
                                self.quick.tab = tab;
                            }
                            self.queue_panel.open = false;
                        }
                        menu::Action::Mute => {
                            self.pb.muted = !self.pb.muted;
                            if let Some(p) = self.player.as_mut() {
                                p.set_muted(self.pb.muted);
                            }
                        }
                        menu::Action::AudioTrack(id) => {
                            if let Some(p) = self.player.as_mut() {
                                p.set_audio_track(id);
                            }
                        }
                        menu::Action::SpuTrack(id) => {
                            self.pick_spu_track(id);
                        }
                        menu::Action::DelayMinus | menu::Action::DelayPlus => {
                            let d = if action == menu::Action::DelayPlus { 0.1 } else { -0.1 };
                            self.sub_delay = ((self.sub_delay + d) * 100.0).round() / 100.0;
                            if let Some(p) = self.player.as_mut() {
                                p.set_spu_delay(self.sub_delay);
                            }
                            self.osd = Some((crate::i18n::tr("Subtitle delay %1 s").replace("%1", &format!("{:.1}", self.sub_delay)), self.now));
                        }
                        menu::Action::Queue => {
                            self.in_player = true;
                            self.queue_panel.open = !self.queue_panel.open;
                        }
                        menu::Action::None => {}
                        menu::Action::HideSidebar => {
                            self.side_hidden = true;
                            self.settings.set_bool("sideHidden", true);
                        }
                        // Main.qml:203-210 toggleQueue() / toggleSide(): in the player the queue panel, otherwise the
                        // sidebar switches between the library and the queue; and the labels toggle
                        menu::Action::ToggleQueue => {
                            if self.in_player {
                                let on = self.settings.get_bool("queuePanel", false);
                                self.settings.set_bool("queuePanel", !on);
                                if on {
                                    self.quick.open = false;
                                }
                            } else {
                                if self.settings.get_bool("navExpanded", false) {
                                    self.settings.set_bool("navExpanded", false);
                                }
                                if self.nav.side_mode == "queue" && !self.side_hidden {
                                    self.nav.side_mode = "view".to_string();
                                    self.side_hidden = true;
                                    self.settings.set_bool("sideHidden", true);
                                } else {
                                    self.nav.side_mode = "queue".to_string();
                                    self.side_hidden = false;
                                    self.settings.set_bool("sideHidden", false);
                                }
                            }
                        }
                        menu::Action::ToggleNavExpanded => {
                            let on = self.settings.get_bool("navExpanded", false);
                            self.settings.set_bool("navExpanded", !on);
                        }
                    }
                }
                if close && !just_opened {
                    self.menu_at = None;
                    self.menu_sub = None;
                }
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("menu-prev-open"), self.menu_at.is_some()));
            }
            // Select.qml's popup for the TV channels' list picker: a C.Popup, so it is drawn over the page, not in
            // it, and it closes on Escape, on a pick, and on a click outside its box and itself
            if self.nav.view == "tv" && !self.in_player && self.channels_ui.list_open {
                if let Some(box_rect) = self.pick_rect {
                    let items: Vec<menu::Item> = self
                        .pick_choices
                        .iter()
                        .enumerate()
                        .map(|(i, (id, name))| menu::Item {
                            label: name.clone(),
                            icon: "",
                            kbd: "",
                            action: menu::Action::Pick(i),
                            disabled: false,
                            sep: false,
                            header: false,
                            checked: self.channels.list == *id,
                            accent: false,
                            danger: false,
                            sub: Vec::new(),
                        })
                        .collect();
                    // Select.qml `y:` — below the box, or above it when the list does not fit below and there is
                    // more room above it; `width: Math.max(root.width, 200)`
                    let h = menu::height(&items);
                    let win = ui.ctx().screen_rect();
                    let below = win.bottom() - box_rect.bottom() - 8.0;
                    let above = box_rect.top() - 8.0;
                    let y = if h > below && above > below { box_rect.top() - 4.0 - h } else { box_rect.bottom() + 4.0 };
                    let width = box_rect.width().max(200.0);
                    let (picked, close) = menu::show_width(ui, &mut self.icons, &self.theme, pos2(box_rect.left(), y), &items, &mut self.menu_sub, width);
                    if let Some(menu::Action::Pick(i)) = picked {
                        // ChannelsView.qml: `onPicked: v => { Channels.list = v; … }`; Channels.cpp sets the list
                        // and the group goes back to all of them, the grid to its top
                        if let Some((id, _)) = self.pick_choices.get(i) {
                            self.channels.set_list(id.clone());
                            self.channels_scroll = 0.0;
                            crate::log::line(&format!("channels: list {}", id));
                        }
                    }
                    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    if close || escape {
                        self.channels_ui.list_open = false;
                    }
                }
            }
            // Main.qml #osd: a short message over the top of the window (Main.qml:1142-1148), gone after a moment
            if let Some((text, at)) = self.osd.clone() {
                let age = self.now - at;
                if age > 1.75 {
                    self.osd = None;
                } else {
                    let fade = if age > 1.5 { ((1.75 - age) / 0.25).clamp(0.0, 1.0) } else { (age / 0.25).clamp(0.0, 1.0) } as f32;
                    // the OSD can carry a file name or a folder name
                    // measured shaped, drawn through `t::t_left_top`: the marks (harakat) are painted on their own,
                    // and a galley laid out from `shape()` would leave them out of the string entirely
                    let galley = ui.painter().layout_no_wrap(crate::shape::shape(&text).into_owned(), t::font(13.0), Color32::WHITE);
                    let w = galley.size().x + 28.0;
                    let h = galley.size().y + 12.0;
                    // Main.qml:1144 `y: 16` is 16 below the top of the picture, not of the window: the title bar sits
                    // above it (and goes away with the bars in full screen)
                    let top = full.top() + if self.hide_ui { 0.0 } else { TITLE_H } + 16.0;
                    // A deliberate departure from the reference at the owner's request: the reference centres the OSD
                    // on the content item (Main.qml:1142-1148) and draws the queue panel over it (Main.qml:1102-1106),
                    // so a wide OSD line runs under the panel's header. The OSD keeps its band and its look, but
                    // centres on the part of the picture the panel does not cover, so it is never cut.
                    let mut cx = full.center().x;
                    if self.queue_panel.open && self.in_player && std::env::var("YPLAYER_OSD_CENTRE").map(|v| v != "window").unwrap_or(true) {
                        let qw = crate::ui::queue_panel::WIDTH;
                        cx = if crate::i18n::rtl() { full.left() + qw + (full.width() - qw) / 2.0 } else { full.left() + (full.width() - qw) / 2.0 };
                    }
                    let box_rect = Rect::from_min_size(pos2(cx - w / 2.0, top), vec2(w, h));
                    ui.painter().rect_filled(box_rect, 20.0, Color32::from_black_alpha((0.8 * fade * 255.0) as u8));
                    t::t_left_top(
                        ui.painter(),
                        pos2(box_rect.center().x - galley.size().x / 2.0, box_rect.center().y - galley.size().y / 2.0),
                        &text,
                        13.0,
                        Color32::from_white_alpha((255.0 * fade) as u8),
                    );
                    ui.ctx().request_repaint();
                }
            }
            // Main.qml:1153-1170 #172: "%1 moved to the %2" with Undo, ten seconds, above the OSD (z 7 over z 6)
            if let Some((src, name)) = self.trashed.clone() {
                let at = self.trashed_at.unwrap_or(self.now);
                if self.now - at > 10.0 {
                    self.trashed = None;
                    self.trashed_at = None;
                } else {
                    ui.ctx().request_repaint();
                    let theme = self.theme.clone();
                    let text = crate::i18n::tr("%1 moved to the %2").replace("%1", &name).replace("%2", crate::trash::name());
                    // `width: Math.min(implicitWidth, 420); elide: Text.ElideMiddle`
                    let mut label = text.clone();
                    let mut galley = ui.painter().layout_no_wrap(crate::shape::shape(&label).into_owned(), t::font(13.0), Color32::WHITE);
                    if galley.size().x > 420.0 {
                        let chars: Vec<char> = label.chars().collect();
                        let mut keep = chars.len().saturating_sub(2);
                        while keep >= 8 {
                            let head = keep / 2;
                            let tail = keep - head;
                            let head_s: String = chars[..head].iter().collect();
                            let tail_s: String = chars[chars.len() - tail..].iter().collect();
                            let cut = format!("{head_s}\u{2026}{tail_s}");
                            let g = ui.painter().layout_no_wrap(crate::shape::shape(&cut).into_owned(), t::font(13.0), Color32::WHITE);
                            if g.size().x <= 420.0 {
                                label = cut;
                                galley = g;
                                break;
                            }
                            keep -= 2;
                        }
                    }
                    let _ = &label;
                    let label_w = galley.size().x.min(420.0);
                    let undo_label = crate::i18n::tr("Undo");
                    let undo_w = ui.painter().layout_no_wrap(undo_label.to_string(), t::font(13.0), Color32::WHITE).size().x + 24.0;
                    // Button.qml with `compact: true`: 30 tall, its label plus 24 wide
                    let row_w = label_w + 10.0 + undo_w + 10.0 + 30.0;
                    let w = row_w + 24.0;
                    let h = 44.0;
                    let top = full.top() + if self.hide_ui { 0.0 } else { TITLE_H } + 16.0;
                    let bar = Rect::from_min_size(pos2(full.center().x - w / 2.0, top), vec2(w, h));
                    ui.painter().rect_filled(bar, 22.0, Color32::from_black_alpha(230));
                    let cy = bar.center().y;
                    let mut row = crate::ui::layout::Dir::leading(bar.left() + 12.0, bar.right() - 12.0, 10.0);
                    let text_rect = row.take(label_w, 22.0, cy);
                    ui.painter().galley(
                        pos2(text_rect.center().x - galley.size().x / 2.0, text_rect.center().y - galley.size().y / 2.0),
                        galley,
                        Color32::WHITE,
                    );
                    let undo_rect = row.take(undo_w, 30.0, cy);
                    let undo_resp = ui.interact(undo_rect, egui::Id::new("trashundo"), Sense::click());
                    let undo = undo_resp.clicked();
                    ui.painter().rect_filled(undo_rect, crate::theme::RADIUS, if undo_resp.hovered() { theme.accent2() } else { theme.accent });
                    t::t(ui.painter(), undo_rect.center(), Align2::CENTER_CENTER, undo_label, 13.0, theme.accent_text);
                    let _ = undo_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let x_rect = row.take(30.0, 30.0, cy);
                    let closed = icon_button::show(ui, &mut self.icons, &theme, x_rect, &IconButton::new("x").tip(crate::i18n::tr("Close")));
                    // Playback.qml:218-224 undoTrash(): the file goes back where it was, or the bar says it could not
                    if undo {
                        if crate::trash::restore(&src) {
                            self.library.scan();
                            self.osd = Some((crate::i18n::tr("%1 is back").replace("%1", &name), self.now));
                            crate::log::line(&format!("restored {src}"));
                        } else {
                            self.osd = Some((
                                crate::i18n::tr("Could not put %1 back. It is still in the %2.")
                                    .replace("%1", &name)
                                    .replace("%2", crate::trash::name()),
                                self.now,
                            ));
                            crate::log::line(&format!("restore failed {src}"));
                        }
                        self.trashed = None;
                        self.trashed_at = None;
                    } else if closed {
                        self.trashed = None;
                        self.trashed_at = None;
                    }
                }
            }
            // Main.qml: while files are dragged over the window, "Drop to add" over the accent
            let dragging = ui.ctx().input(|i| !i.raw.hovered_files.is_empty())
                && !self.new_playlist.open && !self.ask.open && self.dialog.is_none();
            if dragging {
                ui.painter().rect_filled(full, 0.0, self.theme.accent_soft);
                ui.painter().rect_stroke(full.shrink(1.5), 0.0, egui::Stroke::new(3.0_f32, self.theme.accent), egui::StrokeKind::Inside);
                crate::controls::t::t(ui.painter(), full.center(), egui::Align2::CENTER_CENTER, crate::i18n::tr("Drop to add"), 20.0, self.theme.text);
            }
            // SpeedPopup.qml (#168): the speed choices, above the control bar's speed cell and over everything else
            if self.speed_popup.open {
                match self.speed_at {
                    Some(at) => {
                        let soute = crate::ui::speed_popup::show(ui, &self.theme, at, self.pb.rate, self.speed_popup.opened_at, self.now);
                        if soute.close {
                            self.speed_popup.open = false;
                            self.speed_popup.closed_at = self.now;
                        }
                        if let Some(d) = soute.step {
                            self.step_speed(d);
                        }
                        if let Some(v) = soute.set_speed {
                            self.set_speed(v);
                        }
                        if let Some(v) = soute.moved {
                            self.slider_speed(v);
                        }
                    }
                    None => self.speed_popup.open = false,
                }
            }
            // the search fields' right-click menus, drawn last of all: the queue panel and the settings window are
            // drawn after the library, so a menu drawn inside the browser had their scrollbars painted over it
            crate::ui::text_model::show_menu(ui, &mut self.icons, &self.theme, &mut self.browser.edit_menu, &mut self.browser.query, &mut self.browser.sel, false, false, menu::OWNER_BROWSER_FIELD);
            if self.settings_window.open {
                crate::ui::text_model::show_menu(ui, &mut self.icons, &self.theme, &mut self.settings_window.edit_menu, &mut self.settings_window.query, &mut self.settings_window.sel, false, false, menu::OWNER_SETTINGS_FIELD);
            }
        });
        // Main.qml:1335-1337 (#61): `awake` follows what plays - 2 for a video (the screen stays on), 1 for a song
        // (the machine stays awake, the screen may sleep), 0 when nothing plays. keep_awake() only calls the system
        // when the level changes, so this runs every frame and the machine is asked once per change.
        let playing = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
        let audio_now = self
            .current
            .as_ref()
            .map(|src| self.library.items.iter().any(|i| i.path.to_string_lossy() == *src && i.kind == crate::library::Kind::Audio))
            .unwrap_or(false);
        crate::keep_awake::keep_awake(crate::keep_awake::level_for(playing, audio_now));
        // The cursor is not in a frame, so this line is the only way to see which icon won: egui keeps the last one
        // any widget asked for, and the title bar and the resize edges are drawn in that order. Written when the icon
        // changes, and after any key press - so a pointer held still on the video, an edge or a button can be read
        // out without moving it (her report, 23 December 2026: the hand everywhere).
        let asked = ctx.output(|o| o.cursor_icon);
        if self.cursor_sample || self.cursor_logged != Some(asked) {
            self.cursor_sample = false;
            self.cursor_logged = Some(asked);
            log::line(&format!("cursor: {}", cursor_name(asked)));
        }
        // YPLAYER_FPS=1: one line a second saying how many frames were drawn, what one cost, and how many pictures
        // libVLC delivered in the same time - the numbers behind a CPU report, off unless asked for
        if std::env::var("YPLAYER_FPS").is_ok() {
            self.fps_frames += 1;
            self.fps_ms += draw_t0.elapsed().as_secs_f64() * 1000.0;
            let (delivered, shown, held, _) = match self.player.as_ref() {
                Some(p) => p.counters(),
                None => (0, 0, 0, 0),
            };
            if self.fps_since == 0.0 {
                self.fps_since = self.now;
                self.fps_delivered = delivered;
            } else if self.now - self.fps_since >= 1.0 {
                let span = self.now - self.fps_since;
                let fps = self.fps_frames as f64 / span;
                log::line(&format!(
                    "fps: {:.1} drawn/s over {:.2} s, {:.2} ms per drawn frame, libVLC {} delivered/s, {} shown, {} held",
                    fps,
                    span,
                    self.fps_ms / self.fps_frames.max(1) as f64,
                    (delivered.saturating_sub(self.fps_delivered)) as f64 / span,
                    shown,
                    held
                ));
                self.fps_since = self.now;
                self.fps_frames = 0;
                self.fps_ms = 0.0;
                self.fps_delivered = delivered;
            }
        }
        // diagnostic (0.8.313): a draw that itself took long, with the phase boundaries the caller can see
        {
            let ms = draw_t0.elapsed().as_secs_f64() * 1000.0;
            if ms > 50.0 {
                log::line(&format!("draw: {ms:.1} ms in one update"));
            }
        }
        // the vmem callback needs the context to ask for the repaint that shows a picture (src/vlc_player.rs)
        if let Some(p) = self.player.as_mut() {
            p.attach_ctx(ctx);
        }
        // The picture wakes the UI now: the vmem callback asks for one repaint per delivered picture (see
        // `Shared::ctx` in src/vlc_player.rs), so this used to draw 50 times a second for a 25 fps video. The 60 ms
        // floor keeps the clock and the progress bar moving when nothing arrives.
        if self.in_player {
            // while pictures arrive they ask for their own repaint; the floor is only for the times nothing does -
            // paused, buffering, a still frame - so the clock and the progress bar keep moving
            let playing_now = self.player.as_ref().map(|p| p.playing()).unwrap_or(false);
            if !playing_now {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        self.settings.save();
    }
}

/// The name a cursor is logged under: the icons this app asks for by name, everything else as "Other".
fn cursor_name(icon: egui::CursorIcon) -> &'static str {
    use egui::CursorIcon as C;
    match icon {
        C::Default => "Default",
        C::None => "None",
        C::PointingHand => "PointingHand",
        C::ResizeHorizontal => "ResizeHorizontal",
        C::ResizeVertical => "ResizeVertical",
        C::ResizeNwSe => "ResizeNwSe",
        C::ResizeNeSw => "ResizeNeSw",
        C::Text => "Text",
        C::Grab => "Grab",
        C::Grabbing => "Grabbing",
        C::NotAllowed => "NotAllowed",
        C::Crosshair => "Crosshair",
        _ => "Other",
    }
}

/// ChannelsView.qml channelMenu(): Play in the accent, the favourite row that says which way it goes, Copy link
fn channel_items(ch: &crate::channels::Channels, url: &str) -> Vec<menu::Item> {
    let mut play = menu::Item::row("Play", "play", "", menu::Action::PlayChannel, false);
    play.accent = true;
    let fav = if ch.is_favourite(url) { "Remove from favorites" } else { "Add to favorites" };
    vec![
        play,
        menu::Item::row(fav, "star", "", menu::Action::ToggleFavouriteChannel, false),
        menu::Item::row("Copy link", "link", "", menu::Action::CopyChannelLink, false),
    ]
}

/// ChannelsView.qml moreMenu(): the same entries in the same order. All of them work: "Find lists in Extensions…"
/// opens the extensions page, "Show logos" toggles `tvLogos` and the logos are fetched (logos.rs), "Rename this
/// list…" uses the Ask dialog's prompt mode, and a list can be given as a link. (The comment here said the opposite
/// until 0.8.229, three versions after the rows went live; corrected in the documentation audit.)
fn channels_more_items(ch: &crate::channels::Channels, logos: bool) -> Vec<menu::Item> {
    let mut v: Vec<menu::Item> = Vec::new();
    v.push(menu::Item::row("Add a channel list…", "plus", "", menu::Action::AddChannelList, false));
    v.push(menu::Item::row("Find lists in Extensions…", "puzzle", "", menu::Action::OpenExtensions, false));
    v.push(menu::Item::sep());
    let mut show_logos = menu::Item::row("Show logos", "ph_video", "", menu::Action::ToggleTvLogos, false);
    show_logos.checked = logos;
    v.push(show_logos);
    if let Some(l) = ch.current() {
        v.push(menu::Item::row("Load this list again", "refresh", "", menu::Action::RefreshChannelList, false));
        // ChannelsView.qml:50: only a list this port holds itself can be renamed (an extension's cannot)
        v.push(menu::Item::row("Rename this list…", "general", "", menu::Action::RenameChannelList, false));
        let mut remove = menu::Item::row("Remove this list", "trash", "", menu::Action::RemoveChannelList, false);
        remove.danger = true;
        v.push(remove);
        let _ = l;
    }
    v
}

/// Settings → Library → media folders (a list of paths)
fn settings_list(settings: &Settings) -> Vec<std::path::PathBuf> {
    settings.get_str_list("mediaFolders").into_iter().map(std::path::PathBuf::from).collect()
}

/// Writes one picture as PNG or JPG. libVLC's RV32 lands in memory as B, G, R, X on a little-endian machine, so the
/// bytes are swapped the way the stage swaps them before it draws.
fn save_picture(frame: &crate::vlc_player::Frame, file: &str) -> bool {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w == 0 || h == 0 || frame.pixels.len() < w * h {
        return false;
    }
    let mut img = image::RgbImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let p = frame.pixels[y * w + x];
            img.put_pixel(x as u32, y as u32, image::Rgb([p.r(), p.g(), p.b()]));
        }
    }
    img.save(file).is_ok()
}

/// Engine.qml:128-129 (#144): the preferred audio language (Settings → Audio), as libVLC's own media option - the
/// first two letters of each code, "en,nl". A file without one of them plays its own default track.
pub fn open_options(settings: &crate::settings::Settings, src: &str) -> Vec<String> {
    open_options_len(settings, src, 0.0, 0, false)
}
/// Engine.qml:15-22 applyFx(), for the player that is running: the filter chain as libvlccore wants it (comma
/// separated) and every setting of it, with a signature so the same values are not pushed twice (difference #4).
fn audio_fx_live(settings: &crate::settings::Settings) -> (String, Vec<(String, f32)>, String) {
    let num = |k: &str, d: f32| settings.get_str(k, &d.to_string()).parse::<f32>().unwrap_or(d);
    let mut names: Vec<&str> = Vec::new();
    let mut opts: Vec<(String, f32)> = Vec::new();
    if settings.get_bool("compOn", false) {
        names.push("compressor");
        for (k, n, d) in [
            ("comp.threshold", "compressor-threshold", -11.0),
            ("comp.ratio", "compressor-ratio", 4.0),
            ("comp.knee", "compressor-knee", 5.0),
            ("comp.attack", "compressor-attack", 25.0),
            ("comp.release", "compressor-release", 100.0),
            ("comp.makeup", "compressor-makeup-gain", 7.0),
        ] {
            opts.push((n.to_string(), num(k, d)));
        }
    }
    if settings.get_bool("reverbOn", false) {
        names.push("spatializer");
        for (k, n, d) in [
            ("reverb.size", "spatializer-roomsize", 8.0),
            ("reverb.width", "spatializer-width", 10.0),
            ("reverb.wet", "spatializer-wet", 4.0),
            ("reverb.dry", "spatializer-dry", 5.0),
            ("reverb.damp", "spatializer-damp", 5.0),
        ] {
            opts.push((n.to_string(), num(k, d) / 10.0));
        }
    }
    if settings.get_bool("widenOn", false) {
        names.push("stereo_widen");
        for (k, n, d) in [
            ("widen.delay", "stereowiden-delay", 20.0),
            ("widen.feedback", "stereowiden-feedback", 0.2),
            ("widen.crossfeed", "stereowiden-crossfeed", 0.3),
            ("widen.dry", "stereowiden-dry-mix", 0.8),
        ] {
            opts.push((n.to_string(), num(k, d)));
        }
    }
    let sig = format!("{}|{:?}", names.join(","), opts);
    (names.join(","), opts, sig)
}

/// Main.qml:1320-1352 with #168's guard: whether the top and the bottom bar are shown in full screen. Each bar has
/// its own timer, as the reference has `fsTop` and `fsBottom` separately: the pointer at the top edge brings the top
/// bar only. `since_enter` is how long ago full screen was entered and `guard` how long the edge trigger stays
/// ignored; each bar's hide time moves forward while the pointer is near its own edge.
#[allow(clippy::too_many_arguments)]
fn fs_bars(
    fullscreen: bool,
    since_enter: f64,
    guard: f64,
    in_top: bool,
    in_bottom: bool,
    hide_after: f64,
    top_hide_at: &mut f64,
    bottom_hide_at: &mut f64,
    now: f64,
) -> (bool, bool) {
    if !fullscreen {
        *top_hide_at = now + hide_after;
        *bottom_hide_at = now + hide_after;
        return (false, false);
    }
    if since_enter < guard {
        // the window is still growing: the pointer shows nothing, so nothing can flash
        return (false, false);
    }
    if in_top {
        *top_hide_at = now + hide_after;
    }
    if in_bottom {
        *bottom_hide_at = now + hide_after;
    }
    (in_top || now < *top_hide_at, in_bottom || now < *bottom_hide_at)
}

pub fn open_options_len(settings: &crate::settings::Settings, src: &str, seconds: f64, sq: u32, soft: bool) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    // Engine.qml:111 (Engine.qml's `midiRe`): a MIDI file is played by libVLC's FluidSynth with the SoundFont chosen in
    // Settings → Audio, or the built-in FluidR3 Mono when none is chosen. First, as in the reference, so nothing after
    // it can stand in the way.
    let lower = src.to_ascii_lowercase();
    if [".mid", ".midi", ".kar", ".rmi", ".smf"].iter().any(|e| lower.ends_with(e)) {
        let chosen = settings.get_str("soundfont", "");
        let sf = if chosen.is_empty() { crate::settings::builtin_soundfont() } else { Some(chosen) };
        // (her decision of 28 December 2026: without the file beside the program the MIDI plays without its
        // instruments, and the log says so - nothing stops)
        match sf {
            Some(p) => options.push(format!(":soundfont={p}")),
            None => crate::log::line("midi: no SoundFont, playing without sound"),
        }
    }
    // Engine.qml:104-107 (#145): no damaged frames in a file. After a seek or a resume, frames whose reference frames
    // are missing come out with grey blocks; without them the last good picture stays until a whole one. A stream is
    // better with a few damaged blocks than with a frozen picture, so this is for files only.
    let is_url = src.contains("://") && !src.starts_with("file:");
    if !is_url {
        options.push(":no-avcodec-corrupted".to_string());
    }
    // Engine.qml:130-133 (#127/#167): streams in several qualities never play above the chosen height. A quality
    // picked in the badge is the best up to that height and no lower while the connection allows; without one, the
    // Settings → Playback ceiling applies.
    let mq: u32 = settings.get_str("maxQuality", "0").parse().unwrap_or(0);
    if sq > 0 {
        options.push(format!(":adaptive-maxheight={sq}"));
        options.push(format!(":preferred-resolution={sq}"));
        options.push(":adaptive-logic=highest".to_string());
    } else if mq > 0 {
        options.push(format!(":adaptive-maxheight={mq}"));
        options.push(format!(":preferred-resolution={mq}"));
    }
    // Engine.qml:136-141 (#141): the network buffer, in seconds. HLS and DASH keep their own buffer and do not follow
    // network-caching, so 30 and 60 seconds stretch that one too. Before the extra options, so those still win.
    let nb: i64 = settings.get_str("netBuffer", "0").parse().unwrap_or(0);
    if nb > 0 {
        options.push(format!(":network-caching={}", nb * 1000));
        if nb >= 30 {
            options.push(format!(":adaptive-livedelay={}", nb * 1000));
            options.push(format!(":adaptive-maxbuffer={}", nb * 2000));
        }
    }
    // Engine.qml:142 (#123): the user's own options, on every media as `:name=value`
    for a in extra_args(settings) {
        options.push(format!(":{}", &a[2..]));
    }
    // Engine.qml:118-127 (#159/#171): decoding on the graphics card, asked for by name. libVLC's own choice stayed on
    // the processor on Windows with this video output, and on Linux it is VA-API, whose pictures are copied back from
    // the card, so Automatic is the processor there and VA-API only on request.
    // Engine.qml:108 `hwOn()`: `!ctl.pb.dvdRe.test(src)` - a disc never goes through the graphics card, and :128 puts
    // the processor in its place with `:avcodec-hw=none` (plus `:no-videotoolbox` on macOS): a disc's menus and its
    // image subtitles are drawn into the picture by libVLC, which it cannot do with the card's own pictures.
    // Engine.qml:127: a file that must be decoded on the processor (Subtitles.qml:89 softPicture(), #174) is treated
    // like a disc: the card's own pictures never carry libVLC's image subtitles
    let disc = crate::dvd::is_disc(src) || soft;
    let hw = settings.get_str("hwDecode", "auto");
    if disc {
        options.push(":avcodec-hw=none".to_string());
        if cfg!(target_os = "macos") {
            options.push(":no-videotoolbox".to_string());
        }
    } else if hw == "off" {
        options.push(":avcodec-hw=none".to_string());
    } else if cfg!(target_os = "windows") {
        options.push(format!(":avcodec-hw={}", if hw == "dxva2" { "dxva2" } else { "d3d11va" }));
        // Engine.qml:130-134 (#171, #163): one thread hands the graphics card its work. With more (libVLC's default) one
        // of them could wait for room for its picture while the film is paused - the paused pictures keep all the room -
        // give up after a second, and after the pause the picture stood still or came with coloured blocks. (A video the
        // card turns out not to decode is opened again with all the processor's threads: see checkPicture, not ported.)
        options.push(":avcodec-threads=1".to_string());
    } else if cfg!(target_os = "linux") {
        options.push(format!(":avcodec-hw={}", if hw == "vaapi" { "vaapi" } else { "none" }));
    }
    // Engine.qml:112-116 (#126): deinterlacing off / on (default: libVLC decides), sound only (no picture is
    // decoded), and power saving (H.264's in-loop filter skipped, the decoder's faster shortcuts, no post-processing)
    match settings.get_str("deinterlace", "auto").as_str() {
        "off" => options.push(":deinterlace=0".to_string()),
        "on" => options.push(":deinterlace=1".to_string()),
        _ => {}
    }
    // Engine.qml:112-116 (#126): sound only. The reference pushes `:no-video`, and that is what the Windows build
    // ships. On this box's libVLC (3.0.16) `:no-video` ends the input at once - measured with a bare libVLC, no
    // program around it (docs/differences.md) - so a Linux build asks for a dummy video output instead: the picture
    // is decoded and thrown away rather than not decoded at all, which costs the decoding `:no-video` saves but
    // plays. Her decision, 2026-12-24: keep the reference's option on Windows, use the provable one on Linux.
    if settings.get_bool("audioOnly", false) {
        if cfg!(target_os = "linux") {
            options.push(":vout=dummy".to_string());
        } else {
            options.push(":no-video".to_string());
        }
    }
    if settings.get_bool("powerSave", false) {
        options.push(":avcodec-skiploopfilter=4".to_string());
        options.push(":avcodec-fast".to_string());
        options.push(":postproc-q=0".to_string());
    }
    // Engine.qml:15-22 applyFx(): VLC's own audio filters with the reference's settings and its defaults.json values.
    // The reference sets them as variables on the player object; here they go on the media as options, which is the
    // public way to the same filters (logged in docs/differences.md). The equalizer is not in this string: it goes on
    // the player through libvlc_media_player_set_equalizer, as vlcplayer.cpp does.
    let num = |k: &str, d: f32| settings.get_str(k, &d.to_string()).parse::<f32>().unwrap_or(d);
    let mut filters: Vec<&str> = Vec::new();
    let mut fx: Vec<String> = Vec::new();
    if settings.get_bool("compOn", false) {
        filters.push("compressor");
        fx.push(format!(":compressor-threshold={}", num("comp.threshold", -11.0)));
        fx.push(format!(":compressor-ratio={}", num("comp.ratio", 4.0)));
        fx.push(format!(":compressor-knee={}", num("comp.knee", 5.0)));
        fx.push(format!(":compressor-attack={}", num("comp.attack", 25.0)));
        fx.push(format!(":compressor-release={}", num("comp.release", 100.0)));
        fx.push(format!(":compressor-makeup-gain={}", num("comp.makeup", 7.0)));
    }
    if settings.get_bool("reverbOn", false) {
        filters.push("spatializer");
        // the reference's 0-10 sliders are VLC's 0-1: Engine.qml divides each by ten
        fx.push(format!(":spatializer-roomsize={}", num("reverb.size", 8.0) / 10.0));
        fx.push(format!(":spatializer-width={}", num("reverb.width", 10.0) / 10.0));
        fx.push(format!(":spatializer-wet={}", num("reverb.wet", 4.0) / 10.0));
        fx.push(format!(":spatializer-dry={}", num("reverb.dry", 5.0) / 10.0));
        fx.push(format!(":spatializer-damp={}", num("reverb.damp", 5.0) / 10.0));
    }
    if settings.get_bool("widenOn", false) {
        filters.push("stereo_widen");
        fx.push(format!(":stereowiden-delay={}", num("widen.delay", 20.0)));
        fx.push(format!(":stereowiden-feedback={}", num("widen.feedback", 0.2)));
        fx.push(format!(":stereowiden-crossfeed={}", num("widen.crossfeed", 0.3)));
        fx.push(format!(":stereowiden-dry-mix={}", num("widen.dry", 0.8)));
    }
    if !filters.is_empty() {
        // libvlccore's audio-filter is a comma-separated chain (var_InheritString + vlc_split on ','): the
        // reference joins with a colon, which it reads as one filter name nobody has (#4)
        let chain = filters.join(",");
        crate::log::line(&format!("audio filter: {chain} with {}", fx.join(" ")));
        options.push(format!(":audio-filter={chain}"));
        options.extend(fx);
    }
    let langs: Vec<String> = crate::subtitles::lang_codes(&settings.get_str("audioLang", ""))
        .iter()
        .map(|c| c.chars().take(2).collect::<String>())
        .collect();
    if !langs.is_empty() {
        options.push(format!(":audio-language={}", langs.join(",")));
    }
    // Engine.qml:96-111: an extension in Settings → Engine → "Always play with FFmpeg" plays through the reference's
    // own FFmpeg stream (vlcplayer.cpp:408-416), the length coming along because the stream does not know it
    if !disc {
        if let Some(ext) = ffmpeg_ext(src) {
            if ffmpeg_types(settings).contains(&ext) {
                options.push(format!(":vlcr-ffmpeg={seconds}"));
            }
        }
    }
    log::line(&format!("open: options {}", options.join(" ")));
    options
}

/// Engine.qml:96 `ffmpegTypes()`: the list, lowercased, split on whitespace, comma, semicolon and dot
fn ffmpeg_types(settings: &crate::settings::Settings) -> Vec<String> {
    settings
        .get_str("classicTypes", "")
        .to_lowercase()
        .split([' ', '\t', '\n', ',', ';', '.'])
        .filter(|x| !x.is_empty())
        .map(|x| x.to_string())
        .collect()
}

/// Engine.qml:97 `ext(src)`: the extension, lowercased; nothing for a name without one or a MIDI file
fn ffmpeg_ext(src: &str) -> Option<String> {
    let ext = std::path::Path::new(src).extension()?.to_string_lossy().to_lowercase();
    if ext.is_empty() || matches!(ext.as_str(), "mid" | "midi") {
        return None;
    }
    Some(ext)
}

/// Engine.qml:98 `byFfmpeg(src)`: is this file one the list sends through FFmpeg?
pub fn by_ffmpeg(settings: &crate::settings::Settings, src: &str) -> bool {
    match ffmpeg_ext(src) {
        Some(ext) => ffmpeg_types(settings).contains(&ext),
        None => false,
    }
}

/// Engine.qml:99 `setByFfmpeg(e, on)`: the list without this extension, plus it when on, joined with ", "
pub fn set_by_ffmpeg(settings: &mut crate::settings::Settings, ext: &str, on: bool) {
    let ext = ext.to_lowercase();
    let mut list: Vec<String> = ffmpeg_types(settings).into_iter().filter(|x| *x != ext).collect();
    if on {
        list.push(ext);
    }
    settings.set_str("classicTypes", &list.join(", "));
}


/// ControlBar.qml:65 `/^https?:\/\/[^?#]*\.m3u8/i`: a link to a playlist of qualities, and nothing after a query or a
/// fragment, so a live stream that never ends is not read.
pub fn is_m3u8(src: &str) -> bool {
    let l = src.to_ascii_lowercase();
    let rest = match l.strip_prefix("http://").or_else(|| l.strip_prefix("https://")) {
        Some(r) => r,
        None => return false,
    };
    // `[^?#]*` then `\.m3u8`, unanchored at the end: the ".m3u8" has to be in the part before the first ? or #, and
    // whatever follows (a token in the query, which is how a TV channel link usually comes) does not matter
    let head = rest.split(['?', '#']).next().unwrap_or("");
    head.to_ascii_lowercase().contains(".m3u8")
}

/// Engine.qml:69-79 readQualities(): GET the master playlist and read its `#EXT-X-STREAM-INF ... RESOLUTION=WxH`
/// lines, keeping the distinct heights, highest first. The reference does this with an XMLHttpRequest on the GUI
/// thread; here it is a thread of its own that answers through a channel, so the window never waits on a link.
fn read_qualities(src: String) -> std::sync::mpsc::Receiver<(String, Vec<u32>)> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // the same fetch Channels.cpp:177-190 does: 30 s, the VLC user agent, a cap on the reply
        let text = {
            use std::io::Read;
            let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
            match agent.get(&src).set("User-Agent", "VLC/3.0.24 LibVLC/3.0.24").call() {
                Ok(r) => {
                    let mut buf: Vec<u8> = Vec::new();
                    let _ = r.into_reader().take(4 * 1024 * 1024).read_to_end(&mut buf);
                    String::from_utf8_lossy(&buf).to_string()
                }
                Err(e) => {
                    crate::log::line(&format!("quality: the playlist could not be read ({e})"));
                    String::new()
                }
            }
        };
        let hs = parse_qualities(&text);
        crate::log::line(&format!("quality: {src} offers {hs:?}"));
        let _ = tx.send((src, hs));
    });
    rx
}

/// Engine.qml:73-77: every `#EXT-X-STREAM-INF ... RESOLUTION=WxH` line of a master playlist, the distinct heights
/// kept and sorted highest first. Nothing else in the file is read, so a row can only be one the playlist names.
pub fn parse_qualities(text: &str) -> Vec<u32> {
    let mut hs: Vec<u32> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if !l.to_ascii_uppercase().starts_with("#EXT-X-STREAM-INF:") {
            continue;
        }
        if let Some(i) = l.to_ascii_uppercase().find("RESOLUTION=") {
            let rest = &l[i + "RESOLUTION=".len()..];
            let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let after = &rest[num.len()..];
            if let Some(h) = after.strip_prefix('x').or_else(|| after.strip_prefix('X')) {
                let hh: String = h.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(hv) = hh.parse::<u32>() {
                    if hv > 0 && !hs.contains(&hv) {
                        hs.push(hv);
                    }
                }
            }
        }
    }
    hs.sort_unstable_by(|a, b| b.cmp(a));
    hs
}


#[cfg(test)]
mod quality_tests {
    use super::*;

    #[test]
    fn a_disc_gets_no_hardware_decoder_and_no_ffmpeg_pipe() {
        // Engine.qml:108 `!ctl.pb.dvdRe.test(src)` and :128 `:avcodec-hw=none`; the same test keeps a disc off
        // `:vlcr-ffmpeg=` (Engine.qml:111 is only reached through byFfmpeg, which the reference guards with dvdRe)
        let settings = crate::settings::Settings::load();
        let disc = open_options_len(&settings, "/films/x.iso", 0.0, 0, false);
        assert!(disc.iter().any(|o| o == ":avcodec-hw=none"), "disc options: {disc:?}");
        assert!(!disc.iter().any(|o| o.starts_with(":vlcr-ffmpeg=")), "disc options: {disc:?}");
    }

    #[test]
    fn the_heights_come_from_the_playlist_and_nowhere_else() {
        // the local fixture: three variants over one segment, and a live-style playlist with no heights at all
        let master = "#EXTM3U\n#EXT-X-VERSION:3\n\
#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.42e01e,mp4a.40.2\"\nseg.ts\n\
#EXT-X-STREAM-INF:BANDWIDTH=1400000,RESOLUTION=1280x720,CODECS=\"avc1.42e01e,mp4a.40.2\"\nseg.ts\n\
#EXT-X-STREAM-INF:BANDWIDTH=2800000,RESOLUTION=1920x1080,CODECS=\"avc1.42e01e,mp4a.40.2\"\nseg.ts\n";
        assert_eq!(parse_qualities(master), vec![1080, 720, 360]);
        // a repeated height is one row, and a media playlist (no STREAM-INF) offers none
        let repeated = "#EXT-X-STREAM-INF:BANDWIDTH=1,RESOLUTION=1280x720\na\n#EXT-X-STREAM-INF:BANDWIDTH=2,RESOLUTION=1280x720\nb\n";
        assert_eq!(parse_qualities(repeated), vec![720]);
        assert_eq!(parse_qualities("#EXTM3U\n#EXTINF:8,\nseg.ts\n"), Vec::<u32>::new());
        // 4K is labelled by the menu, not by the parser: the height is what the file says
        assert_eq!(parse_qualities("#EXT-X-STREAM-INF:BANDWIDTH=1,RESOLUTION=3840x2160\na\n"), vec![2160]);
    }

    #[test]
    fn only_a_playlist_link_is_choosable() {
        assert!(is_m3u8("http://127.0.0.1:8099/master.m3u8"));
        assert!(is_m3u8("https://example.com/a/b.M3U8"));
        // ControlBar.qml:65 / Engine.qml:70: `^https?:\/\/[^?#]*\.m3u8` is unanchored at the end, so a token in the
        // query - how a TV channel link usually comes - still counts
        assert!(is_m3u8("http://example.com/live.m3u8?token=1"));
        assert!(is_m3u8("https://example.com/a.m3u8#t=10"));
        assert!(!is_m3u8("http://example.com/video.mp4?name=x.m3u8"));
        assert!(!is_m3u8("http://example.com/video.mp4"));
        assert!(!is_m3u8("/tmp/local.m3u8"));
    }
    #[test]
    fn the_users_own_vlc_options_are_parsed_the_reference_way() {
        // Engine.qml:48-53: `--name`, `--name=value`, one dash, quotes that keep their spaces and lose the quotes,
        // and anything that is not an option left alone
        let mk = |v: &str| {
            let dir = std::env::temp_dir().join(format!("yplayer-args-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            std::env::set_var("YPLAYER_USER_DATA", &dir);
            let mut s = crate::settings::Settings::load();
            s.set_str("vlcArgs", v);
            extra_args(&s)
        };
        assert_eq!(mk("--network-caching=60000"), vec!["--network-caching=60000"]);
        assert_eq!(mk("--foo -bar"), vec!["--foo", "--bar"]);
        assert_eq!(mk("--x=\"a b\" --y='c d'"), vec!["--x=a b", "--y=c d"]);
        assert_eq!(mk("plain text --ok=1"), vec!["--ok=1"]);
        assert_eq!(mk(""), Vec::<String>::new());
    }
}


/// Engine.qml:48-53 extraArgs(): the user's VLC options from Settings → Playback. The reference's regex is
/// `/(?:^|\s)--?([A-Za-z0-9][A-Za-z0-9-]*)(?:=("[^"]*"|'[^']*'|\S*))?/g`: a name of letters, digits and dashes after
/// one or two dashes at a word boundary, and an optional value that may be quoted (the quotes are stripped and the
/// spaces inside kept). Everything else in the string is ignored, and VLC ignores a name it does not know.
pub fn extra_args(settings: &crate::settings::Settings) -> Vec<String> {
    let s = settings.get_str("vlcArgs", "");
    let b: Vec<char> = s.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let at_boundary = i == 0 || b[i - 1].is_whitespace();
        if !at_boundary || b[i] != '-' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        if j < b.len() && b[j] == '-' {
            j += 1;
        }
        let name_start = j;
        if j < b.len() && (b[j].is_ascii_alphanumeric()) {
            j += 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == '-') {
                j += 1;
            }
        } else {
            i += 1;
            continue;
        }
        let name: String = b[name_start..j].iter().collect();
        let mut value: Option<String> = None;
        if j < b.len() && b[j] == '=' {
            j += 1;
            if j < b.len() && (b[j] == '"' || b[j] == '\'') {
                let q = b[j];
                let vstart = j + 1;
                let mut k = vstart;
                while k < b.len() && b[k] != q {
                    k += 1;
                }
                value = Some(b[vstart..k.min(b.len())].iter().collect());
                j = (k + 1).min(b.len());
            } else {
                let vstart = j;
                while j < b.len() && !b[j].is_whitespace() {
                    j += 1;
                }
                value = Some(b[vstart..j].iter().collect());
            }
        }
        out.push(match value {
            Some(v) => format!("--{name}={v}"),
            None => format!("--{name}"),
        });
        i = j.max(i + 1);
    }
    out


}

/// Qt's Locale.ShortFormat date for the facts label: day/month/year. The reference takes it from the Qt locale, which
/// this port has no equivalent of, so the numeric short form is written here.
fn day_month_year(days: i64) -> String {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{d:02}/{m:02}/{y}")
}

#[cfg(test)]
mod anim_tests {
    use super::MainWindow;

    /// Rail.qml:17's `Behavior on width { NumberAnimation { duration: 180 } }`: the width moves every frame, in a
    /// straight line, and reaches its target at 180ms - not before, and not in one jump. The same function drives the
    /// side panel over 200ms (Main.qml:1083). This is the sequence the window lays out from, frame by frame.
    #[test]
    fn the_rail_width_animates_over_180ms() {
        let (mut w, mut from, mut to, mut t0) = (52.0_f32, 52.0_f32, 52.0_f32, 0.0_f64);
        // the toggle is pressed at t = 1.0s: the target becomes 200 and the animation starts from 52
        let mut now = 1.0;
        let (start, moving) = MainWindow::anim_step(&mut w, &mut from, &mut to, &mut t0, 200.0, 0.180, now);
        assert_eq!(start, 52.0, "the first frame is still the old width");
        assert!(moving);
        let mut seq = vec![start];
        // 60 frames a second for 200ms
        for _ in 0..12 {
            now += 1.0 / 60.0;
            let (v, _) = MainWindow::anim_step(&mut w, &mut from, &mut to, &mut t0, 200.0, 0.180, now);
            seq.push(v);
        }
        // every frame between the two widths is a width of its own: no jump from 52 to 200
        assert!(seq.iter().any(|v| *v > 60.0 && *v < 190.0), "no intermediate width: {seq:?}");
        // a straight line: the step between frames is the same every frame
        let d: Vec<f32> = seq.windows(2).map(|p| p[1] - p[0]).collect();
        // the last step is shorter because the width lands exactly on the target and stops there, so the line is
        // checked on the frames before it
        let first = d[1];
        assert!(d[1..d.len() - 2].iter().all(|x| (x - first).abs() < 0.01), "not linear: {d:?}");
        // and it lands exactly on the target, and stops
        now = 1.0 + 0.180;
        let (end, moving) = MainWindow::anim_step(&mut w, &mut from, &mut to, &mut t0, 200.0, 0.180, now);
        assert_eq!(end, 200.0);
        assert!(!moving);
        // the duration does not depend on the frame rate: the same 200ms at 15 frames a second and at 120
        for fps in [15.0_f64, 120.0] {
            let (mut w3, mut f3, mut t3, mut s3) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f64);
            let dt = 1.0 / fps;
            let mut clock = 5.0_f64;
            MainWindow::anim_step(&mut w3, &mut f3, &mut t3, &mut s3, 250.0, 0.200, clock);
            let mut frames = 0;
            while (w3 - 250.0).abs() > 0.01 && frames < 1000 {
                clock += dt;
                MainWindow::anim_step(&mut w3, &mut f3, &mut t3, &mut s3, 250.0, 0.200, clock);
                frames += 1;
            }
            // it lands on the target at 200ms of wall clock whatever the frame rate, and not before
            let elapsed = frames as f64 * dt;
            assert!((elapsed - 0.200).abs() <= dt + 1e-9, "at {fps} fps the animation took {elapsed}s");
            assert_eq!(w3, 250.0);
        }

        // a second press halfway through starts from where the width is, not from the width it set out from
        let (mut w2, mut f2, mut t2, mut s2) = (52.0_f32, 52.0_f32, 200.0_f32, 0.0_f64);
        let (a, _) = MainWindow::anim_step(&mut w2, &mut f2, &mut t2, &mut s2, 200.0, 0.180, 0.09);
        assert!(a > 52.0 && a < 200.0);
        let (b, _) = MainWindow::anim_step(&mut w2, &mut f2, &mut t2, &mut s2, 52.0, 0.180, 0.09);
        assert_eq!(b, a, "reversing mid-flight starts from the width on screen");
    }
}

/// Where QuickPanel.qml stands: over the body, 12 in from the window's edges, the width of the panel, docked to the
/// left in an Arabic window (`yPlayerRTL`). One function, because the drawing and the press handlers both ask.
fn quick_panel_rect(full: Rect) -> Rect {
    let panels = Rect::from_min_max(pos2(full.left() + 12.0, full.top() + TITLE_H + 12.0), pos2(full.right() - 12.0, full.bottom() - control_bar::height(full.width()) - 12.0));
    let quick_x = if crate::i18n::rtl() { panels.left() } else { panels.right() - crate::ui::quick_panel::WIDTH };
    crate::ui::layout::clamp_x(Rect::from_min_size(pos2(quick_x, panels.top()), vec2(crate::ui::quick_panel::WIDTH, panels.height())), panels)
}

#[cfg(test)]
mod fs_bars_tests {
    use super::fs_bars;

    /// The state table for #168: five pointers, 100 ms steps, entering full screen at t = 0 with the default 2.5 s
    /// hide delay and the 400 ms guard. Prints a row whenever either bar changes.
    #[test]
    fn state_table() {
        let hide_after = 2.5;
        let guard = 0.4;
        let scenarios: [(&str, Box<dyn Fn(f64) -> (bool, bool)>); 5] = [
            ("middle, never moves", Box::new(|_t: f64| (false, false))),
            ("top edge during the first 200 ms", Box::new(|t: f64| (t < 0.2, false))),
            ("top edge 1.0-1.5 s, then away", Box::new(|t: f64| (t >= 1.0 && t < 1.5, false))),
            ("bottom edge 1.0-1.5 s, then away", Box::new(|t: f64| (false, t >= 1.0 && t < 1.5))),
            ("top 1.0-1.2 s, then bottom 1.6-1.8 s", Box::new(|t: f64| (t >= 1.0 && t < 1.2, t >= 1.6 && t < 1.8))),
        ];
        for (name, at) in scenarios {
            println!("\n-- {name}");
            let (mut top_hide, mut bottom_hide) = (0.0, 0.0);
            let mut last = (true, true);
            let mut t = 0.0;
            while t <= 5.001 {
                let (in_top, in_bottom) = at(t);
                let (top, bottom) = fs_bars(true, t, guard, in_top, in_bottom, hide_after, &mut top_hide, &mut bottom_hide, t);
                if (top, bottom) != last || t == 0.0 {
                    println!(
                        "   t = {:4.1} s   pointer: top {:<5} bottom {:<5}   top bar: {:<5} bottom bar: {}",
                        t, in_top, in_bottom, top, bottom
                    );
                    last = (top, bottom);
                }
                t = (t * 10.0 + 1.0).round() / 10.0;
            }
        }
    }
}
