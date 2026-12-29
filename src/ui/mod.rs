// ui/ - the reference's QML components, one Rust module per component (qml/…), the same names.
pub mod layout; // the shared layout: Row, Col, measure
pub mod panel; // the panel surface and the band QuickPanel.qml and QueuePanel.qml both draw
pub mod dialog; // DialogBox.qml's frame: one head, one body edge, for every dialog
pub mod text_model; // TextField.qml's caret, selection and keys, once for every field
pub mod main_window; // qml/Main.qml
pub mod player_view; // qml/player/PlayerView.qml
pub mod rail; // qml/library/Rail.qml
pub mod control_bar; // qml/player/ControlBar.qml
pub mod playback; // qml/player/Playback.qml (the parts the bar needs)
pub mod seek_bar; // qml/player/SeekBar.qml
pub mod frames; // frames.cpp: the waveform, the storyboard and the exact frame
pub mod browser; // qml/library/Browser.qml
pub mod list_row; // qml/library/ListRow.qml
pub mod channels_view; // qml/library/ChannelsView.qml
pub mod card; // qml/library/Card.qml
pub mod side_panel; // qml/library/SidePanel.qml
pub mod stage;
pub mod stats_panel; // qml/player/StatsPanel.qml // qml/player/PlayerView.qml (its overlays: spinner, flash, hold)
pub mod onboarding; // qml/Onboarding.qml: the first-run wizard
pub mod home; // qml/Lib.js home()
pub mod lyrics_view; // qml/player/LyricsView.qml
#[allow(dead_code)] // dormant by her decision of 23 December 2026 («حيد القطة»): kept so it is one call to bring back
pub mod pixel_cat; // qml/player/PixelCat.qml
pub mod convert; // qml/dialogs/Convert.qml on DialogBox.qml
pub mod media_info; // qml/dialogs/MediaInfo.qml on DialogBox.qml
pub mod shortcuts; // qml/dialogs/Shortcuts.qml on DialogBox.qml (F1)
pub mod bookmarks; // qml/dialogs/Bookmarks.qml (#120)
pub mod menu; // qml/controls/MenuBackground.qml, MenuItem.qml
pub mod add_channels;
pub mod ask; // qml/dialogs/Ask.qml (choose) on DialogBox.qml
pub mod new_playlist; // qml/dialogs/NewPlaylist.qml and DialogBox.qml
pub mod network; // qml/dialogs/Network.qml on DialogBox.qml
pub mod whatsnew; // qml/dialogs/WhatsNew.qml on DialogBox.qml (#71)
pub mod settings_window; // qml/pages/SettingsWindow.qml and its pages // qml/controls/MenuBackground.qml, MenuItem.qml
pub mod thumbs; // library.cpp thumbs + Card.qml .thumb
pub mod mini_player; // qml/player/MiniPlayer.qml
pub mod pip; // qml/player/PipWindow.qml
pub mod quick_panel; // qml/player/QuickPanel.qml
pub mod speed_popup; // qml/player/SpeedPopup.qml (#168)
pub mod search_subs; // qml/dialogs/SearchSubs.qml on DialogBox.qml
pub mod queue_panel; // qml/player/QueuePanel.qml
pub mod scrollbar; // qml/controls/ScrollBar.qml (the one bar every scrolling surface uses)
pub mod video_shader; // the colour work as a fragment shader (off until proven identical)
pub mod upscale;
