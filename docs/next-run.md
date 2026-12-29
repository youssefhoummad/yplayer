# Where 0.8.9 leaves the port

## The layout (route 1, her choice): stage 1 is done, stages 2-3 are not

`src/ui/layout.rs` is the one owner of a position: `Row::left` / `Row::right` (`take`, `take_right`),
`Col`, `measure` (a label's width before it is drawn), `clamp_x`. Converted in 0.8.9:

- **control_bar.rs**: the two ends are measured before anything is drawn (`left_w`, `right_w` from the
  visible ctl.* buttons), the timeline gets the remainder with a 60px minimum, and when the bar is too
  narrow the volume bar goes first and then the length. Before this, `x` walked right and `right` walked
  left with nothing reserving the middle, so hiding a button or narrowing the window made them cross.
- **browser.rs**: the toolbar's right cluster (search 230, grid/list 30, rescan 30, sort 30, count) is laid
  out with `Row::right` and measured first; the breadcrumb elides into what is left; the count is hidden
  under 780px. The grid advances a row by the card's full height (thumbnail + caption): it used to advance
  by the thumbnail alone, so every caption drew over the card below it.
- **main_window.rs**: the quick panel and the queue panel are placed with `clamp_x` inside the panel area.

Still on hand-computed rects (unchanged sizes and positions): settings_window 58, browser grid/list 26,
main_window 24 (title bar, side panel), mini_player 13, side_panel 11, control_bar 11, queue_panel 10,
home 9, quick_panel 8, card 7, player_view 6, seek_bar 5, rail 3, menu 3, icon 2, thumbs 1, icon_button 1.

Next, in the order that removes the most risk first:
1. main_window's title bar (24 rects): the window buttons are laid out right to left by hand; the title is
   centred by hand. One `Row::right` for the buttons and the title's centre from the two clusters.
2. side_panel (11) and mini_player (13): a `Col` for the rows, the mini player's cluster from `Row::right`.
3. card.rs (7): `Col` for thumbnail and caption, so the caption's height comes from the layout.
4. quick_panel (8) and queue_panel (10): their frames and their children's rows.
5. settings_window (58): the rows come from `plan()` already; what is still hand-placed is the frame, the
   sidebar and the search field.

## Parked, not cancelled

- **The right-click player menu** is in the tree (menu.rs `player_items`, `PlayerView.qml:276` wired through
  `player_view::show`'s `right_click`) and has now been looked at on screen (2026-12-22, frame Y1): it opens at the
  click, and its rows, order, icons, shortcuts and separators match `Main.qml:1190`'s `playerMenu()` for a local
  file - Play/Pause (the row follows the playing state), Stop (S), Previous (P), Next (N), Record (R), Hide
  interface (Ctrl + \), then the Playback, Video, Audio, Subtitle, More settings, Playlist and Open media submenus,
  then Quit (Ctrl + Q). Previous and Next are drawn disabled because this port has no queue to step through; the
  reference disables them only with nothing playing, so that is the one row to revisit when the queue lands.
- **Subtitle stage 2 remainder**: the file's internal text tracks (libVLC's track list + `setSpu`), speed
  and dur, bitmap subtitles, and the non-UTF-8 encodings (`subEncoding`).
- **The reasons under disabled rows**: `plan()` no longer pushes `Entry::Reason` and `draw_row` moved the
  reason into the ⓘ, yet "Not read by this port: …" still prints under some rows. A second renderer is
  still to be found.

## The test rig (this machine)

`export DISPLAY=:99`; `pkill -x yplayer; pkill -x Xvfb; pkill -x xfwm4` (never `pkill -f` with a pattern
that matches the shell's own command line: it kills the shell mid-script); `rm -f /tmp/.X99-lock
/tmp/.X11-unix/X99`; start `Xvfb :99 -screen 0 1600x1000x24`, `xfwm4`, then the app with
`LD_LIBRARY_PATH=$HOME/vlc/usr/lib/x86_64-linux-gnu`, `VLC_PLUGIN_PATH=.../vlc/plugins`,
`VLCR_FFMPEG=/tmp/ffmpeg-linux-x64`, `YPLAYER_USER_DATA=/tmp/ydataN`, `YPLAYER_FOLDER=/tmp/lib2`.
Everything must happen in ONE bash call (detached children are killed when the call returns). The first
click on a window only focuses it, so click once to focus before the click that matters. Synthetic clicks do
not open a `select` in the settings window or the quick panel; hers do.

## Progress: 185 of 252 controls work (73%), counted at 0.8.113

Basis, so it can be checked: every row the reference's own settings pages and quick panel declare, as this port's two
row tables hold them (`src/ui/settings_window.rs`, `src/ui/quick_panel.rs`) - 252 rows. "Works" means the control
writes its setting and the port acts on it. Rows drawn at the reference's 0.4 with a reason, and rows read but with no
control yet, do not count. Engine internals (libVLC calls, vmem, event handling) have no row of their own and are not
in this number.

- 185 rows work (73%).
- 46 rows are drawn disabled with a reason (Interface language, updates, onboarding, log details, the recent-list
  clears, the privacy-policy link, "set as default player", the thumbnail cache, the settings page's upright equalizer
  sliders, the compressor/spatial rows on the settings page, ...). The surround switch left this list in 0.8.113.
- 21 rows are read by the port but have no control yet.

Modules, one line: of the reference's 18 portable C++ classes, 9 have their own module here (main, settings,
windowframe, vlcplayer, vsync, library, channels, subtitles, extensions), 4 live inside another (frames in
vlc_player, system in vsync/icons, store in settings, keyfilter in keys), 5 have none yet (live_subs, converter,
yt_dlp, i18n, crash_log).

Still open, one line each:
- Live subtitles (Whisper): no speech engine in the port.
- Search online (OpenSubtitles): no client and no account handling.
- Compress or convert: no converter module.
- Onboarding: no first-run screen.
- Updates: no updater.
- Interface language: English only.
- Subtitle stage 2 remainder: the file's own text tracks beyond libVLC's list, bitmap subtitles, non-UTF-8 encodings.
- Queue panel, StatsPanel, LyricsView, ReadAloud, PixelCat: not started.
- Layout conversion (stages 2-3): parked by her instruction; only a defect she reports is fixed inside the current
  arrangement.
