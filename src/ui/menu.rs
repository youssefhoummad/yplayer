// MenuBackground.qml / MenuItem.qml / ContextMenu.qml - a popup menu: a panel over the window, items with an
// icon (or a check), a label, a shortcut and a chevron when the item opens a submenu, hover in panel2,
// separators and headers, submenus opening to the side.
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::{self, IconCache};
use crate::theme::Theme;

pub struct Item {
    pub label: String,
    pub icon: &'static str,
    pub kbd: &'static str,
    pub action: Action,
    /// MenuItem.qml `disabled:` - drawn at 0.4 and not clickable
    pub disabled: bool,
    /// MenuItem.qml `{ sep: true }`
    pub sep: bool,
    /// ContextMenu.qml `{ header: ... }`: a caption, not a row
    pub header: bool,
    /// MenuItem.qml `checked:` - a check in place of the icon
    pub checked: bool,
    /// MenuItem.qml `accent:` - the icon in the accent colour
    pub accent: bool,
    /// MenuItem.qml `danger:` - the label in the danger colour (Remove this list)
    pub danger: bool,
    /// ContextMenu.qml `sub:` - the submenu's items
    pub sub: Vec<Item>,
}

impl Item {
    pub fn row(label: &str, icon: &'static str, kbd: &'static str, action: Action, disabled: bool) -> Item {
        Item { label: label.to_string(), icon, kbd, action, disabled, sep: false, header: false, checked: false, accent: false, danger: false, sub: Vec::new() }
    }
    pub fn sep() -> Item {
        Item { label: String::new(), icon: "", kbd: "", action: Action::None, disabled: false, sep: true, header: false, checked: false, accent: false, danger: false, sub: Vec::new() }
    }
    pub fn header(label: &str) -> Item {
        Item { label: label.to_string(), icon: "", kbd: "", action: Action::None, disabled: true, sep: false, header: true, checked: false, accent: false, danger: false, sub: Vec::new() }
    }
    pub fn sub(label: &str, icon: &'static str, items: Vec<Item>) -> Item {
        Item { label: label.to_string(), icon, kbd: "", action: Action::None, disabled: false, sep: false, header: false, checked: false, accent: false, danger: false, sub: items }
    }
    fn check(mut self, on: bool) -> Item {
        self.checked = on;
        self
    }
    fn accent(mut self) -> Item {
        self.accent = true;
        self
    }
    fn off(mut self, disabled: bool) -> Item {
        self.disabled = disabled;
        self
    }
    fn danger(mut self) -> Item {
        self.danger = true;
        self
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    None,
    /// Main.qml:1291 and 1338 (#143): "Picture-in-picture" opens the small window, or puts it away
    Pip,
    /// Main.qml:94-99 (#176) newWindowEntry(): the files in a Vela window of its own
    NewWindow,
    /// Engine.qml:183 showDvdMenu(): the disc's own menu, the reference's "DVD menu" row
    DvdMenu,
    /// vlcplayer.cpp:761 setTitle(): one of the disc's titles, picked from the same submenu
    DvdTitle(u32),
    /// Main.qml:149 (#125): "Remove text from names…", the prompt that takes a piece out of the selected names
    SelRemoveFromNames,
    /// Main.qml:150: "Original names", for the sources that carry a name of their own
    SelOriginalNames,
    /// Main.qml:187 `toggleList`: the queue panel's Grid / list row
    ToggleList,
    /// Main.qml:1228: vf.upscale, the picture sampled hard instead of smoothed
    ToggleUpscale,
    /// Main.qml:548-566 originalSize(): the window to the picture's own size (#..)
    OriginalSize,
    /// Main.qml:196-197: the sidebar menu's "Show queue" / "Show library" and "Sidebar with labels"
    ToggleQueue,
    ToggleNavExpanded,
    /// Main.qml:1276 / Playback.qml:195 trashCurrent(): the file into the Recycle Bin or the Trash (#172)
    MoveToTrash,
    /// Main.qml:1251 / PlaybackPage.qml:29: the trashAfter toggle (#172)
    ToggleTrashAfter,
    /// Playback.qml:340-347 abSet()/abClear(): the playback submenu's A-B rows (#42)
    AbSetA,
    AbSetB,
    AbClear,
    /// controls/EditMenu.qml: a text field's Cut, Copy, Paste and Select all
    EditCut,
    EditCopy,
    EditPaste,
    EditSelectAll,
    /// Main.qml:139-152 selActions(): the bulk actions on the selected items
    SelPlay,
    SelAddToPlaylist,
    SelToggleWatched,
    SelRemove,
    /// Main.qml:227: the Select / Deselect row a card carries, kbd "Ctrl + click"
    SelToggle,
    /// Subtitles.qml:88 select(i): show the i-th file track (0-based)
    SubsFile(usize),
    /// Main.qml:675 subDlg (addSubtitleFile): "Add file..." picks a subtitle that joins the track list
    SubsAddFile,
    /// Select.qml's popup (the TV channels' list picker): the choice at this index was picked
    Pick(usize),
    /// Main.qml:1281: the "…" menu's "What's new" row opens dialogs/WhatsNew.qml with since ""
    WhatsNew,
    /// ControlBar.qml:71-82: a height picked in the quality badge (0 is Auto); Engine.qml:81 setStreamQuality()
    StreamQuality(u32),
    /// Main.qml:1266/1268: the title menu's "New playlist…" (doAct("newpl")) and "Add current to playlist…"
    NewPlaylist,
    /// Main.qml:1269 `pb.snapshot()`
    Snapshot,
    /// Main.qml:1198/1271 `en.toggleRecord()` - libVLC's own record of the input's streams (Engine.qml:151-167)
    Record,
    /// Main.qml:187-188: the library toolbar's More menu - Rescan (F5) and Sort by name/date
    BrowserRescan,
    /// Main.qml:246-256 sideMenu's `e.kind === "folder"` branch: Open
    FolderOpen,
    /// the same branch: Play all - the folder's own files, the first one plays and the list is the queue
    FolderPlayAll,
    /// the same branch: Shuffle play
    FolderShuffle,
    /// the same branch: Show in folder
    FolderReveal,
    BrowserSort,
    /// Main.qml:1279 `shortcuts` - F1's dialog
    Shortcuts,
    /// Main.qml playerMenu: `pb.jumpMark(1)` / `pb.jumpMark(-1)`
    JumpMarkNext,
    JumpMarkPrev,
    /// ChannelsView.qml moreMenu(): add a list, load the current one again, remove it
    AddChannelList,
    RefreshChannelList,
    /// ChannelsView.qml:48: Show logos — `Settings.set("tvLogos", Settings.values.tvLogos === false)`
    ToggleTvLogos,
    /// ChannelsView.qml:46: "Find lists in Extensions…" → `ctl.openSettings("extensions")`
    OpenExtensions,
    RemoveChannelList,
    /// ChannelsView.qml:50: rename the list on screen (Ask.qml in "prompt" mode)
    RenameChannelList,
    /// ChannelsView.qml channelMenu(): play the channel, favourite it or not, copy its address
    PlayChannel,
    ToggleFavouriteChannel,
    CopyChannelLink,
    OpenFiles,
    OpenFolder,
    AddMediaFolder,
    NetworkStream,
    HideSidebar,
    Settings(&'static str),
    About,
    Quit,
    PlayPause,
    Stop,
    Prev,
    Next,
    HideUi,
    /// Subtitles.qml toggleLyrics(): lyricsHidden = !lyricsHidden
    ToggleLyrics,
    /// Engine.qml:99 setByFfmpeg(): the file's extension in (or out of) the FFmpeg list
    ToggleByFfmpeg,
    /// Main.qml:224: "Compress or convert…" (dialogs/Convert.qml)
    Convert,
    Fullscreen,
    Speed(f32),
    RepeatCycle,
    Shuffle,
    AutoNext,
    JumpForward,
    JumpBack,
    QuickPanel(&'static str),
    Mute,
    AudioTrack(i32),
    SpuTrack(i32),
    DelayMinus,
    DelayPlus,
    Queue,
    PlayItem,
    /// Main.qml:229-232: a row inside one's own playlist
    PlaylistMoveUp,
    PlaylistMoveDown,
    RemoveFromPlaylist,
    /// Main.qml:220: "Add to playlist…" - the Ask dialog, or the New playlist one when there are none
    AddToPlaylist,
    /// Main.qml:236-250: the menu of a playlist (a card or a side row)
    PlaylistPlay,
    PlaylistShuffle,
    PlaylistExport,
    PlaylistRename,
    PlaylistCover,
    PlaylistDelete,
    ToggleWatched,
    /// Main.qml:222 `library.reveal(it.src)`
    RevealFolder,
    /// Main.qml:223 dialog("dialogs/MediaInfo.qml")
    MediaInfo,
    /// Bookmarks.qml (#120): put one at the current place, or open the panel
    Bookmark,
    Bookmarks,
    /// Main.qml:231-233 removeItems([it.src]) for an item that is not in one's own playlist
    RemoveFromLibrary,
    /// Main.qml:1248/1272: statsOn = !statsOn (#171)
    ToggleStats,
    /// Main.qml:1230: the Aspect ratio rows - set a string setting to this value
    SetStr(&'static str, &'static str),
    /// Main.qml:1233: "Rotate 90°" - the next quarter turn
    Rotate90,
    /// Main.qml:1234: a boolean setting flipped by its row (Mirror)
    ToggleSetting(&'static str),
}

pub const ITEM_H: f32 = 34.0;
/// ContextMenu.qml `padding: 6`
pub const PAD: f32 = 6.0;
pub const SEP_H: f32 = 11.0;
pub const HEAD_H: f32 = 24.0;
pub const WIDTH: f32 = 260.0;

fn item_h(i: &Item) -> f32 {
    if i.sep {
        SEP_H
    } else if i.header {
        HEAD_H
    } else {
        ITEM_H
    }
}

pub fn height(items: &[Item]) -> f32 {
    items.iter().map(item_h).sum::<f32>() + PAD * 2.0
}

/// ContextMenu.qml:23-24: `height: Math.min(implicitHeight, parent.height - 12)` and
/// `scrolls: implicitHeight > height` - a menu is never taller than the window, and what does not fit scrolls.
pub fn scrolls(items: &[Item], screen: Rect) -> bool {
    height(items) > (screen.height() - 12.0).max(0.0)
}

/// ContextMenu.qml:82: `width: menu.width - 12 - (menu.scrolls ? 10 : 0)` - the rows narrow so the bar does not
/// sit on the labels.
/// Which popup owns the screen. ContextMenu.qml is CloseOnPressOutside, so at most one is ever open: the popup that
/// opens last claims the owner, and any other popup that finds itself drawing closes instead of drawing.
pub const OWNER_APP: u64 = 1;
pub const OWNER_BROWSER_FIELD: u64 = 2;
/// the network dialog's URL box, which carries its own EditMenu
pub const OWNER_NETWORK_FIELD: u64 = 3;
pub const OWNER_SETTINGS_FIELD: u64 = 3;

fn owner_key() -> egui::Id {
    egui::Id::new("menu-owner")
}

pub fn claim(ctx: &egui::Context, owner: u64) {
    ctx.data_mut(|d| d.insert_temp(owner_key(), owner));
}

/// True while this popup may draw. A popup that was never claimed (the first one of the session) still owns it.
pub fn owns(ctx: &egui::Context, owner: u64) -> bool {
    ctx.data(|d| d.get_temp::<u64>(owner_key())).map(|o| o == owner).unwrap_or(true)
}

/// ControlBar.qml:70-82: the quality badge's menu - the "Quality" header, "Auto" (checked while nothing is chosen),
/// then one row per height the stream's playlist offers, "4K (h p)" from 2160 and "h p" below it.
pub fn quality_items(heights: &[u32], now: u32) -> Vec<Item> {
    let mut items = vec![
        Item::header("Quality"),
        Item::row("Auto", "", "", Action::StreamQuality(0), false).check(now == 0),
    ];
    for h in heights {
        let label = if *h >= 2160 { format!("4K ({h}p)") } else { format!("{h}p") };
        items.push(Item::row(&label, "", "", Action::StreamQuality(*h), false).check(now == *h));
    }
    items
}

pub fn row_width(width: f32, scrolls: bool) -> f32 {
    width - PAD * 2.0 - if scrolls { 10.0 } else { 0.0 }
}

/// ContextMenu.qml:15-20: `width` is `Math.min(460, Math.ceil(max(250, widest row's implicitWidth + 12)))`, where a
/// row's own width is its icon, its label and its key together. A menu that is too narrow cuts the label at the key's
/// edge, which is what "Open network strea" was.
fn natural_width(ui: &Ui, items: &[Item], theme: &Theme) -> f32 {
    let mut w: f32 = 250.0;
    for it in items {
        let row_w = if it.sep {
            0.0
        } else if it.header {
            // the drawn string, not the source label: an Arabic header is wider than the English it replaces
            let head = crate::i18n::tr(&it.label);
            10.0 + ui.painter().layout_no_wrap(head.to_uppercase(), t::font(11.0), theme.dim).size().x + 10.0
        } else {
            let kbd = if it.kbd.is_empty() || !it.sub.is_empty() {
                0.0
            } else {
                ui.painter().layout_no_wrap(it.kbd.to_string(), t::font(12.0), theme.dim).size().x + 12.0
            };
            // measured from the drawn (translated) string: the menu used to be sized from the English label, so an
            // Arabic row was cut at the key's edge ("اختصارات لوحة المفاتي…", "Player 0.8.272 حول")
            let label = crate::ui::layout::text_width(ui, crate::i18n::tr(&it.label), t::font(13.0));
            // the icon's cell (10 in, 18 wide), the label from 40, then the key, then the chevron when it has a sub
            40.0 + label + 10.0 + kbd + if it.sub.is_empty() { 10.0 } else { 24.0 }
        };
        w = w.max(row_w + 12.0);
    }
    w.min(460.0).ceil()
}

/// The scroll a menu carries between frames, keyed like the panel that owns it.
pub fn scroll_of(ui: &Ui, id: u64) -> f32 {
    ui.ctx().data(|d| d.get_temp(egui::Id::new(("menu-scroll", id)))).unwrap_or(0.0)
}

/// Main.qml openMediaItems(): the same four entries, the same order, the same shortcuts.
pub fn media_items() -> Vec<Item> {
    vec![
        Item::row("Open files…", "file", "Ctrl + O", Action::OpenFiles, false),
        Item::row("Open folder…", "folder", "Ctrl + F", Action::OpenFolder, false),
        Item::row("Add media folder…", "library", "", Action::AddMediaFolder, false),
        Item::row("Open network stream…", "network", "Ctrl + N", Action::NetworkStream, false),
    ]
}

/// Main.qml titleMenu(): the title bar's "…" button (Main.qml:934 menuBtn) opens this list, item for item.
pub fn title_items(stats_on: bool, has_media: bool, remote: bool, recording: bool, trashable: bool) -> Vec<Item> {
    let mut v = media_items();
    v.push(Item::sep());
    // Main.qml:1266: "New playlist…" carries no disabled at all
    v.push(Item::row("New playlist…", "playlist", "", Action::NewPlaylist, false));
    v.push(Item::row("Add current to playlist…", "plus", "", Action::AddToPlaylist, !has_media));
    v.push(Item::sep());
    // Main.qml:1269-1276: every row here is `disabled: !current` except the two with a rule of their own
    v.push(Item::row("Snapshot", "camera", "Shift + S", Action::Snapshot, !has_media));
    v.push(Item::row(if recording { "Stop recording" } else { "Record" }, "record", "R", Action::Record, false));
    // Main.qml:1291 (#143): `action: togglePip, disabled: !it`
    v.push(Item::row("Picture-in-picture", "pip", "", Action::Pip, !has_media));
    v.push(Item::row("Media information", "info", "Ctrl + I", Action::MediaInfo, !has_media));
    // Main.qml:1272: checked while the panel shows, disabled when nothing plays
    v.push(Item::row("Statistics", "info", "", Action::ToggleStats, !has_media).check(stats_on));
    // Main.qml:1273: `disabled: !current || current.remote`
    v.push(Item::row("Compress or convert…", "download", "", Action::Convert, !has_media || remote));
    // Main.qml:1274: `disabled: !current || !pb.canTrash(current.src)`; the label carries the platform's own name
    // the row's words go through the table too: the template carries the bin's own name, which is already Arabic
    let trash_row = crate::i18n::tr("Move to the %1").replace("%1", crate::trash::name());
    v.push(Item::row(&trash_row, "trash", "", Action::MoveToTrash, !trashable).danger());
    v.push(Item::sep());
    v.push(Item::row("Settings…", "settings", "Ctrl + P", Action::Settings("general"), false));
    v.push(Item::row("Keyboard shortcuts", "keyboard", "F1", Action::Shortcuts, false));
    v.push(Item::sep());
    // Main.qml's titleMenu has no "Check for updates" row: that one lives in the macOS app menu (MacMenu.qml:27)
    v.push(Item::row("What's new", "file", "", Action::WhatsNew, false));
    // Main.qml:1282: `qsTr("About yPlayer %1").arg(System.version)`
    v.push(Item::row(&crate::i18n::tr("About yPlayer {}").replace("{}", env!("CARGO_PKG_VERSION")), "info", "", Action::About, false));
    v.push(Item::sep());
    v.push(Item::row("Quit", "quit", "Ctrl + Q", Action::Quit, false));
    v
}

/// Main.qml sideMenu(): the reference lists three entries there. The queue panel and the rail both exist now; the
/// menu still carries the one entry it carried before, and the other two are a row to add, not a feature to build.
/// Main.qml:212-234 `entryMenu()`, the `item` branch: Play, Add to playlist, the watched mark (library.watched,
/// src/library.rs), Show in folder, Media information, Compress or convert, the per-extension FFmpeg row, the
/// Select / Deselect row for a card, and the footer's Remove from library (or the playlist's own three rows). Every
/// row the reference has here is drawn and backed; the multi-select header is the `card && sel_count > 1` branch.
/// `own_playlist` is the entry's place in the playlist that is open: its index and the list's length. Main.qml:229
/// gives a row inside one's own playlist "Move up", "Move down" and, after a separator, "Remove from playlist".
pub fn entry_items(
    watched: bool,
    own_playlist: Option<(usize, usize)>,
    ffmpeg: Option<(String, bool)>,
    // #49: how many items are selected, whether this one is among them, and whether this menu is a card's
    sel_count: usize,
    sel_here: bool,
    card: bool,
    // Main.qml:222-223: a remote source has no folder and no file on disk, so both rows are hidden for it
    remote: bool,
) -> Vec<Item> {
    // Main.qml:215-216: a card, more than one selected, and this card among them - the menu is the header and the
    // bulk actions, not the single item's rows
    if card && sel_count > 1 && sel_here {
        let mut v = vec![Item::header(&crate::i18n::tr("{} selected").replace("{}", &sel_count.to_string()))];
        v.extend(sel_actions(sel_count, own_playlist.is_some(), false));
        return v;
    }
    let mut items = vec![
        Item::row("Play", "play", "", Action::PlayItem, false).accent(),
        // Main.qml:95-99 (#176): `Theme.mobile || list.length > 50 ? null : {…"Play in a new window"…}`
        Item::row(crate::i18n::tr("Play in a new window"), "newwindow", "", Action::NewWindow, false),
        Item::row("Add to playlist…", "playlist", "", Action::AddToPlaylist, false),
        Item::row(if watched { "Mark as unwatched" } else { "Mark as watched" }, "eye", "", Action::ToggleWatched, false),
    ];
    // Main.qml:222-223, for a file on disk only: a stream has no folder to show
    if !remote {
        items.push(Item::row("Show in folder", "folder", "", Action::RevealFolder, false));
    }
    items.push(Item::row("Media information", "info", "", Action::MediaInfo, false));
    // Main.qml:224 (#150): `!it.remote ? {...Compress or convert…} : null` - a stream has no file to convert either,
    // so the row is left out for it, exactly as the Show in folder row above is
    if !remote {
        items.push(Item::row("Compress or convert…", "download", "", Action::Convert, false));
    }
    // Main.qml:226: only a file whose extension can go through FFmpeg gets this row, checked while it does
    if let Some((ext, on)) = ffmpeg {
        items.push(Item::row(&crate::i18n::tr("Always play .{ext} files with FFmpeg").replace("{ext}", &ext), "", "", Action::ToggleByFfmpeg, false).check(on));
    }
    // Main.qml:227: the Select / Deselect row is the last row of the first group, before the separator - a card
    // only, and it says what a click does to the selection right now
    if card {
        items.push(Item::row(if sel_here { "Deselect" } else { "Select" }, "check", "Ctrl + نقرة", Action::SelToggle, false));
    }
    if let Some((i, len)) = own_playlist {
        items.push(Item::sep());
        items.push(Item::row("Move up", "", "", Action::PlaylistMoveUp, i == 0));
        items.push(Item::row("Move down", "", "", Action::PlaylistMoveDown, i + 1 >= len));
        items.push(Item::sep());
        items.push(Item::row("Remove from playlist", "trash", "", Action::RemoveFromPlaylist, false).danger());
    } else {
        // Main.qml:231-233: the footer group is always there, behind a separator; for an item that is not in
        // one's own playlist it is "Remove from library"
        items.push(Item::sep());
        items.push(Item::row("Remove from library", "trash", "", Action::RemoveFromLibrary, false).danger());
    }
    // Main.qml:227: only a card gets this row, and it says what a click does to the selection right now
    items
}

/// Main.qml:139-152 selActions(list): Play (accent), Add %1 items to a playlist…, Mark as watched / unwatched, then a
/// separator and Remove %1 items from library (or from the playlist one is in). "Remove text from names…" (#125) and
/// "Original names" are left out: the rename they act on is not ported, and a menu omits a row it cannot back.
pub fn sel_actions(n: usize, in_playlist: bool, any_own_name: bool) -> Vec<Item> {
    // the counted rows take the Arabic count rule, the same one the bar's own label takes
    let add = crate::i18n::count(n, "Add %1 items to a playlist…", "أضف عناصر إلى قائمة تشغيل…", "أضف عنصرًا واحدًا إلى قائمة تشغيل…", "أضف عنصرين إلى قائمة تشغيل…", "أضف %1 عناصر إلى قائمة تشغيل…", "أضف %1 عنصرًا إلى قائمة تشغيل…");
    let mut v = vec![
        Item::row(crate::i18n::tr("Play"), "play", "", Action::SelPlay, false).accent(),
        // Main.qml:150 (#176): the whole selection in a window of its own, up to fifty files
        Item::row(crate::i18n::tr("Play in a new window"), "newwindow", "", Action::NewWindow, n > 50),
        Item::row(&add, "playlist", "", Action::SelAddToPlaylist, false),
        Item::row(crate::i18n::tr("Mark as watched"), "eye", "", Action::SelToggleWatched, false),
        // Main.qml:149-150 (#125): the text out of the names, and the way back for names already changed
        Item::row(crate::i18n::tr("Remove text from names…"), "general", "", Action::SelRemoveFromNames, false),
    ];
    if any_own_name {
        v.push(Item::row(crate::i18n::tr("Original names"), "general", "", Action::SelOriginalNames, false));
    }
    v.push(Item::sep());
    if in_playlist {
        let rm = crate::i18n::count(n, "Remove %1 items from playlist", "إزالة العناصر من قائمة التشغيل", "إزالة عنصر واحد من قائمة التشغيل", "إزالة عنصرين من قائمة التشغيل", "إزالة %1 عناصر من قائمة التشغيل", "إزالة %1 عنصرًا من قائمة التشغيل");
        v.push(Item::row(&rm, "trash", "", Action::SelRemove, false).danger());
    } else {
        let rm = crate::i18n::count(n, "Remove %1 items from library", "إزالة العناصر من المكتبة", "إزالة عنصر واحد من المكتبة", "إزالة عنصرين من المكتبة", "إزالة %1 عناصر من المكتبة", "إزالة %1 عنصرًا من المكتبة");
        v.push(Item::row(&rm, "trash", "", Action::SelRemove, false).danger());
    }
    v
}

/// Main.qml:246-256 sideMenu, the `e.kind === "folder"` branch: a folder row's own menu, in the reference's order.
/// A right click on a folder in the side panel opens this instead of the item menu, because a folder has no picture
/// to play, no watched mark and no file to convert.
pub fn folder_items() -> Vec<Item> {
    vec![
        Item::row("Open", "folder", "", Action::FolderOpen, false),
        Item::row("Play all", "play", "", Action::FolderPlayAll, false).accent(),
        Item::row("Shuffle play", "shuffle", "", Action::FolderShuffle, false),
        Item::row("Show in folder", "open", "", Action::FolderReveal, false),
    ]
}

/// Main.qml:236-250 entryMenu(playlist): Play, Shuffle play, Export playlist…, then - for one's own playlist -
/// Rename…, Choose cover… and Delete. The two that need the reference's text and confirm dialogs are drawn
/// disabled (0.4, as the reference draws a disabled row) until those dialogs exist, and logged.
pub fn playlist_items(all: bool) -> Vec<Item> {
    let mut items = vec![
        Item::row("Play", "play", "", Action::PlaylistPlay, false).accent(),
        Item::row("Shuffle play", "shuffle", "", Action::PlaylistShuffle, false),
        Item::row("Export playlist…", "download", "", Action::PlaylistExport, false),
    ];
    if !all {
        items.push(Item::row("Rename…", "general", "", Action::PlaylistRename, false));
        items.push(Item::row("Choose cover…", "camera", "", Action::PlaylistCover, false));
        items.push(Item::sep());
        items.push(Item::row("Delete", "trash", "", Action::PlaylistDelete, false).danger());
    }
    items
}

/// Main.qml:185-193 moreMenu(): the library toolbar's More button. "Grid / list" has no action here - the port has
/// one layout for the library - so it is drawn dead and logged.
pub fn browser_more_items(pl_open: bool, sort_by_name: bool) -> Vec<Item> {
    let mut v = vec![
        Item::row("Grid / list", "queue", "", Action::ToggleList, false),
        Item::row("Rescan", "refresh", "F5", Action::BrowserRescan, false),
        Item::row(if sort_by_name { "Sort by date" } else { "Sort by name" }, "speed", "", Action::BrowserSort, false),
    ];
    if pl_open {
        v.push(Item::row("Export playlist…", "download", "", Action::PlaylistExport, false));
    }
    v.push(Item::sep());
    v.extend(media_items());
    v.push(Item::sep());
    v.push(Item::row("Manage media folders…", "library", "", Action::Settings("library"), false));
    v
}

/// Main.qml:195-201 sideMenu(): the sidebar's own three rows, the first one named for what it switches to
pub fn side_items(side_mode: &str, nav_expanded: bool) -> Vec<Item> {
    vec![
        Item::row(
            if side_mode == "queue" { "Show library" } else { "Show queue" },
            "queue",
            "Q",
            Action::ToggleQueue,
            false,
        ),
        Item::row("Sidebar with labels", "pointer", "", Action::ToggleNavExpanded, nav_expanded),
        Item::row("Hide sidebar", "hide", "", Action::HideSidebar, false),
    ]
}

/// What the player menu needs from the app to build the reference's list.
pub struct Ctx {
    pub playing: bool,
    /// `player.recording`: the row reads "Stop recording" while it is on
    pub recording: bool,
    pub has_media: bool,
    /// vlcplayer.cpp:442 m_dvd, through the player's isDvd: the disc's own rows appear only for a disc
    pub dvd: bool,
    /// player.titles(): (duration ms, name, flags) - flags bit 1 `menu`, bit 2 `interactive`
    pub dvd_titles: Vec<(i64, String, u32)>,
    /// player.title: which title the disc is on
    pub dvd_title: i32,
    /// #172: Settings.values.trashAfter, the check on "Move to the trash after playing"
    pub trash_after: bool,
    pub rate: f32,
    pub repeat: String,
    pub shuffle: bool,
    pub auto_next: bool,
    pub jump: i64,
    pub muted: bool,
    pub hidden_ui: bool,
    pub fullscreen: bool,
    pub audio_tracks: Vec<(i32, String)>,
    pub audio_track: i32,
    pub spu_tracks: Vec<(i32, String)>,
    /// Subtitles.qml:15 `tracks` - the subtitle files added to what plays, and which one is active (-1: off)
    pub subs_files: Vec<String>,
    pub subs_active: i32,
    /// Subtitles.qml:197 canSync: the active track is a file track with cues, so Sync automatically can run
    pub subs_can_sync: bool,
    pub spu_track: i32,
    /// Main.qml:1230: Settings.values.aspect ("" / "fill" / "stretch")
    pub aspect: String,
    /// Main.qml:1234: Settings.values.vf.mirror
    pub mirror: bool,
    /// Main.qml:1224 (#126): Settings.values.audioOnly, the check on "Sound only"
    pub audio_only: bool,
    /// Main.qml `statsOn` (#171)
    pub stats_on: bool,
    /// Subtitles.qml `sb.lyrics`: the song has lyrics, so the "Show lyrics" row exists
    pub has_lyrics: bool,
    /// Subtitles.qml `lyricsOn`: the lyrics screen shows instead of the cover
    pub lyrics_on: bool,
    /// Main.qml playerMenu: `pb.markTimes().length`, which disables the two chapter/bookmark jump rows
    pub marks: usize,
    /// Main.qml:1228 `checked: playerView.upscale`
    pub upscale: bool,
    /// Playback.qml:332: the A-B range, so the two rows can carry the point they hold
    pub ab_a: Option<i64>,
    pub ab_b: Option<i64>,
}

/// PlayerView.qml:276 -> Main.qml playerMenu(): the right-click menu over the picture, item for item.
pub fn player_items(c: &Ctx) -> Vec<Item> {
    let repeat_name = match c.repeat.as_str() {
        "one" => "Current",
        "all" => "All",
        _ => "Off",
    };
    let rate = (c.rate * 100.0).round() / 100.0;
    let mut v: Vec<Item> = Vec::new();
    v.push(Item::row(if c.playing { "Pause" } else { "Play" }, if c.playing { "pause" } else { "play" }, "Space", Action::PlayPause, false).accent());
    v.push(Item::row("Stop", "stop", "S", Action::Stop, !c.has_media).accent());
    // Main.qml:1196-1197: `pb.prev()` and `pb.step(1)`, disabled only with nothing playing - the queue this port
    // now has is what they step through (0.8.169)
    v.push(Item::row("Previous", "prev", "P", Action::Prev, !c.has_media).accent());
    v.push(Item::row("Next", "next", "N", Action::Next, !c.has_media).accent());
    v.push(Item::row(if c.recording { "Stop recording" } else { "Record" }, "record", "R", Action::Record, false).accent());
    v.push(Item::row(if c.hidden_ui { "Show interface" } else { "Hide interface" }, "hide", "Ctrl + \\", Action::HideUi, false));
    v.push(Item::sep());

    // Playback
    let mut pb: Vec<Item> = vec![Item::header("Speed")];
    for r in [0.25f32, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0] {
        pb.push(Item::row(&format!("{r}×"), "", "", Action::Speed(r), false).check((rate - r).abs() < 0.001));
    }
    pb.push(Item::sep());
    pb.push(Item::row(&format!("Repeat: {repeat_name}"), "repeat", "", Action::RepeatCycle, false));
    pb.push(Item::row("Shuffle", "shuffle", "", Action::Shuffle, false).check(c.shuffle));
    pb.push(Item::row("Autoplay next", "", "", Action::AutoNext, false).check(c.auto_next));
    pb.push(Item::sep());
    // the glyph is the key she would press: in Arabic the arrows run with the text (her decision, 23 December 2026)
    let (fwd_glyph, back_glyph) = if crate::i18n::rtl() { ("←", "→") } else { ("→", "←") };
    pb.push(Item::row(&crate::i18n::tr("{} s forward").replace("{}", &c.jump.to_string()), "", fwd_glyph, Action::JumpForward, false));
    pb.push(Item::row(&crate::i18n::tr("{} s back").replace("{}", &c.jump.to_string()), "", back_glyph, Action::JumpBack, false));
    pb.push(Item::sep());
    pb.push(Item::row("Add bookmark", "bookmark", "Ctrl + B", Action::Bookmark, !c.has_media));
    pb.push(Item::row("Chapters and bookmarks…", "", "Ctrl + Shift + B", Action::Bookmarks, !c.has_media));
    pb.push(Item::sep());
    pb.push(Item::header("A-B repeat"));
    // Main.qml:1215 carries `kbd: "A"` on "Set point A (%1)"; Main.qml:1216, the "Set point B" row, has no kbd at
    // all. The asymmetry is the reference's own and must stay - do not give B a shortcut.
    // Main.qml:1215-1217: the label carries the point once it is set, and "A-B repeat off" is there only once A is
    let a_label = match c.ab_a {
        Some(a) => crate::i18n::tr("Set point A ({})").replace("{}", &crate::ui::bookmarks::clock(a as f64 / 1000.0)),
        None => crate::i18n::tr("Set point A").to_string(),
    };
    let b_label = match c.ab_b {
        Some(b) => crate::i18n::tr("Set point B ({})").replace("{}", &crate::ui::bookmarks::clock(b as f64 / 1000.0)),
        None => crate::i18n::tr("Set point B").to_string(),
    };
    pb.push(Item::row(&a_label, "", "A", Action::AbSetA, !c.has_media));
    pb.push(Item::row(&b_label, "", "", Action::AbSetB, !c.has_media));
    pb.push(Item::row(&crate::i18n::tr("A-B repeat off"), "", "", Action::AbClear, c.ab_a.is_none()));
    pb.push(Item::row("Next chapter / bookmark", "", "Shift + N", Action::JumpMarkNext, !c.has_media || c.marks == 0));
    pb.push(Item::row("Previous chapter / bookmark", "", "Shift + P", Action::JumpMarkPrev, !c.has_media || c.marks == 0));
    // Main.qml:1220-1221: on a disc, a separator, the "DVD" header, the menu row (kbd "Shift + M", which is the key:
    // Playback.qml:417 binds "M" and Playback.qml:390 binds "m" to the mute, so the capital is the shifted one) and one
    // row per title but the menu's
    if c.dvd {
        pb.push(Item::sep());
        pb.push(Item::header("DVD"));
        pb.push(Item::row("DVD menu", "", "Shift + M", Action::DvdMenu, false));
        for (i, (dur, _name, menu)) in c.dvd_titles.iter().enumerate() {
            if i == 0 || (*menu & 1) != 0 { continue; }
            let label = if *dur > 0 {
                format!("{}  ·  {}", crate::i18n::fill("Title {}", &[&i.to_string()]), crate::library::short_fmt(*dur))
            } else {
                crate::i18n::fill("Title {}", &[&i.to_string()])
            };
            pb.push(Item::row(&label, "", "", Action::DvdTitle(i as u32), false).check(c.dvd_title == i as i32));
        }
    }
    v.push(Item::sub("Playback", "playback", pb));

    // Video
    let mut vid: Vec<Item> = Vec::new();
    // Main.qml playerMenu: Fullscreen carries no checked state in the reference
    vid.push(Item::row("Fullscreen", "fullscreen", "F", Action::Fullscreen, false));
    // Main.qml:1224: checked while sound only is on, and the row is a Settings.set("audioOnly", !audioOnly)
    vid.push(Item::row("Sound only", "", "", Action::ToggleSetting("audioOnly"), false).check(c.audio_only));
    vid.push(Item::row("Snapshot", "camera", "Shift + S", Action::None, true));
    // Main.qml:1338 (#143): `action: togglePip, disabled: !current`
    vid.push(Item::row("Picture-in-picture", "pip", "", Action::Pip, !c.has_media));
    vid.push(Item::row("Original size (1:1)", "", "", Action::OriginalSize, !c.has_media));
    // Main.qml:1228: checked while vf.upscale is on, and disabled while nothing plays
    vid.push(Item::row("Sharp upscaling", "", "", Action::ToggleUpscale, !c.has_media).check(c.upscale));
    vid.push(Item::row("360° video", "", "", Action::None, true));
    vid.push(Item::row("Reset 360° view", "", "", Action::None, true));
    vid.push(Item::sep());
    vid.push(Item::header("Aspect ratio"));
    // Main.qml:1230: three rows, the current aspect checked, each one a Settings.set("aspect", v)
    for (v, l) in [("", "Default"), ("fill", "Fill"), ("stretch", "Stretch")] {
        vid.push(Item::row(l, "", "", Action::SetStr("aspect", v), false).check(c.aspect == v));
    }
    vid.push(Item::sep());
    vid.push(Item::row("Rotate 90°", "rotate", "", Action::Rotate90, false));
    vid.push(Item::row("Mirror", "", "", Action::ToggleSetting("vf.mirror"), false).check(c.mirror));
    vid.push(Item::row("Video filters…", "settings", "", Action::QuickPanel("video"), false));
    v.push(Item::sub("Video", "video", vid));

    // Audio
    // Main.qml playerMenu, Audio: the header and the tracks, and nothing at all when the file has none
    // (the Subtitle menu is the one that draws a "None in this video" row)
    let mut au: Vec<Item> = vec![Item::header("Audio track")];
    for (id, name) in &c.audio_tracks {
        au.push(Item::row(name, "", "", Action::AudioTrack(*id), false).check(*id == c.audio_track));
    }
    au.push(Item::sep());
    au.push(Item::row(if c.muted { "Unmute" } else { "Mute" }, if c.muted { "volume" } else { "mute" }, "M", Action::Mute, false));
    au.push(Item::row("Equalizer", "", "", Action::None, true));
    au.push(Item::row("Audio effects…", "settings", "", Action::QuickPanel("audio"), false));
    v.push(Item::sub("Audio", "audio", au));

    // Subtitle (Main.qml subtitleMenu())
    let mut su: Vec<Item> = Vec::new();
    su.push(Item::row("Off", "", "", Action::SpuTrack(-1), false).check(c.spu_track < 0 && c.subs_active < 0));
    su.push(Item::header("From a file"));
    if c.spu_tracks.is_empty() && c.subs_files.is_empty() {
        su.push(Item::row("None in this video", "", "", Action::None, true));
    } else {
        for (id, name) in &c.spu_tracks {
            su.push(Item::row(name, "", "", Action::SpuTrack(*id), false).check(*id == c.spu_track));
        }
    }
    // Subtitles.qml: the file tracks sit in the same list, after the video's own
    for (i, label) in c.subs_files.iter().enumerate() {
        su.push(Item::row(label, "", "", Action::SubsFile(i), false).check(c.subs_active == i as i32));
    }
    su.push(Item::row("Add file…", "file", "", Action::SubsAddFile, !c.has_media));
    su.push(Item::row("Search online…", "search", "", Action::None, true));
    su.push(Item::header("Live (Whisper)"));
    su.push(Item::row("Start live subtitles", "subtitle", "Shift+V", Action::None, true));
    su.push(Item::row("Spoken language", "", "", Action::None, true));
    su.push(Item::row("Translate into English", "", "", Action::None, true));
    su.push(Item::row("Live subtitle settings…", "settings", "", Action::Settings("subtitles"), false));
    su.push(Item::header("Timing"));
    // Main.qml:707 gates this on `!sb.canSync && !sb.syncing`. canSync is computed (Subtitles.qml:197), but
    // autoSync() itself is not ported, so the row stays dim rather than being an enabled control that does
    // nothing. It becomes live the day syncOffset/syncSegs exist.
    su.push(Item::row("Sync automatically", "subtitle", "Shift+G", Action::None, true));
    // Main.qml:708: only a song with lyrics gets this row, checked while the lyrics show
    if c.has_lyrics {
        su.push(Item::row("Show lyrics", "", "Y", Action::ToggleLyrics, false).check(c.lyrics_on));
    }
    su.push(Item::row("Delay −0.1 s", "", "G", Action::DelayMinus, false));
    su.push(Item::row("Delay +0.1 s", "", "H", Action::DelayPlus, false));
    v.push(Item::sub("Subtitle", "subtitle", su));

    // More settings
    v.push(Item::sub("More settings", "settings", vec![
        Item::row("Quick settings", "settings", "", Action::QuickPanel(""), false),
        Item::row("Global settings…", "general", "Ctrl + P", Action::Settings("general"), false),
        Item::row("Media information", "info", "Ctrl + I", Action::None, true),
        // Main.qml:1248: checked while the panel shows, disabled when nothing plays
        Item::row("Statistics", "info", "", Action::ToggleStats, !c.has_media).check(c.stats_on),
        Item::row("Move to the trash after playing", "", "", Action::ToggleTrashAfter, false).check(c.trash_after),
        Item::row("Keyboard shortcuts", "keyboard", "F1", Action::None, true),
    ]));

    // Playlist
    v.push(Item::sub("Playlist", "playlist", vec![
        Item::row("Show queue", "queue", "Q", Action::Queue, false),
        Item::row("Add current to playlist…", "plus", "", Action::None, true),
        Item::row("New playlist…", "playlist", "", Action::None, true),
        Item::sep(),
    ]));

    v.push(Item::sub("Open media", "open", media_items()));
    v.push(Item::sep());
    v.push(Item::row("Quit", "quit", "Ctrl + Q", Action::Quit, false));
    v
}

/// Draws one panel of items with its top-left at `at`; returns the action picked, whether the menu closes,
/// and which row's submenu the pointer is on.
/// ContextMenu.qml:65-74: the arrow keys move the chosen row (Down and Up step over separators, headers and rows
/// that cannot work, and the row they land on stays in view), Return, Space and Right run the chosen row, and Left
/// closes the submenu it opened. The reference's `menu.current` is kept in the context between frames, as the scroll
/// is, and the pointer puts it on the row it rests on (`MenuItem.qml onHovered: menu.current = index`).
///
/// A submenu is a ContextMenu of its own in the reference, with its own focus and its own `current`, so while one is
/// open the keys drive the submenu and Left is what comes back out of it. Takes the context rather than the Ui so the
/// keys can be driven by a test that feeds the same key events the window would hand it.
pub fn keys(ctx: &egui::Context, items: &[Item], open_sub: &mut Option<usize>) -> Option<Action> {
    let in_sub = match *open_sub {
        Some(n) if items.get(n).map(|i| !i.sub.is_empty()).unwrap_or(false) => Some(n),
        _ => None,
    };
    let (list, id): (&[Item], egui::Id) = match in_sub {
        Some(n) => (&items[n].sub, egui::Id::new(("menu-current", 100 + n as u64))),
        None => (items, egui::Id::new(("menu-current", 1u64))),
    };
    let mut cur: Option<usize> = ctx.data(|d| d.get_temp(id)).unwrap_or(None);
    let (down, up, right, left, enter) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowRight),
            i.key_pressed(egui::Key::ArrowLeft),
            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space),
        )
    });
    let step = |from: Option<usize>, d: i64| -> Option<usize> {
        let n = list.len() as i64;
        if n == 0 {
            return None;
        }
        let mut i = match from {
            Some(c) => c as i64,
            None => {
                if d > 0 {
                    -1
                } else {
                    n
                }
            }
        };
        for _ in 0..n {
            i = (i + d).rem_euclid(n);
            let it = &list[i as usize];
            if !it.sep && !it.header && !it.disabled {
                return Some(i as usize);
            }
        }
        from
    };
    if down {
        cur = step(cur, 1);
    }
    if up {
        cur = step(cur, -1);
    }
    // Her decision of 25 December 2026, «قلب مع جهة اللغة»: in an Arabic window the keys follow the side the submenu
    // is drawn on, so the outward key goes into it and the inward one comes back out. That is the app's existing rule
    // for the horizontal arrows (keys.rs arrow_swap, her decision of 23 December 2026, «بدلهم»), so the menu asks
    // that function instead of deciding for itself and cannot drift from the seek keys and the rest. In English the
    // reference's own keys stand (ContextMenu.qml:68-70). Recorded in docs/differences.md, not a port defect.
    let swapped = crate::keys::arrow_swap("ArrowRight").as_ref() == "ArrowLeft";
    let into_sub = if swapped { left } else { right };
    let out_of_sub = if swapped { right } else { left };
    let mut out = None;
    // ContextMenu.qml:70 `else if (e.key === Qt.Key_Left && menu.parentMenu) menu.close()` - the outward key comes
    // back out of the submenu whether or not a row of it has been chosen yet
    if out_of_sub && in_sub.is_some() {
        *open_sub = None;
        ctx.data_mut(|d| d.insert_temp(id, cur));
        return None;
    }
    if let Some(c) = cur {
        if c < list.len() {
            let has_sub = !list[c].sub.is_empty();
            if into_sub && !has_sub {
                // nothing to open
            } else if (into_sub || enter) && has_sub && !list[c].disabled {
                // ContextMenu.qml:68 the outward key, and 69 Return or Space, open the row's submenu
                *open_sub = Some(c);
            } else if enter && !list[c].disabled {
                out = Some(list[c].action);
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, cur));
    out
}

fn panel(ui: &Ui, cache: &mut IconCache, theme: &Theme, at: egui::Pos2, items: &[Item], id: u64, width: f32) -> (Option<Action>, bool, Option<usize>, bool, Rect) {
    let screen = ui.ctx().screen_rect();
    // yPlayerRTL: a menu opens with its other edge at the pointer, so it grows away from the side it was opened at
    let mut origin = if crate::i18n::rtl() { pos2(at.x - width, at.y) } else { at };
    let full = height(items);
    // ContextMenu.qml:23: `height: Math.min(implicitHeight, (parent ? parent.height : 10000) - 12)`
    let h = full.min((screen.height() - 12.0).max(0.0));
    let scrolls = full > h;
    // ContextMenu.qml:38-41 placeAt(): `if (x + width > W - 6) …; if (y + height > H - 6) y = Math.max(6, H - height - 6)`
    if origin.x + width > screen.right() - 6.0 {
        origin.x = (screen.right() - 6.0 - width).max(6.0);
    }
    if origin.x < 6.0 {
        origin.x = 6.0;
    }
    if origin.y + h > screen.bottom() - 6.0 {
        origin.y = (screen.bottom() - 6.0 - h).max(6.0);
    }
    let rect = Rect::from_min_size(origin, vec2(width, h));
    // MenuBackground.qml: the box is `Theme.panel` with a 1px `Theme.line` and 10px corners - not panel3, which is
    // what the scrollbar's thumb is drawn in, so the two read apart
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    // ContextMenu.qml:59 `WheelScroll {}` on the Flickable: while the menu scrolls the wheel scrolls it, and the
    // surface behind it does not also take the wheel
    let sid = egui::Id::new(("menu-scroll", id));
    let mut off: f32 = scroll_of(ui, id);
    if scrolls && rect.contains(ui.ctx().pointer_interact_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let dy = ui.ctx().input_mut(|i| {
            let d = i.raw_scroll_delta.y + i.smooth_scroll_delta.y;
            i.raw_scroll_delta = egui::Vec2::ZERO;
            i.smooth_scroll_delta = egui::Vec2::ZERO;
            d
        });
        off -= dy;
    }
    off = off.clamp(0.0, (full - h).max(0.0));
    // ContextMenu.qml reveal(i): the row the arrow keys chose stays in view, and the scroll follows it
    let cur_id = egui::Id::new(("menu-current", id));
    let current: Option<usize> = ui.ctx().data(|d| d.get_temp(cur_id)).unwrap_or(None);
    if let Some(c) = current {
        if c < items.len() {
            let top = items[..c].iter().map(item_h).sum::<f32>();
            let row_h = item_h(&items[c]);
            if top < off {
                off = top;
            } else if top + row_h > off + (h - PAD * 2.0) {
                off = top + row_h - (h - PAD * 2.0);
            }
            off = off.clamp(0.0, (full - h).max(0.0));
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(sid, off));
    // the popup's padding: the rows live inside it and are clipped to it, as the Flickable is (clip: menu.scrolls)
    let content = Rect::from_min_max(rect.min + egui::vec2(PAD, PAD), rect.max - egui::vec2(PAD, PAD));
    let painter = ui.painter().with_clip_rect(content);
    let iw = row_width(width, scrolls);
    let mut picked = None;
    let mut on_sub = None;
    let mut on_plain = false;
    let mut y = content.top() - off;
    for (n, item) in items.iter().enumerate() {
        if item.sep {
            painter.rect_filled(Rect::from_min_size(pos2(content.left() + 4.0, y + 5.0), vec2(iw - 8.0, 1.0)), 0.0, theme.line);
            y += SEP_H;
            continue;
        }
        if item.header {
            // ContextMenu.qml:86: the header is `qsTr(modelData.header).toUpperCase()`, 10 in from the item's edge
            let (hx, ha) = if crate::i18n::rtl() { (content.right() - 10.0, Align2::RIGHT_CENTER) } else { (content.left() + 10.0, Align2::LEFT_CENTER) };
            // the header is a caption in the reference (`qsTr(header).toUpperCase()`); in yPlayerRTL it is drawn as
            // the table has it, since an Arabic caption has no upper case
            let head_text = crate::i18n::tr(&item.label);
            let head_text = if crate::i18n::rtl() { head_text.to_string() } else { head_text.to_uppercase() };
            t::t(&painter, pos2(hx, y + HEAD_H / 2.0), ha, &head_text, 11.0, theme.dim);
            y += HEAD_H;
            continue;
        }
        // the row's cells: the icon 10 in, the label from 40, the check mark 10 in from the row's right edge
        let row = crate::ui::layout::Row::left(content.left(), 0.0).take(iw, ITEM_H, y + ITEM_H / 2.0);
        // a row scrolled out of the content box is not hoverable or clickable
        let hit = if row.bottom() > content.top() + 1.0 && row.top() < content.bottom() - 1.0 {
            row.intersect(content)
        } else {
            Rect::from_min_size(pos2(-1000.0, -1000.0), vec2(1.0, 1.0))
        };
        let resp = ui.interact(hit, egui::Id::new(("menu-item", id, n)), Sense::click());
        // MenuItem.qml `highlighted: menu.current === index || hoveredNow`: the pointer puts the chosen row where it
        // rests, and the arrow keys leave it where they moved it
        if resp.hovered() && !item.disabled {
            ui.ctx().data_mut(|d| d.insert_temp(cur_id, Some(n)));
        }
        let hot = (resp.hovered() || current == Some(n)) && !item.disabled;
        if hot {
            painter.rect_filled(row, 6.0, theme.panel2);
        }
        // MenuItem.qml `opacity: disabled ? 0.4 : 1` — the whole row at 0.4, the check included, so a row that
        // cannot work yet never reads as a live one
        let f = |c: egui::Color32| if item.disabled { egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 102) } else { c };
        let ic = if item.checked { "check" } else { item.icon };
        if !ic.is_empty() {
            let col = if item.accent { f(theme.accent) } else { f(theme.muted) };
            if let Some(tex) = cache.icon(ui.ctx(), ic, col, 18.0) {
                let icon_cell = if crate::i18n::rtl() {
                    crate::ui::layout::Row::right(row.right() - 10.0, 0.0).take_right(18.0, 16.0, row.center().y)
                } else {
                    crate::ui::layout::Row::left(row.left() + 10.0, 0.0).take(18.0, 16.0, row.center().y)
                };
                icon::draw(&painter, tex, icon_cell);
            }
        }
        // MenuItem.qml: `color: root.danger ? Theme.danger : root.highlighted ? Theme.text : Theme.text2`, with the
        // row's own `opacity: disabled ? 0.4 : 1` over it - so a danger row that cannot work yet is still the danger
        // colour at 0.4, not text2 (which is what a disabled "Move to Trash" was drawn in)
        let label_col = if item.danger { f(theme.danger) } else if hot { f(theme.text) } else { f(theme.text2) };
        let has_sub = !item.sub.is_empty();
        // ContextMenu.qml: `onHovered: { … if (modelData.sub) { …restart() } else { subTimer.stop(); menu.closeSub() } }`
        if hot && !has_sub {
            on_plain = true;
        }
        let kbd_shown = !item.kbd.is_empty() && !has_sub;
        // MenuItem.qml: the label's width is `parent.width - 18 - 24 - (kb.visible ? kb.implicitWidth : 14)` and
        // its `elide: Text.ElideNone`, so the shortcut's own width is measured here, not assumed, and the label is
        // cut at its edge instead of being shortened with an ellipsis.
        let kbd_w = if kbd_shown {
            ui.painter().layout_no_wrap(item.kbd.to_string(), t::font(12.0), theme.dim).size().x + 12.0
        } else {
            14.0
        };
        let (lrect, lanchor) = if crate::i18n::rtl() {
            (Rect::from_min_max(pos2(row.left() + 2.0 + kbd_w, row.top()), pos2(row.right() - 36.0, row.bottom())), Align2::RIGHT_CENTER)
        } else {
            (Rect::from_min_max(pos2(row.left() + 40.0, row.top()), pos2(row.right() - 10.0 - kbd_w, row.bottom())), Align2::LEFT_CENTER)
        };
        t::t_clipped(&painter, lrect, lanchor, crate::i18n::tr(&item.label), 13.0, label_col);
        if kbd_shown {
            let (kx, ka) = if crate::i18n::rtl() { (row.left() + 10.0, Align2::LEFT_CENTER) } else { (row.right() - 10.0, Align2::RIGHT_CENTER) };
            t::t(&painter, pos2(kx, row.center().y), ka, item.kbd, 12.0, theme.dim);
        }
        if has_sub {
            if let Some(tex) = cache.icon(ui.ctx(), "chevron", theme.dim, 14.0) {
                let check_cell = if crate::i18n::rtl() {
                    crate::ui::layout::Row::left(row.left() + 10.0, 0.0).take(14.0, 14.0, row.center().y)
                } else {
                    crate::ui::layout::Row::right(row.right() - 10.0, 0.0).take_right(14.0, 14.0, row.center().y)
                };
                icon::draw(&painter, tex, check_cell);
            }
            if hot {
                on_sub = Some(n);
            }
        }
        if !item.disabled && resp.clicked() && !has_sub {
            picked = Some(item.action);
        }
        y += ITEM_H;
    }
    // ContextMenu.qml:64 `C.ScrollBar.vertical: ScrollBar { policy: menu.scrolls ? AlwaysOn : AlwaysOff }`
    if scrolls {
        crate::ui::scrollbar::draw(ui, theme, content, content.height(), full - PAD * 2.0, off);
    }
    let inside = rect.expand(2.0).contains(ui.ctx().pointer_interact_pos().unwrap_or(pos2(-1.0, -1.0)));
    (picked, inside, on_sub, on_plain, rect)
}

/// The menu at `at`; `open_sub` remembers which submenu is open between frames. Returns the action picked
/// and whether the menu should close.
pub fn show(ui: &Ui, cache: &mut IconCache, theme: &Theme, at: egui::Pos2, items: &[Item], open_sub: &mut Option<usize>) -> (Option<Action>, bool) {
    show_width(ui, cache, theme, at, items, open_sub, WIDTH)
}

/// The same menu in another width: Select.qml's popup is `Math.max(root.width, 200)` wide, not the menu's 260
pub fn show_width(ui: &Ui, cache: &mut IconCache, theme: &Theme, at: egui::Pos2, items: &[Item], open_sub: &mut Option<usize>, width: f32) -> (Option<Action>, bool) {
    let screen = ui.ctx().screen_rect();
    // ContextMenu.qml:15-20: a menu of its own is as wide as its widest row (250 at least, 460 at most); the Select
    // popup keeps the width its caller gave it
    let width = if (width - WIDTH).abs() < 0.5 { natural_width(ui, items, theme) } else { width };
    let (picked, _inside, on_sub, on_plain, menu_rect) = panel(ui, cache, theme, at, items, 1, width);
    // ContextMenu.qml's CloseOnPressOutside: the dismiss area is the screen minus the menu's own rect, so a
    // click on a row is never seen by it. A scrim over the whole screen took the click first whenever the menu
    // opened inside a region that registers interactions of its own (the queue panel), and the row never fired.
    // The press is read, not claimed. A scrim that senses clicks takes the press from whatever is under it, so a
    // right click on another row closed the menu and did nothing else - her "clicking another folder does not switch
    // it, the old menu stays where it was". Reading the press leaves it for the row below, which opens its own menu
    // in the same pass (the app's open_menu puts it at that row), while a press on empty space still closes this one.
    if picked.is_some() {
        return (picked, true);
    }
    match on_sub {
        Some(n) => {
            // ContextMenu.qml:44 subTimer: a submenu opens after 120ms on the row, not at once, so the pointer
            // crossing a column of submenu rows on its way down does not open each of them
            if *open_sub == Some(n) {
                // already open
            } else {
                let id = egui::Id::new("menu-sub-hover");
                let now = ui.ctx().input(|i| i.time);
                let since: Option<(usize, f64)> = ui.ctx().data(|d| d.get_temp(id));
                let started = match since {
                    Some((m, t)) if m == n => t,
                    _ => {
                        ui.ctx().data_mut(|d| d.insert_temp(id, (n, now)));
                        now
                    }
                };
                if now - started >= 0.120 {
                    *open_sub = Some(n);
                } else {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(20));
                }
            }
        }
        None => {
            // ContextMenu.qml:76-77: the submenu closes when the pointer is on a row of the parent that has no
            // submenu of its own. It does not close when the pointer leaves the parent, which is what lets the
            // pointer travel into the submenu (an 8px gap away) without the parent taking it away first: the
            // submenu is a popup of its own with NoAutoClose (ContextMenu.qml:29).
            if on_plain {
                *open_sub = None;
            }
        }
    }
    let mut out = None;
    let mut open_sub_rect: Option<Rect> = None;
    if let Some(n) = *open_sub {
        if let Some(item) = items.get(n) {
            if !item.sub.is_empty() {
                // ContextMenu.qml:22-27 placeAt(): to the right of the row, 8px out; to the left of the parent
                // when it would run off the window; pulled up when it is too tall for the room below it, so its
                // last row stays reachable.
                let h = height(&item.sub);
                // ContextMenu.qml openSub(): `sub.placeAt(p.x + row.width + 8, p.y - 6, p.x - 6)`, with p the row's
                // own place inside the parent - so the parent's scroll moves it too
                let pscroll = scrolls(items, screen);
                let row_left = menu_rect.left() + PAD;
                let row_top = menu_rect.top() + PAD + items[..n].iter().map(item_h).sum::<f32>() - scroll_of(ui, 1);
                let sub_w = natural_width(ui, &item.sub, theme);
                // yPlayerRTL: the submenu opens BESIDE the parent, on the side the layout reads from - left in
                // Arabic, right in English - never over it. The old line anchored on the parent's row and only fell
                // back to the other side on overflow, which in RTL put the submenu on top of the parent's own rows.
                let rtl = crate::i18n::rtl();
                let left_want = if rtl {
                    menu_rect.left() - 8.0 - sub_w
                } else {
                    row_left + row_width(menu_rect.width(), pscroll) + 8.0
                };
                // the other side only when this one has no room at all
                // the other side when this one has no room: no room on the left (an RTL menu already against the
                // window's left edge) means the submenu goes to the parent's right, and the other way round in LTR
                let left_want = if left_want < 6.0 {
                    if rtl { menu_rect.right() + 8.0 } else { row_left - 6.0 - sub_w - 2.0 }
                } else if left_want + sub_w > screen.right() - 6.0 {
                    if rtl { menu_rect.right() + 8.0 } else { row_left - 6.0 - sub_w - 2.0 }
                } else {
                    left_want
                };
                let left_want = left_want.clamp(6.0, (screen.right() - 6.0 - sub_w).max(6.0));
                // panel() puts the menu's other edge at the pointer in RTL, so hand it the right edge
                let x = if rtl { left_want + sub_w } else { left_want };
                let mut y = row_top - 6.0;
                if y + h > screen.bottom() - 6.0 {
                    y = (screen.bottom() - 6.0 - h).max(6.0);
                }
                let (p2, _inside2, _, _, sub_rect) = panel(ui, cache, theme, pos2(x, y), &item.sub, 100 + n as u64, sub_w);
                open_sub_rect = Some(sub_rect);
                if p2.is_some() {
                    out = p2;
                }
            }
        }
    }
    if out.is_some() {
        return (out, true);
    }
    // ContextMenu.qml's CloseOnPressOutside: the dismiss area is the screen minus the menu's own rect - and minus the
    // rect of the submenu it has open, which stands 8px outside the parent. Without that second rect a press on a
    // submenu row counted as a press outside the menu, so the parent closed itself on the press and the row's own click
    // never arrived: the submenu opened and accepted nothing (her «Submenu ما كتقبلش الكليك», 0.8.344). The press is
    // read, not claimed, so leaving it for the row below still works for a press on another row.
    let outside_hit = ui.input(|i| i.pointer.any_pressed())
        && ui.ctx().pointer_interact_pos().map_or(false, |p| {
            !menu_rect.expand(2.0).contains(p) && !open_sub_rect.map_or(false, |r| r.expand(2.0).contains(p))
        });
    // ContextMenu.qml is a `C.Popup` with `closePolicy: CloseOnPressOutside` (line 25), and it is not modal, so the
    // press that closes it is not blocked: QQuickPopupPrivate::blockInput in qquickpopup.cpp blocks a press only
    // "a) outside a non-modal popup" - it does not - so the press that dismisses the menu also reaches the control
    // under it. Her rule (2026-12-25) is that every dropdown closes on an outside press; the press itself stays the
    // page's, which is what the reference does. (0.8.357 spent it here; 0.8.358 puts it back.)
    (None, outside_hit)
}

#[cfg(test)]
mod key_tests {
    use super::*;
    use std::sync::Mutex;

    /// The language is a process-wide switch, so these run one at a time.
    static LANG: Mutex<()> = Mutex::new(());

    fn with_lang<T>(code: &str, f: impl FnOnce() -> T) -> T {
        let _g = LANG.lock().unwrap_or_else(|e| e.into_inner());
        let was = crate::i18n::lang();
        crate::i18n::set_lang(code);
        let out = f();
        crate::i18n::set_lang(was);
        out
    }

    /// The keys the window hands the menu, fed the way the window would hand them: egui's own key events, one per
    /// frame, on the context the menu reads. This drives `keys()` and nothing else - it does not prove that a real
    /// key press reaches the window on a headless box, only that the port's own path does what she decided.
    fn drive(items: &[Item], open_sub: &mut Option<usize>, seq: &[egui::Key]) -> (Option<Action>, Option<usize>) {
        let ctx = egui::Context::default();
        let mut out = None;
        for k in seq {
            let raw = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: *k,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::default(),
                }],
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                out = keys(ctx, items, open_sub);
            });
        }
        let cur = ctx.data(|d| d.get_temp(egui::Id::new(("menu-current", 1u64)))).unwrap_or(None);
        (out, cur)
    }

    fn list() -> Vec<Item> {
        vec![
            Item::header("head"),
            Item::row("a", "", "", Action::None, false),
            Item::sep(),
            Item::row("b", "", "", Action::None, false).off(true),
            Item::row("c", "", "", Action::Quit, false),
            Item::sub("more", "", vec![Item::row("x", "", "", Action::Quit, false)]),
        ]
    }

    #[test]
    fn down_and_up_step_over_the_header_the_separator_and_the_dead_row() {
        with_lang("ar", || {
            let items = list();
            let mut sub = None;
            let (_, cur) = drive(&items, &mut sub, &[egui::Key::ArrowDown]);
            assert_eq!(cur, Some(1));
            let (_, cur) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowDown]);
            assert_eq!(cur, Some(4));
            let (_, cur) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowUp]);
            assert_eq!(cur, Some(1));
            let (_, cur) = drive(&items, &mut sub, &[egui::Key::ArrowUp]);
            assert_eq!(cur, Some(5), "Up from nothing lands on the last row that works");
        });
    }

    #[test]
    fn return_and_space_run_the_chosen_row() {
        with_lang("ar", || {
            let items = list();
            let mut sub = None;
            let (out, _) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::Enter]);
            assert_eq!(out, Some(Action::Quit));
            let (out, _) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::Space]);
            assert_eq!(out, Some(Action::Quit));
        });
    }

    /// Her decision of 25 December 2026, «قلب مع جهة اللغة»: in Arabic the submenus open on the left, so Left is the
    /// key that goes into one and Right the key that comes back out.
    #[test]
    fn in_arabic_left_opens_the_submenu_and_right_comes_back_out() {
        with_lang("ar", || {
            let items = list();
            let mut sub = None;
            let (out, _) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowLeft]);
            assert_eq!(sub, Some(5), "Left opens the submenu in an Arabic window");
            assert_eq!(out, None, "opening a submenu is not an action");
            let mut sub2 = Some(5);
            let (out, _) = drive(&items, &mut sub2, &[egui::Key::ArrowDown, egui::Key::Enter]);
            assert_eq!(out, Some(Action::Quit));
            let mut sub3 = Some(5);
            let (out, _) = drive(&items, &mut sub3, &[egui::Key::ArrowRight]);
            assert_eq!(sub3, None);
            assert_eq!(out, None);
            let mut sub4 = None;
            let (_, _) = drive(&items, &mut sub4, &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowRight]);
            assert_eq!(sub4, None, "Right does not open a submenu in an Arabic window");
        });
    }

    /// The reference's own keys, kept for the English interface: ContextMenu.qml:68-70.
    #[test]
    fn in_english_right_opens_the_submenu_and_left_comes_back_out() {
        with_lang("en", || {
            let items = list();
            let mut sub = None;
            let (out, _) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowRight]);
            assert_eq!(sub, Some(5), "Right opens the submenu in an English window");
            assert_eq!(out, None);
            let mut sub3 = Some(5);
            let (out, _) = drive(&items, &mut sub3, &[egui::Key::ArrowLeft]);
            assert_eq!(sub3, None);
            assert_eq!(out, None);
        });
    }

    #[test]
    fn the_outward_key_on_a_row_with_no_submenu_opens_nothing() {
        with_lang("ar", || {
            let items = list();
            let mut sub = None;
            let (out, cur) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowLeft]);
            assert_eq!(sub, None);
            assert_eq!(cur, Some(1));
            assert_eq!(out, None);
        });
        with_lang("en", || {
            let items = list();
            let mut sub = None;
            let (out, cur) = drive(&items, &mut sub, &[egui::Key::ArrowDown, egui::Key::ArrowRight]);
            assert_eq!(sub, None);
            assert_eq!(cur, Some(1));
            assert_eq!(out, None);
        });
    }
}
