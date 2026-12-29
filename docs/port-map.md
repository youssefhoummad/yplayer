# Port map: the reference -> yPlayer

Source: github.com/stanotermans/vlcmediaplayerv2, the C++/Qt tree in `qt/` (v3 "Vela Player 3").
One Qt/C++ class or QML component becomes one Rust module of the same name. Nothing else changes: same
libVLC calls in the same order, same options, same defaults, same event handling.

## Playback (the answer to "window handle or vmem")

The reference hands libVLC **no window handle**. `qt/src/vlcplayer.h` says it: libVLC decodes straight into
the memory of Qt video frames (no extra copy), the frames go to a QVideoSink, and sound goes from libVLC to
the sound card. The vmem callbacks are `onFormat / onLock / onUnlock / onDisplay`, writing into a pooled ring
of 6 pictures, newest-only waiting to be shown, paced to the window's screen refresh. No `set_hwnd`,
`set_xwindow` or `set_nsobject` anywhere in the tree.

So the Rust tree keeps a **vmem path** and has **no custom audio sink** (libVLC's own audio output plays the
sound). The picture is a texture the interface draws, which is what QVideoSink is to QML.

## C++ classes (qt/src)

| reference | yPlayer | state |
| --- | --- | --- |
| main.cpp | src/main.rs | chunk 1 |
| settings.cpp/.h | src/settings.rs | chunk 1 (read/write of settings.json) |
| windowframe.cpp/.h | src/window_frame.rs | chunk 1 (title bar commands) |
| vlcplayer.cpp/.h | src/vlc_player.rs | chunk 2 (runtime-loaded libVLC, one instance, vmem ring of 6, its own audio output) |
| frames.cpp/.h | src/frames.rs | chunk 2 |
| vsync.cpp/.h | src/vsync.rs | chunk 2 |
| library.cpp/.h | src/library.rs | chunk 3 (folders from the settings, scan, sort, search; thumbnails and durations not yet) |
| channels.cpp/.h | src/channels.rs | chunk 3 |
| store.cpp/.h | src/store.rs | chunk 3 |
| system.cpp/.h | src/system.rs | chunk 3 |
| i18n.cpp/.h | src/i18n.rs | chunk 4 |
| subtitles.cpp/.h | src/subtitles.rs | after chunk 4 |
| livesubs.cpp/.h | src/live_subs.rs | after chunk 4 |
| converter.cpp/.h | src/converter.rs | after chunk 4 |
| extensions.cpp/.h | src/extensions.rs | after chunk 4 |
| ytdlp.cpp/.h | src/yt_dlp.rs | after chunk 4 |
| keyfilter.cpp/.h | src/key_filter.rs | chunk 4 |
| crashlog.cpp/.h | src/crash_log.rs | chunk 4 |
| android.cpp/.h, mac.mm | not ported | Android/macOS only in the reference |

## QML components (qt/qml)

| reference | yPlayer | state |
| --- | --- | --- |
| Main.qml | src/ui/main_window.rs | chunk 1 (title bar, rail, main area) |
| Theme.qml | src/theme.rs | chunk 1 |
| Icons.js | src/icons.rs | chunk 1 (data copied verbatim) |
| controls/Icon.qml | src/icon.rs | chunk 1 |
| controls/T.qml | src/controls/t.rs | chunk 1 |
| controls/IconButton.qml | src/controls/icon_button.rs | chunk 1 |
| library/Rail.qml | src/ui/rail.rs | chunk 1 |
| player/PlayerView.qml | src/ui/player_view.rs | chunk 2 (picture on the stage; its overlays next) |
| player/ControlBar.qml | src/ui/control_bar.rs | chunk 2 (play/pause, time, length, mute, volume; the panel buttons come with their panels) |
| player/SeekBar.qml | src/ui/seek_bar.rs | chunk 2 (click, drag, wheel, hover time) |
| player/Playback.qml | src/ui/playback.rs | chunk 2 (fmt, volume, what plays; the rest with the queue) |
| player/Engine.qml | src/ui/engine.rs | chunk 2 |
| player/MiniPlayer.qml, PipWindow.qml, PhoneControls.qml, PhoneMiniBar.qml | src/ui/mini_player.rs, pip_window.rs, phone_controls.rs, phone_mini_bar.rs | chunk 2 |
| player/Subtitles.qml, SubtitleView.qml, LyricsView.qml, ReadAloud.qml, StatsPanel.qml, QueuePanel.qml, QuickPanel.qml, PixelCat.qml | src/ui/... | after chunk 4 |
| library/SidePanel.qml | src/ui/side_panel.rs | chunk 3 (title, count, sort button, the list) |
| library/Browser.qml | src/ui/browser.rs | chunk 3 (toolbar, grid and list, empty state) |
| library/Card.qml | src/ui/card.rs | chunk 3 (placeholder thumb, name, size; duration badge with the frame reader) |
| library/ListRow.qml, ChannelsView.qml | src/ui/list_row.rs, channels_view.rs | after chunk 4 |
| controls/*.qml (the rest) | src/controls/*.rs | chunk 3/4 |
| dialogs/*.qml | src/ui/dialogs/*.rs | chunk 4 |
| pages/*.qml (settings window) | src/ui/pages/*.rs | chunk 4 |
| Onboarding.qml, UpdateBanner.qml, ConvertApp/ConvertWindow.qml | src/ui/... | after chunk 4 |

## The interface toolkit

egui (with eframe) instead of Qt Quick: pure Rust, no Qt, no QML. Icons are the reference's own SVG path
data rasterised with resvg, so the icons are the reference's, not redrawn by hand.
