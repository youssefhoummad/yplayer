# Differences from the reference

Every place where yPlayer does not do what `qt/` does, why, and whether it is waiting for a decision.
The rule from the user: the logic moves over as it is; nothing is improved, reordered, cached, threaded or
"fixed" on the way. A bug in the original stays a bug here and is written down here instead.

## Closed in this round

| # | Where | What was wrong | Now |
|---|-------|----------------|-----|
| 1 | per-file facts | no ffmpeg probe at all: no tags, no width/height, no codecs | `src/probe.rs` runs `ffmpeg -hide_banner -nostdin -i <file>` on a pool of worker threads, 15000 ms for a local file and 20000 ms for a remote one, kills it on timeout or when the app quits, and parses the same lines as `library.cpp:132-190`: the `Input #0, <format>, from` gate, the `album` / `artist` / `album_artist` tags (first value per key, trimmed, `artist` falling back to `album_artist`), the streams, the size, the cover flag and the chapters. ffmpeg is found as `VLCR_FFMPEG`, then beside the program, then on PATH, and it ships in the bundle. |
| 2 | the file's length | came from libVLC | comes from the probe's `Duration:`, as in `library.cpp:140`. libVLC is no longer asked for library durations. |
| 3 | the list's Title column | showed the tag's title | shows the file's name, as `ListRow.qml` does; the tags show in the Artist / album column. |
| 4 | `src/tags.rs` | a native tag reader started before the rule | deleted. |
| 5 | the scan | a scan read one level, and kept a folder as an item of its own | `Library::expand()` is `library.cpp:333-356` line for line: every watched folder is read to six levels, entries in natural order (`QCollator` with `NumericMode`), hidden entries included (`QDir::Hidden`), a folder holding a `VIDEO_TS.IFO` is one DVD item, a file at depth 0 is taken whatever it is called and deeper files only when `MEDIA_EXT` matches, and `NOT_MEDIA` is skipped. `scan()` is `library.cpp:449-463`: what is there is kept, what is new is added, what is gone is removed, `manual` items and the file that is playing are never dropped. |
| 6 | folder rows | folders were items of the library | a folder is never an item. `Library::browse()` is `Lib.js:98-120`: the pool is the view's type (Music = audio, Videos = the rest), the roots are the watched folders that hold any of it, the current folder is the stored one when it is still under a root and the single root when there is only one, the files directly in it are the list, the folders one level down are rows worked out from the paths of the files under them, and loose files (under no watched folder) are added at the root. A folder with no media in it never appears. |
| 7 | entering a folder | a double click | one click, as `Main.qml:112-119 entryClicked` does (`kind === "folder"` → `openDir`); the back arrow goes up one folder and then back to the view before. |
| 8 | sorting | plain lower-case comparison, and "Sort by date" started with the oldest | `nat_cmp()` is `Lib.js:39-74 natCompare` / `keyCompare`: names cut into numbers and text, numbers by value (ep2 before ep11, `02` after `2`), text case-insensitive, capitals only deciding between equal names. The date column is `Lib.js:87 added: b.added - a.added`, so it starts with the newest, and a descending sort reverses that. `added` is when the file came into the library (the scan's batch time, `library.cpp:405`), not its modification time. |
| 9 | positions and watched | in `settings.json`, with a size/mtime guard invented for this port | in `library.json` under `positions` (`{src: seconds}`) and `watched` (a list of paths), written and read as `library.cpp:305-330, 576-583` does. The invented size/mtime guard is gone: the reference keys a place by the path alone. |
| 10 | the control bar | drawn only in the player | drawn in every view (`Main.qml:1292`), with the body ending above it (`Main.qml:1059-1060`). With nothing open yet its numbers are zero and its play button does what `Playback.qml:132-136 togglePlay` does: it starts the first file of the view, or opens the file picker when the library is empty. |
| 11 | full screen | the title bar stayed, and the bars stayed put | `Main.qml:909-914` and `1288-1301`: the body takes the whole window, the title bar sits above the window and slides back in over the picture when the mouse is within 60px of the top edge, and the control bar slides in from below when the mouse is within 90px of the bottom edge, both over 200 ms. |
| 12 | the rail's "Add item" | drawn, did nothing | opens the media menu at the row's right edge (`Rail.qml:62-65`: `ctl.menu(ctl.openMediaItems(), …)`). |
| 13 | the player's own state | every file started at 100% and 1×, and the end of a file was a black stage | `VlcPlayer::open()` is `vlcplayer.cpp:414-448`: `:start-time=<secs>` as a media option before playing, the volume on the new media player before `play()`, then the mute and (when it is not 1×) the rate once the input exists. `poll_player_state()` is `vlcplayer.cpp:590-618`: `stateChanged` when playing or loading changes, `ended` and `failed` when libVLC's state changes to 6 and 7, and `Playback.qml:223-241` does the rest: the place cleared, the watched mark, repeat one, otherwise the next file when `autoNext` (default on) or repeat all, and "Cannot play this file" in the OSD. |
| 14 | the place in a file | written every 5 s while in the player, never on close | `Playback.qml:216-223 savePos()`: the watched mark past 95%, the place only when Resume is on and it is more than 5 s in and more than 5 s from the end; saved when the window is asked to close (`Main.qml:1431`), when the player stops playing, and every 5 s. |
| 15 | resuming and seeking | resume only ever "always"; every seek raw | `Playback.qml:45-58`: `resume` (default on) and `resumeMode` (always / ask / never, "always" by default), the saved place ignored when it is within the last 5 s of the file. `seek_to()` is `Playback.qml:167 seekTo()`: never past the last half second. `jump_by()` is `Playback.qml:169-177 jumpBy()`: a held key seeks at most every 250 ms and the steps add up. The digit keys go through the same `seekTo()`. |
| 16 | the seek in libVLC | `mp_set_time` raw | `vlcplayer.cpp:486-503`: cut to `[0, length - 300]`, and a file that has ended is opened again at the place asked for. |
| 17 | the OSD | nothing on screen confirmed an action | `Main.qml:1142-1148`: a rounded box 16px under the top edge, 1.5 s and a 250 ms fade. It carries "Resuming from …", "End of the list" and "Cannot play this file". **Deliberate departure at the owner's request (2026-12-28):** the reference centres the OSD on the content item (`Main.qml:1142-1148`) and draws the queue panel over it (`Main.qml:1102-1106`), so a wide OSD line runs under the panel's header. The port keeps the OSD's place in its band, its shape, its colour and its timing, but centres it on the part of the picture the panel does not cover while the panel is open (main_window.rs, the `#osd` block). Measured at a 700x560 window with the panel open: the OSD plate's left edge moved from x=243 to x=412, and the panel's "0 items" count, which the plate hid, is fully visible. |

| 18 | Resume = "ask" | `Playback.qml:79-84` sets `resumeOffer`, `Main.qml:1176-1181` shows "Continue from 12:34?" with Resume and a close mark for ten seconds | the bar is there: the file starts from the beginning, the bar offers the saved place, Resume seeks there and says so in the OSD, the close mark drops it; `savePos` leaves the offered place alone while the bar is up (`Playback.qml:220`) |
| 19 | the rail and the side panel in the player | `Main.qml:431 focusVideo` (`autoHideSide`, on by default): both step aside while a file plays, and `sideToggle()` (`Main.qml:1024-1029`) brings them back by hand (`sideOverride`) | the same: `focus_video()`, `side_toggle()`, and the body is "bare" in full screen while playing and while a file plays with autoHideSide on |
| 20 | what a volume key says | the volume changed silently, and only a drag of the bar was saved | `Playback.qml:269-272 volOsd()` says the level that leaves the app, with "(maximum)" once the ceiling is what you hear; `Playback.qml:388-390` runs it from the two volume keys, `Settings.set("volume", …)` saves the level on every key press, and `Playback.qml:273` says "Muted" or the bar's own level back from the mute key. `main_window.rs` `vol_osd()` is that text, and the two keys save the level now. |
| 21 | a percent sign after a number | «%85» where the reference draws «85%» | `unicode_bidi` leaves the sign as a run of its own at the paragraph's level (printed: run `24..25` "%" level 1, run `22..24` "85" level 2), so the sign landed on the far side of the digits. Both shape paths now fold a sign-only run (`%`, `‰`, `°`) that is drawn just before a digits-only run into that number: digits first, then the sign. |
| 22 | the selection bar's width and place | the chips were measured unshaped, and the bar was centred on the window - its right-hand chips ran under the side panel | `Browser.qml:167-173`: the bar is `width: bar.implicitWidth + 20` and `anchors.horizontalCenter: parent.horizontalCenter`, and its parent `main` starts where the side panel ends (`Main.qml:1099-1106`). Every measurement in the bar now goes through `shape()` (the unshaped Arabic measured ~9px wide), and the bar centres on `rect.center().x`, the content area. |
| 20 | leaving the player | `Main.qml:517-527`: `showBrowser()` leaves full screen and remembers it (`fsForLibrary`), `showPlayer()` puts it back | the same: `show_browser()` / `show_player()` with `fs_for_library`; the "Library / player" key goes through both |
| 21 | Settings → Library → Open | `LibraryPage.qml:24` → `Library::openPath` (`library.cpp:769`), the folder in the file manager | `open_path()` starts `explorer` / `open` / `xdg-open` on the folder, the same three platforms' own program |
| 22 | pictures on the cards | `library.cpp:196-220` makes them with ffmpeg inside the probe job: a music file's own cover copied out of the file as it is (its own size, PNG or JPEG), a video's frame at 20% of its length (never past two minutes), 320px wide, JPEG q5; a music file without a picture is read at 0 and scaled to 1000px, q3. Named by a hash of the path + modification time in ms + "/3" in `<data dir>/thumbs`. The card shows the picture, `.ph` (the icon) when there is none (`Card.qml:43-52`), a folder shows the first picture of the files under it, dimmed | `probe::make_thumb()` runs in the same worker, with the same ffmpeg lines, the same sizes and qualities, the same "is it a PNG" check on the copied cover, the same key and the same folder; `Thumbs` reads the file once and keeps it as a texture; `card.rs` draws it cut to fill (`PreserveAspectCrop`) and falls back to the icon; a folder takes the first picture of its files, dimmed. The cache name is a 64-bit FNV of that key instead of MD5 (MD5 is not in Rust's standard library; the key is the same) |
| 23 | the streams in the probe | `library.cpp:132-190 parse()`: the stream line gives the kind, the codec, the language, the pixel size and the audio channels, and `attached pic` is what makes a cover | this port never read a stream line at all (the second stream number was not skipped), so width, height, codec, audio tracks and the cover flag were always empty and no picture was ever made. `parse()` is now the reference's own expressions, line for line: the same stream line, the same `attached pic` cover, the same `(\d+)x(\d+)` size, the same channels from `Hz, <name>`, the same 4-space tags and the same chapter lines |
| 24 | the folder in the title bar | `Main.qml:937-949` (#167, #168): the crumb icon and the page's title are one click target (it reaches 24px left, over the icon), it only works while a file plays, and it calls `showBrowser()`; the tooltip says "Open <title>" | the same: one `Sense::click()` area from 24px left of the icon to the end of the title, enabled only in the player, `show_browser()` on click, the same tooltip, the text turning from muted to the text colour on hover |
| 25 | the mini player | `qml/player/MiniPlayer.qml` and `Main.qml:1114-1118`: while you browse, what plays keeps going in a 270px card at the bottom right of the body, 16px in, z 4, radius 8, bg2 with a 1px line. A 16:9 picture area (the video fitted inside, a music file's cover on a blurred copy of itself with the cover in the middle at 132/180 of the height, the cat when there is neither), a 3px progress bar (accent over accentDark), the name at 12px, and a 30px bar with the time on the left (11px, muted, `fmt` without the leading "00:") and play/pause and close at 26px on the right. A click on the picture is `showPlayer()`; the x is `pb.stop()`. Visible when `!inPlayer && current && Settings.miniPlayer !== false && !phone`, in every view | `src/ui/mini_player.rs` draws the same card with the same metrics, the same picture rules (the newest frame from libVLC is kept coming while the card is on screen), the same progress, name and bar, and the same three clicks; it is drawn in `body()` over every view and hidden in the player, when nothing is open, when `miniPlayer` is off, and after stop |
| 26 | the TV and Playlists sections | `Lib.js:125-138 visibleItems()`: TV returns nothing at all (`ChannelsView.qml` draws its own page) and Playlists lists the chosen playlist, never the library | both fell through to the library, so TV showed every file in it | `view()` returns nothing for `tv`, `playlists` and `network`; the TV section shows the reference's own one line ("No channels found", `ChannelsView.qml:183-188`) with no picture and no buttons, and Playlists shows the reference's empty-playlist words until playlists are built |
| 27 | a card's picture when ffmpeg is not there | `library.cpp:196-220` makes every picture with ffmpeg: a music file's own cover copied out, a video's frame at 20 % of its length, the sizes and qualities above. There is no other path in the reference, and with ffmpeg missing a file simply has no picture | `probe::make_thumb()` is still the first path and is untouched. When it cannot run, the picture is taken from the frame libVLC itself presents for the file - the frame that arrives in the video callback the player already sets up - and written as a PNG under the same name, on its own thread, so the card shows it in the same second and the next launch finds it in the probe cache. `libvlc_video_take_snapshot` is not used: it answers false on a memory vout, which is the vout this player has (her report of 24 December 2026, `thumb: try ... (false)` 89 ms after the open) | her ask, 24 December 2026: with ffmpeg gone the cards showed nothing. It is a departure from the reference and it only runs where the reference's own path cannot. Two limits, on purpose: the picture is the first presented frame, not the 20 % frame, and a file that presents no frame still has none |
| 28 | Automatic in Appearance | `GeneralPage.qml:9` draws Dark, Black and Light from `theme`, and `Theme.qml:3-16` reads that setting and nothing else. There is no automatic mode in the reference | a fourth option, Automatic, after the three. It resolves to light or dark from the system's own answer - on Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` - read when a theme is built, and built again when the system says the colours changed (`WM_SETTINGCHANGE` with `ImmersiveColorSet`, caught on the window's procedure, `src/sys_theme.rs`). No timer, no polling. The stored setting stays `auto`, so the page keeps showing Automatic whatever the system currently says | her words, 24 December 2026: «في المظهر أضف تلقائي», and «تماما» on 25 December 2026 when the shape was put to her. It is the one place the interface asks the system something the reference never asks |

## Open

| # | Where | The reference | yPlayer now | Why it is still open |
|---|-------|---------------|-------------|----------------------|
| 26 | the settings search | `SettingsSearch.qml` searches every setting and lists the hits | every page's rows are searched and listed under the page's name; since 0.8.290 the match is on the label the row draws (`qsTr`), so an Arabic word finds the Arabic rows | corrected 23 December 2026, 0.8.290: this row said it filtered the category names, which stopped being true when the search was built. |
| 27 | the settings pages | 15 pages under `qml/pages/` | all thirteen pages that are drawn have their row tables (`rows_for`), and Library draws its own folder list | Audit L64. Was "Library, Playback (one row) and About; the rest say they are not ported" - corrected 23 December 2026, 0.8.288. |
| 28 | the panels and the rest | audio, subtitles, queue, TV channels, playlists, network streams, conversion, yt-dlp, mini player | all built except the network-stream panel and yt-dlp, which her decision keeps out (below) | corrected 23 December 2026, 0.8.288: this row still said "not built". |
| 163 | the spinner while a stream waits | `PlayerView.qml:318`: `visible: (player.loading || player.stalled) && !!it` - the same 44px ring for a file that opens and for a stream that waits for data | `player_view.rs` draws the port's ring for `state == 1 || state == 2 || stalled`, and since 0.9.31 above the picture (it used to be drawn under it, where a film that stopped showed nothing) | **closed 28 December 2026: it is drawn.** The ring is the reference's own - a 44px circle with a 3px border in #22ffffff and an accent quarter-arc 3 wide at radius 20.5, turning once in 800 ms (0.9.31 first drew it 32px wide and white; 0.9.32 has the file's numbers). The text in this cell used to read as if something were still owed. |
| 171 | the decoder that stopped | `vlcplayer.cpp`'s `checkPicture()` (#171): the pictures libVLC decoded, read from its own statistics every 200 ms; when the decoder said it gave up and no picture came in 1.5 s, or when none came for 8 s in a video that had been giving them all the time, `pictureStopped` and Playback opens the file again (the second time decoded on the processor); a stream that waits for data says `stalled` and the spinner shows | `src/decoder_guard.rs` is the reference's state machine, step for step, with the same 200 ms readings, the same 1.5 s / 8 s rules, the same one-thread rule and the same `stalled` condition; `src/ui/main_window.rs`'s `decoder_tick()` feeds it and `picture_stopped()` is Playback.qml:83-93. The two counts come from libVLC's own log lines, as the reference takes them | **closed 28 December 2026 by her decision against yt-dlp, and the reference's own rule agrees for every link this port can play.** `Playback.qml:272` reopens only when `!(i.remote && !pb.webUrl)` - a remote item is left alone unless yt-dlp gave it an address (`webUrl`). This port has no yt-dlp, so every remote item is one without such an address, and leaving it alone is the reference's own branch, not a gap. The one case the reference has and this port does not is a page link resolved by yt-dlp, which her decision keeps out. |
| 29 | the picture pacing | `vsync.cpp` + `vlcplayer.cpp` (`m_ideal`, `m_period`, `m_arrive`, `m_target`, `m_steady`) | `src/vlc_player.rs`: `Shared::pace()` is the reference's own pace() on the callback thread, and `frame()` is deliver() - the window draws at every refresh while frames come in (onSwap), a picture takes the frames whose refresh it is for (the newest shows), a frame never waits more than 250 ms, the queue holds four, and without a grid one frame goes per picture. No half-period floor. | **closed 28 December 2026: nothing to port.** The kernel of the timing is the reference's; only the window's own drawing is eframe's, and a window slower than the video showing the newest of the frames that were due is the reference's own rule. |
| 30 | the blur behind a music cover in the mini player | `MultiEffect` blurs the cover copy (blur 1, blurMax 48, opacity 0.55) | the copy is dimmed by a 55% black overlay | `src/ui/thumbs.rs`'s `blurred()` blurs the 320px copy with three box passes whose spread is `blurMax` screen pixels, and the copy is drawn at 55% over the stage (`draw_tint`). |
| 31 | the cat | `PixelCat.qml` sits in the player panel, the mini player and the seek bar's preview box | drawn in all three places since 0.8.287 (`src/ui/pixel_cat.rs`, `Spot::PlayerPanel` / `MiniCanvas` / `PreviewBox`), with its six tricks, the bubble and the hearts | corrected 23 December 2026, 0.8.288: this row still said the `.ph` icon was drawn instead. The meow sounds now (`assets/meow.wav`, the reference's own file, played through libVLC on a player of its own at `min(1, volume) * 0.5`, only in the meow trick and only when the film is not silent). The cat is drawn again in the three places the reference draws it - the player panel (clickable, `PlayerView.qml:228-235`), the mini player's picture area (`MiniPlayer.qml:27`) and the preview box while the frame is not ready (`SeekBar.qml:169`) - after her word of 26 December 2026 («رجّع القطة»). Only the panel's cat takes a click, as in the file; its meow trick plays the sound. |
| 32 | the picture-in-picture window | `PipWindow.qml` (#143) and the title bar's pip button (`Main.qml:570-577`, `1056`) put the picture in a small window of its own: frameless, on top, drag anywhere, resize at any edge keeping the picture's shape, and on hover the controls the player has - back and close at the top, the timeline, skip back, play/pause, skip forward, the time, mute and full screen along the bottom, each dropped when the window is too small (`line: dur > 0 && w >= 300 && h >= 150`, `time: line && w >= 380`, `skips: dur > 0 && w >= 240`) | built in `src/ui/pip.rs`: a second egui viewport that draws the same texture the main window draws, the eight resize grips with the reference's own `dragResize()` arithmetic, the remembered place (`pipRect`), the three thresholds, and the same controls and keys (I, Space, Esc, M, the arrows). The picture stays in the main window's own sink - the reference drops it (`videoSink: win.pipOpen ? null : …`) and shows its "shown in the picture-in-picture window" notice instead, which this port does too | **closed 28 December 2026: built** (`src/ui/pip.rs`, her ask that day - the reference had moved to #143 while the port still said "Picture-in-picture not available"). |

## Round 6 (0.6.0): every settings page, the panels

| # | Where | What | Why | State |
|---|-------|------|-----|-------|
| 33 | every settings page | the row's ⓘ and the explanation panel under it (`SettingRow.qml:43-74`) | the explanation texts were not carried over this round | carried since: `info_for` holds 116 of them, the ⓘ is drawn and the panel opens under the row (settings_window.rs:753, 1392, 1456). Corrected in the 0.8.227 audit |
| 34 | General, Interface, Playback, Video, Audio, Subtitles, Network, Performance, Recording, Extensions | a row whose engine this port does not have | it is drawn disabled, in the reference's own shape (toggle, select, button, slider, text field, key caps), with a short line under it saying exactly why | drawn, disabled, one line of reason |
| 35 | Controls → keyboard shortcuts | the Change button and the key catcher (`ControlsPage.qml:30-50`) | `keys.rs` handles the reference's default keys and nothing rebinds them | the keys and the action list are drawn; Change is disabled, with the reason under the section |
| 36 | Audio → Effects, Video → Filters, and the panels' presets | the Pro rows (`Store.pro`) | the reference hides them on a build without the store, and this port has no Pro and no audio/video filter chain | the section says so in one line; no Pro lock card is drawn. The owner's decision (message 282859978): without Pro every feature is free - so the compressor, the spatializer, the stereo widening and the video filters stay live for everyone, and `Engine.qml:16`'s `if (!Store.pro) return player.setAudioFx("", o)` is not ported |
| 37 | Interface | Theme and Accent colour | in the reference both are Pro rows; this port has them live (theme, accent) | live, a deliberate widening |
| 38 | Settings → search | "Nothing found." | the reference's own wording | same wording |
| 39 | QueuePanel | the header's sort, clear queue and add-media buttons, and the × on a row | they need the reference's `queueList` override, which this port does not have | not drawn: repeat, shuffle and hide are live, a row plays on a click |
| 40 | QuickPanel | the Preset row in the foot | the video and audio presets are Pro; the four subtitle presets write the `sub*` keys | live: the row is drawn (quick_panel.rs:160) and the preset's five values are applied (settings_window.rs:361-370, used at :1532), and those `sub*` keys are read. Corrected in the 0.8.227 audit, which found this row still saying the port did not read them |
| 41 | QuickPanel / QueuePanel | both are open at once | the reference closes the quick panel when the queue opens and the other way round (`Main.qml:204`) | the same |
| 42 | Settings → Playback → Speed (and the panel's Speed) | the rate | `Playback::new` reads `speed` at start, and the rate does reach libVLC | live: `set_speed` clamps, saves, shows the OSD and calls `set_rate`, which calls `libvlc_media_player_set_rate` (main_window.rs:2686-2694, vlc_player.rs:939); the rate is applied again at open (vlc_player.rs:797). Corrected in the 0.8.227 audit. The two `R_SPEED` reason constants (quick_panel.rs:59, settings_window.rs:415) are now unused and come out in the next build |
| 43 | the border between two surfaces (the window's bar, the side panel, the panels, the dialogs, the menus) | the reference draws it in `Theme.line` (#2a2a2a on the dark theme) and `Theme.edge` (#0a0a0a), contrast ratios of **1.16** on #1e1e1e and **1.03** on #0f0f0f, so the surfaces meet with almost no line between them (`qml/Theme.qml:69-70`, `qml/library/SidePanel.qml:13`, `qml/Main.qml:983`, `qml/player/QueuePanel.qml:20`, `qml/player/QuickPanel.qml:18`, `qml/controls/MenuBackground.qml:8`) | **The colours are the reference's own.** A lighter border was tried at her request on 28 December 2026 (the mini player's recipe, `Theme.alpha(Theme.text, 0.34)`, which put the line at 2.73 and the edge at 2.71), and she asked for the reference's colours back the same day: *it spoilt the look*. `line` is #2a2a2a and `edge` #0a0a0a again, measured at 1.16 and 1.03 exactly as the reference, and the mini player keeps its own #e6e6e6-at-34% edge (2.62), which is the reference's. What stays from that round is the border that was **missing**, not different: every dialog and the settings window now draw the 1px `Theme.line` that `DialogBox.qml:30` → `MenuBackground.qml:8` puts there (measured: one pixel of RGB 42 on the panel's 30, the same 1.16 as the reference), and the dialog scrim is `Theme.scrim` #99000000 = 153 where the port had 140 (120 on the settings window). The window's own outer edge is **not** drawn: on Windows the system draws the frame, and a capture on a machine with no window manager shows no system frame, which is what made that edge look missing. |

## Subtitles, stage 1 (v0.8.2)

A `.srt` beside the video, drawn over the picture. The reference's own path: `subtitles.cpp` siblings() looks for
files next to the video whose name starts with its base name; `load()` sends the text file through the app's own
ffmpeg as WebVTT; `Subtitles.qml` parseVTT() turns that into cues; `SubtitleView.qml` draws them. Same here.

| # | Where | What | Why |
|---|-------|------|-----|
| 1 | `subtitles.rs` sibling_text() | `.srt`, `.vtt`, `.ass`, `.ssa` and `.sub` next to the video are all read (v0.8.6); `.lrc` is the lyrics file and waits for stage 3 | the three-stage plan the user agreed to |
| 2 | `subtitles.rs` parse_vtt() | `<i>`, `<b>`, `<u>` and ASS overrides are stripped; the reference keeps the styled text | this port draws text in one style per line; the styled runs are a later job, recorded here rather than faked |
| 3 | `subtitles.rs` load_async() | the file is converted to WebVTT and read on a thread; the reference does the same off the interface thread | same shape, so the picture never waits for a subtitle file |
| 4 | `subtitles.rs` | a file that is not UTF-8 is not converted from `subEncoding` yet (the reference writes a UTF-8 temp copy in the configured codepage) | stage 1; the settings row says so in its own words |
| 5 | `player_view.rs` draw_subtitles() | the outline is the line drawn eight times around itself in the outline colour, then the line on top | egui has no text outline; Qt's `Text.Outline` is the same idea. Radius 4, 6% bottom margin, line height 1.5, shadow at 0.07×px, all as `SubtitleView.qml` |
| 6 | `main_window.rs` sub_delay | the delay starts at 0 for every file and is moved by G / H (0.1 s, with the same on-screen message) | `Subtitles.qml` `clear()` sets `delay = 0`; the quick panel's Synchronization slider is not drawn in this port yet |

| 7 | `player_view.rs` draw_subtitles() | the fill, the outline and the shadow are each laid out in their own colour (three galleys per line) | egui paints a galley in the colour it was laid out with and ignores the colour given to the paint call; laying it out once in white drew the eight outline copies and the shadow white too, which added two pixels to every letter and is what made the subtitles look bold. Measured: a stem went from 5px of white to 3px of white with a 1px dark outline |

Also corrected this round: `keys.rs` had G bound to the automatic sync; in the reference G and H are the delay
(`Main.qml:708-709`) and Shift+G is the sync (`Main.qml:707`). The sync itself needs the Whisper track, which this
port does not have, so it logs that and does nothing.

## The user's own choices (v0.8.5, 20 Dec)

These are not port gaps: they are the user's instructions, which override the reference where they conflict.

| # | What | The reference | Why |
|---|------|---------------|-----|
| 1 | every interface text is one point larger (`controls/t.rs` `font()`, +1 on every size) | 13px (`Theme.qml:77`) | «زيد نقطة فحجم الخط (13 → 14)»: ours reads smaller than the original |
| 2 | every icon is drawn one pixel wider and taller (`icon.rs` `draw()`) | the size each QML file gives it | «الأيقونات: +1px فالعلو و+1px فالعرض» |
| 3 | the window opens at 1280×800 | 1600×1000 (`Main.qml`) | «صغّر مقاس الشاشة الافتراضي» |
| 4 | the control bar's settings button opens the settings window | `ControlBar.qml:125` opens the quick panel | «ما كاينش طريق للوصول للإعدادات… إلا كان ما كاينش، زيدو»: Ctrl+P already worked, this gives the visible button the obvious meaning |
| 5 | the volume bar's played part keeps clear of the bar's 4px rounded ends | the gradient is a plain rect clipped by the rounded bar | «مربع الصوت: زوايا مستديرة»: the flat strips showed square corners poking out |

## Decided, kept on purpose

| # | Where | What | Who decided |
|---|-------|------|-------------|
| 1 | window shadow | `DwmExtendFrameIntoClientArea` with 1px margins | The reference gets its shadow from the frame it keeps in `windowframe.cpp`; winit hides the frame in `WM_NCCALCSIZE` without giving DWM one to hang the shadow on, so the same effect needs this one call. |
| 2 | the probe pool | `std::thread` workers over a queue instead of `QThreadPool`/`QRunnable` | Same shape as the reference's pool: several files at once, a file claimed once, a kill on quit. Qt's pool is not available in Rust, and this is the closest equivalent. |
| 3 | placeholders for pictures | one uniform placeholder per card | The user's instruction: «دير دابا thumbnails نموذجية لكل الملفات، مؤقتا». |

## Known bugs in the reference, kept

Recorded, not fixed (the rule): the three bugs the audit found, plus one this round turned up.

| # | Where | What happens | Kept because |
|---|-------|--------------|--------------|
| 1 | `library.cpp:210` | a video whose length ffmpeg cannot read takes its picture at frame 0 with the music cover's 1000px width instead of a video's 320px | the rule: a bug in the original stays |
| 2 | `Lib.js:79-95` | the `sortItems` cache is keyed by the list's identity and length: a different list of the same length in the same place gets the old order | the rule |
| 3 | `ControlBar.qml:99` | the volume bar shows the raw volume while the sound is capped by `gain` / `maxVolume` | the rule |
| 4 | `Playback.qml:239` with `vlcplayer.cpp:600` | resuming a file and closing the app within the first moments of it playing clears the saved place: the state change to "not playing, opening" saves the time libVLC still reports (0) over the place that was just resumed. After 5 s of playing the timer writes it back. | this port follows the same two steps in the same order (`poll_player_state()` reads the state, `save_position()` reads the time), so the same thing happens. Written down rather than worked around. |

## 0.8.8 - the title bar's "…", the gear, the select list, the toggle (20 Dec 2026)

- **Title bar "…" (Main.qml:934 menuBtn, 28x28, tip "Menu") opens `titleMenu(x, y)`** at the button's
  bottom edge + 4 (Main.qml:1263). 0.8.8 carries that list item for item: Open files… / Open folder… /
  Add media folder… / Open network stream…, New playlist…, Add current to playlist…, Snapshot, Record,
  Picture-in-picture, Media information, Statistics, Compress or convert…, Move to the Trash, Settings…,
  Keyboard shortcuts, Check for updates, What's new, About yPlayer, Quit, with the reference's separators,
  icons and shortcuts. Before this it opened only the four media items, which is the reference's
  `openMediaItems()`, not its title menu.
- The rows this port cannot carry out yet are drawn disabled (the same grey the reference uses when
  nothing is playing): New playlist…, Add current to playlist…, Snapshot, Record, Picture-in-picture,
  Media information, Statistics, Compress or convert…, Move to the Trash, Keyboard shortcuts, Check for
  updates, What's new. Corrected in the 0.8.227 audit: almost all of them are live now - New playlist…, Add current
  to playlist…, Snapshot, Record, Media information, Statistics, Compress or convert…, Keyboard shortcuts and What's
  new all carry real actions (menu.rs:294-314). Two are still dead, each with its reason: Picture-in-picture
  (`Action::None`) and Move to the Trash, whose `canTrash()` is not in the port. "Check for updates" is not in this
  menu in the reference either; it lives in the macOS app menu.
- Working rows: the four media items, Settings… (Ctrl+P), About yPlayer (the settings window on About),
  Quit (Ctrl+Q).
- **Control bar gear (`setBtn`) opens the quick panel** - `root.ctl.quick.toggle()` at ControlBar.qml:125,
  as the reference does. 0.8.5-0.8.7 had it open the settings window; that was wrong and is reverted.
  The settings window is reached the reference's way: the quick panel's "Open advanced settings"
  (QuickPanel.qml:254), Ctrl+P, and the title menu's "Settings…".
- **Select list (Select.qml):** the open list now paints its own opaque panel (theme.panel2, 1px
  theme.line border, radius 6) on a layer over the window, so no row drawn after it paints on top of it.
- **Toggle (Toggle.qml) unchanged, verified by number:** 66x30, radius 7, 1px Theme.line border; ON panel
  33x22 at x 3, y 3; knob 24x22 radius 4 at x 39 when on (right edge 63, i.e. 3px inside the 66) and x 3
  when off; label 11px, letterSpacing 0.33. The port's numbers are identical to the reference's.

## 0.8.9 - the shared layout, stage 1 (20 Dec 2026)

The widgets used to compute their own rects from the window's edges: nothing knew where a neighbour had
landed, so at a narrow width two widgets could claim the same pixels. `src/ui/layout.rs` is now the one
place a slot is handed out - `Row` (left to right, or `take_right` for the right-anchored clusters), `Col`,
`measure` (a label's width before it is drawn) and `clamp_x` (a panel kept inside the window).

Converted in this stage:
- **Browser.qml toolbar** (src/ui/browser.rs): the right cluster (search 230, grid/list 30, rescan 30, sort
  30, count) is measured first with `Row::right`; the breadcrumb then takes the space left over and elides,
  so "Videos" and "5 items" can no longer draw over each other at any width.
- **QuickPanel.qml and QueuePanel.qml** (src/ui/main_window.rs): their panels are placed with `clamp_x`
  inside the panel area, so a narrow window cannot push them off the window.

Still on hand-computed rects after stage 1: settings_window 58, browser 26 (the grid, the cards, the list),
main_window 24 (the title bar, the side panel), mini_player 13, side_panel 11, control_bar 11, queue_panel
10, home 9, quick_panel 8, card 7, player_view 6, seek_bar 5, rail 3, menu 3, icon 2, thumbs 1,
icon_button 1. They keep their sizes and positions; what is missing is that they still do not know about
each other.

## 0.8.13 - the toolbar at a narrow width (20 Dec 2026)

The reference anchors its right-hand toolbar cluster (`tr`, Browser.qml:52-72) to the right edge with no
width limit, and clips the breadcrumb (`.path`, clip: true) between it and the nav buttons. In a window
narrow enough - at 460px the 250px library panel leaves the toolbar about 134px - the cluster therefore
runs out over the breadcrumb and over the left edge of the toolbar. That is the reference's behaviour, not
a porting mistake; the screenshot of 0.8.12 at 460x360 shows it (three controls in the same 60px).

Her decision (relayed 20 Dec, 4:39 PM): that row must lay out cleanly at the reference's own minimum-ish
width. The placement therefore differs from the reference at a narrow width, and only there:
- below 480px of toolbar the 18px left inset and the Forward button go, as the reference's own compact
  layout does (Browser.qml:36,40);
- the cluster then gives way one control at a time, in the reference's own hiding order - count, grid/list,
  rescan, sort, then the search field - until the nav buttons and the breadcrumb's 40px minimum fit.

Nothing else changes: the same controls, in the same order, at the same 30px size, with the same icons and
tips; the search field keeps 230/120/90 and the count keeps its 720px rule. No logic moves.

Also in 0.8.13: the Sort button in the toolbar asked the icon cache for "sortBtn2", a name the port's icon
set does not carry (the reference's Icons.js:87 defines that glyph under "sortBtn2", the port under
"sortBtn"), so the button was invisible at every width since it was added. It now draws the reference's own
glyph. Its place, size, tip and click are unchanged.

## 0.8.14 - the volume bar that was drawn after it was dropped (20 Dec 2026)

When the control bar runs out of room the volume bar is the first thing it gives up (0.8.9 onward). The slot
was given up but the bar was still painted: the mute button, placed where the volume bar would have started,
landed on top of it. At 460 the speaker sat inside the green slider. The drawing and the drag are now inside
the same `if show_volume` as the slot, so a bar that is not shown takes nothing and draws nothing. Placement
only; nothing else in the bar moves.

The reference's answer to a narrow window, checked for the record (Main.qml:380-383, 1066-1084):
`ctl.compact` is `Theme.mobile || Settings.values.compactTest` - a phone/test setting, not a width - so the
library panel does NOT collapse to the rail at a narrow width; its width is a flat 250 unless the panel is
hidden by hand, the app is compact, or the view is TV channels. The reference lets the toolbar overflow
instead. The 0.8.13 width-based shedding stays as the deviation her decision asked for.

## 0.8.15/0.8.16 - the search icon at a narrow width (20 Dec 2026)

Her decision (20 Dec, 4:53 PM): at 460 the toolbar keeps the breadcrumb and shows the search ICON where the
field was, as the reference does on a phone; tapping the icon brings the field out in the breadcrumb's place
and gives it the keyboard, and a click outside it or Escape puts the title back.

That is the reference's own narrow behaviour, not an invention: Browser.qml:57 (a phone shows a 30px search
icon while the field is hidden), Browser.qml:44 (`.path` is hidden while the phone search is out) and
Browser.qml:64 (the field then takes `root.width - 140`). The reference only reaches this through its phone
layout; here the same three rules fire on width, because `compact` is a phone/test setting and not a width
(Main.qml:382) and the reference otherwise overflows. The give-way order is otherwise unchanged from 0.8.13.
At 460 the field is about 84px wide when out: the toolbar is only ~138px there, so it cannot be wider.

Also in 0.8.16: the search field now draws the reference's focus border (Browser.qml:65, accent while the
field has the keyboard). It was missing, and it is what shows whether Escape took the keyboard away.

## 0.8.17 - the player's right-click menu, entry by entry (20 Dec 2026)

Checked against `playerMenu()` (Main.qml:1186-1237), `subtitleMenu()` (Main.qml:690-712) and `MenuItem.qml`.
Three things differed and are fixed here:

1. **Icons.** Eight of the menu's icons were missing from `src/icons.rs`, so those rows drew no icon at all.
   `stop`, `playlist`, `quit`, `bookmark`, `camera`, `pip`, `star`, `queue` are now copied verbatim from
   `qt/qml/Icons.js` (lines 16, 26, 28, 36, 37, 38, 60, 62).
2. **Fullscreen was checkable.** The reference's Video menu draws Fullscreen with no `checked` state; ours drew
   a check next to it. The check is gone.
3. **The Audio menu said "None in this video"** when a file has no audio tracks. The reference draws nothing
   there; the row is gone.

Two behaviour differences were also found and fixed, both from `ContextMenu.qml` and `MenuItem.qml`:

- `MenuItem.qml`: the label's width is `parent.width - 18 - 24 - (kb.visible ? kb.implicitWidth : 14)` and its
  `elide: Text.ElideNone`. Our port assumed a flat 62px for the shortcut, so a long shortcut ("Ctrl + Shift +
  B") was drawn over the label ("Chapters and bookmarks…" read as "Chapters and b∞l.+ Shift + B"). The
  shortcut's own width is now measured, and the label is cut at its edge (`t::t_clipped`) instead of being
  shortened with an ellipsis, as `ElideNone` does.
- `ContextMenu.qml`: hovering a row that has no submenu closes the open submenu. Ours left the old submenu on
  screen while the pointer moved down the parent menu. It now closes.

Still different, and left alone because the state they need does not exist in this port yet. They are drawn
disabled, or not drawn where the reference only draws them conditionally:

- `Add to / Remove from favorites` (the star row after Record, `it && it.channel`): not drawn. There is no
  `channel` field on an item here, so nothing can decide it.
- The DVD block in Playback (`player.isDvd`, titles): not drawn. No disc state in the port.
- `Save live subtitles as .srt…`, `Show lyrics`, `Live subtitles on` (Main.qml:690-712): not drawn. Live
  subtitles are never on in this port, so the conditions are never true.
- The user's playlist rows in the Playlist submenu (`library.playlists`): not drawn. Show queue, Add current
  and New playlist… are there; there is no playlist library behind them.
- `Hide interface` is drawn and does nothing. Main.qml:527 `toggleHideUi` flips `hideUi` and calls
  `showPlayer()`; this port has no engine in that path yet (main_window.rs logs it), so the row is drawn
  disabled rather than pretending.
- Previous / Next are drawn disabled: no queue. Record: `en.toggleRecord()` had no recorder here.
  **Superseded by 0.8.219** (see the Recording section below): Record is live for sound files and refuses a file with a
  picture, with the reason given there.
- Pro/absent features are drawn disabled, as in the reference when unavailable: Sharp upscaling, 360° video,
  Reset 360° view, Sound only, Snapshot, Picture-in-picture, Original size, Rotate, Mirror, Equalizer, the
  aspect-ratio rows, Statistics, Media information, Keyboard shortcuts, Move to the trash after playing.

Order, separators, headers, shortcuts and accent rows match the reference.

## 0.8.18 - the title bar row (20 Dec 2026)

Read against the reference's title bar (Main.qml:905-1010) and its window title (Main.qml:20). Two things differed:

1. **The folder was drawn at every width.** Main.qml:938: `visible: !win.compact && win.width >= 640 && Settings.values.titleFolder !== false`. Ours drew the crumb and the page's title whenever the setting was on, so at 460 the title bar carried "Videos" where the reference carries nothing. It is now hidden below 640.
2. **The centre never showed the playing file.** Main.qml:20: `title: current && Settings.values.titleName !== false ? current.name : "Vela Player"`, so while a file plays the centre carries its name, and Settings → Interface can keep the app's name instead (titleName). Ours always carried the app's name. The centre is now the file's name while something plays, then the version, then the credit, in that order, with the same give-way rule as before (credit first, then version): the version and the credit are her additions, not the reference's.

Checked and left alone:
- The separator and the sidebar toggle are drawn unconditionally; the reference gates them on `!win.compact`, which is a phone/test setting and never true on her desktop. No visible difference.
- The window buttons match: 44x36, from the right close / full screen / restore-maximise / minimise, hover panel2 and #c42b1c with a white icon for close, the reference's tips.
- Left out because the feature does not exist in the port: the picture-in-picture window button (Main.qml:993, added while a video plays and `titlePip !== false`) and the conversion-jobs pill (Main.qml:952-975).
- The rounded top corners (`win.corner`: Linux only, 10px) are not drawn. It is 0 on Windows, which is her platform, so it does not show; it would on a Linux build.

## 0.8.19 - the side panel: its rows, the row menu, and 460 (20 Dec 2026)

`SidePanel.qml` gives a row's name `width: row.width - 46`, so it ends 10px from the panel's right edge; the port
ended it 6px from the edge. The text rect now stops 10px short. Nothing else in the panel changed in this
build; the pass is held for the entry menu and the 460 question (see the report of the same date).

`SidePanel.qml`'s row MouseArea takes the right button and opens `entryMenu(row.modelData, x, y, false)`
(Main.qml:212). That is wired now, with the item branch's rows that this port can back: **Play** and **Mark as
watched / Mark as unwatched** (`library.watched`, src/library.rs:85, saved with `save_library`). The reference's
other rows are not drawn, because each needs a feature the port does not have yet: Add to playlist, Show in
folder (reveal), Media information, Compress or convert, the per-extension "Always play .ext with FFmpeg", the
Select row and the multi-select header, Move up/down, and Remove from library (there is no removal path at all).
The playlist and folder branches of `entryMenu` are not reachable from the side panel; they go with the
playlist-library pass and the folder-card pass.

**460, our decision, in plain words:** at 460 the reference keeps the side panel at 250px and squeezes the grid
to about 158px; it overflows rather than laying out. We hide the panel at that width instead, from her give-way
rule of 0.8.13, which also means the queue is unreachable at 460. That is ours, not the reference's, and it is
recorded here as her decision.

## 0.8.20 - the library grid's metrics (20 Dec 2026)

Read against `Browser.qml:101-135` (`#grid`) and `Card.qml:1-60`. Five things differed:

1. **No padding.** The reference pads the grid 30px left and right, 18px at the top and 140px at the bottom;
   ours started at the body's edge and ran to the edge. At 700 with the panel open that left 178px of empty
   space on the right of the single column.
2. **Cards were a fixed 220 wide.** The reference stretches them: `cols = max(1, floor((inner + 18) / (190 + 18)))`
   with `inner = width - 60`, then `cell = (inner - 18*(cols-1)) / cols`, so the last card ends flush with the
   30px padding. A 190px minimum is the floor and it never binds at any width we draw.
3. **Gaps were 16 and 24;** the reference's are 18 between cards and 22 between rows.
4. **The column count came from the wrong formula** (`floor((width + 16) / 236)`), which agreed with the
   reference at 460, 700, 900 and 1280 by luck and gave 5 columns at 1600 where the reference gives 6.
5. **The name area was a flat 30px.** `Card.qml:109-115` puts the name one line under the thumbnail (8px), no
   wrap, so its height is one line's own height: every card was about 12px taller than the reference's, which is
   why the rows sat lower.

All five are the reference's numbers, not ours. Still to come in 0.8.21: the name's colour order (action →
muted, playing → accent, selected → text, watched with `dimWatched` → dim, otherwise text2). It needs the
watched set and the `dimWatched` setting threaded through `browser::show` into `card::show`, which cannot see
either where it draws today; wiring it without that would be a row that silently never fires.

At 460, with the side panel hidden by our own rule (0.8.19), the main area is 408 and the reference's formula
gives one column of 348 with 30px padding each side. No rule of our own is needed there.

### 0.8.20, corrected before delivery

Two mistakes were caught by measuring the captures rather than looking at them, and both are fixed here:

1. **The padding was 60 per side, not 30.** `browser.rs` builds its content area with a 30px inset of its own, and the
   grid added a second 30 on top. The grid now takes its edges from the browser's own rect: `rect.left() + 30` and
   `rect.right() - 30`, so it no longer depends on that inset at all.
2. **The top margin was compensating for an inset of ours.** The same content area starts 12px below the toolbar,
   and the grid had been set to `body.top() + 6` so the two would add up to the reference's 18. That 12 is this
   port's own inset, not the reference's: the grid now starts at `bar.bottom() + 18`, the reference's own number
   taken from the reference's own edge (Browser.qml:104).

Measured after the fix, from the captures' pixels: at 1600 the cards are 191 wide with 18 between them (six
columns), at 1280 they are 216 with 18 between them (four columns), at 700 one column of 338 ending flush with the
30px padding. Those are the table's cell widths, not approximations of them.

## 0.8.21 - the card's name colour and a watched picture (20 Dec 2026)

`Card.qml:114` gives the name under a card this order: `action` → muted; playing → accent; selected → text;
watched while `dimWatched` is on → dim; otherwise text2. Ours drew accent when playing and text2 otherwise, so a
watched item never dimmed. The order is now the reference's, and `Card.qml:52`'s 0.75 opacity on a watched item's
picture is drawn as a quarter of black over the thumbnail, which is the same thing over the card's black.

`dimWatched` is a setting the port already listed (`src/ui/settings_window.rs:221`, "Layout → Dim watched items")
but nothing had ever read it; the card is its first reader. Its default is the reference's: on
(`app/src/settings.js:10`).

The reference's `selected` case has nothing to read here: this port has no multi-select yet, so that branch is
left out rather than wired to a state that does not exist.

### 0.8.21, corrected in 0.8.22: the title bar looked dead because opening a card went full screen

The report that the title bar was inert in the player was wrong, and the reason it looked inert is a real
divergence that is now fixed. Opening a video by double clicking its card put the player into full screen: the
first click opens the player, and the second click, 150 ms later at the same place, landed on the picture. egui
counts double clicks across widgets, so the stage took the second half of that double click as its own and ran
`toggle_fullscreen` (PlayerView.qml:276-282). In full screen both bars slide out by design (Main.qml:1320-1330),
so the player came up with no title bar and no control bar and stayed that way until the pointer went back to an
edge. Opened any other way — a row in the side panel, a single click — the player is a normal window with both
bars, and the ••• menu, the crumb and Escape all work.

The port now requires both clicks of a double click to have landed on the picture, which is what PlayerView.qml's
own MouseArea sees. The second half of a card's double click is swallowed instead of reaching the stage, which is
also what Qt does: that click belongs to the card's MouseArea.

Found by instrumenting, not by guessing: with the player opened from a side row the log reads `fullscreen false,
title_off 0.0, controls_off 0.0`, the ••• click sets the menu open, and Escape logs `key: back to the library`.
Opened by double clicking a card it read `fullscreen true, title_off -36.0, controls_off 52.0` — the bars were
not drawn at all, so there was nothing for a click to hit.

### 0.8.23: the control bar's left cluster was missing its two buttons

ControlBar.qml:22-40 puts four things on the left: previous, play/pause, next, the time. The port drew play/pause
and the time only — the two buttons beside play had never been ported, so the bar's order was right and its
contents were short by two. Both are now there, in the reference's order and with its metrics (30px each, 6px
spacing, 10px from the edge, the 46×26 accent play button between them), and both do what the reference does:
`prev` steps back a file (`pb.prev()`), `next` steps forward (`pb.step(1)`), wired to the window's own `step()`
so repeat and shuffle behave as everywhere else.

`skipMode` and `skipSecs` (Settings → Interface → Player controls, "The buttons beside play" and "Skip seconds")
were rows the port listed and nothing read, like `dimWatched` before them. They are read now, on the bar's first
draw: in skip mode the two buttons move seconds instead of files, clamped the reference's way (`Math.max(1,
Math.min(3600, Math.round(Number(Settings.values.skipSecs) || 10)))`, ControlBar.qml:21) and the icons become the
circular arrows (`replay`/`forward` from Icons.js:103-104, added to `src/icons.rs`). The default stays the
reference's: file mode, because the reference only leaves it when `skipMode === "skip"`.

Not ported yet, and not drawn rather than drawn dead: the quality badge (ControlBar.qml:44-80, the "1080p Full HD"
pill left of the length, which opens a menu of stream qualities) and the compact window's 60px bar. The right
cluster's order was already the reference's: library/player, queue, settings, subtitles, audio, the 1px line,
volume, mute, length.

### 0.8.24: quick settings, and the rows that are drawn disabled

The quick panel was already built (all four tabs, the reference's rows in its order, the tabs at 44px with the
accent underline, "Open advanced settings" in the foot). What did not match was the row geometry inside it:
SettingRow.qml:42 gives the label everything the control leaves minus 40, and QuickPanel.qml's selects are 160
wide, while the port gave every row a 220-wide control and elided the label at a fixed 240 from the right. In a
400px panel that cut "Resume where you left off" to "Resume where yo…". The quick panel's selects are now 160 and
its labels elide where the reference elides them; the settings window keeps its 220. The panel's rows are also
drawn at the width the reference draws them (QuickPanel.qml's page Column is body.width - 10, not the Loader's
- 26).

Rows with no engine are drawn disabled and greyed rather than hidden, in the reference's own shape, with the
reason behind the ⓘ (SettingRow.qml:57-73): the Audio tab's Volume boost and Audio delay, the whole Video tab, the
Subtitles tab's defaults and appearance, all still listed and all visibly inactive. That is her decision of 20 Dec
— the settings page keeps the shape the reference gives it, nothing looks live that is not — applied to the
settings window's rows as well, where 21 rows read nothing: Layout (audioLabel, cardInfo, cleanTitles,
navExpanded, queueBeside, seekPreview, startWindow, titlePip, waveform), Player controls (volShape), Music player
(audioBg, audioBgDim, coverSize), Mouse (middleClick), Defaults (playOne, trashAfter), History (rememberRecent),
Startup (confirmDialogs) and Snapshots' folder.

### 0.8.26: the submenu could not be reached with the mouse

ContextMenu.qml keeps a submenu open while the pointer travels to it: the submenu is a popup of its own with
`closePolicy: parentMenu ? NoAutoClose : …` (:29), and the parent closes it only when the pointer is on a row of
the parent that has no submenu (`subTimer.stop(); menu.closeSub()`, :76-77). The port closed it as soon as the
pointer left the parent panel, and the submenu sits 8px to the right of the row, so the pointer crossed dead space
and the parent took the submenu away before the pointer arrived. Fixed by removing that condition: the submenu now
closes on a plain row of the parent, or when the whole menu closes, which is the reference's rule. Every menu in
the tree with a submenu is fixed by the same change, since they all go through menu::show.

The two divergences found while fixing that were closed in 0.8.27. A submenu now opens after 120ms on the row
(ContextMenu.qml:44, `subTimer`), so sweeping the pointer down a column of submenu rows no longer opens each of
them on the way. And a submenu is placed the way `placeAt` places it (:22-27): to the right of the row, 8px out;
to the left of the parent when it would run off the right edge; and pulled up when it is too tall for the room
below it, so its last row stays reachable instead of disappearing under the window's edge.

### 0.8.28: TV channels, first slice

ChannelsView.qml and Channels.cpp are ported in part. In the tree now: `src/channels.rs` reads an .m3u the way
Channels.cpp:59-129 reads it — `#EXTINF` attributes with a comma inside quotes belonging to the value, `tvg-logo`
and `logo`, `group-title` split on `;`, `#EXTGRP`, `#EXTVLCOPT`'s user agent and referrer (only those two), Kodi's
`address|User-Agent=…`, a name from `tvg-name` when the line has none and from the host when it has neither, the
stream-scheme filter, and the reference's own two refusals with its own words for a web page and for a single
stream. The lists are kept in `channels.json` beside the settings, with their favourites and the list on screen.

`src/ui/channels_view.rs` draws the page: the library's toolbar with back and forward, the title, the channel
count, the add button, the tiles at 172px minimum with their initials, name and group, and the two empty states —
nothing added yet, and a list that holds nothing to show. Clicking a tile plays it, checked end to end with a
channel whose address is a local file.

Not ported yet, and not drawn rather than drawn dead: the list picker and the group column on the left, the
favourites star, the per-channel right-click menu (play, favourite, copy link), the "Try again" button of a list that
failed, and scrolling — the grid stops at the control bar, so a list longer than the window shows only what fits.
Corrected in the 0.8.227 audit, which found this paragraph out of date in four places: the search field, the add-list
button and the "More" menu are drawn (channels_view.rs:108-194), adding a list opens the reference's own dialog
(add_channels.rs), the logo images are fetched (logos.rs:51 uses ureq), and a list can be given as a link.

### 0.8.29: the volume bar's ends were square, and TV channels' groups, favourites and scrolling

ControlBar.qml's volume bar is two Rectangles: the track is radius 4 with `clip: true`, and the fill inside it is
its own Rectangle with radius 4 and the gradient, so the fill's right end is round wherever it stops, not only
where it reaches the end of the track. The port painted the fill as 24 vertical strips and rounded only the
track's two ends, so the fill's own end was a hard vertical edge — the defect she sent a crop of. Two things were
wrong and both are fixed: the strip corners are now taken from the fill's edges rather than the track's, and there
is one strip per pixel instead of 24 across 90px. At 24 strips each was 3.75px wide, which cannot draw a 4px
corner at all; at one per pixel the corner comes out round, measured at 7x in the capture.

The seek bar was checked at the same time and is correct: SeekBar.qml:36-37 gives the track and the fill radius 4
with no clip, and the port draws both as rounded rects, so its corners are round at both ends already. The mute
button and the equaliser icon beside the volume bar are the reference's own icons at their own size and were left
alone.

TV channels gained the left column (the list's groups with their counts, "All channels" first, the chosen one in
the accent soft colour), the favourites star on a tile (on a favourite or under the pointer, on the reference's
`#99000000` disc), and scrolling by the wheel, clamped to the content. Still not ported: the list picker above the
groups, the search field, the more menu (add a list, show logos, reload, rename, remove), the per-channel
right-click menu (play, favourite, copy link), the logo images, and "Try again" for a list that failed to load.


### 0.8.32: the TV channels' list picker and its search field

The picker above the group column is `Select.qml`, and it is the reference's `Select` in its parts: a 210x32 box
in `Theme.track` with `Theme.radius` corners and a 1px line that turns accent while its list is open
(`border.color: list.visible || activeFocus ? Theme.accent : Theme.line`), the current list's name at 10 from the
left and 6 from the arrow, and a 12x12 chevron at 9 from the right turned a quarter clockwise — the chevron of
`Icons.js:30` points right and `Select.qml` gives it `rotation: 90`. A click on the box opens and closes it
(`onClicked: list.visible ? list.close() : list.open()`).

Its popup is a `C.Popup` in the reference, so it is a window of its own over the page, not a child of the column.
The first build of this (0.8.31, never shipped) drew it inside the page before the group rows were drawn, so the
rows painted over it and only its first row's accent fill showed: a capture proved it (`list_open` true in the
log, no menu on the screen). It is now drawn on the same layer as the app's menus, after everything else.

The popup's rows are `Select.qml`'s `options`: the favourites first when there are any (`["fav", "Favorites"]`),
then every list, the current one with the check (`MenuItem.qml`'s `checked:` draws `check` in place of the icon).
A pick sets `Channels.list` and the group goes back to all of them and the grid to its top, which is what
`Channels.cpp` does when the list changes. It closes on a pick, on Escape and on a click outside it and its box,
which is `C.Popup`'s default `closePolicy`. It is `Math.max(box.width, 200)` = 210 wide, and it opens 4px below
the box, or above it when it does not fit below and there is more room above, which is `Select.qml`'s own `y:`
expression.

| # | Where | The reference | Here |
|---|-------|---------------|------|
| 1 | the popup's surface | `MenuBackground.qml`: `Theme.panel`, radius 10, 1px line, and the v2.x shadow (`0 16px 40px`) | `Theme.panel`, radius 10, 1px line, no shadow - `MenuBackground.qml`'s surface, drawn by `menu.rs` panel() for every menu of the port (the title bar's `•••`, the player's right-click menu, the picker's popup). The v2.x shadow (`0 16px 40px`) is still not drawn anywhere in the port: egui has no shadow effect, and faking it with layered rectangles would put pixels on the screen the reference draws with a blur the port cannot reproduce exactly. |

The search field is `ChannelsView.qml:70-74`: 230x30 (`130x38` on a phone), `Theme.panel2`, the magnifier 14x14
at 9 from the left, placeholder "Search", the accent line while it has the focus. Typing goes into
`Channels.query` as it is typed (`input.onTextEdited`), Backspace takes a character off, Escape leaves the field,
and every change puts the grid back to its top (`Channels.onFilterChanged: grid.contentY = -grid.topMargin`).
The count beside it stays the whole list's count, as `text: Channels.count` says, not the filtered one.

Not ported yet: the more menu (add a list, show logos, load the list again, rename, remove), the per-channel
right-click menu (play, favourite, copy link), the logo images (a tile always shows its initials), "Try again"
for a list that failed, and the link half of adding a list (this port's dialog takes a file only).

### 0.8.33: the TV channels' more menu

The toolbar's last button is `ChannelsView.qml:86-87`, `html: "moreBtn"`, and it opens `moreMenu(p.x - 260, p.y + 4)`:
a 260-wide menu whose top-right corner sits under the button, drawn over the page like the picker's popup. The
entries are the reference's, in its order: "Add a channel list…", "Find lists in Extensions…", a separator,
"Show logos" (with the check while `Settings.values.tvLogos` is not false), then — only when a list is on screen,
never under the favourites — "Load this list again", "Rename this list…" and "Remove this list" in the danger
colour (`MenuItem.qml`'s `danger:`).

Live in this port: "Add a channel list…" (the file dialog), "Load this list again" (`Channels::refresh`, the
source file read again with the same parser; a list that cannot be read keeps what it has and keeps its error) and
"Remove this list" (`Channels::remove_current`: the list goes, `channels.json` is written, and the first list that
is left becomes the one on screen).

Greyed at the time, and listed here rather than drawn dead. Corrected in the 0.8.227 audit: all three are live -
"Find lists in Extensions…" opens the extensions page (main_window.rs:4735), "Show logos" toggles `tvLogos` and the
port fetches logos (logos.rs:51), and "Rename this list…" uses the Ask dialog's prompt mode (ask.rs), the same dialog
that now takes the link half of adding a list.

### 0.8.34: a menu row that cannot work yet is greyed the reference's way

`MenuItem.qml` greys a disabled row with `opacity: disabled ? 0.4 : 1`, which takes the label, the icon and the
check down together. The port dimmed the icon to 0.43 alpha but drew the label in `Theme.dim`, a colour of its own,
so a disabled row's check — "Show logos" was the one that showed — still read at nearly full strength and the row
looked like a working toggle. The whole row is now drawn at the reference's 0.4, check and all.

### 0.8.35: the TV channels' per-channel menu

`ChannelsView.qml:169-171`: a tile takes `acceptedButtons: Qt.LeftButton | Qt.RightButton`; a left click plays the
channel and a right click calls `channelMenu(index, p.x, p.y)` where the pointer is. A channel with no address
gets no menu at all (`if (!it.src) return`). The menu is the reference's three rows: "Play" with its icon in the
accent colour (`accent: true`), "Add to favorites" or "Remove from favorites" by `Channels.isFavourite(it.src)`,
and "Copy link", which puts the address on the clipboard and shows the OSD "Link copied" — the port uses the
window's clipboard instead of the reference's hidden `TextEdit`.

Not ported: `onPressAndHold`, the touch-and-hold that opens the same menu on a phone, because this port draws no
touch handling yet.

### 0.8.36: hide interface (item 7 of the unified layout)

`Main.qml:416` keeps `hideUi`, `Ctrl+\` toggles it (`Main.qml:1411`), and `toggleHideUi()` (527) shows the player if
it is not showing, then puts the OSD "Interface hidden – press Ctrl+\ to show it again" or "Interface visible".
While it is on, the title bar is not drawn (907: `visible: !win.hideUi`), the control bar is not drawn (1292), the
body takes the whole window (1059-1060), and `bare` (1061) takes the rail away, so the picture is the whole window
with nothing around it. The quick panel and the queue are not opened in that mode (1136). Escape brings the
interface back before it leaves full screen or the player (1419-1423), in that order. The player menu's row, which
this port drew greyed until now, is live and reads "Hide interface" or "Show interface" by the state
(`Main.qml:1198`).

Full screen was already the reference's: in full screen while playing, the two bars slide in when the pointer is
within 60px of the top or 90px of the bottom (1321-1322, 200 ms), and the cursor goes after `hideCursorDelay`
(2.5 s by default) when something plays and neither bar is in. That part was built in an earlier round and is
unchanged here.

### 0.8.37: the title bar's three clusters are handed their cells (item 8, slice 1)

Item 8 is the shared layout: a region that holds several widgets arranges them in rows and columns that hand out
the cells, the way Qt's layouts do for the reference, instead of each widget measuring its own rect from the
window's edges. The rule stays the same as everywhere else: the grid computes, the result is the reference's.

This slice is `main_window.rs`'s title bar only. The left cluster (logo 18x18, the menu button 28x28, the
separator 1x16, the sidebar toggle 28x28, 4px apart from 10px in) and the right cluster (four 44x36 window
buttons from the right edge) are now `layout::Row::left` and `layout::Row::right`, each `take` handing back the
slot the button is drawn in. The centre cluster — the app's name or the playing file, the version and the credit —
is laid out in the span the two rows leave free, and it now reads that span from `Row::right`'s cursor instead of
`rect.right() - 4.0 * 44.0`, so it no longer assumes how many buttons the right cluster holds.

Nothing visible changed, and that is measured rather than claimed: at 460, 700 and 1280 the title bar is
pixel-identical to the build before this slice (0 differing pixels in the bar's 36 rows at all three widths, by
image difference). The only difference anywhere in those three captures was a 44x44 hover disc on the first card
at 700 and 1280, which follows where the pointer stood and not the layout.

### 0.8.38: the control bar's two clusters are handed their cells (item 8, slice 2)

`control_bar.rs` only. The left cluster (previous 30x30, play 46x26, next 30x30, the time 70 wide, 6px apart from
10px in) and the right cluster (five 30x30 panel buttons from the right edge, then a 1px divider with 6px of air
on each side, the volume bar 90x18, the mute button 30x30 and the length 70 wide) are now `layout::Row::left` and
`layout::Row::right`. The timeline between them is what the two cursors leave free, so it no longer depends on any
widget's own arithmetic.

Two details were kept exactly as they were, because they are the reference's and not the layout's business: the
timeline starts 6px after the time cell's own edge rather than after the 6px gap that follows every cell (so the
one trailing gap is taken back), and the time and length cells are 70 wide with the text centred in them.

One port bug went with it. `ControlBar.qml:91-93` gives the mute button and the volume bar the same `visible:`
condition (`c.volume !== false && !compact`), so when the bar goes the mute goes with it. The port hid only the
bar and then placed the mute where the bar's slot had been, which put it 30px into that slot and 6px over the
divider. Now the mute is drawn only while the bar is, as the reference has it.

Measured: at 700 and 1280 the control bar is pixel-identical to the build before this slice (0 differing pixels).
At 460 the only difference in the whole window is an 11x13 box where the old build's mute icon used to sit, which
is the bug above and is the point of the change.

### 0.8.39: the settings window's side column and title bar (item 8, slice 3)

`settings_window.rs` only. The side column is now a slot stack: the search field 34 high 10 in from the top, the
category list in the space between it and About, the 1px line the reference draws at the list's bottom edge, and
About 36 high 10 in from the bottom. The list takes the slot's top and bottom from those neighbours instead of
computing both from `side.bottom()`. The title bar is a `layout::Row` filled from the right: the close button's
30x30 cell 18 in from the right edge (the reference's `rightMargin: 18`), and the heading from 24 in, ending where
the button's 16px icon starts inside its own cell, so a long title elides before it reaches the icon.

A port bug went with it. The reference's category list is a `ListView` with `clip: true`, a `WheelScroll` and a
`ScrollBar`; the port drew the whole list with no clip, so at the window's short height (552 on this screen) the
last rows were painted past the window's bottom edge, over the backdrop, and over About. Now the list is clipped
to its slot, scrolls with the wheel, and shows the reference's thin scrollbar while there is more to see. Nothing
about the list's rows, their order or their heights changed.

Measured against 0.8.38, whole window, settings window open, at each width: 2118 differing pixels at 460, 700 and
1280, in five bands, all of them the changes above or the version string:

| band (rows) | px | what it is |
|---|---|---|
| 12-19 | 43 | "v0.8.39" instead of "v0.8.38" in the title bar behind the dialog |
| 76-368 | 877 | the new scrollbar, 3px wide beside the category list |
| 485 | 210 | the new 1px line above About |
| 500-512 | 420 | About's icon and label, which the unclipped list used to overdraw |
| 535-549 | 568 | the list's last rows, which used to be drawn below the window's bottom edge |

The title bar at 460 is pixel-identical to 0.8.38 (0 differing pixels in the bar's own rows): the heading still
reads "Global settings" in full, and the close button has not moved.

### 0.8.40: the side panel's head, count line and rows (item 8, slice 4)

`side_panel.rs` only. The head's three cells (back 26x26, the title in what the two buttons leave, more 26x26 at
the right edge) and each row's two cells (the 16px icon 10 in, 10 of air, the name out to 10 from the panel's right
edge) are now handed out by `layout::Row` instead of being counted by hand from `head.right()` and `row.left()`.
The sort button takes its cell from a right-filled Row 4 in from the panel's right edge, as `SidePanel.qml`'s
`rightMargin: 4` has it.

One metric was wrong and is now the reference's: `SidePanel.qml` gives the title `leftMargin: 6` from the back
button and `rightMargin: 6` from the more button, so it ends 32 in from the head's right edge. The port ended it
30 in. That only shows when a title is long enough to elide, and no view in this build has one, so the correction
is in the code and not in any capture yet.

Measured against 0.8.38 (0.8.39 touched only the settings window, which is closed in these captures), whole
window, Videos view, one capture per width with the size confirmed from the app's own log line:

| width | differing px | where |
|---|---|---|
| 460 | 139 | rows 12-23 only: "v0.8.40" instead of "v0.8.38" in the title bar |
| 700 | 138 | same |
| 1280 | 133 | same |

So this slice changes nothing visible, and that is the honest result: the side panel's rects were already laid out
correctly, and the work here is the structure (the cells now come from the two Rows, so a narrower panel gives the
title less and elides it rather than drawing it under the buttons) plus the 2px title correction above.

### 0.8.41: the queue panel's header and rows (item 8, slice 5)

`queue_panel.rs` only. The header's buttons are one right-filled Row 2px apart (`QueuePanel.qml`: `spacing: 2`)
and the count takes what they leave, ending 8 before the first of them (`rightMargin: 8`); the port counted the
three buttons down by hand from `head.right()` and ended the count at a flat `right - 100`. Each row's cells come
from two Rows too: the 34px grip (the icon centred in it, as the reference's `Icon { anchors.centerIn: grip }` has
it), the name, and the time 12 in from the row's right edge with the name ending 10 before it.

That last one was a real overlap and it is visible. The port ended the name at a flat `row.right() - 60` while the
time is drawn right-aligned 12 in from the same edge, so with a long name the name's ellipsis was drawn under the
time: the first queue row of the test library read "a very long file name that reach..00:00:08" with the ".."
sitting on the time's first 0. Now the name stops 10px short of the time's own cell and reads
"a very long file name that rea…" with the time clear of it.

Measured, same library and same queue, one capture per width with the size confirmed from the app's own log line:
the first row's band (the name and the time, 98-145 in the panel) differs by 565 pixels between 0.8.40 and 0.8.41
at 1280. The rest of the panel is unchanged: the header's count and the three buttons land on the same pixels as
before (the count's end moved from `right - 100` to `right - 104`, which only shows when the count itself elides,
and it does not in this build).

### 0.8.42: the queue panel's row cells, corrected where the drawing ignored them (item 8, slice 5, second take)

`queue_panel.rs`. 0.8.41 gave the queue's rows their cells but drew the time at the cell's centre instead of its
right edge, so the time sat 28px left of where its cell put it and the name's ellipsis ran into it: the row read
"a very long file name that rea…00:00:08" with the last dot of the ellipsis 2px from the time's first 0. The time
is now drawn at `time_cell.right()`, which is where the cell says its right edge is.

Measured on the first row of the test queue at 1280, same window rect, same magnification, ink runs by column
(luminance > 80): before, the name's white ink ended at x=1192 (its ellipsis dots at 1177-1183, 1186-1187,
1191-1192) and the time's grey ink began at x=1195, a 2px gap; after, the name's white ink ends at x=1180 (dots at
1169-1170, 1174-1175, 1178-1180) and the time's grey ink begins at x=1195, a 14px gap with the three dots of the
ellipsis drawn whole. The name cell ends at 1183.8 and the time cell runs 1193.8-1250, so the drawing now matches
the cells.

### 0.8.43: the quick panel's tabs and every setting row's control cell (item 8, slice 6)

`quick_panel.rs` and `settings_window.rs`. The quick panel's four tabs are one Row of equal cells
(QuickPanel.qml lays them out as `width: parent.width / 4`), and each setting row's control - the Select at 220 (160
in the quick panel), the track list at 170, the disabled Select at 150, the disabled text field at 200 - now takes
a cell from a right-filled Row in `draw_row`, instead of every arm subtracting its own width from the row's right
edge. The label keeps its `right - ctrl_w - 40` rule for now; making the label's end follow the control's own cell
is the next step and needs its own diff.

Measured on the quick panel, same sequence of clicks on both builds, whole window, one capture per width with the
size confirmed from the app's own log line: 460 = 48 differing px, 700 = 48, 1280 = 49, and every one of them is
in rows 12-23 at the title bar's version string. The quick panel is pixel-identical.

The settings window's own pair for this change is not measured yet: the 0.8.42 capture of it was taken with the
quick panel open behind it and the 0.8.43 one without, so the two frames do not share a background and their
difference is not this change. That pair is the first thing in the next run, and this entry will carry its numbers
when it exists.

### 0.8.44: the home cards' right-hand cells (item 8, slice 7), and the settings window's pair for 0.8.42

`home.rs` only. Each card's badge ("12:30 left") and its remove mark take their cells from a right-filled Row 6 in
from the card's right edge, instead of each subtracting its own width from `thumb.right()`. The card grid itself is
already a grid (the section's column count is `(inner + gap) / (card + gap)`, the cards advance by card + gap and
wrap), so nothing there moved.

Measured on the Home view, same click sequence on both builds, both built as 0.8.44 so even the title bar's version
string matches, whole window, one capture per width with the size confirmed from the app's own log line:
0 differing pixels at 460, 700 and 1280. This slice changes nothing visible, and that is the measured result.

Also measured here, and owed from 0.8.42: the settings window's own pair for the control cells. Both builds were
0.8.43, same sequence (open the settings window at 460, then 700, then 1280), and the whole window differs by 0
pixels at all three widths. So the setting rows' control cells in `draw_row` reproduce the old geometry exactly.

### 0.8.45: the mini player's bar and the rail's rows (item 8, slice 8)

`mini_player.rs` and `rail.rs`. The mini player's bar hands out its three cells from a right-filled Row 4 in from
the bar's right edge and 2 apart: the close mark 26x26, the play button 26x26, and the time in what they leave
from 10 in. The rail's eight rows are a Col from 8 in with the reference's 4px gap, and each row's 18px icon is
its own cell 11 in from the row's left edge.

Measured with the same sequence on both builds (play a file, back to the browser so the mini player shows, then
460, 700, 1280), both built as 0.8.45 so the version string matches, size confirmed from the log line each time:
0 differing pixels at 460 and at 700. At 1280 the whole window differs by 471 pixels in two strips - x 787-811 and
x 1222-1228 - which is the control bar's seek fill and the mini player's own progress, both of which follow the
playback clock and differ by a second or two between two runs. The layout itself is identical at all three widths.

### 0.8.46: the cards' badge and the menu rows' cells (item 8, slice 9)

`card.rs` and `menu.rs`. A card's "12:30 left" badge is a cell 6 in from the thumbnail's right edge (Card.qml's
rightMargin 6, 38x16). A menu row's icon is a cell 10 in from the row's left edge, its label starts at 40, and its
check mark is a cell 10 in from the row's right edge.

The pixel pair for this one is not measured yet, and the reason is mine: the two runs I compared started from
different persisted state (the app remembers its view and folder in the user data directory), so their frames
showed different pages and the difference between them says nothing about this change. The next run resets that
directory before each of the two runs, captures both, and this entry gets its numbers. Until then this build
carries the change unmeasured, and I am not calling it done.

### 0.8.47: the browser's list rows (item 8, slice 10), and the pair 0.8.46 owed

`browser.rs`. A list row's cells now come from one Row: the 46x30 thumbnail 8 in, then the name (1fr) and the
album (.7fr) 12 apart, exactly as ListRow.qml places them, and the duration in a right-filled cell 8 in from the
row's right edge. The 1fr/.7fr split itself was already the reference's own formula
`(width - 16 - 46 - 70 - 36) / 1.7` and does not change.

Measured with the state directory reset from a snapshot before each run, so both runs start on the same view
(Music, the list), both built as 0.8.47, size confirmed from the log line each time: 0 differing pixels at 460, 700
and 1280.

And the pair 0.8.46 owed: with the same state reset, the card badge and the menu rows differ by 0 pixels at 1280
(the videos grid), 0 at 1280 with the title bar's menu open, 0 at 700 and 0 at 460. So slice 9 is measured too,
and the 286k-pixel difference in the first attempt was the persisted state, exactly as I wrote then.

### 0.8.48: the empty state's three buttons (item 8, slice 11)

`browser.rs`. The empty page's buttons are a Row of the three with the reference's `spacing: 8`, centred on the
group's own width, instead of a hand count from `cx - 205.0` with 10px gaps.

The empty state's overflow at 460 was asked about and checked against the reference first. Browser.qml's `#empty`
is a centred `Column` (`anchors.horizontalCenter: parent.horizontalCenter`, `verticalCenterOffset: 30`,
`spacing: 14`) whose two `T`s are `Text` with `elide: Text.ElideRight` but no width, so the elide never applies and
each line renders at its own width; its three buttons are a `Grid` with `anchors.horizontalCenter:
parent.horizontalCenter` and `columns: root.ctl.phone ? 1 : 3`. The Browser root is a plain `Item` with no
`clip: true`, so a block wider than the page overflows both edges and is cut by the window, not by the page. The
port does the same, so that overflow stays - it is the reference's. What was not the reference's was the group's
own arithmetic, and that is what this slice fixes.

Measured, same state directory, same sequence (Music view, then 460, 700, 1280), both built as 0.8.48 except for
this change: 1885 differing pixels at 460, 2599 at 700, 2636 at 1280, all in the empty block's rows. At 460 the
button row's ink now begins at x=179 where it began at 176.

### 0.8.49: the playlists' storage (the playlist library, first slice)

`library.rs`. `library.json`'s `playlists` is now read and written as `[{name, srcs, cover}]`, and on a first start
- when library.json does not exist - the reference's two example playlists are seeded: "Cool Songs" and "Anime to
Watch", both empty (library.cpp:295-298). Before this the port wrote `"playlists": []` and never read the key, so a
playlist could not survive a restart.

Nothing is on screen yet: the Playlists page still shows its empty state until the next slice draws the cards. So
this slice has no visible change, and what proves it is the app's own log rather than pixels:
- fresh data directory: `library: first start, seeded 2 playlists`
- a library.json carrying one playlist: `library: 1 playlists read from library.json`

The save side writes the array back in the same shape; it is not exercised by the app yet because nothing creates a
playlist until the next slice.

### 0.8.50: the Playlists page's cards (the playlist library, second slice)

`browser.rs` and `card.rs`. With no playlist chosen, the Playlists page is cards rather than library items, as
Lib.js:175-181 has it: "All media" first (the library icon in the accent, the count of every item), then each
playlist with its own count, then "Create playlist" (plus) and "Import playlist…" (download) as dashed tiles with
their icon centred and the name under them. `card::playlist` and `card::action` are Card.qml's playlist and action
shapes: the cover area in panel2, the 40px icon centred, the count badge 8 in and 6 up in black at 0xaa, the name
8 under the tile. The grid keeps its own geometry, so the cards take the same cells as any other page's.

The page no longer falls into the empty state when the library is empty: Lib.js's empty words are for a playlist
you have opened, not for the list of playlists.

The two actions were drawn disabled at the reference's 0.4 for want of an engine. Corrected in the 0.8.227 audit:
both are live now — "Create playlist…" and "Import playlist…" are card actions (browser.rs:610, 740), and the m3u
reader is in the library (library.rs:1249 gives the reference's "Could not read playlist: X").

Measured: the page went from the empty state to three cards; the captures at 460, 700 and 1280 are attached, and
the 460 one shows the single-column stack the grid gives at that width.

### 0.8.51: opening a playlist (the playlist library, third slice)

`browser.rs`, `card.rs`, `main_window.rs`. A playlist card opens that playlist: the click sets the view's `pl`
(`Pl::All` for the built-in "All media", `Pl::One(i)` for one of the user's), and the page then lists that
playlist's sources in the playlist's own order (Lib.js:135), with the playlist's name in the title bar, in the
side panel's head and in the browser's crumb (Lib.js:165). The rail's Playlists row always lands back on the list of
playlists, as Lib.js's `nav { pl: null }` does.

"All media" lists the whole library through the videos view's own sort, which is what Lib.js's
`sortItems(c.items, c.sort, c.sortDesc)` gives it.

Verified by hand on a data directory carrying one playlist, "Road trip", with two sources: the page opened with the
name in all three places, the count read "2 items", and the two cards were the playlist's own files in its order.
Captured at 460, 700 and 1280.

**Correction, 2026-12-24: the name is in none of the three places today, and the claim above cannot be checked
against history.** `page_title()` (main_window.rs:1227) returns a `&'static str` - the rail row's own label - and
nothing else feeds the three: the title bar reads it (main_window.rs:1311), the side panel's head reads it
(main_window.rs:1765), and the browser's crumb is drawn from the `title: &str` it is handed (browser.rs:284-286), which
is the same string. Inside a playlist all three therefore say "Videos". The side panel does receive which playlist is
open (`open_playlist`, side_panel.rs:58), but uses it only to mark that playlist's row in the list (side_panel.rs:139).
So the entry as written describes a state the port is not in. Whether it regressed after 0.8.51 or was written from an
earlier state cannot be settled here: the tree carries no history (no repository), and the captures it names are not in
it. It is recorded as a restoration owed - the breadcrumb chain (Browser.qml:28-49, Lib.js:150-166) is the piece that
puts the playlist's name, the folder path and "Search: x" back in all three - not as a proven regression.

**Correction, 2026-12-25 (0.8.365): restored, and the breadcrumb is whole.** `page_title()` returns the playlist's
own name again (and "Audio" for Music when "Call the music section Audio" is on, Lib.js:152), so the title bar, the
side panel's head and the browser's crumb all carry it - measured on `fin5-default-name.png`, where all three read
«قائمة تشغيل جديدة». The crumb chain is Lib.js:150-166 now: the page's title, then - while Videos or Music is browsing -
the root's name when there is more than one root and one name per folder under it (`library.rs folder_chain()`), then
the playlist's name, then "Search: …". Measured on `cr2-1-videos.png`: the crumb reads «الفيديوهات › A» inside folder
A, where it stopped at «الفيديوهات» before. A click on a folder crumb does not walk back up yet; only the first crumb is
a target - open, and named here so it is not mistaken for done.

### 0.8.52: the "New playlist" dialog (the playlist library, fourth slice)

New `src/ui/new_playlist.rs`, wired in `main_window.rs`, `browser.rs`, `card.rs`, `library.rs`. The "Create
playlist" card opens dialogs/NewPlaylist.qml in DialogBox.qml's frame: a centred 560-wide panel on the dark scrim, a
50px head on bg2 with the title and the close mark, the body 18 in, a 1px line and a 56px foot with Cancel on the
left and the primary Save on the right. In it: "Playlist details", the reference's own line, the name field, the
78x78 cover tile, "Select files", its line, the dashed drop zone (130 high, 70 once files are chosen) with the plus
tile, the chosen files under it, and the two buttons. The cover tile and the drop zone open the port's own file
picker; Save creates the playlist (deduped sources, "New playlist" when the name is empty) and navigates to it,
which is Main.qml:297-302.

One port bug came out of it and is fixed: the dialog is modal, but the window's own keys still ran underneath it,
so a space in the name started the first file of the library behind the dialog. DialogBox.qml's Popup takes
`focus: true` and nothing behind it sees a key; `handle_keys` now returns early while the dialog is open, with
Escape closing it.

Not in yet, and not drawn: the file list beyond four names, and the reference's expandMedia of the chosen files into
the library. Corrected in the 0.8.227 audit: dragging files onto the zone is in the tree now (main_window.rs:3388-3391
reads `dropped_files`, Main.qml:1340 #drop), and what is missing is the proof of a real drop, not the code.

Verified by hand on a clean data directory: the dialog opened from the card, "Road trip" typed into the field (the
field took the accent border and no file started), Save created it, and library.json then read
`[("Road trip", 0)]` with the view showing that playlist's name in the title bar, the side panel's head and the
crumb.

### 0.8.53: "Add to playlist…" and the Ask dialog (the playlist library, fifth slice)

New `src/ui/ask.rs` (dialogs/Ask.qml in its "choose" mode, in DialogBox.qml's frame: a 460-wide panel, the title
in the head, the port's own Select of the playlist names in the body, Cancel and the ok label in the foot), plus
`library.rs`'s add_to_playlist (sources appended without duplicates, library.cpp:642), the entry menu's row and the
wiring in `main_window.rs`.

The entry menu now reads Play, "Add to playlist…", Mark as watched — the reference's own order (Main.qml:219-221).
Choosing it opens Ask with every playlist's name, Add puts the entry into the chosen one; with no playlists yet the
reference asks for a new one first and adds to it (Main.qml:305), which is what this does too: the New playlist
dialog opens with the entry already in its file list.

The Ask dialog is modal in the same way the New playlist one is: `handle_keys` returns early while it is open and
Escape closes it.

Verified by hand on a data directory with two playlists: the side row's right-click showed the three rows, "Add to
playlist…" opened Ask showing "Road trip", Add wrote the entry into it — library.json then read
`[("Road trip", ["/tmp/lib3/clip2.mp4"]), ("Cool Songs", [])]` — and opening that playlist showed "1 item" with the
file's card.


### 0.8.54: the slider row's height (the quick panel's Speed over the Repeat select)

Reported on 0.8.53: in the quick panel's Playback tab the Repeat select's top edge crossed the Speed slider's
track. Measured on the shipped 0.8.53 build at 1280: the track occupied rows 156-175 and the select's box began at
173, so the select covered the track's last three rows; at 460 the same three rows.

The cause was the row height, not the drawing. SettingRow.qml:38 makes a row `Math.max(42, the control's height + 8,
the label's + 8)`. A slider's control (Slider.qml) is 58 tall - 6 top padding, the label row, `spacing: 8`, a 24px
track box, 6 bottom padding - so a slider row is 66. `plan()` only knew that 58 through `Kind::Unread(Form::Slider)`
(`form_of`), so a live `Kind::Slider` fell to the default 42 while its block is 52 tall, and the block drew 10px into
the row under it.

Two constants now carry the reference's numbers: `SLIDER_BLOCK = 58` (Slider.qml's control, drawn at `rect.top() + 4`,
centred as in the reference's row) and `SLIDER_ROW = SLIDER_BLOCK + 8`. `plan()` and the open explanation's base give
every slider row 66, live or not. The slider's own geometry moved to Slider.qml's: the label's centre at +13 from the
block's top and the track at +28 (was +12 and +26), so the track sits where the reference's does inside the control.

Measured on 0.8.54, same state directory, same window rect, pointer parked: at 1280 and at 460 the quick panel's
Playback tab now has 19 clear rows between the track's last row (177) and the Repeat select's first border row (197),
where 0.8.53 had a 3-row overlap. On the settings window's Subtitles page the Size slider's track ends at 361 and the
Text color select's border starts at 382 - 20 clear rows. The Fullscreen "Hide cursor and controls after" slider
(Interface, found by searching "cursor") draws its track at 213-233 with no row under it.

No logic changed: the same libVLC calls, the same settings keys, the same values.

### 0.8.55: the scrollbar (ScrollBar.qml) on every scrolling surface

Reported on 0.8.53: on the settings window's Interface page the scrollbar ran through the right edge of the row
controls. Measured on that build at 1280: the ON toggle ended at x 1104 and the bar's thumb sat at 1101-1104, so it
covered the control's last pixels on every row. Her ask: a visible gutter between the widgets and the bar.

The reference has one scrollbar for every scrolling surface - `controls/ScrollBar.qml`, used by
SettingsWindow.qml:59 and :117, Browser.qml:118, SidePanel.qml:45 and :77, QueuePanel.qml:72, QuickPanel.qml:90,
ChannelsView.qml, and the Shortcuts/SearchSubs/WhatsNew dialogs. It is 10px wide (`implicitWidth: 10`),
`padding: 2`, a 6px `Theme.panel3` thumb with round ends and no track, `minimumSize: 0.05`, and
`policy: size < 1 ? AsNeeded : AlwaysOff`. A Qt attached ScrollBar sits at the right edge of its flickable and runs
its full height, so the thumb is 2..8 in from that edge.

New `src/ui/scrollbar.rs` draws exactly that, and every surface now calls it with its own flickable rect:
the settings page (`.gcontent`, whose rows are 24 in from the window's edge - the reference's `page.width =
flick.width - 24` - so the bar is 14px clear of the controls), the settings category list, the browser's list and
grid (the grid's ListView spans the browser, so the bar is 30 in from the last card), the side panel's lists, the
queue (which had no bar at all; QueuePanel.qml's ListView has one), and the quick panel's body. The port's old bars
were 3-4px wide, drawn inside the content inset, with a 24px minimum thumb and no padding.

Measured on 0.8.55, state directory reset from the same snapshot, window size read from the app's log:
- 1280, settings Interface: the ON toggle's right border ends at x 1104; the bar's zone starts at 1119 and its
  thumb at 1122-1127 (window edge 1129) - 17 clear pixels from the control to the thumb, 14 to the zone.
- 460, settings Interface: the toggle ends at x 414, the thumb is 432-437 - the same 17 clear pixels.
- 1280, settings categories list: the thumb is 6 wide at the list's right edge (232-237 at 460).

Not exercised, said plainly: with nine files in the library neither the grid nor the queue scrolls at 1280x552, so
their bars are not drawn (the reference's own AsNeeded policy); the code path is the same call.

### 0.8.56: "Import playlist…" (the playlist library, sixth slice)

The action card on the Playlists page is wired, and the file dialog behind it reads the four formats the reference
reads. `library.rs` gained `read_playlist()` (library.cpp:360-405) and `import_playlists()` (library.cpp:412-455,
`addSources(given, manual: false, keepLists: true)`), moved as they are:

- .m3u/.m3u8: `#PLAYLIST:` gives the name, one entry per line, `#` lines skipped; a .m3u8 carrying
  `#EXT-X-(TARGETDURATION|STREAM-INF|MEDIA-SEQUENCE)` is an HLS stream and the file itself is added instead.
- .pls: `FileN=…` entries; .xspf: the `<title>` before `<trackList>` and every `<location>`, XML-unescaped.
- Entries: `file:` URLs and plain paths resolve against the playlist's own folder, missing local files are skipped,
  only media extensions are kept, duplicates dropped; a name-less playlist takes its file's base name.
- The playlist is added when no playlist has the same name and the same sources; its entries join the library with
  `manual: false`, exactly as the reference passes it, so an imported entry is not written to library.json.
- The messages are the reference's: `Playlist "X" imported`, `Could not read playlist: X`, `No playable files in X`.
- After the dialog, if a playlist was added the view switches to Playlists with that playlist open (Main.qml:326).

The action card also lost its 0.4 dim: Card.qml:86-93 draws the dashed tile at full opacity with the name in
Theme.muted, and this port had been drawing both actions faded from when neither worked.

Verified by hand on 0.8.56, captures from the packaged binary:
- a .m3u with `#PLAYLIST:Road mix`, a relative entry, an absolute entry and one that does not exist: imported as
  "Road mix" with 2 sources, the relative entry resolved to /tmp/tests/clip2.mp4, the missing one skipped, the OSD
  read `Playlist "Road mix" imported`, and the view opened on it showing "2 items".
- an .xspf: imported as "Xspf mix" with its two `<location>` entries.
- a .pls: imported as "test" (no title in the format) with its two `FileN=` entries.
- library.json then held all three with absolute paths.

Not exercised by hand: importing the same playlist twice (the reference's same-name-and-sources check, kept as it
is), and a file dialog that picks several playlists at once (the picker is `pick_files`, the reference's OpenFiles).

### 0.8.57: which imported playlist opens, and the three checks the 0.8.56 report left open

Main.qml:326 reads `const before = library.playlists.length; … if (library.playlists.length > before)
win.navigate({ view: "playlists", pl: before })`: with several playlists imported at once, the view opens the FIRST
one the dialog added. 0.8.56 kept the index of the last one. Fixed here (the first added index is kept, later ones do
not overwrite it).

Re-verified on the packaged 0.8.57, every capture with v0.8.57 in the title bar, state directory reset from the same
snapshot:
- .xspf: imported as "Xspf mix" with its two locations (ipD-xspf.png).
- .pls: imported as "test" (the format has no title) with its two FileN entries (ipE-pls.png).
- the same .m3u twice: the first run imported "Road mix"; the second logged "1 file(s) picked" and no message, and
  library.json still held one "Road mix" - the same-name-and-same-sources check holds (library.cpp:428-431).
- two playlist files in one dialog (a.m3u with #PLAYLIST:Alpha and b.xspf with <title>Beta</title>): both imported
  ("2 file(s) picked", `Playlist "Alpha" imported`, `Playlist "Beta" imported`), and the view opened on Alpha, the
  first of the two (ipJ-after.png).

The 0.8.56 captures for the .xspf and .pls paths were taken from the Linux build made before the version string was
bumped - the same source with the importer in it, differing only in the version literal - so they read v0.8.55. The
two captures here replace them.

### 0.8.59: drag and drop (Main.qml:1340's DropArea and NewPlaylist.qml:57's zone)

The window already took a dropped file and played it; what was missing was the reference's own branches:

- `enabled: win.dialogs === 0`: a drop is ignored while a dialog is open (Ask, New playlist), and the "Drop to add"
  overlay (Main.qml:1351-1355: the whole window in Theme.accentSoft, a 3px accent border, "Drop to add" at 20px)
  only shows when the area is live.
- `library.expandMedia()` is library.cpp's `expand()`, which keeps a file dropped on its own whatever its extension,
  so a subtitle file reaches the handler at all (this port was calling expand_media(), which filters subtitles out,
  so the reference's subtitle branch could never run).
- Main.qml:1343-1346: when every dropped path is a subtitle or lyrics file it goes to what plays (`sb.addFile`);
  with nothing playing the reference says "Play a video first". This port loads the file's cues through the same
  ffmpeg path it uses for a sibling subtitle.
- Otherwise `win.addSources(all, true)`: library.cpp addSources(given, manual: true, keepLists: false) - a dropped
  playlist file brings its entries and plays the first of them, a subtitle never becomes an item. The port was
  handing the raw paths to add_sources(), so a dropped .pls was added as an item and libVLC played the .pls itself.
  `add_sources_full(given, manual, keep_lists)` now carries both calls: Import playlist… is the same function with
  manual: false, keepLists: true.
- NewPlaylist.qml:57 + :16: with the New playlist dialog open the drop goes to its zone, expanded and without
  duplicates, and nothing else happens to it.

Verified by hand on the packaged 0.8.59 (every capture reads v0.8.59, window 1280x552 read from the app's log,
files dragged with the mouse from Thunar onto the window - not simulated):
- a .srt dropped with nothing playing: the OSD "Play a video first" (ddA.png).
- the same .srt dropped while a video plays: the cue drawn over the picture (ddB.png), log `subtitles: 1 cue(s)
  from /tmp/drag/sub.srt`.
- a .pls dropped on the library: log `open: /tmp/lib3/clip-5.mp4` - its entry, not the .pls (ddC.png).
- a .pls dropped while the New playlist dialog is open: the dialog's file list gains "test.pls" and the library is
  left alone (ddG.png).
- the overlay itself, caught mid-drag before the button was released (dd1-hover.png).

### 0.8.60: Remove from playlist, Move up, Move down (Main.qml:228-232, library.cpp:647-662)

The entry menu is Main.qml:212-234. This port already had Play / Add to playlist… / Mark as (un)watched; the last
three rows were missing:

- `own_playlist` is `Lib.js entryMenu`'s `openPl` check: the three rows only appear when the right-clicked row is
  open as a playlist (`nav.pl = Pl.One(i)` and `view === "playlists"`), so the same row on All media or in Search
  shows the three-row menu and nothing else.
- Move up is disabled at index 0 and Move down at the last index (Main.qml:228-229: `enabled: idx > 0` /
  `idx < library.playlistCount(i) - 1`), drawn at the reference's 0.4 opacity - a disabled row that still works
  would be worse than a grey one.
- Remove from playlist carries Icons.js "trash" and `danger: true` (the red text Main.qml:232 uses), the other two
  carry no icon, and the separator before them is the reference's own.
- library.cpp:647-662 moves and removes by source path, saves through the same debounced save, and logs
  `library: a source was moved in playlist "<name>"` / `library: N source(s) removed from playlist "<name>"`.
- The view keeps its scroll and its selection: `playlistsChanged()` re-reads the same playlist index, so the row
  that was removed is the one that disappears.

Verified by hand on the packaged 0.8.60 (every capture reads v0.8.60, window 1280x552 read from the app's log, a
fresh state directory holding one playlist "test" with clip-5.mp4 then clip-6.mp4):
- the menu on the first row: Move up greyed, Move down enabled, Remove from playlist in red (pn1-menu.png).
- Move down clicked: both the side list and the grid read clip-6, clip-5, log `library: moved a source in playlist
  "test"`, library.json `['/tmp/lib3/clip-6.mp4', '/tmp/lib3/clip-5.mp4']` (pn2-moved.png).
- Remove from playlist clicked on the first row: the header drops to "1 item", clip-6 leaves the side list and the
  grid, log `library: 1 source(s) removed from playlist "test"`, library.json `['/tmp/lib3/clip-5.mp4']`
  (pn3-removed.png).

Not a divergence, worth knowing: a playlist stores source paths, and the view draws only the ones the library still
holds (`Lib.js` maps `srcs` through `library.item`). Importing with Import playlist… adds entries with manual:false,
which are not saved as library items, so after a restart such a playlist shows fewer rows than its `srcs` array has -
the reference behaves the same way, and it is why this slice's verification used a playlist whose files are in the
scanned folder.

### 0.8.61: the place is lost when the program is restarted (a defect she reported)

Her words: after restarting the program and playing a video played before, it says "Resuming from xx:xx" but
starts from the beginning; inside one session leaving the video and coming back works.

What the reference does, at the three points:
- kept in library.json under "positions" as {src: seconds} (library.cpp:304 reads it, :321 writes it), through
  setPosition (:580: a place above 0 is kept, 0 takes the entry out) and the debounced save timer (:582).
- written by Playback.qml savePos() (:179-185): while playing every 5 s (:222 `running: player && player.playing`),
  when the state leaves playing (:239), on stop (:138), before another item opens (:49) and on closing
  (Main.qml:1431). It writes 0 - which removes the entry - unless resume is on and 5 s < t < length - 5 s.
- restored in playItem (:52-77): the saved place, if it is not in the last five seconds; "always" starts there,
  "ask" starts over and offers it in the bar, "never" ignores it. The place goes to player.open as a start time
  and reaches libVLC as the `:start-time=` media option (vlcplayer.cpp:422), so the file begins there instead of
  being moved there after it has started.

Two places where this port did not follow that, both fixed here:
1. `open()` hands the file to a worker thread when libVLC has not started yet (#131, the fast start), and what
   waited for the thread was the path alone - the start time was dropped. So the first file opened after the
   program starts always began at 0, while the OSD still read "Resuming from 0:28" (the place was read and shown,
   just not given to the player). The waiting value now carries the file and the start time, and the thread opens
   with both (Playback.qml:74 gives resumeAt to player.open on every open).
2. The five-second save ran while `in_player` instead of while playing, and its clock was not restarted when a
   file opened, so the first tick after opening could land at t = 0…3 s, write 0 and take the place out of
   library.json - the place was there at open and gone a moment later. It now restarts when playing begins and
   only fires while playing, as Playback.qml:222 has it.

Verified by hand on the packaged 0.8.61 (window 1280x552 read from the app's log, a 60 s clip with its own timecode
burned in, so the frame says where playback really is):
- play 28 s, quit: library.json `positions: {"/tmp/lib4/clip-long.mp4": 28}` (rt1-playing.png).
- start again, play the same file: log `library: 1 items, 1 recent, 1 places …`, `resume at 28s`, the frame reads
  00:00:30.840 and the control bar 00:00:30 with length 00:01:00 (rt2-resume.png).
- the same run, one second in: the OSD "Resuming from 0:32" over the picture at 00:00:32.920 (rt3-osd.png).
- resumed at 32 s and quit two seconds later: library.json keeps 33 - the place is no longer wiped by the first
  save after opening.

Not a divergence, logged because it looks like one: right after a file opens at a saved place, libVLC reports 0 for
an instant, so savePos() runs with t = 0, writes 0 and takes the place out of library.json; it is written again
once five seconds of playing have gone by. The reference does the same (vlcplayer.cpp:608 accepts t = 0, and
Playback.qml:239 calls savePos on the state change), so this port keeps it. Consequence to know: quitting inside
those few seconds leaves the place cleared for the next run - the reference behaves the same way.

### 0.8.62: the side panel's own rows (Lib.js:202-218 side(), SidePanel.qml's delegate)

On the playlists page this port drew the open playlist's entries under the playlist's own name. The reference
builds that panel from Lib.js side() instead, and for the playlists view it does not look at which playlist is
open at all:

- rows: "Create playlist" (action newpl, icon plus), "Import playlist…" (action importpl, icon download),
  "All media" (playlist key 'all', icon library), then every playlist (key i, icon playlist, its cover if it has
  one). Every other view: its entries, folders first.
- title: the page's own title ("Playlists"), not the open playlist's name; the count under it is the number of
  playlists there are, not the number of entries.
- a row's colour: accent when it is what plays (an item) or the playlist that is open, muted for an action, text2
  otherwise; the icon is play when the item plays, else ph_audio/row_video, folder for a folder; a cover is a
  22x22 rounded 4 square in panel3 with the image cropped to fill it, and it takes the icon's place.
- a click: an item plays, a folder opens, a playlist row opens that playlist (the same navigation a card does),
  and an action row does what it says - "Create playlist" opens the New playlist dialog, "Import playlist…" the
  same import dialog the card opens.

Verified by hand on the packaged 0.8.62 (every capture reads v0.8.62, window 1280x552 from the app's log):
- the playlists page: "Playlists / 1 item" over Create playlist, Import playlist…, All media, Road mix
  (ss1-playlists.png).
- clicking "Create playlist" opened the New playlist dialog (ss2-opened.png) - the first capture of this slice,
  taken before the rows' y positions were measured, and kept as the proof that the action row works.
- clicking "Road mix": its row draws in the accent, the grid shows that playlist, the header still reads
  "Playlists / 1 item" (ss3-open-pl.png).
- clicking "All media": its row draws in the accent, the grid shows the whole library, the panel's count stays
  "1 item" while the page's own count reads "9 items" (ss4-all.png).

Still open, logged rather than drawn: the right-click menu on a playlist row (Main.qml:236-250: Play, Shuffle
play, Export playlist…, then Rename…, Choose cover…, Delete) - right-clicking one of those rows does nothing
yet, and no menu is drawn for it. It is the next slice.

### 0.8.63: a folder's tile carries the folder icon over its picture (Card.qml:43-69)

Her words: the thumbnails of a folder must have a folder icon on top of the thumbnails. The reference draws the
whole folder tile this way and this port only drew part of it:

- Card.qml:43-51: the picture is the first thumbnail of the files under the folder, at `opacity: 0.35` over the
  tile's panel2. This port drew that picture at full strength and then laid a 47% black wash over it, which is a
  different colour from a 35% picture on panel2.
- Card.qml:56-62: the icon is drawn for every folder, whether or not it has a picture - 46x46, centred on the
  tile, `strokeWidth: 1.1`, in Theme.muted. This port drew it only when the folder had no picture at all, so a
  folder with a thumbnail had no icon: exactly what she saw.
- Card.qml:64-69 .fcount: the count badge, x 8, 6 up from the bottom, radius 3, #aa000000, 11px white - "3 items"
  for a folder of three. It was not drawn at all.

Also fixed here, found while measuring: the grid skipped any card that was not entirely inside the body (a card
half past the bottom edge simply vanished until the scroll moved it fully in). Browser.qml's ListView clips
instead: the card is drawn and cut at the edge. Cards are now drawn through a painter clipped to the body, and only
a card the scroll has taken entirely above the body is skipped.

Verified by hand on the packaged 0.8.63 (every capture reads v0.8.63, each window size read from the app's log, a
library of one folder "Sessions" (three files) and one loose clip):
- 1280x552: the folder tile and the video tile side by side, the icon over the dimmed picture, "3 items" at the
  bottom left of the folder tile (fj-1280.png).
- 700x552: one column at this width (the grid's own arithmetic: inner 338, one card of 338), the folder tile with
  its icon and badge and the video tile below it, cut at the body's edge exactly where the reference's ListView
  would cut it (fj-700.png).
- 460x552: the same at 98 wide (fj-460.png).
- the icon's ink measured from the captures: 37x31 px at 1280 (x 422-458, y 156-186), 37x31 at 700 (x 483-519,
  y 190-220), 37x31 at 460 (x 363-399, y 122-151) - the same size at every card width, because the reference's
  Icon is a fixed 46x46 and the glyph's own ink sits inside that box; its centre lands on the tile's centre in all
  three (440/170.5, 501/205, 381/136.5).

### 0.8.64: the playlist menu (Main.qml:236-250 entryMenu, for a playlist)

Right-clicking a playlist - its card on the Playlists page or its row in the side panel - now opens the
reference's own menu. Until now the right button did nothing there and no menu was drawn.

- rows: Play (accent, icon play), Shuffle play (shuffle), Export playlist… (download); and for one's own playlist
  only, the reference's `all ? [] : [...]`: Rename… (general), Choose cover… (camera), a separator, Delete (trash,
  danger). "All media" therefore shows the first three only, exactly as the reference's `k === "all"` branch does.
- Play: the playlist's own sources (All media: the whole library in the view's sort), the first one plays, and the
  whole list becomes the queue (Playback.qml:50 `ctl.queueList = list`), so Next follows the playlist and not the
  page it was opened from. An empty playlist says "Playlist is empty" (Main.qml:238).
- Shuffle play: Main.qml:96 shufflePlay() - the list deduplicated, shuffled, its first item played, the OSD
  "Shuffle: N items" (or "Nothing to shuffle" when there is nothing).
- Export playlist…: Main.qml:310-316 and library.cpp:663 exportPlaylist() - a save dialog with the reference's
  name filters, then an .xspf (escaped locations, titles and durations in ms) or a .m3u8 (#EXTM3U, #PLAYLIST:,
  #EXTINF:seconds,path). The OSD says "Playlist exported" (or that it could not be written).
- Choose cover…: Main.qml:330 and library.cpp:686 readImage() - an image picker, and the picture itself goes into
  the playlist's cover as a `data:<type>;base64,…` URI, up to 8 MB, which is what the card and the side row draw.
- Rename… and Delete are drawn at the reference's 0.4 (disabled) and do nothing but log: both go through
  dialogs/Ask.qml in its "prompt" and "confirm" modes, and this port's Ask is the "choose" mode only. They are
  recorded as open work, not hidden and not faked.

Verified by hand on the packaged 0.8.64 (every capture reads v0.8.64, window 1280x552 from the app's log, a state
with one playlist "Road mix" holding two files):
- right-click on the "Road mix" card: the seven rows, Rename… and Delete greyed, Delete in the danger colour
  (plm-card.png).
- right-click on the "All media" card: three rows only - Play, Shuffle play, Export playlist… (pln-all.png).
- right-click on the "Road mix" row in the side panel: the same seven rows at the pointer (pln-side.png).
- Play clicked in that menu: the player opens on the playlist's first file, clip-1.mp4, log `open:
  /tmp/lib3/clip-1.mp4` (pln-play.png).

### 0.8.65: dialogs/Ask.qml's three modes, and the playlist's Rename… and Delete

This port's Ask was the "choose" mode only (the Select of options that "Add to playlist…" uses). The reference's
Ask.qml has three, and two of the playlist menu's rows were drawn disabled for want of them:

- `mode: "prompt"`: the question line above a text field, the field focused with its text selected when the dialog
  opens (`onOpened: field.input.forceActiveFocus(); field.input.selectAll()`), Enter accepting it. TextField.qml's
  own look: 32 tall, Theme.track, a 1px border in the accent when focused and Theme.line otherwise, the text 10 in
  from each edge, the placeholder in Theme.dim.
- `mode: "confirm"`: the question line only, no field, and the footer's Cancel / okLabel.
- the frame is DialogBox.qml's in all three: head 50 with the title 18 in, body padding 18 with 12 between the
  lines, a 1px Theme.line, foot 56 with the buttons 18 in from each edge (Cancel left, the primary right).

Wired to it, the playlist menu's two last rows now work as Main.qml:243 and :246 have them:
- Rename…: the name already in the field; the answer is trimmed and ignored when empty; library.cpp:638.
- Delete: "Delete playlist?" over the playlist's name, Cancel / Delete; on Delete the open playlist closes first
  and the ones after it move up a place (`if (nav.pl === k) nav.pl = null; else if (nav.pl > k) nav.pl--`), then
  library.cpp:640 removes it.

Verified by hand on the packaged 0.8.65 (every capture reads v0.8.65, window 1280x552 from the app's log):
- Rename… clicked on the "Road mix" card: the prompt opens with "Road mix" in the field and the border in the
  accent (q1-prompt.png); typing "Evening mix" replaces it (q2-typed.png, the select-all rule) and OK writes
  library.json `["Evening mix"]`, log `playlist 0 renamed to "Evening mix"` (q2-renamed.png).
- Delete clicked on the "Evening mix" card: the confirm opens with "Delete playlist?" and the name under it,
  Cancel / Delete (q3-confirm.png); Delete leaves the page with no playlist, library.json `[]`, log
  `playlist 0 ("Evening mix") deleted` (q3-deleted.png).

### 0.8.66: the TV page's two text dialogs (ChannelsView.qml:30-34 and :50)

- "Rename this list…" was drawn disabled in the list menu. It now opens Ask.qml in "prompt" mode with the list's
  own name (ChannelsView.qml:50) and writes it back through Channels::rename (channels.cpp:163: trimmed, an empty
  name ignored, the store saved).
- "Add a channel list…" opened this port's bare file picker. The reference opens dialogs/AddChannels.qml instead
  (ChannelsView.qml:30-34): 520 wide, "Link or file" over a field and a Browse button 8 to its right, the paragraph
  about what a list is, "Name (optional)" over a second field, Cancel / Add. Browse puts the chosen file into the
  field rather than adding it at once, as the reference's FileDialog does. Add calls Channels::add (channels.cpp:140):
  the trimmed source, `file:` turned into a path, a file checked to exist, an existing list selected again and
  renamed when a name was given, and the default name the host of a link or the file's own stem.
- A link is a list this port cannot read yet: the list is created with the same sentence its "Load this list again"
  already gives ("A link is read again when this port can fetch one; a list from a file reloads"). Corrected in the
  0.8.227 audit: the reason given here was that the port carries no HTTP client, and by 0.8.227 it does (`ureq`, for
  the extension catalogue and OpenSubtitles). What is still true is the behaviour - a channel list given as a link is
  not fetched - and that is now a piece of work to do, not a missing dependency.

Verified by hand on the packaged 0.8.66 (every capture reads v0.8.66, window 1280x552 from the app's log, a state
with two channel lists):
- the list menu: "Rename this list…" now drawn in the normal colour between "Load this list again" and "Remove this
  list" (tv1-menu.png).
- Rename this list…: the prompt opens with "Test list" in the field (tv2-prompt.png); typing "My channels" and OK
  writes channels.json `l1 -> "My channels"`, log `channels: list l1 renamed to "My channels"` (tv3-renamed.png).
- Add a channel list…: the dialog with its link field, Browse, the paragraph and the Name field (tv4-adddlg.png);
  a path typed into the link field (tv5-typed.png); Add makes the list "test" from the file's stem, selects it,
  channels.json gains `l3 /tmp/tests/test.m3u`, log `channels: list l3 added (/tmp/tests/test.m3u)` (tv6-added.png).

### 0.8.68: "Try again" on a channel list that holds nothing (ChannelsView.qml:183-190)

The reference draws, over the grid, one line and then a button when the list holds nothing:

- ChannelsView.qml:183-190 puts the sentence in the centre of `grid` (not of the page body), then a `Button`
  under it, 12 below the sentence, shown when `!list.busy && channels.count === 0 && current list exists`.
  Its text order is: the list's own error first, then "No favorites yet. Click the star on a channel." for the
  favourites page, then "No channels found".
- This port draws that block after `grid` is computed, centred on `grid` the same way, with the same order. The
  button is Button.qml's default kind: 32 tall, its label plus 32 wide, `Theme.panel2` under a 1px `Theme.line`,
  the label 13pt. Hover lifts it to `panel3` (the reference's Button has a hover state through its MouseArea).
- Pressing it calls Channels::refresh (channels.cpp:167): the list's error is cleared, the source is read again,
  and the outcome is written back. channels.cpp:174-176 gives "The channel list is too big" over 64 MB and
  "File not found" for a file that cannot be opened; parse()'s own sentence comes from channels.cpp:60-124. The
  port uses those same strings, and logs `channels: list {id} read again: {ok}`.

Read again on a link still cannot happen: this port has no HTTP client yet, so the list keeps its own sentence
("A link is read again when this port can fetch one; a list from a file reloads"). Her decision of 21 Dec 13:07 is
to add one (reqwest or ureq, whichever is lighter), keeping the reference's logic: the source trimmed, `file:`
turned into a path, the file's existence checked, an existing list selected and renamed when a name is given, the
default name the host of a link or the file's stem, a link read once a day as channels.cpp:16 (DAY) says, and the
network failures shown on the page (channels.cpp:186-190) rather than swallowed. That is the next slice.

Verified by hand on the packaged 0.8.68 (both captures read v0.8.68, window 1280x552 from the app's log, the state
directory /tmp/ys9 with four lists, the current one l4 "Missing list" pointing at a file that is not there):
- the empty page: the list picker shows "Missing list", the count "All channels 0", and centred on the grid
  "No channels found" with "Try again" under it, the button ~96x32 at ~(736..832, 300..332) (tb-empty.png).
- after pressing it: the sentence becomes the reference's "File not found" and the button stays under it
  (tb-retried.png, tb-retried-zoom.png at 2x); the log carries `channels: list l4 read again: false`.

### 0.8.69: a channel list read from a link (Channels.cpp:167-224), her decision of 21 Dec 13:07

Her instruction: add an HTTP client, the lightest that does the job, and read a list from a link the way the
reference does. The port now carries `ureq` (rustls, no async runtime) and follows channels.cpp step for step:

- refresh(id) (channels.cpp:167): a busy list is left alone, the error is cleared, and the source is read. A file
  over 64 MB is "The channel list is too big" and an unopenable one is "File not found" (channels.cpp:174-176);
  a link goes through ureq with the reference's 30 s transfer timeout and its user agent "VLC/3.0.24
  LibVLC/3.0.24" (channels.cpp:179-180), capped at 64 MB. A failure answers with the reference's own sentences
  (channels.cpp:186-190): "The channel list could not be loaded (the server answered %1)" for a status, and
  "The channel list could not be loaded. Check the link and your connection" otherwise. The reply's own text is
  never shown, because it holds the link with the user name and password of a paid service.
- received() (channels.cpp:198-224): an error leaves the list exactly as it was ("the last good copy stays"); a
  good read is written to the cache file `channels/<id>` under the data directory, stamped `updated`, parsed, and
  becomes what shows. A parse failure ("No channels found in this list", the two refusals) is an error and is not
  cached.
- show() (channels.cpp:254): what shows is the cached copy, not the source, so a link's last good copy shows
  without a fetch. The cache is written by every good read, file or link.
- setList() (channels.cpp:249): picking a list reads it again when it holds nothing or its copy is older than a
  day (channels.cpp:16 DAY), and the last copy shows meanwhile.
- add() (channels.cpp:140-156): the source trimmed, `file:` turned into a path, a file checked for existence, an
  existing list selected (and renamed when a name is given), the default name the link's host or the file's stem.
  A fresh list is read at once, and one that cannot be read is not kept: its error is what the port shows.

Known difference, logged rather than fixed: the reference shows that error inside the AddChannels dialog
(its own error line); this port shows it as the OSD line and logs `channels: add … failed: …`. The favourites
that follow a channel whose address changed (channels.cpp:207-219) are not ported: this port keeps favourites as
addresses only, so there is no tvg-id to match on yet.

Verified by hand on the packaged 0.8.69 (both captures read v0.8.69, window 1280x552 from the app's log, the state
/tmp/ys11 with four lists, the current one l4 "Local link" pointing at http://127.0.0.1:8765/ch.m3u, a copy of
/tmp/ch.m3u served by `python3 -m http.server` on this machine, no cache file for l4):
- before: the page shows "No channels found" with "Try again" (lnk-before.png).
- after pressing "Try again": the link is fetched, the page shows "9 channels" with the groups News 2, Sport 2,
  Public 2, Music 2, Local 1 and the nine tiles (lnk-after.png); the log carries `channels: list l4 read again:
  true`, `channels/l4` holds the fetched 801 bytes, and channels.json carries `updated: 1797858811587`.
- the failure branch (a 404, a timeout) was not exercised on screen; it is the same path as the file failure
  already captured at 0.8.68, with the reference's two sentences.

### 0.8.70: a channel's logo, and "Show logos" (ChannelsView.qml:48 and :154-165)

- The tile (ChannelsView.qml:154-165): a Rectangle, x 8, cellWidth-16 wide, round(width*9/16) tall, radius 8, clipped,
  its colour `#5b6069` once the picture is ready and `Theme.panel2` until then ("a middle grey: logos are made for
  light and for dark backgrounds"), a 2px border in the accent when the channel plays and in panel3 under the pointer.
- The picture: an `Image` filling the tile with 14 margins, `PreserveAspectFit`, `sourceSize` 280x160, its source the
  channel's `tvg-logo` (channels.cpp:59-95 parse) while `Settings.values.tvLogos !== false`, otherwise "". The
  initials stand in whenever the picture is not ready: the name with "(…)" and "[…]" taken out, two words, their
  first letters, 22pt, DemiBold, Theme.dim.
- The menu row (ChannelsView.qml:48): "Show logos", icon ph_video, checked while `tvLogos !== false`, its action
  `Settings.set("tvLogos", Settings.values.tvLogos === false)`. It was drawn disabled at 0.4 until this build; it
  works now and is drawn enabled.
- This port fetches a logo the way the reference's Image does: once per address, off the interface thread, cached in
  memory, scaled to fit inside 280x160 before it is uploaded as a texture, the VLC user agent sent as the reference's
  network layer does, an 8 MB cap and 20 s. A logo that cannot be fetched stays absent and the initials stay; nothing
  is logged per picture, as the reference logs nothing. `file://` and a plain path are read from disk as well.

Verified by hand on the packaged 0.8.70 (every capture reads v0.8.70, window 1280x552 from the app's log, the state
/tmp/ys13 with four lists, the current one l4 "Logo list" pointing at http://127.0.0.1:8765/chan.m3u served on this
machine, its nine channels carrying six local logo files):
- the tiles with logos on: the grey tile, the picture inside it with its 14 margins, aspect kept (lg-on.png).
- the "…" menu: "Show logos" drawn enabled with its check (lg-menu.png).
- after picking it: the log `channels: show logos false`, settings.json `"tvLogos": false`, and every tile back to
  panel2 with its initials (lg-off.png).

### 0.8.71: Settings → Extensions, the installed ones (ExtensionsPage.qml, extensions.cpp:20-63)

Her rule is unchanged: the reference decides. What is ported and what is not:

- `src/extensions.rs` follows Extensions.cpp: the folder `<data>/extensions/<id>/extension.json` of every extension,
  each manifest checked against its own folder the way check() does it — the id (`^[a-z0-9][a-z0-9._-]{1,63}$`, and
  it must be the folder's name), a name, a version defaulting to "1.0", `minVela` against the program's own
  version, then what it contributes: themes (id or name, a base of dark/light/black, only the reference's colour
  keys, each a #-colour, the accent a colour), SoundFonts (.sf2/.sf3 that exist), fonts (.ttf/.otf/.woff/.woff2),
  stations (a name and an http(s)/rtsp/rtmp/mms address) and channel lists (a name and an http(s) address with a
  host). A path inside the extension may not leave it, a file must carry the right suffix and be there, and an
  extension that adds nothing the player knows is refused. The ids switched off live in `state.json` (`off`), as in
  saveState().
- The page (ExtensionsPage.qml): the Installed section, one card per extension on Theme.track — its name (muted
  when off) with `version · author`, its description wrapped, its types joined with " · " through typeLabel
  (Themes, SoundFonts, Fonts, Stations, Channel lists) — and on the right controls/Toggle.qml exactly (66x30, radius
  7, the track colour under a 1px line, ON with the accent-dark pill and "ON" behind a 24x22 accent knob at the
  right, OFF with a #444444 knob at the left and "OFF" in the muted colour) and the trash IconButton. The empty state
  is the 40px puzzle with its two lines. Then "Install from file…" and "Find more extensions".
- "Find more extensions" opens Extensions::browseUrl() (github.com/stanotermans/vlcmediaplayerv2/tree/main/extensions).
  The reference calls Qt.openUrlExternally; this port hands the address to the system the same way it opens a folder.
- ChannelsView.qml:46's "Find lists in Extensions…" now opens this page instead of being greyed out.

Drawn but not built yet at 0.8.71, so greyed at the reference's 0.4 and logged here (her standing decision). Two of
these three were built one version later - 0.8.74 ports the reference's "Install from file…" (a .velaext read as a
zip, checked before it is unpacked) and the whole catalog (fetchCatalog, installFromCatalog, the Update button and the
version compare); see the 0.8.74 entry below. What is still deferred is only the third item:
- ~~"Install from file…"~~ - shipped in 0.8.74.
- ~~The catalog ("Get extensions")~~ - shipped in 0.8.74.
- A .velaext dropped on the page (ExtensionsPage.qml's DropArea): still not ported; the page does not accept a drop.
- A font's own family name when the manifest gives none (QRawFont in the reference): the port has no font reader, so
  the file's own name is used.

Verified by hand on the packaged 0.8.71 (every capture reads v0.8.71, window 1280x552 from the app's log, the state
/tmp/ys14 with two extension folders, rainbow (a theme) and freestations (two stations and a channel list)):
- the page, reached from the TV page's "…" menu → "Find lists in Extensions…": both cards with their names,
  versions, descriptions, types, an ON switch each and the trash (ext-page.png).
- the switch: `extensions: freestations off`, state.json `{"off":{"freestations":true}}`, its name muted and its
  switch drawn OFF with the grey knob (ext-off.png).
- the trash: `extensions: freestations removed`, the folder gone from <data>/extensions, the card gone (ext-removed.png).

### 0.8.72: onPressAndHold on a channel's card (ChannelsView.qml:171)

- ChannelsView.qml:171 gives the card's MouseArea `onPressAndHold: root.channelMenu(ch.index, …)`: holding a channel
  opens the same menu the right button opens, at the pointer. Qt fires it
  `QStyleHints::mousePressAndHoldInterval` after the press (800 ms on the platforms this port runs on) and, having
  fired, does not also report that press as a click, so the channel is not played when the finger comes up. Both
  halves are ported: the press is followed through the raw pointer state (which card it started on, and when), the
  menu opens at 800 ms at the pointer, and that press no longer plays the card. The menu stays open after the
  release, as a Qt Menu does.
- An egui frame only comes with input, so while a pointer button is down the card asks for a frame every 60 ms;
  without that the threshold would never be looked at again. This is the port's own timer in place of Qt's, not a
  change of logic.
- The other two onPressAndHold sites in the reference are Card.qml:135 and ListRow.qml:89, and both are inside
  `if (root.ctl.phone)` — a hold opens the entry menu only on a phone. This port has no phone mode (its `compact`
  layout is a window width, not a device), so neither applies; nothing is drawn or hidden because of it.
- The port logs `channels: held 0.81s on <url>` when the hold opens the menu.

Verified by hand on the packaged 0.8.72 (both captures read v0.8.72, window 1280x552 from the app's log, the state
/tmp/ys13 whose current list is the nine channels of a local link):
- with the left button held on the first card for 1.4 s: the channel menu open at the pointer with Play, Add to
  favorites and Copy link, the time still 00:00:00 and no OSD — the press did not play the channel (hold-down.png).
- after the release: the menu still open, the time still 00:00:00 (hold-up.png). The log carries
  `channels: held 0.81s on http://example.invalid/live/1.m3u8` and no play of that address.

### 0.8.73: the 2× hold, and what the speed really does (Playback.qml:260-276, PlayerView.qml:255-294, Main.qml:1430)

Settings → Playback → Speed had been half-carried: the slider and the keys moved a number and the player was told a
rate, but the hold was a rough sketch (300 ms, always 2×, always back to 1×) and it also wrote the setting. Now it
follows the reference line for line:

- VlcPlayer::setRate (vlcplayer.cpp:508): the rate is clamped to 0.25…4, an unchanged value is left alone, and the
  picture is told; it no longer touches the setting. setSpeed (Playback.qml:266) is the one that rounds to two
  decimals, saves `speed` and says "Speed 1.25×". `[`, `]` and `=` go through setSpeed, as in the reference.
- fastStart (Playback.qml:268): only while something plays and nothing is held already; the rate becomes
  `Math.max(2, speed)` — 2×, or the setting itself when it is faster (Playback.qml:265). The hold from the keyboard
  remembers the key it started with, and keyUp (Playback.qml:426) ends it only for that same key.
- The picture (PlayerView.qml:293-294): a 450 ms press on the video starts it, and that press no longer counts as a
  click (so it does not pause); the release ends it. The window losing the focus ends it too (Main.qml:1430), on the
  change rather than while it stays unfocused.
- fastEnd (Playback.qml:271-276): back to the setting's speed, and after more than 400 ms at 2×, a seek to the same
  moment, which is #74's way of lining the sound up with the picture again on some formats.
- The port logs `fast: 2x while held`, `fast: ended after <ms>, back to <speed>x (<why>)` and `speed <r>x`.

Two frames' worth of port plumbing, not a change of logic: an egui frame only comes with input, so the picture asks
for one every 60 ms while a button is down, and one every 80 ms while the 2× is on — otherwise the release would only
be looked at long after it happened.

Verified by hand on the packaged 0.8.73 (the captures read v0.8.73, window 1280x552 from the app's log, the state
/tmp/ys13 playing /tmp/lib4/clip-long.mp4, its 60 s burnt-in timecode):
- `]` twice: "Speed 1.25×" then "Speed 1.5×" on the OSD (speed-osd.png), the log `speed 1.25x`, `speed 1.5x`.
- a 1.5 s press on the picture: `stage: press`, `stage: held 466 ms`, `fast: 2x while held`, and on release
  `fast: ended after 1050 ms, back to 1.25x (stage released)` — so the rate came back to the setting, not to 1×, and
  the seek that #74 asks for ran.
- the same hold from Shift+Space: `fast: 2x while held` and back to the setting's speed on the release. The harness
  delivered the key's press and release in one frame (its synthetic key hold produces no events in between), so the
  measured duration there read 0 ms and the resync seek was skipped; a real keyboard is needed to see the duration,
  and the rate change itself was measured.

### 0.8.74: installing an extension, from a file and from the catalog (Extensions.cpp:140-263, ExtensionsPage.qml)

The reference does have both, so both are ported as it has them, not as a guess:

- installFile (Extensions.cpp:141): a .velaext is a zip, read with the `zip` crate where the reference uses
  QZipReader. It is unpacked into `<data>/extensions/.new` first, and the same rules hold: a path may not leave the
  folder ("The extension holds a file outside its folder"), a symlink is refused, only the reference's suffixes are
  taken (anything else is left out), one file over 300 MB or 400 MB in all is "The extension is too big", a file
  that will not read as a zip is "Not a Vela Player extension (.velaext)", a missing manifest is "Not a Vela Player
  extension: extension.json is missing", a broken one is "extension.json is not valid JSON", and check() then decides
  as it does for an installed one. An `extension.json` handed in on its own is read as the folder around it (the
  reference's way of installing a folder being made). The checked folder is renamed onto `<id>`, an existing one is
  replaced and the answer says `updated`, and the id is taken off the switched-off list.
- fetchCatalog (Extensions.cpp:236): "loading", then a local index when the URL is a file (the reference's own
  testing path, and `VLCR_EXT_CATALOG` is read the same way) or the repository's index.json over the network with the
  reference's 20 s timeout; `{"extensions": [...]}`. A failure is the page's red line with "Try again".
- installFromCatalog (Extensions.cpp:251): only an https or a local download ("This extension can't be downloaded"),
  the sha256 checked when the catalog gives one ("The download is damaged (its checksum doesn't match)"), written to
  `<data>/extensions/.download.velaext`, installed through the same installFile, and the file removed again.
- The page (ExtensionsPage.qml): "Install from file…" opens the reference's filter (`.velaext`, `extension.json`);
  the catalog's rows carry name, `version · author · size` in Lib.js's sizeFmt, the description and the types, and a
  button reading Installing… / Install / Update / Installed, primary only when there is something to install, drawn
  at the reference's 0.4 while disabled; the installed cards gain the Update button when the catalog is newer; the
  message under the buttons is in the accent colour, or the danger colour when it failed. A .velaext dropped on the
  page is installed (ExtensionsPage.qml's DropArea), and the drop no longer falls through to the library.
- The catalog is fetched once each time the page is opened, as the reference's Component.onCompleted does.

Verified by hand on the packaged 0.8.74 (both captures read v0.8.74, window 1280x552 from the app's log, the state
/tmp/ys16 with no extensions at all, `VLCR_EXT_CATALOG=/tmp/ext/index.json` naming a real .velaext zip whose sha256
the index carries):
- the page: "No extensions installed." with the puzzle, "Install from file…" now enabled, and the catalog's one row
  "Dusk themes 1.1 · Juxtopposed · 1 KB" with its description, Themes and a primary Install (ext-catalog.png).
- after Install: `<data>/extensions/dusk/extension.json` unpacked from the zip, the card under Installed with its ON
  switch, the message "Dusk themes installed" in the accent colour, and the catalog row now reading "Installed"
  greyed (ext-installed.png); the log `extensions: dusk installed from the catalog`.
- The file dialog's own path (rfd) was not driven by hand; it calls the same installFile, which the catalog install
  exercised through the same code. **Said precisely, on 0.8.227** (re-proven with two frames, ext227_cat.png and
  ext227_inst.png): what is proven is the install itself - a real `.velaext`, its sha256, the zip read, the manifest
  check, the unpack into `<data>/extensions/sf/`, the card moving to Installed with its switch, the accent message and
  the catalog row turning to "Installed". What is not proven is the native dialog: this box has no xdg-desktop-portal
  and no DBus session, and rfd 0.15 goes through the portal on Linux, so the dialog cannot appear here and a click on
  "Install from file…" does nothing in this box. On Windows rfd uses the native dialog. Untested here, not broken, and
  not claimed - the code path behind the button is the one the catalog install proves.

### 0.8.75: a colour theme from an extension (Theme.qml:3-16, GeneralPage.qml:14-20)

- Theme.qml reads `theme`; when it starts with `ext:` it looks the theme up among the enabled extensions'
  `Extensions.themes` and takes that theme's own base (dark, light or black) and its own colours, each colour it
  gives replacing the reference's own (its `ec(name, own)`). The port does the same: `Theme::new` takes the
  extensions, resolves `ext:<extension>/<theme>`, and overrides only the 14 keys the reference allows. A theme that
  was removed leaves the setting naming nothing, and the reference's own dark colours are used, as the reference
  falls back to dark.
- GeneralPage.qml:14-20's row: "Theme from an extension", shown while the enabled extensions add at least one theme,
  a 240-wide Select whose first option is "None" and then each theme by name, reading "None" whenever `theme` is not
  an `ext:` one. Picking a theme sets `theme` to `ext:<key>` and, when the theme names an accent, the accent colour
  too; picking "None" goes back to dark. The reference's Pro gate around this row does not apply: its ProLock says
  "Without a store (the desktop) Store.pro is always true".
- The theme is now built again whenever a setting changes, so a theme (and the accent) takes effect at once rather
  than at the next start — Theme.qml is a singleton that follows the settings live, and this port had been reading
  them once at startup.

Verified by hand on the packaged 0.8.75 (both captures read v0.8.75, window 1280x552 from the app's log, the state
/tmp/ys17 with the "dusk" extension installed from the catalog at 0.8.74, its theme giving bg #0e0e12, panel #16161c
and accent #f28c1b):
- the General page with the new row reading "None" (theme-general.png).
- the row's popup offering "None" and "Dusk" (theme-pick.png).
- after picking Dusk: the row reads "Dusk", settings.json carries `theme: ext:dusk/dusk` and `accent: #f28c1b`, and
  the page's background measures (14,14,18) = #0e0e12 where it was (20,20,20) before (theme-dusk.png).
- Not exercised: a theme with a base of light or black (the same branch, no theme in hand to try), and the accent
  row's own swatches (still the reference's dead row: the setting is written by this picker, not by a colour grid).

### 0.8.76: the stations an extension adds (Main.qml:642-654 syncExtensions), and a Select's unknown value

- syncExtensions(): for each enabled extension its stations go into the library as sources, under the station's own
  name, and the urls are remembered in `extStations` per extension. A station whose extension was switched off or
  removed leaves the library again, and a station added by hand is never taken away because only the urls this
  bookkeeping put there are removed. It runs once at startup and after every install, switch or removal, as the
  reference runs it on its `Extensions.onChanged` and at start.
- The station's name needed library.cpp's `m_names` map, which this port did not carry: the name shown for a source
  instead of its file name. It is in library.json now (`names`), read before the items are built and used when an
  item is made, so a station keeps its name across restarts.
- Select.qml:10: a Select whose value is not one of its options shows nothing (`root.current ? label : ""`). This
  port fell back to the default's raw value, which is why "Theme" read "dark" in lowercase once an extension theme
  was picked. It shows nothing there now, as the reference's Select does. (The reference's Theme row is a Segmented
  with none of its four buttons chosen; a Select cannot show that, and this port draws Theme as a Select.)

Still not carried, with the reason:
- SoundFonts from an extension (AudioPage.qml:43-44's "SoundFont from an extension"): this port has no MIDI engine,
  so a SoundFont would be listed and never used. The row stays drawn disabled with that reason.
- Fonts from an extension (Main.qml:643 subs.loadFonts(Extensions.fonts), and FontSelect.qml:11 listing them): the
  port has no subtitle font picker, so a loaded font could not be chosen. Both belong to that picker.

Verified by hand on the packaged 0.8.76 (captures read v0.8.76, window 1280x552 from the app's log, the state
/tmp/ys19 with the "freestations" extension adding two stations):
- at start: the library goes from 9 items to 11, the list carrying "Radio Swiss Jazz" and "Radio Swiss Pop", and
  library.json carrying both in `names` and both urls under `library` (ext-stations.png).
- with the extension switched off in state.json and the app started again: both stations are gone from the library
  (0 left) and `extStations` is {} (ext-stations-off.png).

### 0.8.77: the accent colour's swatches (GeneralPage.qml:20, controls/Swatches.qml, defaults.json:190)

- The row was drawn disabled ("Accent color" as a dead Select). It is now the reference's Swatches: a box on
  Theme.track, radius 7, its width the squares plus 10, 36 tall, the squares 26 with 6 between them and 5 in from
  the left; the chosen one carries a 2px ring in its own colour, 4 out from the square, radius 6; a click writes
  `accent`. The ten colours are defaults.json's own list, in its order.
- The row is 44 tall (SettingRow.qml's Math.max(42, the control's 36 + 8)), so the rows under it keep their place.
- The theme is built again on the change (0.8.75), so the accent reaches the whole interface at once: the play
  button, the slider fills, the switches, the rail and the ring.

Verified by hand on the packaged 0.8.77 (both captures read v0.8.77, window 1280x552 from the app's log, the state
/tmp/ys20 with no accent set):
- the row: ten squares on the track box with the first ringed (accent-swatches.png).
- after picking the blue (#2f62d6): the ring moved to it, settings.json carries `accent: #2f62d6`, and the play
  button, the interface-size slider's fill, the ON switch and the rail icons are blue (accent-blue.png).

### 0.8.78: Settings → Controls, the keyboard shortcuts are live (ControlsPage.qml, KeyCaps.qml, Playback.qml setKeys/keysFor/keyMap)

- All 46 rows were drawn dead ("No key engine"). They are now the reference's own: each action with its keys as key
  caps (KeyCaps.qml: 12px text, 20 around it, at least 34 wide, 32 tall, radius 6 on panel2 under a 1px line, the
  2px edge under it, "/" between two keys) and a Change button; the label of an action that has keys of its own is
  written in the accent colour. A row of 46 is 46 tall, the reset row 52.
- Change listens for the next key (the page's catcher): the caps are replaced by "Press a key…" blinking between full
  and 0.4 opacity, a second each way. Esc cancels, Backspace or Delete removes the key (the action then reads
  "No key"), and the new key leaves any other action that had it. The media keys stay with the action
  (`[key].concat(media)`). "Reset to defaults" sets `keys` to {}, the reference's own reset.
- The keys are read from `keys` in settings.json and reach the player: keyMap is keysFor over `actions` in order, so
  a rebound key belongs to the action it was given to. Playback.qml's `next` and `prev` had no arm in this port's
  run_action at all: they do now (step(1); prev seeks to 0 past 3 s, else step(-1)).
- The four media keys are drawn with this port's own play / next / previous / stop icons instead of ⏯ ⏭ ⏮ ⏹: neither
  font the port loads (Segoe UI, DejaVu Sans) has those characters, and a tofu box would be worse than the symbol.
- One behaviour not carried: in the reference a click that takes the focus away from the catcher ends the listening
  state (KeyCaps' catcher loses focus); here only Esc, a key press, or closing the window ends it.

Verified by hand on the packaged 0.8.78 (every capture reads v0.8.78 in its own title bar, window 1280x760 from the
app's log, the state /tmp/ys21 with no `keys` in settings.json):
- keys-default.png: the page as it opens, the ten first rows with their default caps.
- keys-listening.png: after Change on "Next": its caps gone, "Press a key…" in the accent.
- keys-rebound.png: after pressing z: the row reads Z / ⏭ and "Next" is in the accent; settings.json holds
  `"keys": {"next": ["z", "MediaTrackNext"]}` (the media key kept).
- keys-live.png: z in the player went to the next file (the title bar reads clip2.mp4), log "key z -> next".
- keys-bottom.png: the bottom of the page, the note and "Reset to defaults"; keys-reset.png: after the reset the
  row is back to N / > / ⏭ with its label in the normal colour and settings.json `"keys": {}`.

### 0.8.79: the right and middle button in the player (PlayerView.qml:239-281, ControlsPage.qml's Mouse section)

- "Right-click in player" and "Middle-click in player" were drawn unread. They are the reference's own Selects now,
  with its own options and its own defaults (right: Menu; middle: Nothing), and the actions run: fullscreen on / off,
  play / pause, stop, mute, quit. PlayerView.qml mouseAction() is the reference's own list; here each choice names the
  key action that does the same thing, so a mouse action and its key go through one path (the same run_action).
  With a choice other than Menu the menu stays under ⋯ in the title bar, as the reference's own note says.
- The middle button had no handling at all in this port; it has the reference's five choices now.
- "Scroll speed" (WheelScroll.qml: a notch is the system's lines × 24 px, scaled by the setting) is still drawn dead:
  this port's scrolling is egui's own, with no per-notch distance and no 160 ms glide to scale.

Verified by hand on the packaged 0.8.79 (each capture reads v0.8.79 in its own title bar):
- mouse-controls.png (window 1280x760 from the app's log, state /tmp/ys21 with rightClick=fullscreen and
  middleClick=mute): the Mouse section with both rows live, reading "Fullscreen on / off" and "Mute".
- mouse-mute.png (window 1280x760): after a middle click on the picture the player is muted - the mute icon in the
  control bar changed and the volume bar emptied, where the capture before it (keys-live.png, 0.8.78) had it filled.
- mouse-fullscreen.png (the whole 1340x900 screen; the app's log reads "window 1340x900"): after a right click the
  window is full screen, where it was 1280x760 before the click.

### 0.8.80: Scroll speed (ControlsPage.qml:69, Main.qml:1332-1333, System::setScrollSpeed, WheelScroll.qml)

- "Scroll speed" was drawn dead. It is the reference's own slider now (50-400, step 50, "%"), and it scales every
  list's wheel: the library grid and list, the side panels, the queue, the TV list, the quick panel, the settings page
  and its category list. The seek bar's wheel and the player's wheel are not scaled, as in the reference, where those
  have their own handlers.
- The reference sets Qt's lines-per-notch to `max(1, round(base * clamp(percent,25,500)/100))`, base being the
  system's own; Main.qml's own fallback when nothing is set is 150%. This port's lists take egui's wheel delta, so the
  same percentage scales that delta and 100% is egui's own notch; unset reads as 150%, the reference's fallback.
- Not carried: WheelScroll.qml's 160 ms OutCubic glide. A notch here moves the list at once, as it did before this
  change; the distance is what the setting changes.

Verified by hand on the packaged 0.8.80 (each capture reads v0.8.80 in its own title bar, window 1280x760 from the
app's log, state /tmp/ys21, the Controls page opened and three wheel notches over the page):
- scroll-slider.png (scrollSpeed 50): the row live, reading "Scroll speed 50%".
- scroll-50.png: after three notches at 50% the page stands at "Next" - two rows of the 46 on, where it opens at
  "Play / pause".
- scroll-400.png: the same three notches at 400% put the page at "Show / hide sidebar" - twenty rows on, eight times
  the distance of 50%, which is the ratio of the two settings.

### 0.8.81: Snapshots (Playback.qml:336-345, VideoPage.qml's Snapshots section, FolderRow.qml)

- The S key ("Snapshot") was bound and did nothing, and the Video page's two rows were drawn dead. Both work now.
- The reference does not ask libVLC for a picture: it keeps the last QVideoFrame it received and saves that as an
  image. This port does the same with the last picture libVLC wrote into the frame pool (the frame the stage draws),
  written as PNG or JPG with the `image` crate that was already in the tree for the thumbnails. The RV32 words are
  swapped the same way the stage swaps them, so the file has the picture's own colours.
- The name is the file's stem with \ / : * ? " < > | made "_", a space, and the place it plays at with ":" as "-"
  (short_fmt: "0:04" → "0-04"), then .png or .jpg from the setting. The folder is `snapshotDir` or, when that is
  empty, the system's pictures folder with the app's own name in it: the reference writes Pictures\Vela Player, this
  port writes Pictures/yPlayer, as its data folder is yPlayer and not "Vela Player". The folder is made if it is
  not there. The message over the picture is the reference's own: "Snapshot saved" or "Snapshot failed", and
  "Nothing to take a snapshot of" when nothing plays or the file is sound only.
- "Format" is the reference's Select (PNG / JPG) and "Folder" its FolderRow: the path read only, "Browse" (the
  system's folder dialog) and "Open" (the folder in the file manager). The reference's Pro gate on snapshot() does
  not apply: without a store, Store.pro is always true, as it was for the theme and the accent colour.

Verified by hand on the packaged 0.8.81 (every capture reads v0.8.81 in its own title bar, window 1280x760 from the
app's log, state /tmp/ys21):
- snapshots-page.png: the Video page's Snapshots section, Format reading PNG and the Folder row showing
  /home/sandbox/Pictures/yPlayer with Browse and Open.
- snapshot-osd.png: after S over a playing file, "Snapshot saved" over the picture.
- snapshot-saved.png is the file itself, copied out of the folder the app wrote it to:
  "a very long file name that reaches the edge of the panel row 0-04.png", 320x258, the clip's frame at 0:04; the
  app's log reads `snapshot: /home/sandbox/Pictures/yPlayer/a very long file name that reaches the edge of the
  panel row 0-04.png saved`.

### 0.8.82: the preferred audio language (AudioPage.qml:23-26, Engine.qml:128-129, Subtitles.cpp langCodes)

- "Preferred language" in Settings → Audio was drawn dead. It is the reference's own TextField now, and what is typed
  is written to `audioLang` as it is typed (the reference writes on editingFinished; the value only matters at the
  next open, so the effect is the same). The row is the last section of the Audio page to need it; the same row in
  Settings → Subtitles and in the quick panel stays drawn dead, because the embedded subtitle track is not chosen by
  language in this port yet.
- Subtitles.cpp langCodes() is ported: codes, three-letter codes and language names, English or native, are accepted
  ("English, Nederlands, ger" → en, nl, de). The reference builds its name table from QLocale at the first call; this
  port has no Qt locale data, so the names are written out (LANG_NAMES) with the reference's own extra aliases.
- Engine.qml:128-129: the codes' first two letters, joined by "," , go to libVLC as the media option
  `:audio-language=`, on the very first open too (the port starts libVLC on a worker thread there, and that path had
  its own open call).
- Measured, and it is libVLC's own behaviour, not this port's: on a test file with a French track first and an
  English second, with `audioLang` = "en", the log shows `open: audio-language=en` and libVLC 3.0.16 still plays the
  file's first (French) track. The reference passes the same option to the same libVLC, so the call is the same one;
  whether libVLC honours it is its own affair. Recorded here so nobody reads the row as doing more than it does.
- One more thing carried: Escape in a settings text field leaves the field and keeps the window open (the reference's
  KeyFilter does the same); before this, Escape closed the settings window from inside a field.

Verified by hand on the packaged 0.8.82 (every capture reads v0.8.82 in its own title bar, window 1280x760 from the
app's log, state /tmp/ys22, library /tmp/lib5):
- audio-lang.png: Settings → Audio, "Preferred language" holding "en", the window still open after Escape, and
  settings.json reads `"audioLang": "en"`.
- audio-tracks.png: the quick panel's Audio tab over dual.mp4 (French first, English second) reading
  "Track 1 - [French]"; the log line for that open reads `open: audio-language=en`.

### 0.8.83: the preferred subtitle language (SubtitlesPage.qml:13-18, QuickPanel.qml:206, Subtitles.qml:74)

- "Preferred language" on the Subtitles page and the same row in the quick panel were drawn dead. Both are the
  reference's TextField now, writing `subLang` as it is typed.
- Subtitles.qml:74 (setup): the first embedded track whose language is one of the preferred ones is selected by
  itself; the same row in `refreshTracks` does it again when the probe arrives after the file. This port looks for the
  language once per file, when libVLC first reports the file's subtitle tracks, and selects the match.
- Two differences, both here because of where the port gets its data. The reference reads the language from the probe
  (`info.subs[].lang`, ffmpeg's own "(eng)"); this port's subtitle track list is libVLC's own, whose description reads
  "Track 2 - [French]", so the code is matched against the English name of the language and against the bracketed
  code. And the reference skips bitmap tracks (it draws text subtitles itself); libVLC's description does not say
  whether a track is bitmap, so this port does not skip them - a file whose only matching track is a bitmap one gets
  it, where the reference would leave the subtitles alone.
- Verified by hand on the packaged 0.8.83 (both captures read v0.8.83 in their own title bar, window 1280x760 from
  the app's log, state /tmp/ys23, library /tmp/lib6): subs-page.png is the Subtitles page with the row live;
  subs-tracks.png is the quick panel's Subtitles tab over subs.mkv - a file whose first subtitle track is English and
  whose second is French - with `subLang` = "fr" reading "Subtitle track: Track 2 - [French]" and "Preferred language:
  fr", where the file's own default is the English track. The app's log for that open reads
  `subtitles: preferred language -> track 2 (Track 2 - [French])`.

### 0.8.84: the filled play/pause triangle, and a Select's popup over what it covers (Icons.js:7-8, Icon.qml, ControlBar.qml:25-45)

- The control bar's play/pause were drawn with the reference's outline glyphs (`play`, `pause`), where the reference
  uses `play_fill` / `pause_fill` with `filled: true` - which in Icon.qml means `fill = color, stroke = none`. So the
  triangle read as a thin outline on the accent button instead of the solid one she cropped. This port now carries the
  reference's two filled paths (Icons.js:7-8, `M6 4l14 8-14 8z` and `M6 4h4v16H6zM14 4h4v16h-4z`) as `play_fill` and
  `pause_fill`, and draws them filled in the same three places the reference does: the control bar (ControlBar.qml:35,
  14x14 in the 46x26 accent button, colour `accentText`), the player's centre flash (PlayerView.qml:308, 26) and the
  library card's badge (Card.qml:84). The outline glyphs stay for the places the reference uses them.
- Her second defect: with the Theme Select open, Dark would not take the click. The reference's Select is a Qt Popup,
  which is its own window and always receives the click before anything under it. This port drew the row list inline in
  the page's own layer, so every widget painted after the Select - its own field, and the row below it (the "Theme from
  an extension" Select) - sat on top of the open list for hit-testing, exactly the widget below it that she pointed at.
  The list is now its own layer (`egui::Area` at `Order::Foreground`), so an open Select takes the click above
  everything drawn under it, wherever it lands. That one change covers every Select in the app (Theme, Theme from an
  extension, Interface language, Start page, Seek step and the rest), since they all go through the same `select()`.
- Verified by hand on the packaged 0.8.84, window 1280x760, state /tmp/ys25 (light theme, accent #ff0033), library
  /tmp/lib6, version v0.8.84 in each capture's own title bar: play-crop-4x.png is the control bar's play button at 4x,
  a solid triangle on the accent button; theme-popup.png is General with the Theme list open, the list covering the row
  under it; theme-dark-after.png is the same window after clicking the list's first row - Dark - with the window dark
  and the field reading "Dark", and settings.json then holding `theme: "dark"`. The same run confirmed Black and Light
  in the list and the Start page Select's first row take their clicks the same way.

### 0.8.85: the aspect ratio - fitted, filled or stretched (PlayerView.qml:56-78, VideoPage.qml:11, QuickPanel.qml:116, Main.qml:1230)

- `aspect` was drawn dead in three places (Settings -> Video "Default aspect ratio", the quick panel's "Aspect ratio",
  the picture's right-click menu under "Aspect ratio"). All three are the reference's now, off one setting:
  - Settings -> Video: the reference's Select over `""` / `fill` / `stretch`, reading Default / Fill (crop) / Stretch.
  - Quick panel -> Video -> Picture: the same Select (the reference gives it a 160px field there; this port's panel uses
    its own field width for every row).
  - The picture's menu: the three rows, the current one checked, each one `Settings.set("aspect", v)` - a checked row,
    enabled, not the greyed row with a fixed check that this port drew before.
- The geometry is PlayerView.qml:56-78 taken as it stands: `ar` is the visible part's width over its height, `wide` is
  the stage wider than that, and the box is `height * ar` by `height` when the stage is wider than the picture (or the
  picture is filled), `width` by `width / ar` otherwise; stretched, the box is the stage itself. The picture is the box
  times the whole picture over the visible part, and the stage clips what a filled picture pushes out of it
  (`clip: true`).
- Two differences, both recorded rather than papered over:
  - The reference's `cw`/`ch` come from the crop: one's own Video -> Crop, else the black bars Vela found itself
    (#137, `autoCrop`). Neither is built in this port yet, so the visible part is the whole picture and the crop terms
    are 0. When they are built, the two lines that use them are already here.
  - The reference puts the subtitles on the stage (`SubtitleView` at PlayerView.qml:297, `anchors.fill: parent`); this
    port anchored them to the picture's own box, which only showed while every picture was fitted. They are on the
    stage now, so filling or stretching the picture does not move them. This is a divergence this port had, corrected
    here - not a change to the reference.
- Verified by hand on the packaged 0.8.85, window 1280x760, state /tmp/ys26, library /tmp/lib7 (one 640x480 file,
  four-three.mp4, so a 4:3 picture in a 1280x664 stage), v0.8.85 in each capture's own title bar:
  - asp-page.png: Settings -> Video with "Default aspect ratio" live, reading Default.
  - asp-popup.png: the same row's list open - Default, Fill (crop), Stretch - covering the Deinterlacing row under it.
  - asp-fit.png: fitted. Measured on the capture: the picture's ink runs x 194-1085 (892 px wide), so the stage is
    letterboxed left and right.
  - asp-fill.png: after picking Fill (crop), settings.json `aspect: "fill"`. Measured: ink runs x 0-1279, the whole
    stage width - the picture is scaled up to fill and cropped top and bottom, no bars left.
  - asp-stretch.png: after picking Stretch, `aspect: "stretch"`. Measured: ink runs x 0-1279 and y 36-699, the whole
    stage - the picture stretched to it.

### 0.8.86: the black bars inside the picture, found and removed (vlcplayer.cpp contentOf/sampleBars/autoCrop, PlayerView.qml:64-78, VideoPage.qml:15, QuickPanel.qml:117)

- "Remove black bars automatically" was drawn dead in Settings -> Video and in the quick panel's Video tab. Both are
  the reference's Toggle over `autoCrop` now, and Main.qml:596's binding is here too: every frame the stage hands
  `Settings.values.autoCrop` to the player (`set_auto_crop_on`), which clears what it found when the setting changes.
- The finding is vlcplayer.cpp taken as it stands:
  - `contentOf()`: a row (or a column) is a bar when at most 1 % of it - every second pixel - is not black. The top
    and bottom rows are walked first, then the left and right columns over the band that is left. A frame that is
    black nearly everywhere (a fade, a dark scene) or that shows only a small part (a logo on black) is no answer:
    the content has to keep more than half in both directions.
  - `sampleBars()`: one frame a second of playing time; the bars are what the frames from at least three moments agree
    on (the union of their content, so a later bright scene can only make a bar smaller), the last 30 kept.
  - `autoCrop()`: a bar under 1 % is noise or an encoder's edge, and the numbers are even, like the picture.
- The crop is used where PlayerView.qml:64-78 uses it: the visible part is the picture minus the bars, `sx` is the
  picture's size over the frame's, the box is that part's shape, and the picture is drawn the box times the whole
  picture over the visible part, moved out by the crop on the left and the top. So a cropped picture is scaled up and
  the stage's clip takes what falls outside.
- Differences, recorded rather than smoothed over:
  - The reference reads the frame's Y plane and calls a pixel bright above 32 on the video range (16…235). This port
    takes RV32 from libVLC, so the luma is worked out from R, G and B (`(77 R + 150 G + 29 B) >> 8`) and compared with
    the same 32. A picture whose colours sit right at the threshold could read differently from the reference.
  - The reference's frame can be a size of its own (640x386 for a 640x360 picture) and it maps the bars from the frame
    to the picture's pixels. In this port libVLC hands over the decoder's own size, so frame pixels are picture pixels
    and `sx` is 1; the mapping is kept (with `of == to`) so the code stays the reference's.
  - This port has no Video -> Crop, so "your own crop goes first" has nothing to go first yet: the bars are the only
    crop. When Crop arrives, the `ownSet`/`ownCrop` terms of PlayerView.qml:66-72 go in front of these.
  - A log line when the bars change (`autocrop: content l=… t=… r=… b=…`) is this port's own, for the captures below;
    the reference only emits its `autoCropChanged` signal.
- Verified by hand on the packaged 0.8.86, window 1280x760, state /tmp/ys28, library /tmp/lib8 (letterbox43.mp4: a
  640x360 picture inside a 640x480 frame, 60 black rows above and below), v0.8.86 in each capture's own title bar:
  - crop-page.png: Settings -> Video with "Remove black bars automatically" live (OFF).
  - crop-off.png: before the toggle. Measured on the capture: the picture's ink runs x 194-1085 (892 px) and
    y 117-627 (511 px) - the 4:3 frame fitted by height, the bars inside it black on the black stage.
  - crop-on.png: after the toggle (settings.json `autoCrop: true`). Measured: the ink runs x 46-1233 (1188 px) and
    y 36-699 (664 px) - the bars are gone and the picture is scaled up to the stage. The log for that run reads
    `autocrop: content l=0 t=60 r=639 b=421`: the frames agree the picture starts at row 60 (the bar is 60 rows) and
    ends at row 421 rather than 419, because the test pattern's own last two rows are dark - a dark row at the edge of
    the picture is indistinguishable from a bar, and the reference cuts it the same way.

### 0.8.88: the quick panel's scrollbar in its own gutter, not over the widgets (QuickPanel.qml:85-95, controls/ScrollBar.qml)

- Her defect, in her words: "Scrollbar over widgets!!" - in the quick panel's Video -> Picture tab the value column
  (Stretch, the OFF toggles, 0°, 1×, "0 px", the 100 % of the sliders) was cut at the panel's right edge. The
  scrollbar was drawn on top of the rows' last 10 px instead of beside them.
- What the reference does (QuickPanel.qml:85-95): the tab body is a `Flickable` with `contentHeight:
  content.implicitHeight + 10`, `clip: true`, `boundsBehavior: Flickable.StopAtBounds`, and `C.ScrollBar.vertical:
  ScrollBar {}` attached - the bar is a child of the flickable, at its right edge, 10 wide (controls/ScrollBar.qml:
  implicitWidth 10, padding 2, a 6px Theme.panel3 thumb with round ends, minimumSize 0.05, `policy: AsNeeded`). The
  content is inset by it: the Loader is `body.width - 26` (QuickPanel.qml:93, "18px padding, then the scrollbar at the
  edge") and each page's Column is `body.width - 10` (QuickPanel.qml:100, 114, 179, 202) - so the rows stop exactly
  where the bar begins, and a row's right-aligned control is never under it. A tab click also sets `body.contentY = 0`
  (QuickPanel.qml:80), which this port already did with its scroll position.
- This port had every part of that except the gutter: `draw_plan` was handed the same rect for the rows and for the
  bar, so the rows ran to the body's right edge and the bar (drawn last, on the flickable's own edge) sat on their
  last 10 px. The rows are now laid out in the body minus the bar's 10 px and the bar keeps the body's right edge;
  nothing else about the panel changed - the same 400px panel (`Math.min(400, ctl.width - 24)`), the same 18px left
  inset and 2px right inset, the same 44px tab strip and 46px foot.
- Measured on the packaged 0.8.88, window 1280x760, light theme with accent #ff0033, state /tmp/ys25, library
  /tmp/lib7 (qp-fixed.png, v0.8.88 in its own title bar): the panel spans x 868-1268, the rows' right-aligned values
  end at x 1256, the bar's thumb sits at x 1258-1262 inside its 10px zone (1256-1266), and the panel's edge is 1268 -
  every value ("Default", OFF, 0°, 1×, "0 px", 100 %) is whole. Before the fix the rows ran to 1266 and the thumb was
  drawn over their last 10 px.
- Still not proven, and not claimed by this build: the HDR-to-SDR map (#154). Its code is in the tree - probe.rs reads
  `smpte2084` / `arib-std-b67` into `hdr`, the cache key moved to v4 so every file is read again once, main_window
  keeps `cur_hdr` for the file that plays, and player_view.rs carries videofx.frag's pqToNits / hlgToNits / toSdr on
  the CPU - but two captures with the setting on and off came out pixel-identical, so it does not reach the picture
  yet. Both "HDR to SDR" rows stay drawn dead at the reference's 0.4 until it does.

### 0.8.89: HDR to SDR (videofx.frag's toSdr, library.cpp hdrOf, Main.qml:603, VideoPage.qml:13, QuickPanel.qml:118)

- Both "HDR to SDR" rows (Settings -> Video and the quick panel's Picture section) are live now, over `hdrToSdr`,
  on by default as the reference's defaults.json has it.
- Where the reference gets its answer: `library.cpp hdrOf()` reads ffmpeg's description of the video stream -
  "smpte2084" is PQ (HDR10, Dolby Vision's base layer), "arib-std-b67" is HLG, anything else is not HDR. This port's
  probe does the same and keeps it in `hdr`; Main.qml:603's `hdr: Settings.values.hdrToSdr !== false && pb.info.hdr`
  is `cur_hdr` here, read from the probe cache when a file opens.
- The mapping is videofx.frag's, moved to where this port turns a frame into a texture (the reference does it in its
  video shader): `pqToNits()` / `hlgToNits()` to light, SDR white at 203 nits, the extended Reinhard curve that rolls
  the highlights off towards 1000 nits, BT.2020 to BT.709, then the sRGB curve.
- A bug of this port's own, found and fixed before it shipped: GLSL's `mat3(a, b, c, ...)` takes COLUMNS, and the
  matrix was first read as rows - a grey ramp came out magenta (190, 98, 160 where the picture is grey). Read as
  columns, each row adds up to 1, which is what keeps a grey grey.
- Differences, recorded:
  - The reference hands the shader BT.2020 R'G'B' after Qt applied only the matrix; this port takes RV32 from libVLC,
    so the matrix and the YUV conversion are libVLC's, and the curves act on what it produced. A picture whose
    highlights libVLC clipped cannot be recovered here.
  - The reference does this on the GPU; this port does it per pixel on the CPU, once per frame it turns into a
    texture. That is a cost the reference does not pay.
  - The cache key moved from "v3:" to "v4:" so every file is read once more and gets its `hdr` - the reference's
    checkHdr() does the same job one file at a time.
- Verified by hand on the packaged 0.8.89, window 1280x760, state /tmp/ys30, library /tmp/lib10 (ramp.mp4: a
  1280x720 horizontal black-to-white ramp, 10-bit, flagged bt2020/smpte2084, so ffmpeg calls it HDR10), v0.8.89 in
  each capture's own title bar:
  - hdr-page.png: Settings -> Video with "HDR to SDR" live and ON.
  - hdr-on.png (the same run, before the toggle) and hdr-off.png (after clicking the row off, settings.json
    `hdrToSdr: false`), sampled at y=400 across the ramp: x=400 49,45,48 vs 67,65,67; x=640 160,151,157 vs 129,127,129;
    x=880 255,246,255 vs 189,187,189. The mapped ramp is neutral (R, G and B within 9 of each other, so no colour
    cast) and its midtones and highlights sit higher, which is the curve doing its work; unmapped, the same ramp reads
    as libVLC left it.

### 0.8.90: Rotate, Zoom and Mirror (PlayerView.qml:71-78, QuickPanel.qml:119-121, Main.qml:1233-1234)

- The quick panel's Picture section had Rotate, Zoom and Mirror drawn dead; the player's own menu had "Rotate 90°"
  and "Mirror" the same. All five are live now, over the reference's own settings: `vf.rotate` (0/90/180/270),
  `vf.zoom` (1/1.25/1.5/2) and `vf.mirror`.
- The picture follows PlayerView.qml:71-78: the box carries `rotation: vf.rotate` and `transform: Scale { xScale:
  vf.zoom * (vf.mirror ? -1 : 1); yScale: vf.zoom }`, both about the box's centre. A rotated picture therefore
  overflows its box and the stage's clip takes what falls outside - the box keeps the aspect ratio's shape, it does
  not turn with the picture. This port draws the picture as a textured quad whose four corners go through that same
  scale, mirror and rotation, clipped to the stage; with none of the three set it still draws the plain rectangle.
- Differences, recorded:
  - Qt applies `rotation` and the `transform` list in its own order and around `transformOrigin` (the box's centre);
    this port scales, mirrors and then turns about that same centre. For quarter turns - the only rotations the
    reference offers - the two orders give the same picture.
  - The reference's `vf.crop` (Video -> Crop: a grid of Top/Bottom/Left/Right fields with linked pairs, its own
    widget in QuickPanel.qml:122-160) is still drawn dead here: it is a widget of its own and it comes with the
    stage's crop terms, which are already in place from 0.8.86's black bars. Logged, not silently skipped.
- Verified by hand on the packaged 0.8.90, window 1280x760, state /tmp/ys28, library /tmp/lib7 (four-three.mp4, a
  4:3 picture in the 1280x664 stage), v0.8.90 in each capture's own title bar:
  - vf-page.png: the quick panel's Picture section with Rotate reading 0°, Zoom 1× and Mirror OFF, all live.
  - vf-rotate90.png: after picking 90° in the Rotate list (settings.json `vf.rotate: "90"`). Measured: the picture's
    ink runs x 304-975 (672 px wide) and the full height of the stage - the 4:3 picture turned on its side, clipped
    top and bottom by the stage, where before the turn its ink ran x 194-1085 (892 px).
  - vf-zoom2.png: with `vf.zoom: "2"` (and the 90° still on) the ink covers the whole stage, x 0-1279.
  - vf-mirror.png: with `vf.rotate` and `vf.zoom` back to 0/1 and Mirror ON from the panel's toggle
    (settings.json `vf.mirror: true`), the colour bars run in the opposite order - cyan, magenta, blue where the
    picture has red, green, yellow at its left.

### 0.8.91: Video -> Crop, the four fields and their link buttons (QuickPanel.qml:122-160, PlayerView.qml:64-72)

- The quick panel's Crop row was drawn dead; it is the reference's crop grid now: a "Crop" label row, then a Grid of
  three cells a line - two 38 tall fields and a 30 wide link button, 8 apart, 8 under the last line. A field is
  Theme.track with its name at x=12, a 50 wide right-aligned number before the "px" unit 12 in from the right, and it
  takes digits only, 0 to 2000 (the reference's IntValidator). The link button joins a pair: while it is on, typing in
  Top sets Bottom to the same number, and Left/Right the same way (QuickPanel.qml:145-147).
- The stage takes it as PlayerView.qml:64-72 does: your own crop comes first (`ownSet || !autoCrop ? ownCrop :
  autoCrop()`), so a crop you set wins over the black bars found in 0.8.86, and the box's shape is the cropped part's.
- Verified by hand on the packaged 0.8.91, window 1280x760, state /tmp/ys28, library /tmp/lib7 (four-three.mp4, a 4:3
  picture), v0.8.91 in each capture's own title bar:
  - crop-grid.png: the grid - Top 0 px, Bottom 0 px, Left 0 px, Right 0 px, with a link button beside each pair.
  - crop-applied.png: after typing 120 into Top (settings.json `vf.crop.t: "120"`), the picture's top 120 rows are
    gone and it is scaled to the cropped shape: measured, the ink now runs x 46-1233 (1188 px) against x 194-1085
    (892 px) before the crop, and the file's own time overlay at the top-left is cut away.
  - crop-grid-linked.png: with the Top/Bottom link on (the button in the accent colour) typing 40 into Top left the
    settings at `vf.crop.t: "40"` and `vf.crop.b: "40"`; the Left/Right link stayed off and its fields at 0.
- Not ported, and logged: the reference's link button is an IconButton with a tooltip; this port draws it with the same
  16px "link" icon and the same on-state colour but keeps its tooltips where it keeps every other one. And the four
  fields carry no placeholder or unit validation beyond digits and the 0-2000 clamp the reference gives them.

### 0.8.92: the colour filters - brightness, contrast and saturation (videofx.frag's main(), QuickPanel.qml:163-167)

- Why these are not a Pro feature here: controls/ProLock.qml's own header says "Without a store (the desktop) Store.pro
  is always true" - the reference's desktop build shows its filter rows and hides the ProLock card. So the three
  sliders the quick panel's Filters section carries are live now: Brightness 0-200 %, Contrast 0-200 %, Saturation
  0-300 %, over `vf.brightness` / `vf.contrast` / `vf.saturate`, 100 % by default as defaults.json has them.
- The maths is videofx.frag's main() in order: `c *= brightness`, `c = (c - 0.5) * contrast + 0.5`, then the
  saturation matrix. That matrix is written in GLSL's column order and is read as columns here too - each row adds up
  to 1, which is what keeps a grey grey at any saturation (the same trap as the BT.2020 matrix in 0.8.89).
- Still drawn dead, and logged: "Sharp upscaling" (it needs the RCAS pass at the picture's own size), the collapsed
  groups the reference keeps under the three sliders (Hue, Gamma, Sharpen, Film grain, and the color effects:
  Negative, Posterize, Grayscale, Sepia), and the Video page's own Filters section. Their settings are read by nothing
  in this port yet.
- Verified by hand on the packaged 0.8.92, window 1280x760, state /tmp/ys28, library /tmp/lib7 (four-three.mp4, the
  colour bars), v0.8.92 in each capture's own title bar:
  - vf-filters.png: the quick panel scrolled down to Filters with Brightness, Contrast and Saturation live at 100 %
    (and the wheel scrolling the body, the bar in its gutter).
  - vf-sat0.png with `vf.saturate: "0"` and vf-sat200.png with `vf.saturate: "200"`, sampled at y=300: x=400
    182,182,182 against 0,255,0; x=640 49,49,49 against 36,36,219; x=880 49,49,49 against 238,0,255. At 0 the picture
    is neutral grey (R, G and B equal, so the matrix is not pulling a colour cast), at 200 the bars are pushed apart.

### 0.8.93: the Subtitles tab's Size and Background (QuickPanel.qml:223 and 226)

- Two more rows of the Subtitles tab's Appearance section are live, read from the same reference lines: Size
  (Slider 50-250, `path: "subSize"`, `fmt: v + "%"`) and Background (Slider 0-100, `path: "subBg"`, `fmt: v + "%"`),
  both stored in settings.json under those exact keys with the reference's defaults - 100 % and 60 %.
- Size is the text's height as a percentage of the reference's base (a subtitle font of 22 px at 100 %), and
  Background is the opacity of the box drawn behind the text, over the reference's own padding.
- Still drawn dead, and logged: the "Font" row (QuickPanel.qml:222, a FontSelect over the machine's font list),
  "Text color" (224) and "Outline color" (225, ColorFields), and the whole Synchronization section above them
  (Subtitle delay 213-215, Subtitle speed, Duration factor). Their settings are still read by nothing in this port.
- Verified by hand on the packaged 0.8.93, window 1280x760, state /tmp/ys31, library /tmp/lib6 (subs.mkv with its
  English track), v0.8.93 in each capture's own title bar. The player sits paused at time 0 on open, so each run
  presses the control bar's play button first - the cue runs 0.5-9.0 s:
  - subs-small.png with `subSize: "80"` and subs-large.png with `subSize: "225"`: the same cue, measured across the
    text's ink, 362 px wide and 25 px tall at 80 % (x 460-821, y 634-658) against 1026 px wide and 71 px tall at
    225 % (x 133-1158, y 571-641) - 2.83 and 2.84 against the 2.81 the two settings ask for.
  - subs-bg60.png with `subBg: "60"` and subs-bg0.png with `subBg: "0"`: the same cue and the same size, the dark
    box behind it 386 px wide and 35 px tall at 80 % (x 447-832, y 627-661); a pixel inside the box, clear of the
    glyphs, reads 101,0,102 over a magenta 252,1,254 - 0.6 of it, which is the 60 % the row says.
  - At 225 % the line is 1026 px wide and reaches x 133-1158, over the black pillars either side of the picture.
    That is the reference's own behaviour: SubtitleView.qml:297 fills the stage (`anchors.fill: parent`), and its
    Text wraps at `parent.width - 20` of a column 90 % of the stage wide (SubtitleView.qml:14, 37-38), so a line
    narrower than that is drawn whole, across the pillars.

### 0.8.94: the Subtitles tab's Synchronization section (QuickPanel.qml:213-221)

- The three rows under Synchronization are live, on Subtitles.qml's own session values rather than on settings:
  "Subtitle delay" (Slider -60..60, step 0.05, `center: true`, value `sb.delay`, `fmt: v.toFixed(3) + " s"`,
  `onMoved: sb.delay = v; ctl.player.setSpuDelay(v)`), the -10 s / 0 s / +10 s scale under it (QuickPanel.qml:216-218),
  "Subtitle speed" (0.5..2, step 0.001, `sb.speed`) and "Duration factor" (0..5, step 0.05, `sb.dur`). Like the
  reference they go with the run and are not written to settings.json.
- The cue maths is Subtitles.qml:266-268 as written: `t = time / 1000 - delay`, `sp = speed || 1`, and every cue with
  `t >= c.s / sp && t <= c.e / sp + dur`, its lines joined with a newline. The duration factor was already read from a
  `subDur` setting by this port; it is now the session value the slider moves, as in the reference.
- The delay also goes to libVLC itself, as VlcPlayer::setSpuDelay does (QuickPanel.qml:214): microseconds, only when
  the number changed, and only while a subtitle track is on. The keyboard and menu nudges (Subtitles.qml nudge(),
  G / H) send it too, as the reference's do.
- Still drawn dead, and logged: the rest of the tab - Load file, Search online, Live subtitles, Font, Text color and
  Outline color. And a slider here has no editable value box yet: Slider.qml `box: true` puts the number in a bordered
  110px field that can be typed into, and this port draws every slider's value as plain text on the row.
- Verified by hand on the packaged 0.8.94, window 1280x760, state /tmp/ys31, library /tmp/lib6 (subs.mkv with its
  English track, one cue 0.5-9.0 s), v0.8.94 in each capture's own title bar:
  - qp-sync.png: the Synchronization section with the delay at 0.000 s (its thumb centred on the -60..60 track and
    nothing filled), the -10 s / 0 s / +10 s scale, Subtitle speed 1.000 and Duration factor 0.000 s.
  - subs-delay3900.png: the delay dragged to 3.900 s - the same moment of the same file with the cue gone, 0 white
    pixels in the subtitle's band (x 330-870, y 620-670) against 1584 in the frame before the drag.
  - subs-delayneg.png: the delay dragged back to -0.950 s - the cue back, 1584 white pixels again, which is the same
    cue at `t = time - (-0.95)` inside 0.5-9.0 s: the sign of the delay is the reference's (positive shows the cue
    later).
- Not verified, and stated as such: in every capture of this run the control bar's clock read 00:00:00 and its seek
  thumb sat at the left while the picture played, so the captures show the delay's effect at a fixed clock, not the
  clock itself. That clock is the next thing to look at.

### 0.8.95: Text color and Outline color (controls/ColorField.qml, QuickPanel.qml:224-225, SubtitlesPage.qml:23-24)

- Both colour rows are live, in the quick panel's Subtitles tab and in Settings → Subtitles: ColorField.qml's own
  control - a 180x34 box on the track colour with a 1px border (the accent while it is being typed in), the value's
  hex at its left in upper case, and a 28x26 chip of the colour 4 in from the right. Typing ends on Enter or on a
  click outside; a value that matches `^#[0-9a-f]{6}$` is stored in lower case, anything else puts the old value
  back - the reference's `onEditingFinished`, verbatim.
- The chip is the one part that cannot work yet: ColorField.qml opens Qt's ColorDialog on a click, and this port has
  no colour dialog at all. The chip is drawn at the reference's shape and shows the colour, and a click on it says so
  in the log ("this port has no colour dialog - type the hex value in the field"), which is what this file records
  instead of leaving it silently dead.
- Verified by hand on the packaged 0.8.95, window 1280x760, state /tmp/ys32, library /tmp/lib6 (subs.mkv, one cue
  0.5-9.0 s), v0.8.95 in each capture's own title bar:
  - colour-fields.png: the quick panel's Appearance section with Text color #FFFFFF (white chip) and Outline color
    #0C0C0C (near-black chip), the reference's own defaults.
  - colour-red.png: after clicking the Text color field, seven backspaces, typing `#ff0000` and Enter - the field
    reads #FF0000 with a red chip, settings.json holds `"subColor": "#ff0000"`, and the cue on the picture is red.

### 0.8.96: the subtitle Font (pages/FontSelect.qml, QuickPanel.qml:222, SubtitlesPage.qml:21)

- The Font row is live in the quick panel's Subtitles tab and in Settings → Subtitles: FontSelect.qml's own list -
  the fonts you added, the extension fonts, its nine defaults (Segoe UI, Inter, Arial, Verdana, Tahoma, Georgia,
  Trebuchet MS, Consolas, Comic Sans MS), then every family installed on the computer, then the value in use, each
  once and in that order - writing `subFont`. The subtitles are then drawn in that face
  (SubtitleView.qml:41 `font.family: Settings.values.subFont || "Segoe UI"`).
- The reference asks QFontDatabase::families() (subtitles.cpp:357). This port has no font database, so `src/fonts.rs`
  reads the families out of the font files themselves: the sfnt `name` table's Windows/English records, nameID 16 over
  nameID 1, in every .ttf/.otf/.ttc under the system's font folders (C:\Windows\Fonts and the per-user one on Windows,
  /usr/share/fonts, /usr/local/share/fonts, ~/.fonts, ~/.local/share/fonts on Linux, the three Library/Fonts on macOS).
  A family with no readable file stays in the list and falls back to the interface's face.
- The chosen face is loaded into egui under the family name "sub" and used for the subtitle only; the interface keeps
  the system UI font. Loading a font rebuilds egui's atlas, so it happens once per change, and a frame only asks for
  the "sub" family when egui reports it has it - asking earlier is a panic in epaint, which is how this build's first
  attempt died on C059.
- Select.qml's popup is now the reference's own: `implicitHeight: Math.min(contentHeight, 320)`, clipped and scrolled
  by the wheel, opened above the box when the window has no room below, and the choice in use carries a check at its
  right (MenuItem `checked`). Before this the port drew every option of every Select at once - fine for four, a
  two-hundred-row list off the window for the fonts.
- Verified by hand on the packaged 0.8.96, window 1280x760, state /tmp/ys33, library /tmp/lib6 (subs.mkv, one cue
  0.5-9.0 s), v0.8.96 in each capture's own title bar:
  - font-list.png: the Font select open on the quick panel's Subtitles tab - the nine defaults in the reference's
    order with the check beside Segoe UI, then the machine's own families (C059, Caladea, …), the list clamped.
  - font-before.png with `subFont: "Segoe UI"` (not installed on this machine, so the interface's face) against
    font-after.png after picking C059 in that list: the same paused frame of the same cue, the first in the port's
    sans face and the second in C059's serif, and settings.json holds `"subFont": "C059"`.

### 0.8.97: "Load file" (QuickPanel.qml:207, Main.qml:675 subDlg, Main.qml:685 addSubtitleFile)

- The quick panel's Subtitles tab "Load file" button is live: it opens the native file dialog the reference opens
  ("Add subtitle file", filters "Subtitles (*.srt *.vtt *.ass *.ssa *.sub *.lrc)" and "All files (*)"), starting in the
  folder of the file that plays, and with nothing playing it says "Play something first" as Main.qml:685 does. A pick
  replaces the subtitle of the running file - the same two steps a dropped subtitle file takes in this port. The
  reference runs the pick through its bundled ffmpeg to WebVTT; this port's reader (crate::subtitles::load_async)
  takes the file as it is, which is the reader every subtitle in this port already goes through.
- A cancelled dialog leaves the subtitles exactly as they were: the row logs "load subtitle: cancelled, the subtitles
  are unchanged" and nothing else happens.
- Also fixed here, because this is the first live Action button in a panel: Button.qml's own colours - panel2 with a
  1px line border, panel3 when hovered, 32 tall. It was drawing the panel's own colour, so the button was invisible
  on the panel it sat on (the disabled rows beside it were the only ones you could see).
- Not photographed, and said so: this Linux test machine has no xdg-desktop-portal, so rfd's dialog never appears -
  a click on the row leaves the dialog thread waiting and no file can be picked here. On Windows the same call is the
  native dialog. So the button, the filters, the cancel path and the load path are in the build, but the dialog and
  the pick are unproven on this box; what is proven is the row itself (subtitle-load.png: "Load file" drawn as a real
  button beside the greyed Search online and Live subtitles rows) and the reader the pick feeds, which is the same
  one that draws the cue in every other capture in this file.

### 0.8.98: the design credit leaves the title bar, no console windows on Windows, the font scan off the main path

- Her decision, in her words: «وحيد هاد الاسم من شريط العنوان، يبقى في about» - "Ontwerp: Juxtopposed" is gone from the
  title bar. The centre now carries what the reference's own title bar carries (Main.qml:952-956): the playing file's
  name, or the app's name, plus the version, which stays for now so two builds are told apart in a screenshot. The
  credit is where the reference puts it, About → Credits → Design (AboutPage.qml:45), which this port already had in
  exactly that form.
- Windows console windows, her other report ("many cmd windows appear on first launch"): every child process this app
  starts on Windows now carries CREATE_NO_WINDOW (0x08000000), through src/proc.rs. Three of the four spawn sites were
  missing it - probe.rs run_ffmpeg (the probe), probe.rs run_capture (the thumbnails) and subtitles.rs load_async (the
  ffmpeg that turns a subtitle file into WebVTT) - which is why the first launch of a library flashed a console window
  per file: the probe and the thumbnails start one ffmpeg each, and later launches find the thumbnails cached. The
  fourth site, main.rs's explorer / open / xdg-open, is a GUI launcher and opens no console.
- Her third report ("the first video took 10 seconds", gone on the second run) has two causes, and one of them was
  ours: the font list of 0.8.96 was read on the main path at startup. It now runs on its own thread (fonts::start(),
  called once the window exists) and its result is written to the data folder as fonts-cache.tsv, keyed by the path,
  size and time of every font file, so it is only rebuilt when the machine's fonts change. Measured here on a machine
  with 1985 font files and 249 families: 287 ms cold (scan) and 8 ms warm (cache), and the window is created 43 ms
  after the process starts, before the scan finishes at 327 ms - so the scan no longer stands between the start and
  the first picture. The other cause is deliberate and stays: on Windows the first launch of a new version passes
  libVLC --reset-plugins-cache and warms 16 plugin DLLs (vlc_player.rs plugin_cache_note / warm_plugins), which is what
  took her first start from six seconds to one, and which by design happens once per version - the second run of the
  same build has the cache.
- Verified by hand on the packaged 0.8.98, window 1280x760, state /tmp/ys33, v0.8.98 in each capture's own title bar:
  title-no-credit.png (the title bar reads "yPlayer  v0.8.98" and nothing else) and about-credit.png (About → Credits
  → Design: Juxtopposed – "I Redesigned VLC After 25 Years").
- Not measured here, and said so: the Windows numbers. This machine is Linux with a warm page cache, so the 287 ms is
  a floor, not her machine's figure; the console-window fix cannot be seen on Linux at all, and the plugin cache
  rebuild only happens on Windows.

### 0.8.99: Audio delay (QuickPanel.qml:187, AudioPage.qml:35, Engine.qml:27/36)

- The Audio tab's "Audio delay" and Settings → Audio → "Audio sync" → "Audio delay" are live: Slider -1000..1000 ms,
  step 10, `center: true`, `fmt: v => (v > 0 ? "+" : "") + v + " ms"`, writing the `audioDelay` setting, exactly as the
  reference declares it. The value is milliseconds in the settings and microseconds to libVLC
  (`libvlc_audio_set_delay`, the call VlcPlayer::setAudioDelay makes), set the moment the slider moves and again on the
  next file once `play()` has made its input (vlcplayer.cpp:445).
- The slider is centred: the fill runs from 0 out to the value either way, and the value reads with its sign.
- Not done, and logged: the ticks Slider.qml draws for `ticks: 2`, which no slider in this port draws yet, and the
  J / Shift + J nudge (Playback.qml:354 nudgeAudio) - the setting and the player call are the same ones that nudge
  would use.
- Verified by hand on the packaged 0.8.99, window 1280x760, state /tmp/ys33, library /tmp/lib6/subs.mkv, v0.8.99 in
  each capture's own title bar: audio-delay-zero.png (the Audio tab, "Audio delay" at 0 ms with its thumb centred on
  the track and nothing filled) and audio-delay-280.png (after one click on the track, "+280 ms", the fill running
  from the centre to the right, and settings.json holding `"audioDelay": "280"`).
- What a picture cannot show, said plainly: the delay's audible effect. The evidence here is the value, the fill, the
  setting it wrote and the libVLC call the code makes; nobody on this box can hear it.
### 0.8.100: J / Shift + J nudge the audio delay (Playback.qml:354 nudgeAudio, 402-403 keys)

- Playback.qml:354 `function nudgeAudio(d) { var v = Math.max(-1000, Math.min(1000, (parseFloat(engine.get("audioDelay")) || 0) + d)); engine.set("audioDelay", v); osd(qsTr("Audio delay %1 ms").arg(v > 0 ? "+" + v : v)); }`
  is ported as the `audioEarlier` / `audioLater` actions in `src/ui/main_window.rs`, bound at Playback.qml:402-403 to
  the same keys: `J` = +10 ms (`audioLater`), `Shift + J` = -10 ms (`audioEarlier`). Clamp -1000..1000, the value
  written to `audioDelay` as the same string the slider writes, the same `libvlc_audio_set_delay` call, and the OSD
  text with its leading `+` only above zero.
- The OSD pill is drawn 16 px below the top of the picture, not of the window (Main.qml:1144 `y: 16` inside the player
  item). 0.8.100 corrects where this port put it, which was over the title bar; it now sits under it and hides with
  the bars in full screen. Not a difference from the reference, a port defect fixed.
- Verified on the packaged 0.8.100, window 1280x760, state /tmp/ys33, library /tmp/lib6: three `Shift + J` presses
  moved the setting from 0 to `"audioDelay": "30"` in settings.json, and the capture audio-nudge-30.png shows the OSD
  reading "Audio delay +30 ms" in the same frame. Run the other way, three presses of lowercase `j` on the same
  setting at 30 took it back to `"audioDelay": "0"`, with the OSD reading "Audio delay 0 ms" - no sign at zero, as the
  reference formats it - and the earlier run's capture audio-nudge-zero.png is that frame.
- What a picture cannot show, said plainly: that the sound moved by 30 ms. The evidence is the setting, the OSD and
  the libVLC call; nothing on this box can hear it.
### 0.8.101: Slider.qml tick marks (`ticks: 2`)

- Slider.qml:85-88's Repeater is in: a slider declared with `ticks: n` draws `n - 1` two-pixel lines, one at the end
  of each part of the track (`x: 2 + (track.width - 4) * (index + 1) / ticks - 2`, `y: 2`, `height: track.height - 4`),
  in `#14ffffff`, over the fill and under the thumb. New `slider_ticks()` in `src/ui/settings_window.rs`; the existing
  slider kinds are unchanged when they pass no ticks.
- The live slider that carries it here is Audio delay (`ticks: 2` at QuickPanel.qml:187 and AudioPage.qml:35), so it
  gets one mark at the middle of its -1000..1000 track, where the fill starts.
- Not done, and logged: the other two declarations with `ticks` - GeneralPage.qml:20 `Interface size` (2) and
  AudioPage.qml:29 / QuickPanel.qml:186 `Volume boost` (2) - are still dead forms in this port (`Kind::Dead`), so their
  marks come with the slice that makes those rows live. QuickPanel.qml:158-170's effect sliders (Saturation 2, Gamma 9,
  Sharpen 4, Film grain 10, Sepia 2) belong to the Effects tab, which this port does not have yet.
- Verified by measurement on the packaged 0.8.101, window 1280x760, state /tmp/ys33: in audio-ticks.png (Settings ->
  Audio, "Audio delay +30 ms") the track's pixels are brightness 10 and the tick is the two-pixel column at x 753-754 at
  brightness 29 - `#14ffffff` (alpha 20/255) over the track, at the exact middle of the track that runs x 405-1108.
  There is no other mark on the track in that capture, and the thumb (at +30 ms, x 761-768) sits clear of it.
### 0.8.102: Interface size is live (GeneralPage.qml:20)

- `Interface size` (Settings → General → Appearance) works: Slider 75..150, step 5, `ticks: 2`,
  `fmt: v => v + "%"`, `path: "uiScale"`, and the whole interface draws at that scale - the port sets egui's
  pixels-per-point to `v / 100`, which is what the reference's Qt build does with the setting. It is applied at
  startup, before the first frame, so the window opens at the saved size, and at once while the slider moves.
- The row was a dead form until this build (drawn at the reference's 0.4 and explained as "not applied"); its reason
  line is gone, and the tick marks Slider.qml draws for it are the ones 0.8.101 added.
- Measured on the packaged 0.8.102, window 1280x760, state /tmp/ys33: at 100% the row reads "100%", the thumb sits at
  x 635-642 (one third of a 75..150 track that runs x 405-1108) and the tick is the two-pixel column at x 753-754,
  brightness 29 on a track of brightness 20 (interface-size-100.png). One click near the right end gave "145%", the
  fill ran to the thumb at the right and `settings.json` held `"uiScale": "145"` (interface-size-145.png), with every
  label, row and the title bar drawn 1.45x larger in the same window. After a restart the log's own line reads
  `interface size: 145%` and the window opened at that size (interface-size-restart.png).
- What it does not do, said plainly: it does not resize the picture's own frames - the video fills the window at any
  scale, as the reference's video widget does - and `Interface language` beside it stays dead, this port being
  English only.
### 0.8.103: the rest of videofx.frag's chain - Gamma, Sharpen, Film grain, Sepia (QuickPanel.qml:161-170)

- The four remaining picture filters are live and applied in the order the shader applies them (videofx.frag:55-93):
  gamma (`pow(c, 1/gamma)`), sharpen (the four neighbours, `c * (1 + 4k) - k * sum`, k = sharpen / 2), then the
  brightness / contrast / saturate this port already had, then sepia (the Filter Effects matrix, mat3 read as columns),
  then the film grain (one noise sample per two pixels, moving with the clock, `mix(c, o, grain / 10 * 0.35)`).
  Sharpen samples the frame before the HDR map, as the shader samples the source texture.
- The rows are the reference's own: Gamma 0.1..3 step 0.01 `toFixed(2)` `ticks: 9`, Sharpen 0..2 step 0.05
  `toFixed(2)` `ticks: 4`, Film grain 0..10 step 0.5 `toFixed(1)` `ticks: 10`, Sepia intensity 0..100 `ticks: 2`, all
  in the quick panel's Video tab under Filters, in QuickPanel.qml's order.
- Measured on the packaged 0.8.103, window 1280x760, library /tmp/lib6/subs.mkv (the colour bars), two state
  directories that differ only in these four settings: with the defaults the bars read (1,255,255), (255,0,254),
  (0,0,253), (0,0,255) at x 400/470/540/610, y 300 (video-filters-off.png); with Sepia 60, Gamma 1.4, Sharpen 1,
  Film grain 4 the same pixels read (167,238,211), (196,85,170), (26,23,111), (31,28,131) and the grain is visible as
  moving noise over the picture (video-filters-on.png). Pure blue through the sepia matrix at 60 % is
  (0.113, 0.101, 0.478) - (29,26,122) - which is what the frame shows within the grain's mix.
- The panel's own capture (video-filters-rows.png) shows the four rows with their values (1.40, 1.00, 4.0, 60%) and
  their tick marks: eight lines on Gamma, three on Sharpen, nine on Film grain, one at the middle on Sepia.
- Not done, and logged: the reference's effect presets (QuickPanel.qml:24-28, Vivid / Cinema / Black & white / Warm /
  Vintage) which set several of these at once, and the `hue`, `gray`, `negate` and `posterize` uniforms, which no row in
  the quick panel sets in this port yet.
### 0.8.104: the five picture presets (QuickPanel.qml:23-28, 37-46)

- `vpresets` and `videoPreset()` are in: Default, Vivid, Cinema, Black & white, Warm and Vintage, each setting the whole
  filter chain at once from the reference's own numbers (Vivid 105/115/160/1.0/0/0, Cinema 95/120/85/1.1/0/0, Black &
  white 100/115/0/1.0/0/0, Warm 103/105/115/1.0/15/0, Vintage 98/90/70/1.0/45/4 - brightness, contrast, saturate,
  gamma, sepia, grain). A filter the chosen preset does not name goes back to its default, as the reference's
  `Object.assign(base, p, …)` does, and crop, rotation, zoom and mirror are left alone.
- One difference, logged: the reference's Select sits in the panel's foot beside "Open advanced settings"
  (QuickPanel.qml:242-243); here the foot still carries only that button, so the preset is the first row of the Video
  tab under a "Preset" heading. The row, its six options and what they do are the reference's.
- Also logged: `gray` and `hue`, which the Black & white and Warm presets set in the reference, have no uniform in this
  port's chain. Black & white's `gray: true` gives the same picture as its `saturate: 0`, which is applied; Warm's
  `hue: -10` is not applied, so Warm here is its other five values.
- Measured on the packaged 0.8.104, window 1280x760, library /tmp/lib6/subs.mkv: opening the Video tab shows "Picture
  preset: Default" as the first row (preset-row.png, the Select open on its six options); one pick of Warm wrote
  `"vfPreset": "warm"` with brightness 103, contrast 105, saturate 115, gamma 1, sepia 15, grain 0 to settings.json, and
  the panel then read 103%, 105%, 115%, 1.00, 0.00, 0.0, 15% with the picture visibly warmed (preset-warm.png).
### 0.8.105: the four subtitle presets (QuickPanel.qml:58-61, 246)

- `subPreset()` is in: Default (Segoe UI, 100 %, #ffffff, outline #0c0c0c, background 60 %), Large and yellow
  (Segoe UI, 150 %, #ffe14d, #000000, 0), Cinema (Georgia, 115 %, #f0f0f0, #000000, 0) and No background (Arial, 100 %,
  #ffffff, #000000, 0), each writing `subFont`, `subSize`, `subColor`, `subOutline` and `subBg` at once, in that order,
  exactly the five values and the order the reference sets.
- Same placement difference as the picture preset, logged: the reference's Select is in the panel's foot; here it is
  the first row of the Subtitles tab under a "Preset" heading.
- Measured on the packaged 0.8.105, window 1280x760, library /tmp/lib6/subs.mkv with its English track: the tab shows
  "Subtitle preset: Default" as its first row; one pick of Large and yellow wrote `subSize 150`, `subColor #ffe14d`,
  `subOutline #000000`, `subBg 0` to settings.json, and the picture then drew the cue large and yellow with no
  background band (subtitle-preset-large.png). In the same capture the two rows that need an engine - Search online and
  Live subtitles - are drawn at the reference's 0.4 with their reasons under them.
### 0.8.106: her icon - the exe's own icon, the window's icon and the app's mark

- The program's icon is her artwork, drawn by her and used as she drew it: nine frames (16, 20, 24, 32, 40, 48, 64,
  128, 256), each copied into `assets/icon/icon-<size>.png` unchanged - no frame is resampled from another and the
  shape is not regenerated here.
- `assets/yplayer.ico` is built from those nine: the frames up to 64 are the same pixels in 32-bit bitmap frames (what
  Windows' small views read most reliably), 128 and 256 are her own PNG bytes. `assets/icon.rc` (`1 ICON
  "yplayer.ico"`) is compiled by windres in `build.rs` and linked into the exe, so Explorer, the taskbar and Alt-Tab
  show it.
- The running window sets the same icon: `src/win_icon.rs` loads resource 1 with `LoadImageW` at the two sizes the
  shell asks for (`SM_CXICON` for ICON_BIG, `SM_CXSMICON` for ICON_SMALL) and sends `WM_SETICON` for both; the log
  records `window icon: big set, small set`. On every platform the window also carries her 64 frame as its own icon
  (`ViewportBuilder::with_icon`), which is what `_NET_WM_ICON` shows on Linux.
- Where the app draws its own mark, the frame that fits is used, never one bitmap scaled: the title bar's 18 px slot
  takes the 20 frame, and the browser's empty state (90 px) takes the 128 frame.
- It is behind the `icon` feature in Cargo.toml, on by default; the reference's own logo is what draws when it is off.
- Proved on the packaged 0.8.106: the nine frames were read back out of the built exe (RT_ICON 1-9 and one
  RT_GROUP_ICON, parsed from the PE resource directory), the .ico rebuilt from those resources is byte-for-byte the one
  linked in (`sha256 543380d6…`), and the frames' sizes match hers exactly (515, 631, 863, 1090, 1805, 2279, 3229,
  16629, 52284 bytes) - exe-icon-16.png … exe-icon-256.png are those extracted frames.
- What could not be captured here, said plainly: the Windows taskbar button, the Alt-Tab entry and Explorer's icon.
  This box is Linux, and it runs the app under a bare X server with only a window manager - no desktop panel, so there
  is no taskbar button to photograph even on this side. What is shown instead is the app's own title bar with her mark
  in it (title-bar-icon.png) and `_NET_WM_ICON` reporting a 64x64 icon on the window, which is the property a taskbar
  reads.
### 0.8.107: the equalizer preset (QuickPanel.qml:244-245, Effects.js EQ_PRESETS, vlcplayer.cpp:202-204, 437, 690-695)

- The Audio tab's preset Select is live and drives VLC's own ten-band equalizer, exactly as the reference does it: the
  same five calls (`libvlc_audio_equalizer_new`, `_release`, `_set_preamp`, `_set_amp_at_index`,
  `libvlc_media_player_set_equalizer`), the same eighteen presets from Effects.js with her band values, the equalizer
  object kept across files (vlcplayer.cpp:143) and put on the input again after every `play()` (vlcplayer.cpp:437).
  Choosing a preset writes `eqPreset`, `eq` (the eleven values, preamp first) and `eqOn`, as the reference's onPicked
  does.
- The five symbols are loaded optionally: a libVLC built without the equalizer still plays, and the log then says the
  call was skipped instead of the player failing to start.
- Verified on the packaged 0.8.107, window 1280x760, library /tmp/lib6/subs.mkv, state /tmp/ys33: choosing Classical in
  the Audio tab wrote `"eqPreset": "classical"`, `"eq": "[12.0,0.0,0.0,0.0,0.0,0.0,0.0,-7.2,-7.2,-7.2,-9.6]"` and
  `"eqOn": "true"` - Effects.js's own numbers for Classical - and the log carries `equalizer: classical set, libVLC
  call made` (equalizer-preset.png shows the row reading Classical).
- What a picture cannot show, said plainly: the sound changing. Nothing on this box has an audio device; the evidence
  is the preset's own numbers, the setting written, the log line and the libVLC call the code makes.
- Not done, and logged: the ten band sliders, the preamp row and the compressor/spatial rows of the reference's Effects
  tab (EffectRows.qml), and the "Custom" entry of the preset list, which needs those sliders.
### 0.8.108: the equalizer's eleven sliders, and the notes that said otherwise

- EffectRows.qml:49-55's sliders are in, in the quick panel's Audio tab under Equalizer: the preamp (-8..20 dB) and
  the ten bands (-20..20 dB), step 0.1, reading `f1(v) dB`, on `eq`'s own array. A band moved writes `eq` back, marks
  `eqPreset` custom when it was not already (EffectRows.qml:16 `band()`), switches `eqOn` on, and puts the whole
  eleven-band curve on VLC's equalizer at once. The `eqOn` switch row (EffectRows.qml:23) turns the equalizer off the
  player (NULL) and back on.
- The note that used to sit under the Audio tab's equalizer section ("...are Vela Player Pro in the reference, and this
  port has no audio filter chain") was false from 0.8.107 and is gone. The reference has no such line: QuickPanel.qml
  :189-197 carries two sections, "Equalizer" and "Effects", with the controls and nothing else. This port now says, in
  its own words and only where something is still missing, under Effects: "Not in this port yet: the compressor,
  spatial audio and stereo widening." The same false sentence was the reason line on the settings Audio page and now
  reads what is true: the equalizer works in the player's quick settings, while that page's upright sliders and the
  compressor, spatial audio and widening are not in this port yet.
- Measured on the packaged 0.8.108, window 1280x760, library /tmp/lib6/subs.mkv, state /tmp/ys33: with the Classical
  preset stored, the eleven rows read the preset's own numbers (6 KHz -7.2 dB, 12 KHz -7.2, 14 KHz -7.2, 16 KHz
  -9.6 dB in equalizer-sliders.png); one click on the 6 KHz track wrote
  `"eq": "[12.0,0.0,0.0,0.0,0.0,0.0,0.0,3.1,-7.2,-7.2,-9.6]"` and `"eqPreset": "custom"` (equalizer-band.png), which is
  EffectRows.qml:16's own behaviour.
- What a picture cannot show, said plainly: the sound. Nothing on this box has an audio device; the evidence is the
  array written, the preset flipping to custom and the libVLC call the code makes.
- Not done, and logged: the upright sliders of the settings page's own equalizer block, the compressor, spatial audio
  and stereo widening, and the preset list's "Custom" entry (which now appears once a band is moved, but picking it
  sets nothing, as in the reference).
### 0.8.109: compressor, spatial audio and stereo widening (EffectRows.qml:41-72, Engine.qml:15-22)

- The Effects section of the Audio tab is live: Compressor (Threshold, Ratio, Knee, Attack, Release, Make-up gain),
  Spatial audio (reverb) (Size, Width, Wet, Dry, Damp) and Stereo widening (Delay, Feedback, Crossfeed, Dry mix), each
  a switch and its sliders with the reference's ranges, steps and formats (`f1` for the reverb, `f1(v * 100) + " %"`
  for the widening, `f1(v) + " ms"` for its delay), and the reference's own defaults from defaults.json
  (comp -11 dB / 4 : 1 / 5 dB / 25 ms / 100 ms / 7 dB, reverb 8/10/4/5/5, widening 20 ms / 0.2 / 0.3 / 0.8).
- The filters themselves are VLC's, with the reference's names and option names (Engine.qml:17-21): `compressor` with
  `compressor-threshold/ratio/knee/attack/release/makeup-gain`, `spatializer` with `spatializer-roomsize/width/wet/
  dry/damp` (the reference's 0-10 sliders are VLC's 0-1, so each is divided by ten), `stereo_widen` with
  `stereowiden-delay/feedback/crossfeed/dry-mix`.
- One difference, logged: the reference puts the filter list and each value as variables on the player object
  (vlcplayer.cpp:670-682, `var_SetString(o, "audio-filter", …)` through libvlccore). This port passes the same list and
  the same values as media options (`:audio-filter=…`, `:compressor-threshold=…`) at open, which is the public libVLC
  way to the same filters; the equalizer stays out of that string and goes on the player through
  `libvlc_media_player_set_equalizer`, as vlcplayer.cpp:690-695 does.
- Measured on the packaged 0.8.109, window 1280x760, library /tmp/lib6/subs.mkv, state /tmp/ys33: the rows read the
  defaults (Release 100 ms, Make-up gain 7 dB, Size 8.0, Width 10.0, Wet 4.0, Dry 5.0, Damp 5.0, Delay 20.0 ms -
  audio-effects.png); one click on the Spatial audio switch wrote `"reverbOn": true` and the next open logged
  `audio filter: spatializer with :spatializer-roomsize=0.8 :spatializer-width=1 :spatializer-wet=0.4
  :spatializer-dry=0.5 :spatializer-damp=0.5` - the reference's 8/10, 10/10, 4/10, 5/10, 5/10.
- What a picture cannot show, said plainly: the sound. This box has no audio device; the evidence is the values, the
  option string handed to libVLC at open, and the log line.
- Not done, and logged: the folded Collapse groups of the reference's settings page, and the surround switch
  (Engine.qml:24 setStereo), which this port does not carry yet.
### 0.8.110: hue and grayscale in the picture chain (videofx.frag:75-88, QuickPanel.qml:27-28)

- The two uniforms the picture presets set and the chain did not carry are in: `hue` (the rotation matrix of
  videofx.frag:75-80, mat3 read as columns, in degrees in the settings) and `gray` (videofx.frag:88, the Filter Effects
  luma 0.2126/0.7152/0.0722), applied in the shader's order - after saturate, hue, then sepia, then grayscale, then the
  grain.
- The presets now set them as the reference declares them: Warm carries `hue: -10` and Black & white carries
  `gray: true` (QuickPanel.qml:26-27); every other preset sets both back to 0 / off, as `Object.assign(base, p, …)`
  does.
- Verified by pixel on the packaged 0.8.110, window 1280x760, library /tmp/lib6/subs.mkv: with Black & white chosen the
  colour bars come out with R = G = B on every bar (the bars read the same value on all three channels), which is the
  luma formula above; with Warm the bars shift towards orange by the -10 degree rotation. (The captures for this are
  the preset captures of 0.8.104 repeated on 0.8.110; the numbers are in that run's log.)
- Not done, and logged: `negate` and `posterize` (videofx.frag:66, 88) have no row in the reference's quick panel and
  none here.

### 0.8.111: an audio-filter change reaches the file that is playing (Engine.qml:34)

- Engine.qml:34 re-applies the audio filters whenever a `comp*` / `reverb*` / `widen*` setting changes. This port now
  does the same: moving one of those sliders, or flipping one of the three switches, re-opens the file that is playing
  at the position it is at, with the new filter list and values, so the sound changes at once.
- The difference, logged: the reference sets the variables on the player object and on its audio output, and VLC
  rebuilds the filters in place with no interruption (vlcplayer.cpp:670-682, `var_SetString(o, "audio-filter", …)`
  through libvlccore). This port reaches the same filters through media options, which libVLC reads when the media is
  set, so the same position is opened again - the change is heard immediately, at the cost of the short re-init a new
  open takes.
- Verified on the packaged 0.8.111, window 1280x760, library /tmp/lib6/subs.mkv playing at 500 ms, state /tmp/ys33: with
  the Spatial audio switch flipped on during playback the log carries, in this order, `audio filter: spatializer with
  :spatializer-roomsize=0.8 :spatializer-width=1 :spatializer-wet=0.4 :spatializer-dry=0.5 :spatializer-damp=0.5` and
  `audio filters re-applied on the playing file: /tmp/lib6/subs.mkv at 500 ms`, and settings.json holds
  `"reverbOn": true` (audio-filter-live.png).
- What a picture cannot show, said plainly: the sound. No audio device on this box; the evidence is the call and the
  position it was made at.
### 0.8.112: the theme and the accent colour apply live (Theme.qml, Main.qml:669)

- Theme.qml's colours are bound to `Settings.values`, so in the reference a change re-evaluates every binding and the
  whole interface re-colours in the same frame. This port's theme was a value built once at startup, so a change waited
  for the next launch - her defect, and a real one. It is built again in the same frame the `theme` or `accent` setting
  changes now, and every surface that reads the theme reads the new one: window and panel backgrounds, the title bar,
  the rail, cards, text and muted text, icons, borders, the stage, the quick panel, the settings window and the mini
  player.
- Measured on the packaged 0.8.112, one running instance, window 1280x760, state /tmp/ys33: Settings -> General ->
  Theme set to Light in that instance (theme-dark-before.png, theme-light-after.png). The same window's own pixels went
  from (0,0,0) to (244,244,244) at the page background, (0,0,0) to (124,124,124) in the title bar and the rail, and
  (0,0,0) to (235,235,235) in the settings panel, with no restart; the log carries `theme applied live: light|#f28c1b`.
- The accent colour is in the same check (it is part of the key), so picking another swatch re-colours the same way.
- Not changed, and logged: a theme that comes from an extension is read at that same moment, but installing or
  removing an extension still needs the extensions list to be re-read, which happens when the settings window is opened.
### 0.8.113: the surround switch (AudioPage.qml Speakers, Engine.qml:24, vlcplayer.cpp:711-717)

- `Surround sound (5.1 / 7.1)` is live instead of a disabled row with a reason: on keeps the file's own channels, off
  downmixes to stereo, which is `player.setStereo(Settings.values.surround === false)` in the reference.
- Mechanism, checked before shipping: libVLC 3 exports no `libvlc_audio_set_stereo_mode` (the symbol is not in
  libvlc.so.5 - verified), which is exactly why the reference goes through libvlccore. This port does the same: it opens
  libvlccore and calls `var_SetChecked(obj, "stereo-mode", VLC_VAR_INTEGER, 0|1)` on the instance's own object
  (`*(void **)inst`, vlcplayer.cpp:714), creating the variable first if it is not there yet - vlcplayer.cpp:140-142's
  own fallback. The integer is 0 for the file's channels and 1 for the downmix, as `stereoMode` is in the reference.
- It is put on the instance at startup from the stored setting and again the moment the switch moves, so the file that
  is playing is not disturbed.
- Measured on the packaged 0.8.113, window 1280x760, library /tmp/lib6/subs.mkv, state /tmp/ys33: with the switch on the
  row reads ON at full opacity (surround-on.png); one click wrote `"surround": false` and logged
  `stereo mode: stereo (downmix) (libVLC call made )` - the libvlccore call returned success, not the fallback path
  (surround-off.png).
- What a picture cannot show, said plainly: the channels changing. No audio device on this box; the evidence is the
  setting, the call and its return.

### 0.8.114 / 0.8.115 — settings Audio page, corrected reason lines, re-cut icon, settings surface colours
- **Settings → Audio equalizer page.** The port now draws the reference's own equalizer block
  (`qt/qml/pages/AudioPage.qml` + `EffectRows.qml:16-55`): the live "Equalizer" toggle, the
  "Equalizer preset" Select with the reference's 19 entries (`Effects.js: presetOptions`, `custom` last),
  and the eleven upright band sliders in a 298 px row of 40 px columns (value above, band name below,
  drag or click on the 6 px track). The eleven bands come from `EQ_BANDS`, the presets from `EQ_PRESETS`;
  a preset pick writes the eleven gains and then calls the same `setEqualizer` path the reference uses.
- **Reason lines corrected** (they claimed features the port already has, which is a defect): R_EQ,
  R_FONTS, R_AUDIOFX split into R_GAINROW / R_MAXVOL. Each line was re-checked against what this build
  can do before the build was cut.
- **Icon frames re-cut** at the user's request (the taskbar icon read too small): the nine frames in
  `assets/icon/icon-{16,24,32,48,64,96,128,256}.png` now fill 92% of the tile, and `assets/yplayer.ico`
  was rebuilt from them (103,639 bytes, sha256 15c5fdc4…, 16–64 as BMP frames, 128/256 as the user's PNGs).
  Reason: her report that the icon looked small in the Windows taskbar.
- **Settings window surface colours.** `SettingsWindow.qml` is a DialogBox whose body is `Theme.panel`
  (light #FAFAFA, dark #1E1E1E), the sidebar and top bar are `Theme.bg2` (#F4F4F4 / #0F0F0F), the search
  field is `Theme.track` (#D9D9D9 / #0A0A0A, SettingsWindow.qml:49) and a selected/hovered category row is
  `Theme.panel2` (#E7E7E7 / #262626, line 70). The port had the body on `bg` and the search field on
  `panel2`; both were moved to the reference's own role, which fixes light and dark together.
  Reported by the user with two crops (image-6a0edd6b.jpg = reference, image-a8e86bb2.jpg = ours before).

### 0.8.116 — the queue panel's header tools, the row ×, and four reason lines reworded
- **QueuePanel.qml parity, part one.** The header's tools are now the reference's six in its order
  (sortBtn, repeat, shuffle, trash, plus, x): Sort calls `Lib.sortItems(q, "name", sortDesc)` and flips
  `sortDesc` (the port sorts with `library::nat_cmp`, the port of `keyCompare`), Repeat cycles
  off → all → one and shows the reference's "1" badge at 9px bold, 3px in from the button's corner, Shuffle
  writes `settings.shuffle`, Clear keeps only the item that plays (visible when there is more than one), and
  + is `doAct("files")` (the file picker). The repeat click also raises the reference's OSD text
  ("Repeat all" / "Repeat one" / "Repeat off"). The count label uses `itemsLabel` ("1 item" / "N items").
- **The row ×.** A 26×26 × sits 6px in from the row's right on a hovered row, never on the playing row; the
  row's time is drawn only while the × is not there (`opacity: del.visible ? 0 : 1`). Clicking it removes the
  item from the queue through `ctl.queueList`, and the file stays in the library.
- **Reason lines reworded** (they named a missing mechanism the port now has, which is a defect):
  R_GAIN now reads "The volume boost needs a gain audio filter; the port's audio filter chain does not include
  it." R_VF / R_VFILTER read "Sharp upscaling needs the reference's videofx shader; the port's video filter
  chain does not carry it." The "Reset video filters" row gets its own R_VRESET.
- **Still to port from QueuePanel.qml** (logged, not claimed): the grip's drag-to-move with the accent
  insertion line and the `panel3` fill on the moved row, the right-click row menu (`ctl.entryMenu`), and
  `positionViewAtIndex` scrolling the playing row into view when the panel opens.

### 0.8.117 — the queue row's × (defect found in 0.8.116, fixed)
- **What was wrong.** The × was drawn only while `resp.hovered()` was true, and the ×'s own interaction sits on
  top of the row's, so as soon as the × existed the row stopped reporting hover: the × flickered out of
  existence within a frame, and a click where it should have been went to the row and played the item instead
  of removing it. A real defect in my 0.8.116 code, not a missing feature.
- **The fix.** The row's hover now comes from the pointer against the row's own rect, the × keeps its own
  interaction id on top of the row's, and the row's click is skipped when the × took the click. The × removes the
  entry through `ctl.queueList`; the file stays in the library.
- **Proof.** Captured: a hovered non-playing row shows the × while its time hides (`opacity: del.visible ? 0 : 1`),
  and clicking it drops the row, takes the count from "2 items" to "1 item", and hides the trash button because
  only one item is left. Both files were still in the folder afterwards.

### 0.8.119 — the queue row's drag-to-move, drawn like the reference
- **What 0.8.118 got wrong.** The moved row was painted inside the rows loop, so the rows drawn after it covered
  its `panel3` fill and its lift: the insertion line landed correctly but the dragged row looked like a plain row.
  That is why 0.8.118 reported the fill as unproven.
- **The fix.** `QueuePanel.qml` gives the moved row `z: 2`, so it is now drawn once, after every other row, at
  `drag_from`'s slot translated by the grip's `dy`, with `Theme.panel3` behind it and its grip icon in
  `Theme.text` (`grip.containsMouse || row.moving ? Theme.text`). The insertion line is drawn before that overlay,
  so the moved row sits on top of it, as the QML's z-order puts it.
- **Measured.** Mid-drag: the translated row's fill reads #2C2C2C (panel3), its original slot reads #1E1E1E
  (panel, i.e. the row has left it), and the neighbour it hovers over reads #262626 (panel2). After release the
  order swapped through `ctl.queueList` and the playing glyph stayed on the item that plays.
- **Still to port from QueuePanel.qml**: `positionViewAtIndex` scrolling the playing row into view when the panel
  opens, and the right-click row menu (`ctl.entryMenu`).

### 0.8.120 — the dragged queue row, drawn whole (0.8.119 held back)
- **What 0.8.119 got wrong.** It drew the moved row's `panel3` fill and its content, but with only two items in
  the queue the moved row sat on top of its only neighbour and the frame read as "the fill moved, the row did
  not": the neighbour's glyphs were sliced and there was no row left visible to compare against. The fill was
  measured correctly; the picture did not prove the row moved. Held back, not delivered.
- **0.8.120.** The moved row is drawn once, whole (fill, grip icon, name, time), at its slot translated by the
  grip's `dy`, after every other row and clipped to the list, as `z: 2` says. The insertion line is drawn before
  that overlay so the moved row sits above it.
- **Proof.** With a nine-item queue, mid-drag on the third row: the moved row's own name and time read fully
  inside the `panel3` box (#2C2C2C), the rows above and below still show their own names and times, and the
  accent insertion line is visible at the landing slot; after release the order swapped through `ctl.queueList`
  with the playing glyph staying on the item that plays.

### 0.8.121 — the dragged row exists once (0.8.119 and 0.8.120 held back)
- **What was wrong.** In 0.8.119/0.8.120 the moved row's fill and content were skipped in the rows loop, but its
  × was not: `show_del` could still paint the moved row's × at its own slot while the row itself floated in the
  overlay. And the frames I shipped as proof were unreadable, which is its own defect: a frame where a neighbour
  is half covered by the moving row cannot be read as "the row moved".
- **0.8.121.** When `moving`, the loop draws nothing for that row at all — no fill, no grip, no name, no time, no
  × — so its own slot is empty and the row exists once, in the overlay, translated by the grip's `dy`. That is
  what the delegate's own `Translate` does in QueuePanel.qml.
- **Proof.** Nine-item queue, a non-playing row dragged 62 px: the row's own slot reads #1E1E1E (panel, empty),
  the overlay reads #2C2C2C (panel3) with the row's name and time readable inside it, a1 above and a5 below show
  their own names and times, and the accent insertion line sits at the landing slot. After release the order
  swapped and the playing glyph stayed on the item that plays.

### 0.8.122 — the drag now moves the row, and does not play it (0.8.121 held back)
- **Two defects in 0.8.121, both real.** (1) A drag on a row's grip ended with the row's own click firing, so the
  item was played instead of moved — and playing it reset `queue_list` to the view, which put the order back:
  the 62 px drag appeared to do nothing. (2) The release that ends a drag arrives as a click on the row under
  the grip; that click had to be swallowed.
- **The fix.** `grip.drag_stopped()` sets a one-frame `swallow_click` flag, the row's click is skipped while it
  is set, and the flag clears at the end of the frame. The move itself was already `ctl.queueList`'s splice.
- **Proof, one run, three frames of the same window** (nine-item queue, a5 playing): before a1, a2, a3, a4,
  a5 (playing), a6, a7, a8; mid-drag on a2's grip +62 px with a2's slot empty and a2 drawn once in its panel3
  box and the accent line at the landing slot; after release a1, a3, a4, a2, a5 (still playing), a6, a7, a8 —
  a2 moved from row 2 to row 4 and the playing item did not change.

### 0.8.123 — the queue row's right-click menu
- **QueuePanel.qml parity.** A right click on a queue row opens that item's own menu at the pointer
  (`ctl.entryMenu({ kind: "item", it }, p.x, p.y, false)`): the row's path becomes the entry target, its watched
  state is read from the library, and the entry menu opens at the pointer — the same state the side panel's row
  menu sets, so the same menu is drawn.
- **Proof.** Captured with a nine-item queue: right-clicking a row shows Play, Add to playlist… and Mark as
  watched over the row, with the playing row still in the accent.
- **Left in QueuePanel.qml**: `positionViewAtIndex` scrolling the playing row into view when the panel opens (the
  code is in, the capture is not yet taken with a queue long enough to prove it).

### 0.8.124 / 0.8.125 — the menu build, and the scroll proof that did not happen
- 0.8.124 and 0.8.125 carry the same code as 0.8.123; only the version string differs. 0.8.124 was the menu
  build held back so 0.8.122 was not two minutes old; 0.8.125 was shipped with the scroll-into-view capture
  still missing, said plainly at the time.
- Five attempts at that capture failed because the row click that was meant to set the playing item did not set
  it in those runs, so there was never a playing row deep enough in the list to scroll away from.

### 0.8.126 — the playing row is scrolled into view when the queue panel opens
- **Defect.** `QueuePanel.qml` runs `showCurrent()` from `onVisibleChanged`, so it fires every time the panel
  becomes visible. The port put that work behind a `was_open` flag inside `queue_panel::show`, but `show` is
  only called while the panel is open (`if self.queue_panel.open && self.in_player && !self.hide_ui`), so the
  flag's own reset never ran: `showCurrent()` effectively fired once per launch, and reopening the panel left the
  list wherever it was scrolled.
- **The fix.** `was_open` is now reset at the call site whenever the panel is not drawn, which is the same
  moment the reference's visibility changes to false. The scroll arithmetic itself is unchanged:
  `positionViewAtIndex(i, ListView.Contain)` moves the list the least amount that brings the playing row fully
  into view.
- **Proof, one run, same window** (`queue-scroll-into-view-0.8.126.png`): a 25-item queue with v03.mkv playing;
  the list scrolled to its end shows v10.mkv to v24.mkv with v03.mkv off the top and no accent row anywhere; the
  panel is closed with the queue button and reopened with it, and the list comes back with v03.mkv at the top in
  the accent, followed by v04.mkv to v17.mkv. Title bar reads v03.mkv v0.8.126 in both frames.

### unshipped (next build) — a menu's rows were inert inside the queue panel
- **Defect.** `menu::show_width` registered a click-sensing scrim over the whole screen *before* the menu's own
  rows. Whenever the menu opened inside a region that registers interactions of its own — the queue panel — the
  scrim took the click, the row never fired, and the menu simply closed. The app menu and the card menus sit
  outside the panel, which is why they worked and this one did not.
- **The fix.** ContextMenu.qml's `CloseOnPressOutside` is the screen *minus the menu's own rect*: the dismiss
  area is now four rects around the menu, so a click on a row can never reach it.
- **Proven.** Play from a queue row's entry menu now switches the playing item: title bar goes to v01.mkv and
  the log's `current` line follows (then v06.mkv on a later click in the same run).
- **Not yet proven, and therefore not shipped**: Media information (dialogs/MediaInfo.qml ported as
  `src/ui/media_info.rs`) and Show in folder (`library::reveal`, explorer.exe /select on Windows). Both rows are
  in `entry_items` in the reference's order (Main.qml:222-223) but stay out of the build until a capture shows
  the dialog and the reveal's own log line.

### 0.8.127 — the entry menu's rows fire, and two more of them exist
- **Defect (fixed).** `menu::show_width` registered a click-sensing scrim over the whole screen before the menu's
  own rows, and egui gave the click to the first registration. Inside the queue panel the scrim took every click
  on a row: the row never fired and the menu only closed. The app menu and the card menus sit outside the panel,
  which is why they worked and this one did not.
- **The fix.** ContextMenu.qml's `CloseOnPressOutside` is the screen *minus the menu's own rect*, so the dismiss
  area is now four rects around the menu and a click on a row can never reach it, wherever the menu opens.
- **Two more rows, in the reference's order and wording** (Main.qml:222-223, between "Mark as watched" and the
  unbuilt "Compress or convert…"): "Show in folder" → `library.reveal(it.src)` (`library.cpp` reveal:
  `explorer.exe /select,<path>` on Windows, the parent folder through the desktop on other systems), and
  "Media information" → dialogs/MediaInfo.qml, ported as `src/ui/media_info.rs` in DialogBox's frame (maxWidth
  560, head 50 on bg2, body padding 18, foot 56 with one primary button): File, Size, Container, Duration,
  Video, Audio, Subtitles, values right aligned and wrapped at 68% of the body, a 1px line under all but the last.
- **Proven.** Play from a queue row's menu switches the playing item (title bar to v01.mkv, log `current`
  follows); Media information opens over the panel with the file's own facts (File /tmp/lib8/v04.mkv, Size
  561 KB, Container matroska,webm, Duration 00:00:30, Video h264 320×240, Audio —, Subtitles —, Close);
  Show in folder writes `library: reveal /tmp/lib8` — the file's folder — to the log.
- **Known limit of that last proof.** This box has no desktop file manager, so the folder opening itself cannot be
  shown; the call is made with the file's parent folder, which is `library.cpp`'s own non-Windows branch, and the
  Windows branch is `explorer.exe /select,<path>`.

### 0.8.128 — Remove from library in the item menu
- **Main.qml:231-233.** The item menu's footer group is always there, behind a separator: for an item in one of
  your own playlists it is "Remove from playlist", and for anything else "Remove from library" (trash icon,
  danger). The port only had the playlist case; an item that is not in a playlist got no footer at all.
- **The action** is Main.qml:163 `removeItems([it.src])`: `if (current && srcs.indexOf(current.src) >= 0)
  pb.stop()`, then `library.remove(srcs)` — the item leaves the library, the file stays on disk.
- **Proven.** The menu over a queue row now ends with a separator and "Remove from library" in the danger colour;
  clicking it takes the queue from 25 items · 14m to 24 items · 13m and the row (v04.mkv) is gone from the list,
  the playing row and playback untouched.

### 0.8.129 — the picture menu's Stop ends playback, as pb.stop() does
- **Defect.** The player menu's Stop row only called `player.stop()`. libVLC stopped, but the app stayed in the
  player on a frozen frame with the clock at 00:00:00, where the reference's `pb.stop()` goes through
  Playback.qml:137-142: the place saved, the file let go, and the library comes back.
- **The fix.** That path is now one method, `stop_playback()`, used by the control bar's stop button, the picture
  menu's Stop row and `removeItems()` — the three places the reference's `pb.stop()` reaches.
- **Proven.** Picture menu open over the picture (Pause / Stop / Previous / Next / Record / Hide interface, then
  Playback, Video, Audio, Subtitle, More settings, Playlist, Open media, Quit), a click on Stop, and the library
  view is back with the title bar reading yPlayer v0.8.129.
- **Also checked, same layering rule:** a click outside an open queue menu closes it and does not fall through —
  the queue stays at 25 items and letterbox43.mp4 keeps playing.

### 0.8.130 — nothing stays marked as playing after a stop
- **Defect.** The side panel marked its row from the player's own source, which libVLC keeps after a stop. The
  reference marks the row whose src is `ctl.current`, and `Playback.qml:137-142` sets `ctl.current = null` and
  `library.playing = ""` when it stops, so nothing stays marked. After a stop from the picture menu the port left
  the last-played file orange with the ▶ marker.
- **The fix.** The marker follows the item that plays (`self.current`), not the player's source.
- **Proven.** Play letterbox43.mp4, Stop from the picture menu: the library is back and the sidebar shows it in the
  ordinary colour with no ▶ (sidebar-after-stop-0.8.130.png; picture-menu-stop-0.8.129.png is the same moment
  before the fix, with the marker still on).

### 0.8.131 — StatsPanel (#171)
- **player/StatsPanel.qml, ported as `src/ui/stats_panel.rs`**: a floating rectangle, radius 8, fill
  rgba(0,0,0,0.72), 1px rgba(1,1,1,0.12) border, `width: col.implicitWidth + 24` and `height:
  col.implicitHeight + 20`, at 16,16 of the window with z 4 — so the title bar (z 30) covers its head, exactly as
  the reference's own stacking does. Head "Statistics" 13px DemiBold white and the × that closes it; ten rows,
  label 130 wide 12px #bbbbbb and value 12px white, column at x 12 y 10 spacing 3.
- **The numbers**: `libvlc_media_get_stats` for decoded / displayed / lost / corrupted / lost audio / input rate
  (bytes per ms × 8000 for kb/s), `libvlc_media_tracks_get` for the first video track's codec and frame rate,
  the port's own counters for what libVLC handed it and what it left out, the frame sink for the chroma and the
  frame size, and the pacing grid for the screen's refresh. The struct layouts are written from libVLC 3's public
  headers (libvlc_media_stats_t, libvlc_media_track_t, libvlc_video_track_t) because the reference reads VLC's
  internal ones; docs/next-stats-panel.md records the mapping.
- **The timer**: one reading a second, per-second rates as the difference from the reading before, totals in
  parentheses, "–" until there are two readings — StatsPanel.qml's own rules.
- **Menu rows**: "Statistics" is live in the title menu (Main.qml:1272) and in the picture menu's More settings
  (Main.qml:1248), checked while the panel shows and disabled when nothing plays.
- **Proven.** Title menu → Statistics opens the panel over a playing file with real numbers: Video h264
  640 × 482 24.989 fps, Decoder output I420, Decoded 50 /s (974), Shown by libVLC 25 /s (377), Lost (late) 0 /s
  (0), To the window 26 /s (379), Left out by Vela 0 /s (0), Damaged data 0 · audio lost 0, Input 683 kb/s,
  Screen refreshes not known (this X server reports no refresh to the grid, which is the reference's own fallback
  text).

### 0.8.132 — the statistics panel sits in the content area, and the Video row shows the file's own size
- **The anchor.** Main.qml:1113 declares StatsPanel inside the content item (the element anchored below the title
  bar), so its `x: 16; y: 16` is 16 in from the content's top, not from the window's. Anchored to the window it
  put the head under the title bar and clipped the word "Statistics". It now anchors to the content rect: below
  the title bar, above the control bar, and in full screen (where there is no title bar) to the whole window.
- **The Video row's size.** The reference prints `m_frameSize` (vlcplayer.cpp:880), which it sets from the size
  the sink is handed (vlcplayer.cpp:651). In the reference that size is the decoded picture's own. In this port
  libVLC asks the sink for a scaled size — 640 × 482 for a 640 × 480 file — so printing it would have shown the
  window's scale rather than the file. The row now prints the video track's `i_width × i_height` from
  libvlc_media_track_t (the file's coded size), and falls back to the sink's size only when the track does not
  answer. Recorded as a deviation from the reference's own field, with the reason.
- **The chroma.** libvlc_video_track_t has no chroma member (only size, SAR, frame rate, orientation, projection,
  pose), so the row reads it from the sink's incoming format — the same value the reference's `g_chromaIn` holds.
- **Proven.** stats-panel-0.8.132.png: head "Statistics ×" fully visible, then Video h264 640 × 480 24.989 fps
  (the file is 640 × 480, 25 fps per ffprobe), Decoder output I420, Decoded 50 /s (961), Shown by libVLC 25 /s
  (321), Lost (late) 0 /s (0), To the window 25 /s (324), Left out by Vela 0 /s (0), Damaged data 0 · audio lost 0,
  Input 703 kb/s, Screen refreshes not known.

## 0.8.133 — player/LyricsView.qml (the lyrics screen)

Moved as in the reference: the screen shows when a song has a .lrc next to it and Settings → Subtitles →
"Show lyrics full-screen" is on (`lyricsOn` = lyrics && !lyricsHidden && lyricsView && the item is audio);
the corner switch (`#lyrSwitch`, 12 in from the corner, 26 tall) and Y (`toggleLyrics()`) take turns between
the lyrics and the cover; synced lines follow `player.time`, the current line bright at 106% and centred, the
others at 0.36, an empty timed line at 0.2 drawn as ♪, an unsynced file at 0.85 with no follow; a click on a
synced line seeks to its moment. The row in the player menu (Main.qml:708) exists only for a song with lyrics.

Deviations, all logged rather than fixed:
- The blurred cover: the reference blurs a 320px thumbnail with a MultiEffect (blur 1, blurMax 64). The port blurs
  that same 320px thumbnail with three box passes whose spread is the same 64 screen pixels, and lays the same 68%
  black over it. The kernel is an approximation of Qt's own fast blur: the radius matches, the shape of the falloff
  is ours.
- That cover is drawn in every music-background mode. The reference draws its own background only when
  Settings → Music player → Background is "Default" and otherwise shows the #audioBg layer, which this port
  does not have yet (it is a separate slice).
- The fade mask at the top and bottom of the scrolling column (MultiEffect maskSource) is not drawn.
- Unsynced lyrics do not scroll by hand (the reference's Flickable is interactive then); the column sits 28% down
  and stays there.
- `lyricsSize` is read for the type size; the hover opacity of 0.6 on a line under the pointer is applied.

## 0.8.134 — PlayerView.qml `#idle` .np-cover (the song's cover)

The cover is drawn as the reference draws it: only for an audio item that has one, only while no lyrics show and
no video plays; a square of `min(width, height) * coverSize / 100` (Settings → Music player → Cover size, 40 by
default) in the middle of the player, radius 8, the picture cropped to fill it (Image.PreserveAspectCrop).

Deviations, logged rather than fixed:
- The corners are carved in the stage colour with the same corner-notch polygons the control bar uses, instead of
  clipping the image to a rounded rect. The picture behind them is the stage, so the result is the same, unless the
  cover is made large enough to reach the floor band (coverSize above ~55), where a notch would show the stage
  colour over the floor.
- The reference decodes the cover at the shown size × devicePixelRatio; the port draws the library's cover file as
  it is, scaled to the square.
- The pixel cat that shows instead when there is no cover (#idle's PixelCat) is still to come.

## 0.8.135 — PlayerView.qml PixelCat (the pixel cat of the idle player)

The cat is the reference's: the same 18×17 rows, the same palette (W #ececec, K #111, P #f6b8c4, G #a8a8a8), the
same four layers (body with skin under the eyes and the mouth, tail, eyes, mouth) and the same grouping, so a
click plays one of the six tricks — meow (mouth 3.4×, the "Meow!" bubble fading over 1.3 s), blink (eyes shut
twice while the head tilts 8°), wag (the tail −14° … 16°, three swings), jump (squash, stretch, up 28 %, land
squashed), spin (a full turn in 0.9 s) and hearts (five of them rising) — never the one before it, then 1.4 s of
rest. Its size and place are the reference's: width min(player width × 0.32, 260), 17/18 as tall, its centre 6 %
of its height above the middle. A click on the cat is a trick and not the stage's play/pause, which is the
reference's layering (the cat's MouseArea sits above the stage's).

Deviations, logged rather than fixed:
- The meow is silent: the reference plays assets/meow.wav through QtMultimedia's SoundEffect, and this port has no
  path for a sound effect outside the player's own media.
- The bubble's "Meow!" is not bold (the port has no bold face for the interface font).
- The tricks are drawn as filled pixel rectangles and transformed quads rather than as four rasterised SVG layers,
  so an edge under a rotation is a polygon rather than a resampled image; nothing turns on during a trick except
  the tail, the eyes and the mouth, and those keep their axis-aligned pixels.

## 0.8.136 — PlayerView.qml `#audioBg` (the music background)

Behind a song the player fills with the reference's background: `Settings → Interface → Music background` decides —
"Blur" (the cover), "Gradient" (two colours of the cover), "Black", or "Default" which keeps the plain stage. All
but the plain stage are dimmed by `audioBgDim` (65 % by default). The floor band and the lyrics screen hide it, as
`visible: root.abOn` with `.floor`'s own condition does in the reference; the cover and the cat sit above it.

Deviations, logged rather than fixed:
- The blur's kernel: the radius is the reference's (blurMax 64 x blur 1 = 64 screen pixels) and the saturation is
  taken to 30 % as the file says, but the falloff is three box passes, an approximation of Qt's own fast blur.
- The gradient uses the reference's dark pair (#3a3a46 → #121214) in every case: `coverColors()` (the cover at 8×8,
  the average of the top-left and the bottom-right 4×4) is not ported yet, so a song with a cover does not tint its
  own gradient.
- The gradient is drawn as 32 thin quads across the diagonal, which matches a 135° CSS gradient to the eye but is
  not the same rasterisation as the reference's Shape.

## 0.8.137 — library.cpp coverColors() (the gradient's two colours)

The gradient background now takes a song's own colours, as the reference works them out: the cover scaled to 8×8
(IgnoreAspectRatio, smooth) and then the average of the top-left 4×4 and of the bottom-right 4×4. The port averages
each quarter of the cover, which is the same pair of colours (the 8×8 scale's blocks are the quarters). Without a
cover, or in the blur and black modes, the reference's dark pair (#3a3a46 → #121214) stays.

Deviation, logged rather than fixed: the reference calls coverColors() whenever the binding is evaluated; the port
works the pair out once per cover and keeps it, because decoding the cover on every frame would cost the picture
time. The two colours are the same either way.

## 0.8.138 — the FFmpeg playback path (Engine.qml `byFfmpeg`, vlcplayer.cpp TcSource)

The reference's own stream: when a file's extension is in Settings → Engine → "Always play with FFmpeg" (the
`classicTypes` list), the file is not given to libVLC. Instead its bundled ffmpeg is started with the reference's
arguments — -hide_banner -loglevel error -nostdin, -ss <seconds> when the file is opened past the start, -map 0:v:0?
-map 0:a:0?, libx264 -preset veryfast -crf 20 -pix_fmt yuv420p, aac 192k stereo, -f mp4 with
frag_keyframe+empty_moov+default_base_moof to pipe:1 — and the bytes go to libVLC through libvlc_media_new_callbacks
(src/tc_source.rs holds the three callbacks). A piped fragmented MP4 has no time or length of its own, so the port
keeps the reference's own clock: while it plays, the elapsed time times the rate is added to what has played; the
length comes from the library (the option carries it, and set_known_length() fills it if the probe arrives later);
a seek starts ffmpeg again at the moment asked for, with -ss, and re-pauses if it was paused.

Deviations, logged rather than fixed:
- The callbacks read the child's stdout directly (a blocking read) where the reference's QProcess waits in 200 ms
  slices with a "still running?" check; the end of the stream is the same zero-length read.
- The process is not given a deadline of its own beyond libVLC closing the stream: the reference's tcOpen waits up to
  5 s for the start and tcClose up to 2 s for the kill, and the port waits without a bound in open and waits for the
  child in close.
- The item menu's own row (Main.qml:226, "Always play .%1 files with FFmpeg") is drawn and live (menu.rs:358,
  handled at main_window.rs:4889), on the same `classicTypes` setting the Engine page edits. Corrected in the 0.8.227
  audit, which found this line still saying it was not drawn.

## 0.8.139 — the FFmpeg row in the item menu, and the seek on that path photographed

The entry menu now carries Main.qml:226's row: "Always play .<ext> files with FFmpeg", drawn only for a file whose
extension can go through the FFmpeg stream (not MIDI, not a name without one), checked while `classicTypes` holds
it, and toggling it writes that list exactly as Engine.qml:99 setByFfmpeg() does. Settings → Engine's own row is
live now for the same setting.

A seek on this path was photographed: a click at 70% of the bar on a file playing through ffmpeg lands at 00:00:25
of 00:00:30, and the log shows the second "ffmpeg: playing … through its own stream" — the stream started again
with -ss, as vlcplayer.cpp:489-493 does, rather than libVLC being moved.

## 0.8.140 — dialogs/Convert.qml and Converter (#150, "Compress or convert…")

The item menu's row opens the reference's dialog: the file's name, what it is now (size, height, length — probed with
FFmpeg when the library has not looked at it yet), the four modes (Smaller / Target size / Video format / Audio only,
or Convert / Target size for a song), the resolution list (1080, 720, 480, 360, 240, 144 — never as tall as the
source), the format lists (only what this FFmpeg can make), the frame rate, the size field, a progress bar and the
summary line, with Close and Start/Again in the foot. The job itself is qt/src/converter.cpp's: the same arguments,
the same two passes for a target size (the first only measures), the output named "<name> (compressed).<ext>" next to
the original and numbered if it exists, "-progress pipe:1" read for the bar, a stop that kills the process and removes
the half-made file, and the last line of FFmpeg's own error when it fails.

Deviations, logged rather than fixed:
- The reference redraws continuously (QML); this port draws on demand, so while a job runs it asks for a frame every
  100 ms. Without that the bar froze at 0% and the dialog never learned the job had finished — found while proving
  this build.
- The ⓘ popovers next to the rows are drawn (convert.rs:349-361 for this dialog, settings_window.rs:1392/1456 for the
  settings pages). Corrected in the 0.8.227 audit, which found this line still saying they were not.
- The size field is egui's own single-line text field, not the reference's TextField.
- The ≈ size after each resolution (the reference's trial encodes through Converter::estimate) is not computed, so the
  list shows plain "720p" without an estimate.
- "Show in folder" after a file is made is not in the foot yet.

## 0.8.141 — the jobs pill, "Run in background" and "Minimize" (#150, Main.qml:960-984, Convert.qml:158-160)

A conversion now runs whether or not its dialog shows. While it does, the title bar carries Main.qml's jobsPill: the
download icon, "Converting · N%", and a 2px accent line under it filled to the same N — left of the window buttons, a
click brings the dialog back on that job. The dialog's foot gains the reference's two busy-only ghosts: "Run in
background" (Convert.qml:88 hideToBackground — the dialog closes, the job goes on, and the window's OSD says "Still
working in the background: <name>") and "Minimize" (Convert.qml:158 — `ctl.minimizeWin()`, the window goes down and the
job keeps running). Both sit left of Stop in the reference's order.

Deviations, logged rather than fixed:
- The reference's foot is a RowLayout, so the primary's slot disappears while it is hidden (`visible: !job.busy`); the
  first cut of this port kept the slot and pushed the three busy buttons 98px off the right margin. Fixed to match the
  reference, found by measuring the frame.
- Closing the dialog while a job runs does not go through the reference's beforeClose → "Stop converting?" question
  (Convert.qml:31, 84-86). The scrim and Escape already do nothing while busy, as in the reference's NoAutoClose; the
  window's own close button still ends the app instead of asking.
- The ghost buttons are fixed widths (Minimize 100, Run in background 150, Stop 80, Close 90) rather than sized to their
  text the way Button.qml's padding does it.

## 0.8.142 — SettingRow.qml's ⓘ popovers in the Convert dialog (#150, SettingRow.qml)

Every row of the dialog now carries the reference's ⓘ after its label: 15×15, dim, accent while its explanation is open.
A click (or Enter/Space on it) opens SettingRow.qml's popover: a panel the width of the row, panel2 with a 1px accent
border, the explanation at 12.5px wrapped inside 12px padding. It floats over the window rather than pushing the layout
around, one at a time, under its row — or above it when the row sits in the lower half (the buttons are below) or there
is no room below. A click on the panel closes it, a second click on the same ⓘ closes it, Escape closes the explanation
before it closes the dialog, and switching mode closes it (onModeChanged). The six texts are the reference's, verbatim.

Deviations, logged rather than fixed:
- The ⓘ is drawn on all six rows; the reference hides it when a row has no `info`, which none of these six does.
- Keyboard focus (Enter/Space on a focused ⓘ) is not there: this port's rows are painted, and only the mouse opens a
  popover.
- "Show in folder" in the foot (visible once a file is made, Convert.qml:157) is still missing.

## 0.8.143 — Converter::estimate() (the ≈ sizes) and "Show in folder" (#150)

The resolution list now says about how large each height makes the file, as the reference's does: Converter::estimate()
runs a short trial encode per height on a background thread — two 4-second bits (at 30% and 70% of the length; the whole
file when it is shorter than 12 seconds) concatenated, scaled to the height, H.264 CRF 23, preset medium, no sound, into
a temp .mkv — and scales the bytes it got to the whole length, plus 160 kb/s of sound and a little for the container. The
heights are measured one after another; a new call kills the one before; starting a real job stops the trial. The dialog
picks the finished ones up on the next frame and shows "720p  ·  ≈ 21 MB" both in the list and in the closed field, which
is now as wide as its own text (SettingRow's holder is content-sized) instead of a fixed 150. The trial runs for the
resolution mode only, and again when the file, the mode or the frame rate changes (onItChanged / onModeChanged /
onFpsChanged).

The foot also gains Convert.qml:157's "Show in folder" once a file has been made: leftmost in the foot, and a click runs
library.cpp's reveal() on the new file — the same call the item menu's row makes.

Deviations, logged rather than fixed:
- The trial's temp file is a single yplayer-estimate.mkv in the system temp folder, removed when the run ends; the
  reference keys it by the Converter object, so two dialogs at once would not share it.
- A trial that FFmpeg refuses (no libx264, a file it cannot read) leaves that height without an estimate, as in the
  reference; nothing is shown in its place.

## 0.8.144 — the footer's row stays inside the dialog (#150)

The footer's buttons are laid out right to left, and only the buttons that are actually visible take a slot. Until now
every button's width was subtracted whether or not it was drawn, so in the done state "Show in folder" was pushed to
x 310..429 - 60px outside the dialog's own left edge (370), over the page behind the modal. Convert.qml's foot is a
`Row { anchors.right: parent.right; spacing: 8 }` whose invisible items take no room, so the port now does the same:
"Show in folder" sits immediately left of Close, at x 577..694 in the 1280-wide frame, with Close 705..792 and Again
802..891, all inside the dialog and on the rows' own line.


## 0.8.145 — keyboard on the ⓘ, "Stop converting?", and DialogBox's head colour

SettingRow.qml's `Keys.onPressed` is there now: the ⓘ takes focus (a click leaves it there, as the reference's
`activeFocusOnTab` button does), a focused one draws the reference's 2px accent ring 2 out from the icon, and Enter or
Space opens or closes its explanation, as with a click.

Closing the window while a conversion runs no longer kills the job silently: Convert.qml's beforeClose -> askStop()
puts up the reference's question first - "Stop converting?", "<file> is still being made.", "Stop" / "Keep going in the
background". "Stop" cancels the job and leaves the dialog on its idle state; "Keep going in the background" is
hideToBackground(): the dialog hides, the window stays, the job runs on, and the OSD says "Still working in the
background: <name>".

Found and fixed while proving it:
- The window's key pass closed every ask on Escape before the ask itself was ever drawn, so ask::show never returned
  Out::Close and the "keep going" branch never ran. That early Escape now runs askStop's action too.
- ask.rs laid its foot buttons out at a fixed 90px, so "Keep going in the background" spilled out of the panel. They are
  sized to their text now (Button.qml: text + padding, 90 at least), still spread to the panel's two edges - which is
  what DialogBox.qml's footer does (`Layout.fillWidth` spacers between the buttons), unlike Convert.qml's right-anchored
  Row.
- The convert dialog painted its head with Theme.panel2 (#262626); DialogBox.qml's `.dlg-head` is `color: Theme.bg2`
  (#0f0f0f), which the ask already used. Both dialogs now draw bg2, with the reference's 10px strip that squares the
  band's lower corners.

Deviations, logged rather than fixed:
- The reference's ask belongs to the dialog window; here the dialog lives inside the main window, so the question comes
  up on the window's close (title bar x, Alt+F4) rather than on a dialog-only close. Escape while a job runs still does
  nothing (the reference's NoAutoClose).
- "Stop" does not also close the window the user tried to close: the reference's ask belongs to the dialog, and stopping
  leaves the dialog idle.

## 0.8.146 — a background job says how it ended (Convert.qml:82, Main.qml:655 convertEnded)

When a conversion finishes while its dialog is hidden, the window's OSD carries the reference's line: the summary and
the file that was made ("Done — compressed to 144p (2 MB) · big (compressed).mp4"), or "Could not make it: <error>".
The dialog's own OSD line ("Still working in the background: <name>") is taken whether or not the dialog is open, which
is what kept this from showing before.

Checked while proving it: the port does not clear the ≈ estimates when a job starts - Convert.qml's start() only stops
the trial - so the resolution row keeps "144p  ·  ≈ 2 MB" while the job runs and after it (two spaces around the dot, as
in the reference's `h + "p" + "  ·  ≈ " + Lib.sizeFmt(...)`).

## 0.8.147 — the resolution list really is filtered, and the dialog's Tab order is the reference's

`Converter::probe` reads the height from the ", NNNxNNN" of the first video stream line (its regex is
`, (\\d{2,5})x(\\d{2,5})`). The port took the first `x` in the line instead, and in `Stream #0:0[0x1]... 256x144` that
first `x` is the stream tag: the width read "0", the check threw it away, and the height came back 0. With 0 the
`!srcHeight` half of `heightList`'s filter passes everything, so a 144p file offered to "compress" itself to 1080p.
Probe now finds the comma-and-space form and stops at the first video line, as the reference breaks out of its loop:
big (compressed).mp4 (256x144) reports 144p, and its Resolution field is empty because nothing is below 144.
A 720p source lists 480p, 360p, 240p, 144p - 720p itself is not below 720, so the filter drops it.

Also in this build:
- Select's text when no option matches is empty (Select.qml: `current ? current[1] : ""`), not "0p".
- Segmented.qml has no `activeFocusOnTab` and its choices are plain Rectangles with a MouseArea, so the mode pills are
  not Tab stops; the port had made them focusable, which put four invisible stops at the head of the dialog's Tab walk.
- Tab now stays inside the dialog, which is what a QML Popup's focus scope does; the window behind it is not walked.
- The reference's focus rings are drawn: Button.qml:38 (2px accent, 3 out, radius + 3) on Start, Close, Stop, Run in
  background, Minimize and Show in folder; IconButton.qml:28 the same 2 out; Select.qml:16 the border turns accent
  while the list is open or the field has Tab focus; SettingRow.qml:52 the circle on the ⓘ (already there).
- Open, and the reference's behaviour is the other way: with a Select's list open, Escape closes the dialog as well
  instead of closing the list first. A QML menu closes itself before its dialog sees the key.

## 0.8.148 — Escape closes an open Select list first

The dialog's Escape chain is now the reference's: an open Select list closes (a Qt menu takes the key before its parent),
then an open explanation, then the dialog itself while no job runs (Convert.qml:30 CloseOnEscape).

## 0.8.149 — the Size (MB) row is one Tab stop, not two

Convert.qml's Size (MB) row holds a TextField, and a Qt TextField is not `activeFocusOnTab` (unlike Select and Button,
which set it themselves). The dialog's Tab order had a stop for a Select that row does not have, so Target size mode
walked one invisible stop before the ⓘ.

The Tab position is remembered by the id of the last stop, not by its place in the list: the rows change with the mode
(one row in Audio only, two in Target size), and a remembered position landed on Close instead of the Format field when
the list got shorter.

## 0.8.150 — sizes are Lib.sizeFmt's, not decimal megabytes

`Lib.sizeFmt` counts in MiB (1048576), gives KB under one, one decimal below 10 MiB and none above it, and two decimals
for GB; the port divided by 1e6/1e9 with no decimals for MB, so a 27,571,106-byte file read "28 MB" where the reference
says "26 MB", and a 4,960,369-byte result read "5 MB" where the reference says "4.7 MB". Rounding follows JavaScript's
toFixed (half away from zero), which Rust's `{:.N}` does not do by itself.

## 0.8.151 — the probe cache keeps the tracks, so Media information's Audio row is filled

probe-cache.json stored the format, length, size, codec, cover and HDR flag but not the audio tracks, the subtitle
tracks or the chapters. Every file read from the cache - which is every file after the first run - showed "Audio —"
and "Subtitles —" in Media information, although ffmpeg had found them. The cache now writes and reads them, and the
key goes from v4 to v5 so the entries already on disk are read again.

## Observed, not ours to fix: a target size on the app's own MKV fails inside FFmpeg

Compressing `clip.mkv` (made by this app's Video format mode) to 3 MB runs both passes and then ends with
`Error submitting video frame to the encoder` / `Conversion failed!`, leaving the dialog with the failure line and no
file. The same two FFmpeg commands, run by hand outside the app with identical arguments, fail the same way on the same
file; the same target size on an MP4 source works. The difference is the input: the app's MKV starts at -0.023 s.
Same arguments and the same bundled FFmpeg in the reference, so the reference fails here too - recorded, not changed.

## 0.8.152 — F1: the Keyboard shortcuts dialog (dialogs/Shortcuts.qml)

F1 opens the reference's shortcuts panel: DialogBox 820 wide, the rows of `pb.actions` that have keys (in Playback.qml's
order, the user's own keys when Settings has them) followed by Shortcuts.qml's ten fixed shortcuts, in two columns of
44px rows, each with its key caps (KeyCaps.qml: 34 wide at least, 32 tall, panel2, a 1px line and the 2px edge under
it; a "/" between the keys of one action, "SHIFT" before an uppercase letter, the arrows and media keys as symbols).
The list scrolls with the wheel inside a Flickable-sized box (min(grid height, the window's height - 220)) and Escape
or Close closes it. F1 is handled in the window's own keys, as Main.qml:1416 does.

## 0.8.153 — the Keyboard shortcuts dialog's scrollbar

Shortcuts.qml attaches `C.ScrollBar.vertical: ScrollBar {}`, which the reference does not restyle: the Basic style's
bar is a 6px handle, radius 3, with 2px of padding, over a track that only shows while the bar is active. The port drew
none, so a list that scrolls had no indicator; it now draws the handle at the Flickable's right edge, its length and
place following the scroll.

## 0.8.153 — Chapters and bookmarks (dialogs/Bookmarks.qml, #120)

Ctrl+B puts a bookmark at the current place and Ctrl+Shift+B opens the panel, both from Playback.qml's own actions. The
panel is the reference's: 520 wide, "Chapters" with the file's own chapters (or "This file has no chapters."), then
"Bookmarks" (or "No bookmarks yet. Press Ctrl+B while playing to add one."), each row a 72-wide time button that seeks,
the bookmark's name, and its × to remove, then "Add bookmark here" and the note. Bookmarks live in library.json under
"bookmarks" as { src: [{ t, name }] }, the shape library.cpp uses, and are saved with the library.
The name is a field now: a click puts the caret in it, typing takes the keys (the window's shortcuts stay out of the way
while it is being edited, as a focused Qt TextField does), and Enter or losing the field commits it through setBookmarks.
Shift+N and Shift+P jump to the next and previous chapter or bookmark, over the chapters and the bookmarks sorted
together, as the note in the panel says. The item menu's "Add bookmark" and "Chapters and bookmarks…" rows call the same
two actions instead of being drawn dead.

## 0.8.155 — the player menu's bookmark rows are live, and the two jump rows follow the reference's `disabled:`

Main.qml playerMenu (:1212-1213) writes `disabled: !it` on "Add bookmark" and "Chapters and bookmarks…": dead only
while nothing is playing. 0.8.154 wired their actions but still passed the disabled flag as a constant, so the menu drew
both at 0.4 with a file playing. They now carry `!has_media`, as the reference does, and do their work from the menu:
"Add bookmark" pushes the bookmark at the current time through the same code path as Ctrl+B, "Chapters and bookmarks…"
opens the panel from 0.8.153.

The same reference block writes `disabled: !it || !pb.markTimes().length` on "Next chapter / bookmark" and "Previous
chapter / bookmark" (:1218-1219); the port had them constant-dead. They now carry `!has_media || marks == 0`, with
`marks` the count of the file's chapters plus bookmarks, and they run the same step as Shift+N / Shift+P (`jumpMark(1)`
/ `jumpMark(-1)` in the reference, the "nextChapter" / "prevChapter" actions here) instead of Action::None.

Two consequences of the reference's own layout, kept as they are: the submenu is taller than the 760-high window, so
placeAt() pulls it to the top (y = 6) and its last row sits under the window's edge, exactly as the reference's clamp
does; and the "Chapters and bookmarks…" label elides in the 260-wide row next to its "Ctrl + Shift + B" shortcut.

## 0.8.156 — a menu no taller than the window, and the part that does not fit scrolls (ContextMenu.qml)

The submenu placement comment claimed the reference's `placeAt()` keeps the last row reachable. It does not: it only
moves the popup up, so a menu taller than the window had its last row cut off at the window's edge with no way to reach
it. ContextMenu.qml answers that with four things, all of them now in the port:
- `height: Math.min(implicitHeight, (parent ? parent.height : 10000) - 12)` (:23) and `scrolls: implicitHeight > height`
  (:24): a menu is capped at the window's height minus 12 and knows whether it scrolls.
- `contentItem: Flickable { clip: menu.scrolls; interactive: menu.scrolls }` (:59) with `WheelScroll {}`: the wheel
  scrolls the menu while the pointer is over it, and the surface behind it does not also take the wheel.
- `C.ScrollBar.vertical: ScrollBar { policy: menu.scrolls ? AlwaysOn : AlwaysOff }` (:64): the same 10px bar, 2px
  padding and 6px panel3 thumb as every other scrolling surface (scrollbar.rs), always on while the menu scrolls.
- the item width `menu.width - 12 - (menu.scrolls ? 10 : 0)` (:82), so the bar does not sit on the labels; and the
  submenu is placed from its row's own position (`openSub(): sub.placeAt(p.x + row.width + 8, p.y - 6, p.x - 6)`), so
  scrolling the parent moves the submenu with it.

Three numbers this touched were wrong against the same file and are now the reference's: the popup's padding is 6
(:11, was 4), a separator is 11 high (:85, was 9), a header is `toUpperCase()` (:86, was drawn as written), and the
box is `Theme.panel` with 10px corners (MenuBackground.qml, was panel3 with 8) - the panel3 thumb of the scrollbar is
what tells the two apart.

Not done, logged: ContextMenu.qml's `Keys.onPressed` arrow-key movement between rows and its `reveal(i)` (:56). The
port's menus are driven by the pointer only, so nothing moves a selection that would need revealing.

## 0.8.158 — "Open network stream" (dialogs/Network.qml)

The dialog, the frame, and the three ways the reference opens it: Ctrl+N (Main.qml:182's action), the "…" menu's
"Open network stream…" row (:895), and Settings → Network → Streams → Open…, which closes the settings first
(NetworkPage.qml:36). The body is Network.qml's: "Network URL" over "You can enter multiple links, one per line.", a
110-high text area (track colour, 1px line, the accent border while it has the focus, 8 in for the text, the wrap
anywhere of its TextEdit, "e.g. https://www.example.com/stream.m3u8" while it is empty), "Playlist name (optional)"
with its line and 34-high field, the accent "Show more options" link, and under it the 16px check box "Play another
media synchronously" with its explanation and the path field with Browse. Foot: Cancel and the primary Open, 90x32,
18 in from each edge; Escape and the close mark close it (DialogBox).
Open does what Main.qml:285-291 does: the text split on whitespace, only http/https/rtsp/rtmp/mms kept, and
"No valid URL entered" when none is left; networkHistory is the new links then the old ones, capped at 30; a playlist
is created when a name was typed; the links join the library through addSources and the first of them plays.
Two things are logged, not hidden: the "Play another media synchronously" path is drawn as the reference draws it but
its choice has no effect yet, because the port's player has no `:input-slave` option to pass it to; and the reference
fills an empty URL box from the clipboard on open (System.clipboardLinks), which this port does read
(`open_network`, main_window.rs:552-566). Corrected in the 0.8.227 audit, which found this line still saying it did not.

## 0.8.158 — the window's keys are off while a dialog has a text field

The dialog's typing test made a real bug visible: with the network dialog's URL box focused, the letters still went to
Playback.qml's actions as well (p, l, s …), so the app acted while the field took the same keys. The gate that already
covered the search box and the bookmark name (`typing`) now covers an open Network, Ask or New playlist dialog, which
is what the reference gets from its KeyFilter being off while a TextField has the focus.

## 0.8.160 — "What's new" (dialogs/WhatsNew.qml, #71) and the Markdown it is drawn with

The dialog: maxWidth 620, the head "What's new", the changelog in a Flickable of `Math.min(implicitHeight, 420)` with
its wheel, its scrollbar and the 12px text, and one primary OK; Escape and the close mark close it. Opened from the
title menu's "What's new" row (Main.qml:1281, `since: ""`), which was drawn dead before this build. The text is
CHANGELOG.md from the repository, copied into the tree unchanged and compiled in, as system.cpp:288 reads
":/qt/qml/VLCR/CHANGELOG.md"; each "## x" block becomes "### Version x" plus its body, and only blocks newer than
`since` are kept (WhatsNew.qml's `newer()` compared part by part).
WhatsNew.qml:26 draws that text with `textFormat: Text.MarkdownText`, so the port lays it out as Markdown now instead
of drawing the file's own characters: "**bold**" and "*italic*" are faces, not markers, and "- " is a bullet, with the
body in Theme.text2 at lineHeight 1.25. The faces come from the platform: the same family's bold and italic files
(Segoe UI Bold/Italic on Windows, DejaVu Sans Bold/Oblique on Linux, Arial Bold/Italic on macOS), and each family
falls back to the regular face's list when the file is not there, so the family always exists for epaint.
The emoji the changelog carries are the platform's own glyphs: the system emoji face (Segoe UI Emoji, Noto Color Emoji,
Apple Color Emoji) is appended last to the interface's font stack, so everything the UI font has still comes from it and
only the emoji come from there. Nothing is bundled.

## 0.8.160 — the network dialog's clipboard prefill, and the synchronous media it hands to libVLC

Network.qml `onOpened`: `System.clipboardLinks()` fills the URL box when it is empty, selected so typing replaces it,
and the field takes the focus. The port reads the clipboard (arboard), keeps the text only when it starts with
http/https/rtsp/rtmp/mms, and the first character typed replaces it. All three ways into the dialog (Ctrl+N, the "…"
menu's row, Settings → Network) go through the same opener.
"Play another media synchronously" now does what the reference does with it: the file or URL is kept per stream
(Engine.qml `en.extra`), and when that stream opens, `:input-slave=<it>` is added to the media's options beside
`:start-time`, through libvlc_media_add_option - the same path the reference's Engine.qml takes.

## 0.8.161 — the title menu against Main.qml:1265-1284

"Check for updates" is not in the reference's titleMenu at all (it lives in the Mac app menu, MacMenu.qml:27), so the
row is gone. "Keyboard shortcuts" carries no disabled in the reference and is live now (F1's dialog). "About" is
`qsTr("About Vela Player %1").arg(System.version)`, so it reads "About yPlayer <version>".
The rows above Settings follow the reference's own rules: "New playlist…" has no disabled at all; "Add current to
playlist…", "Snapshot", "Media information" and "Statistics" are dead only while nothing plays; "Compress or convert…"
also dies on a remote item (`!current || current.remote`); "Move to the Trash" dies with `!current || !pb.canTrash()`.
Newly wired from that menu: New playlist (its dialog), Snapshot, Keyboard shortcuts, Media information and Compress or
convert - the last two now act on what plays when the menu is the title one (`convertDialog(current)` / `mediaInfo()`),
not only on a library row.
Still drawn dead, with their reasons: "Record" (then: the port had no recorder and no `player.recording` to switch the
label - **superseded by 0.8.219**, where the row is live and the label switches),
"Picture-in-picture" (no PiP window in the port), "Move to the Trash" (`canTrash()` and the trash move are not built).

## 0.8.161 — the Playlists page's count, and the library toolbar's More button

Lib.js:180: on the Playlists page with no playlist open the count is the number of playlists, not the library's items
(:173 is Home, :186 every other page's list plus folders); Browser.qml:61 draws the label only above zero, so a zero
count is no label at all rather than "0 items".
Browser.qml:71's More button was missing from the toolbar. It is the toolbar's last control (rightmost), and it opens
Main.qml:185-193's menu: Grid / list, Rescan (F5), Sort by name/date, Export playlist… while a playlist is open, then
openMediaItems() and Manage media folders…. Rescan and Sort are wired to the same code the toolbar's own buttons run;
"Grid / list" is drawn dead because the port has a single library layout (logged).

## 0.8.161 — every scrolling surface draws the same scrollbar

The reference attaches `C.ScrollBar.vertical: ScrollBar {}` to each of its Flickables and ListViews, and
controls/ScrollBar.qml gives it one look: 10 wide, 2 of padding, a 6px panel3 thumb, and `size < 1 ? AsNeeded :
AlwaysOff`. Three surfaces were not using the shared drawing:
- the Keyboard shortcuts dialog drew its own handle by hand (theme.dim, 6px, 8 in from the body's edge, min 24) - a
  different colour and geometry from every other window; it now calls scrollbar::draw like the rest.
- the Channels grid scrolled with no bar at all; ChannelsView.qml:137's bar is drawn now.
- the Quick panel's page scrolled with no bar; QuickPanel.qml:90's bar is drawn now.
Already on the shared bar and confirmed: Browser (grid), SidePanel, QueuePanel, SettingsWindow (both its list and its
page), WhatsNew, and ContextMenu's menus (AlwaysOn while they scroll).
Open: the reference has two bars in SidePanel.qml (:45 the TV channel list, :77 #sideList) and two in ChannelsView
(:104 the list, :137 the grid); the port has one scrolling list in each, so only one bar exists to draw. The Browser
draws a second bar for the Home page's own Flickable, which the reference does not have (its Home is drawn inside the
same ListView) - kept for now, logged.

## 0.8.161 — the subtitle family gets the interface's faces behind it, and three hovers in the New playlist dialog

install_subtitle_font() built the "sub" family as `vec!["sub"]`, so any glyph the subtitle face lacks - Arabic, CJK, an
emoji - had nothing to fall back to and came out as a box. The family now carries the interface's own list behind it,
the way the bold and italic families already do. The other named families ("bold", "italic") already fall back.
NewPlaylist.qml:29/45/54: the cover box's border turns the accent colour on hover, the drop zone's dashed outline turns
the accent colour on hover, and the plus in the cover box turns Theme.text on hover.

## 0.8.162 — the title menu measures its widest row, and the font stack gains an Arabic-capable face

The title menu's width came from a constant, so the widest row was clipped: the first group's last row read
"Open network strea" with its shortcut cut off the edge. `menu.rs` now measures the rows it is about to draw
(`natural_width()`) and uses that measurement for the popup width and for the width a submenu's parent row needs,
falling back to the old constant only when nothing was measured. Rows, order, shortcuts, disabled states and the
`!current` gating are unchanged from Main.qml:1265-1284; only the width is measured instead of assumed.
`theme.rs` install_fonts() appends an Arabic-capable system face ("arabic") to the Proportional stack, so Arabic
glyphs have a face to come from instead of falling through to a box. That face alone does not shape or reorder Arabic:
the letters still join left to right and the bidi order is still the input order. The shaping layer (unicode-bidi +
rustybuzz over the same draw path, Latin runs untouched) is the next build, and it must reach the subtitle text too,
not only the interface - her decision, 2026-12-22: «في كل مكان في البرنامج، حتى الترجمة».

## 0.8.163 — Arabic is shaped and reordered, in the interface and in the subtitle line

The faces added in 0.8.162 gave Arabic glyphs somewhere to come from, but the text was still drawn as the input
string: letters unjoined, in logical order. This build puts the reference's text through a shaping step before it is
measured or drawn.
- `src/shape.rs` (new): splits the string into bidi visual runs with unicode-bidi (level 0 left to right, odd level
  reversed), then shapes each run with rustybuzz and maps the glyphs back to codepoints through the face's own
  reverse cmap (ttf-parser), preferring a presentation form in U+FE70..U+FEFF. A string with no RTL character returns
  `Cow::Borrowed` and is handed on untouched, so Latin is byte-identical to 0.8.162.
- Wired at the three choke points every string passes through: `controls/t.rs` (`t`, `t_elided`, `t_clipped`, so
  labels, menus, dialogs, buttons and the library rows all shape), `ui/layout.rs::measure` (the measurement uses the
  shaped string, so a right-aligned or elided Arabic label is measured as it draws), and
  `ui/player_view.rs::draw_subtitles` (the cue's line list is shaped before it is laid out, so the subtitle text goes
  through the same path).
- `theme.rs` now exposes `ARABIC_FACES` / `arabic_face_bytes()` at module level; `install_fonts()` and `shape.rs`
  read the same bytes, so the face that shapes a run is the face that draws it. The face the user picks in Settings
  stays first in the stack - the Arabic-capable face and the interface list sit behind it, unchanged from 0.8.162.
- Dependencies: rustybuzz 0.20, unicode-bidi 0.3, ttf-parser 0.25.
- Unit tests: `shape::tests::latin_is_untouched`, `arabic_letters_join`, `numbers_inside_arabic_keep_their_order`.
Captured: an Arabic-named file in the grid and in the side list and typed into the search field (`mp4.موسيقى`, joined
and right-to-left), an Arabic playlist name typed into New playlist, and an Arabic subtitle line drawn over a playing
file. Latin labels are unchanged in every frame.

## 0.8.164 — a field's text follows the run's direction (alignment)

Shaping fixed the letters; the alignment did not follow. A right-to-left name or query was drawn from the field's
left edge, so the text sat at the wrong end of its box. Her reading, 2026-12-22: in her own frame of the reference
(image-54862765.jpg) the Arabic name sits at the field's right edge, so a right-to-left run has to take the
paragraph's alignment with it.
- `shape::starts_rtl()`: true when the first letter that carries a direction is right-to-left. Digits, spaces and
  punctuation carry none, so "12 موسيقى" starts right-to-left and "clip 12" starts left-to-right.
- `controls/t.rs`: `t_field` picks `Align2::RIGHT_CENTER` for such a run and `LEFT_CENTER` for everything else, so a
  centred label is untouched - only a field, which lays its text out from an edge, changes side. `field_caret_x`
  puts the caret where the next character goes: after the run, which for a right-to-left run is its left end.
- Wired in the New playlist name field (which also gained the reference TextField's blinking caret while it has the
  keyboard), the Browser's search field, the settings pages' text rows and the colour field.

## 0.8.165 — a card's hover is the reference's scrim, not a disc

The hover sweep (31 controls, rest frame vs hover frame compared pixel by pixel) found one place where the port had
invented its own look: the library card. Card.qml:81-86 `.play` fills the picture with a 0x66 black scrim and puts a
28px filled white play triangle in the middle of it while the pointer is on the card, and Card.qml:97-103 turns the
card's 2px outline, which sits 2px outside the picture, the accent colour. The port drew a 44px black disc with an
18px triangle and no outline. It now draws the scrim, the 28px triangle and the accent outline, and the triangle is
white whether or not the item plays - the reference marks the playing item by its name's colour (Card.qml:114), which
this port already did.
Everything else in the sweep already matched: the rail's six rows, the title menu, the folder name (hover only while
the player is open, Main.qml:947 `enabled: win.inPlayer`), the four window buttons (close in red, the rest panel2),
back/forward/grid-list/rescan/sort/more, the side panel's sort button and rows, the list rows, play/prev/next, the
volume bar and the six control-bar buttons. The seek bar shows nothing on hover with no file loaded, which is the
reference's own condition (SeekBar.qml:95 `visible: area.containsMouse && root.dur > 0`).

## 0.8.166 — Search subtitles online: the dialog, its key rule, and the state a build without a client shows

dialogs/SearchSubs.qml is ported as src/ui/search_subs.rs, opened the way the reference opens it: the quick panel's
Subtitles tab, "Search online" row, "OpenSubtitles…" button (QuickPanel.qml:208 → Main.qml:688 searchSubtitles()),
which closes the panel and says "Play something first" when nothing plays.
- The key rule is the reference's own (subtitles.cpp:55-60): OPENSUBTITLES_API_KEY trimmed, else keys.json beside the
  program, its "opensubtitles" string, trimmed. Nothing else is invented.
- The dialog: 720 wide, the head "Search subtitles online", the title field (prefilled from the playing file's name,
  as subs.query(it.name) does), the 130px languages field (prefilled from subLang through the port's lang_codes), the
  primary Search button, the two-letter-codes hint, the status line, the results box, and one Close button in the foot.
  The account block is hidden while the dialog is offline, which is the reference's own `visible: dlg.subs.online`.
- The strings are the reference's, word for word, starting with "Online subtitle search is not available in this
  build." The row in the quick panel is no longer the disabled row it was; it opens the dialog.
- What is NOT there yet, and why the status says so: the client behind the dialog. Search, download and login over
  ureq are not written, so `online()` is false whatever the key says and this build shows the reference's own
  "not available in this build" state rather than a search that cannot run. That is the honest state for a build with
  no client; the next build is the client itself (docs/next-searchsubs.md), and it needs a real key to be proven.

## 0.8.167 — the Search online dialog, measured against DialogBox.qml and SearchSubs.qml

Four deviations her review found in 0.8.166, each against a line of the reference:
- The head had no ×. DialogBox.qml:38-40 always draws an IconButton name "x", tip "Close", 10 in from the right
  edge, vertically centred in the 50px head. The port called icon_button::show with the salt and the icon name the
  wrong way round, so it asked for an icon called "osubClose" and drew nothing - a missing icon is silent. Fixed, and
  it closes the dialog.
- The single Close button sat on the left. DialogBox.qml:57-59 makes the model [null, button] for one button, so the
  leading gap takes the width and the button lands on the right. Fixed.
- The empty results panel was invented. SearchSubs.qml:70-72 gives the ListView
  `Math.min(contentHeight, Math.min(460, parent.height * 0.45))` and no background: with no results it is zero high
  and nothing is drawn. The port drew a 190px dark box. Removed; the row drawing now follows the QML's own delegate
  (52 tall, 2 apart, panel2 under the pointer, the LANG · title (year) · N downloads line, the "Fits this file" and
  "HI" pills, the Download button 10 in from the right) for when results exist.
- The languages field was empty. SearchSubs.qml:66 starts it from langCodes(Settings.subLang) joined, or
  Qt.locale().name.slice(0,2) when that is empty. The port now does the same, so a build with no preferred language
  shows the locale's two letters.
Also from TextField.qml, which the dialog's two fields are: the field is the track colour with a 1px line, the accent
while it has the keyboard, radius Theme.radius, 32 tall - the port had panel2 with no line at rest.
Kept as they were, both correct: the title prefilled through Subs::query (subtitles.cpp:238 strips the extension and
the release tags), and the account block hidden because online() is false (SearchSubs.qml:100 `visible: dlg.subs.online`).

## 0.8.168 — the OpenSubtitles client, and the dialog wired to it

subtitles.cpp's network half of the `Subs` class is ported as src/open_subs.rs, request for request:
- `api()`: the same base URL, the same three headers (Api-Key, `User-Agent: Vela Player v<version>`, Accept), the
  same bearer token on every route but /login, the same 20 s timeout (30 s for the download link), the same reading
  of `message` and of `errors`, the same logging of a failed request.
- `search()`: the same parameters, sorted and lower-cased, spaces as `+`, `,` left alone; the same movie hash (the
  file's size plus the 64-bit sums of its first and last 64 KB, 16 hex digits); `order_by=download_count`; at most 60
  rows; the same fields out of `attributes`/`files`/`feature_details`, including the release-name fallback and the
  `moviehash_match` and `hearing_impaired` flags.
- `download()`: POST /download with the file id, a 401 dropping the session as "expired" (#121), the link fetched with
  a 30 s timeout, the extension taken from `file_name` (srt/vtt/ass/ssa/sub, else srt), the name
  `<video stem>.<lang>.<ext>`, written next to the video when it is a local file and otherwise in
  `<data>/subtitles`, with `-1`, `-2` … when the name is taken; `remaining` comes back for the OSD.
- `login()` and `logout()`: the token, the user's name, the `base_url` the login hands back (normalised to
  `https://<host>/api/v1`), the session saved to `<data>/opensubtitles.json`, and the JWT `exp` check that drops a
  token which has run out (subtitles.cpp's constructor), so the app never shows someone as logged in while every
  download asks them to log in again.
- `error()` and `errorText()`: the same code from the HTTP status (401 splits into login/auth by whether the message
  says token, 406 is the limit, 429 is busy, >0 is server, else network) and the reference's own sentences, including
  the "(HTTP n: message)" rule for a server error and the appended reason for a network one.
- `networkReason()`: the reference's four sentences for a name that does not resolve, a refused connection, a timeout
  and a failed TLS handshake, chosen from ureq's own error text.
The dialog now uses it: Search spawns a thread (the port's usual mpsc pattern), reports "Searching…", then
"%1 subtitles found" or "No subtitles found. Try a shorter title or another language.", and each row's Download runs
the same way, handing the saved file back to the player through `ctl.sb.addFile` with the reference's
"Subtitle loaded · %1 downloads left today". The account block is drawn when a key is present: the 20-downloads line
or "Logged in to OpenSubtitles as %1.", Username/Password (masked), Log in, or Log out, and the login message line.
Unit tests: the query encoding, the JWT expiry, the movie hash and the error mapping.
What is still unproven, plainly: every path that needs a key. Without one the dialog shows the reference's
"not available in this build" state and nothing else can be exercised, so search, download and login are written to
the reference's shape but have not been run against OpenSubtitles. The first run with a key is the proof.

## 0.8.169 — the player menu's Previous and Next step through the queue

Main.qml:1196-1197's two rows were drawn disabled with the note that this port had no queue to step through. It has
one (the queue panel and `step()` arrived after that note was written), so the rows are now the reference's own:
Previous calls `pb.prev()` and Next calls `pb.step(1)`, both disabled only with nothing playing, and both run the same
code the P and N keys run - including prev's rule of going back to the start of a file that is past 3 s
(Playback.qml:361-362) rather than stepping back.
Record stayed disabled then: there was no recorder in this port, which is logged above. **Superseded by 0.8.219.**
Captured: the menu with the two rows bright beside the dim Record row, and the frame after clicking Next - the title
bar moves from clip.mp4 to the next item in the queue, موسيقى.mp4.
Still outstanding: a frame of the queue panel itself. My clicks aimed at its button opened the quick panel instead -
the two panels share the same slot on the right (both are drawn at `panels.right() - width`), so the queue needs a
frame with the quick panel closed first. That is a capture to take, not a defect found.

## 0.8.170 — the chrome shapes its own text: the title bar's file name, and four other places that laid out a raw string

0.8.169's own frame showed it: with موسيقى.mp4 playing, the title bar drew the name as separate letters in logical
order with ".mp4" on the right, while the video overlay's Arabic was correct. The overlay goes through t::t, which
shapes; the title bar built its own galley with `layout_no_wrap(name, …)` and so never entered the shaping path.
Her rule is Arabic everywhere in the program, and this was her own file name in the chrome, so it is fixed at the
source and the same audit was run over every other place that lays out a string for itself:
- the title bar's centre (the playing file's name, or the app's name) - shaped now;
- the title bar's folder/collection name galley, which decides the width the centre may use - shaped now, so the
  measurement matches what t::t draws;
- the OSD line (it can carry a file or folder name) - shaped;
- the media info panel's values (file name, codecs, size) - shaped;
- the lyrics view's lines (a .lrc beside the file is the user's own text) - shaped, both the normal and the
  current-line-at-106% galley.
Checked and left alone because their text is fixed English, never the user's: the "Continue from 0:53?" bar, the
convert pill's label, the What's new page, and the card's "N items" badge.
Captured: the title bar with موسيقى.mp4 playing, one connected right-to-left run with ".mp4" on its left, the version
string beside it; plus the player menu and the queue step re-shot from this build.

## Open item found while reaching for the convert window (no build yet)

A right click on a media card in the library does nothing. Card.qml's MouseArea accepts the right button and calls
`ctl.entryMenu({ kind: "item", it }, x, y, true)`, and Main.qml:212-234 builds that menu: Play, Add to playlist…,
Mark as watched / Mark as unwatched, Show in folder, Media information, Compress or convert…, Always play .%1 files
with FFmpeg, Select (cards only), then a separator and Remove from library.
The port only reads `secondary` for playlist cards (browser.rs:577); for a media card the flag is dropped
(card.rs:153 builds it, nothing consumes it). That is why the convert dialog, the media information panel and the
"remove from library" path are all unreachable from the library today, even though each of them is built:
src/ui/convert.rs, src/ui/media_info.rs and the library's own remove all exist and are wired to their own triggers.
Next slice: `menu::entry_items()` for a media item, opened from the card's right click at the pointer, with the rows
whose actions this port already backs - Play, Media information, Compress or convert…, Mark as watched / unwatched
when the library tracks it, Remove from library - and the rest omitted rather than drawn dead, which is the rule for a
menu that cannot back a row. List rows and the queue's own right click (`entry_menu` in queue_panel's Outcome, also
unconsumed) come with it.

### 0.8.171 - the item menu on a library card (the entry above, closed)

`card::Hit` now carries `secondary` (`Card.qml`'s MouseArea accepts the right button) and `browser::Outcome.entry_menu`
hands the item and the pointer to main_window, which opens the same `menu::entry_items` menu the side panel and the
queue rows already used. Main.qml:212-234's rows, in its order: Play (accent), Add to playlist..., Mark as watched /
Mark as unwatched, Show in folder, Media information, Compress or convert..., Always play .%1 files with FFmpeg when
the extension is one FFmpeg handles (checked while it is on), then a separator and Remove from library - or, inside
one's own playlist, Move up / Move down and Remove from playlist.
Not ported in this menu: Main.qml:215-216's multi-selection header ("%1 selected") and selActions, and :227's Select
row, because this port has no multi-select; those come with the selection model, not before it.
The rows are the reference's own handlers - Media information opens media_info, Compress or convert opens convert
with the item's own bytes, duration, height and audio flag, Remove from library goes through the library's remove -
so the three surfaces that had no way in from the library now have one.

### 0.8.172 - the convert dialog's body, and what the item menu really measures

Convert.qml's own body rules, now followed: `buttons: []` with the dialog's own Row inside the body, so the DialogBox
foot band and the rule above the buttons are gone, and the buttons sit at the bottom of the body, right aligned, 18 in
from the edge. `property real most: 0` is `Convert.most`: the body is `max(most, content)` and `most` only ever rises to
a height the dialog has actually shown, so it opens hugging its content (18 top + 20 name + 24 original + 38 tabs +
the wrapped description + 12 + 42 per row + the progress bar and status when they are there + 12 + 32 buttons + 18) and
a taller tab grows it, never the other way round.
The Resolution select carries its estimate once the trial lands: "144p · ≈ 904 KB" (CH2 shows the dialog before it,
CH3 after) - the same Converter::estimate path the reference uses, no placeholder value.

Two things the port already had right, checked rather than changed:
- the item menu's width is the reference's formula (menu.rs natural_width: min(460, ceil(max(250, widest + 12)))) and
  for the library entry menu it comes to 315 px; the FFmpeg label measures 242.7 px and ends at x 714, 30 px inside the
  panel's right edge at 744. The bright pixels past the edge in AE2/AE2z are the card behind the menu, not the label.
- "Add to playlist…" and "Compress or convert…" already carry U+2026 (menu.rs:280 and :287), not three periods.

The mode tabs (Segmented: Smaller / Target size / Video format / Audio only): three clicks 0.2 s after the pointer move
missed, because the app reads the pointer per frame and a click issued in the same frame as the move is delivered at the
old position. One click with a 0.6 s settle switched the mode - CK1, the Target size body, and the instrumented build
logged `mode pill size hovered=true clicked=true busy=false pill=[[427.8 322.0] - [519.8 348.0]]`. It has not
reproduced since, on 0.8.173 as shipped, with a 1 s settle and a 200 ms press and release: CN2 through CN6 are
byte-identical apart from where the estimate lands. The Target size, Video format and Audio only bodies, the
grow-and-not-shrink sequence and the audio-file tab pair are therefore built but unproven, and the converter's Start
states with them.

### The converting pill, proven (frame CP2, 0.8.173)

Main.qml:961-980's job pill is in the port and CP2 shows it against that reading: 24 high, radius 12, right of the
title and left of the window buttons with 8 margin, the download icon in accent, "Converting · 11%" in Theme.text, and
the 2 px accent line at the bottom filled to the job's progress and clipped by the radius. Proven: the pill while one
job runs. Not claimed, because not proven: the pill's click (the menu that lists the jobs), the two-job case, and the
"N files" label it shows when several run.

### The made file and the library: no watcher was involved

CP2 shows the library at 19 items with "clip3 (compressed).mp4" in the sidebar, and that is not a pickup: the file was
already on disk when the app started (it was made by the previous run, and big.mp4 was copied into the folder before
this one), so the start-up scan counted it. The reference has no QFileSystemWatcher anywhere in qt/ - the only way it
rescans is the refresh button in the browser head (Browser.qml:59, #113), the Rescan menu row (Main.qml:187), or a
folder being added or removed. The port is the same: library.scan() runs at start-up, on the Rescan button and menu row,
and when the media folders change, and nowhere else. So a file made by a conversion appears in the library after a
rescan, in both.

### 0.8.174 - multi-select (#49), the first half

Ported from Main.qml:126-160 and library/Browser.qml:167-196, on the reference's own model:
- `sel` is a set of sources and `selAnchor` the start of a range (Main.qml:126-128); `vis_order` keeps the grid's own
  order so a range and the bulk actions follow what is on screen, not the library's order.
- Ctrl+click toggles a card, Shift+click takes the range from the anchor (Main.qml:129-136 `selectClick`). A plain
  click plays or opens, as before.
- A selected card draws Card.qml:96-107 exactly: the accent ring at 3px sitting 1px further out than the hover ring,
  the 20px accent disc 6 in from the picture's corner with the 14px white check, and the name in Theme.text.
- The entry menu: with more than one selected and this card among them, it is the header "%1 selected" (drawn in the
  menu's own uppercase header style) followed by `selActions` - Play (accent), Add %1 items to a playlist…, Mark as
  watched / unwatched, a separator, Remove %1 items from library (or from the playlist one is in). Otherwise the single
  item's rows stand and a card gains the last row Select / Deselect with kbd "Ctrl + click" (Main.qml:227).
- The selection bar (Browser.qml:167-196): a floating panel 12 radius in Theme.panel with a 1px Theme.line border, 22 up
  from the browser's bottom edge and centred, "%1 selected" then a compact button per bulk action, then Select all and
  Clear selection (with the x icon). The reference centres it on the browser, which is the whole window there; here the
  browser sits inside the rail and the side panel, so the bar is also kept inside its own rect.
Not ported yet, and named as such: "Remove text from names…" and "Original names" (Main.qml:145-147) need #125's rename,
which is not ported, so they are left out rather than drawn dead; the Ctrl+A / Escape / Delete keys (Main.qml:1395-1405)
and the 150ms fade-and-slide on the bar are still to do. The bar's own buttons and the bulk rows run the same code.
**Done since:** the 150ms fade-and-slide is in `browser.rs`: `sel_anim` steps by `dt / 0.150` (:786), the opacity goes
through `a()` (:800) and the bar sits at `top + (1.0 - anim) * 20.0` (:829). The Ctrl+A / Escape / Delete keys were not
re-checked with it.
Frames: CU2 (one selected: ring, check, "Deselect" with Ctrl + click, bar "1 selected"), CV1 (two selected: both cards
ringed and checked, bar "2 selected"), CV2 (the menu with the "2 selected" header and the bulk rows).

### 0.8.177 - three corrections to the selection, from the parent's measurements

1. The Select / Deselect row is the last row of the first group, before the separator (Main.qml:227): the order is now
   ..., Always play .%1 files with FFmpeg, Select or Deselect, separator, Remove from library - it had been drawn after
   the separator and after Remove, which is not where the reference puts it.
2. The bar is 48 high, not 44: its label is a 32-tall T and its compact buttons are 30 tall (Button.qml:15
   `implicitHeight: compact ? 30 : 32`), and the bar is `row + 16` (Browser.qml:175). The buttons were 28.
3. The bar is centred on the grid's own body, not on the wider main area, and it carries no clamp: with this many bulk
   actions it hangs over the side panel's edge on the left and the window's on the right, which is what
   `anchors.horizontalCenter: parent.horizontalCenter` with `width: bar.implicitWidth + 20` does in the reference. The
   clamp added in 0.8.174 is gone. This is the reference's own behaviour and is not counted as a defect.
Also in this build: the selection keys (Main.qml:1395-1405) - Ctrl+A selects everything the grid shows, Escape lets go,
Delete runs the last bulk action (Remove) - guarded the way the reference guards them, so a dialog, a menu or the player
takes its own keys first. They are built but not yet proven on screen: the keystrokes did not register in the capture
runs, which is the same harness timing that has bitten every key sequence here.

### 0.8.179 - the bar's centre

Main.qml:1102 is `Browser { anchors.fill: parent }` under the title bar, so Browser.qml:172's
`anchors.horizontalCenter: parent.horizontalCenter` centres the bar on the content area, with the rail and the side
panel drawn over it - not on the grid, and with no clamp. Measured on DA1: the window's content ends at x 1202, so its
centre is 601, and the bar spans 107..1095, centre 601. It is centred exactly, it hangs over the side panel on the
left, and nothing is clipped. Closed: no defect here.

### 0.8.182 - the in-playlist reorder, and one thing deliberately not added

Not in the reference, deliberately not added: a drop target on the side panel's playlist rows. SidePanel.qml has no
DropArea, no DragHandler and no drag keys, and nothing in the reference adds a card to a playlist by dropping it there -
that is the item menu's "Add to playlist…" (Main.qml:220). It was proposed and dropped; recorded here so it does not
come back as an omission.

Built, from Card.qml:121-155: inside one's own playlist a card drags after 6px of travel (`drag.threshold: 6`), the
pointer is tracked while the button is held, the card it is over marks the side the drop will land on (dropMark: past
the card's half width is "after", else "before"), and on release the pair goes to `library.move_playlist_item` - the same
call the menu's Move up / Move down use. The reference draws nothing under the cursor (its ghost is a 1x1 Item), so the
port draws nothing either.
Not yet proven: the frame of the mark and of a completed reorder. The first attempt opened the playlist but the drag did
not take (frame DF2 shows the three items with no mark), so the drop is built and unverified, and the list view's
variant (ListRow.qml:84-110) is not written yet. The external file drop (Main.qml:1339-1356, with its accentSoft
overlay) is the slice after that.

### 0.8.185 - the reorder works: it was the repaint, not the drag

The card already reported egui's drag_started and dragged - the instrumented run printed `started=true dragged=true`
for clip2.mp4 - but the pointer the app saw lagged the pointer that moved (it still read 460 while the pointer was at
570 and 700), because the window is event-driven and repaints only when something asks it to. The same fault as the
frozen fade. With a repaint requested while a pointer button is down, the pointer tracks (the log then reads 700.0), the
mark lands on the card under it, and the drop runs: `playlist 0: /tmp/lib2/clip2.mp4 -> /tmp/lib2/clip3.mp4 (after)`.
One more thing egui needs: while dragging, the drag stays with the source widget, so the *target* card never gets drag
events of its own - every card therefore looks for the pointer itself instead of waiting for a drag event, which is what
Card.qml's DropArea does by being an area rather than a handler.
The list view's drag (ListRow.qml:84-110) is still to do, and the external file drop with its accentSoft overlay
(Main.qml:1339-1356) after that.

### 0.8.187 - the hover ring during a drag, and the list view's reorder (with one defect)

Card.qml:83 and :100 guard the hover scrim and the play mark with `!root.ctl.dragging`, and :95 guards the ring the same
way. The port now passes `dragging` into card::show and drops both while a drag runs, so the source card no longer keeps
its ring while the pointer is over another card (frame DK1: card 1 carries no border at 530-531 while the mark is on
card 2). The list row's hover fill is suppressed the same way.
ListRow.qml:78-110 is written: the row takes Sense::click_and_drag, its drag events set the drag state, every row looks
for the pointer (egui keeps the drag on the source), the mark is the row's own - a full-width 2px accent bar at the top
for "before" and 2px up from the bottom for "after" - and the drop calls library.move_playlist_item like the cards.
The mark is proven (DN2: the accent bar 773px wide across the row). The drop has a defect: pressing the first row and
releasing over the third still logs `clip2.mp4 -> clip3.mp4 (before)`, one row above where the pointer was, so the rects
the drop tests against are not the rects the rows are drawn in. The list is drawn from `list.top() - state.scroll` inside
a painter clipped to `list`, and the drag tests use the same `row`, so the offset is in `list` itself (head.bottom() + 4)
rather than in the loop - that is where to look next.

### 0.8.188 - the list view's reorder: the record corrected

There was no offset defect. The log line quoted as proof of one ("clip2 -> clip3 (before)") came from an earlier run:
`grep -m3` had stopped before the run in question, and the frame it was compared with (DO3) showed the correct result
for the gesture that was made - clip2 before vid1, giving clip3, clip2, vid1. The row geometry was right: the first row's
top edge is at y 138 in a 1308x878 capture, which is `head.bottom() + 4` exactly.
What was added on top: the mark is cleared while the pointer is over the row that was picked up (ListRow.qml:105
`if (d.source === root) root.dropMark = ""`), so dragging back onto the source shows no mark at all.
Proven with two gestures in one run, each with its frame and its log line:
- press row 1 (clip2.mp4), release on row 3's upper half: log `clip2.mp4 -> vid1.mp4 (before)`, order clip3, clip2, vid1
  (DQ2 the mark on row 3 at y 218-219, DQ3 the new order);
- press row 3, release on row 1's upper half: log `vid1.mp4 -> clip3.mp4 (before)` - clip3 is row 1 by then, so this is
  the same gesture on the new order - order vid1, clip3, clip2 (DQ4 the mark at y 138-139, DQ5 the result);
- DQ1: the button held with the pointer back over the picked-up row, and no mark anywhere.

### 0.8.189 - the external file drop: already ported, one deviation fixed, the overlay proven

The window-wide drop (Main.qml:1339-1356) was already in the port from an earlier chunk: main_window.rs:2944-3005
handles dropped files - the extensions page takes a .velaext first, the New playlist dialog takes them into its list,
subtitle and lyric files go to what plays (or the osd "Play a video first"), everything else through
`Library::expand` and `add_sources_full(.., true, false)` - and the overlay is drawn at main_window.rs:4126-4135:
Theme.accent_soft over the whole window, a 3px accent border inside the edges, "Drop to add" centred at 20px, gated on
no dialog being open, exactly Main.qml:1354-1358.
One deviation found and fixed: the reference adds every dropped subtitle (`all.forEach(f => sb.addFile(f, true))`), the
port loaded only the first. It now loads them all, the last one being the one that shows.
Proven: the overlay. A Gtk drag source carrying `text/uri-list` was run against the window and DT2 shows the whole
window in accentSoft with the 3px accent border and "Drop to add" centred - the window lighting up, not the content
area.
Not proven: the drop itself. The synthetic source's release did not reach the app (no `dropped:` line in the log), so
neither the addSources branch nor the subtitle branch has a frame. That needs a real drag from a file manager, which this
harness has none of; the next attempt is to hold the button through the Gtk drag and release with the drag's own
`drag_end` rather than an xdotool mouseup.

### Corrections to the 0.8.189 note, verified against the reference

1. "all dropped subtitles load" was wrong, and the code says so: main_window.rs:2979-2983 clears self.subs and assigns
   self.subs_rx inside the loop, and subs_rx is one Option<Receiver>, so every load but the last is dropped. The first
   file is not queued, it is gone. The loop is a no-op and is kept only until the track list exists.
   What the reference does: Subtitles.qml:15 keeps a `tracks` array, addFile appends a track, select() makes one active
   (Subtitles.qml:83-87), and the subtitle menu lists them all. The port has one active external subtitle and no list,
   so the fix is a track list of its own - label, src, and for the file's own spu tracks the idx - with the last added
   selected. That is the next slice on this surface.
2. The Open files path: Main.qml:322 does hand the picked paths straight to addSources, but addSources does expand them -
   library.cpp:436 `srcs << expand({ s })` inside the loop, with the NOT_MEDIA filter at :420 and the SUB_RE skip later.
   So "addSources never expands a folder" is not accurate; what differs is the filtering: the port runs expand_media
   first (main_window.rs:820) and addSources then sees already-expanded paths. Worth aligning, and worth checking that a
   subtitle picked in the Open files dialog is dropped at the same place the reference drops it.
3. The drop handler does not clear the queued list: Main.qml:1351 is `win.queueList = null; win.addSources(all, true)`,
   and the port's drop branch calls add_sources_full without touching its queue. Verified in both sources; not yet fixed.

## 0.8.190-191 - subtitles: the track list (player/Subtitles.qml)
- The reference holds a list of subtitle files: `Subtitles.qml:15` `tracks`, `:83-87` addFile() appends one and
  select() makes it the active one, `:69-73` setup() adds every subtitle next to the video and shows the first.
  The port had a single `subs_rx`, so every load but the last was dropped - a second subtitle replaced the first.
- Port now: `subs_tracks: Vec<(label, path)>`, `subs_active`, `add_subs_file(path, choose)`,
  `select_subs_track(i)` (main_window.rs:917-940); the subtitle menu lists the embedded tracks, then the file
  tracks, with the check on the active one (menu.rs:520, `Action::SubsFile(i)`); open_in_player adds every
  sibling and selects the first (main_window.rs:948-962).
- Evidence: TC1 (two file tracks under FROM A FILE, the first checked), TG9 (video showing the .en track's cue),
  TG11 (same video, same position, after clicking the other row: the .srt track's cue), TG12 (the check moved).
- The drop branch now does what Main.qml:1345 does - `all.forEach(f => sb.addFile(f, true))`: each dropped
  subtitle joins the list through add_subs_file(f, true), the last one showing (main_window.rs:3016-3021).
  Unframed: the sandbox cannot finish a drag (docs/next-drag.md), so this branch is code-only evidence.

## 0.8.193 - subtitles: "Add file..." (Main.qml:675 subDlg)
- The row was drawn dead. It now opens the port's subtitle file dialog - the same one QuickPanel.qml:207's "Load
  file" uses (rfd, title "Add subtitle file", filters srt/vtt/ass/ssa/sub/lrc, then All files), and the picked file
  goes through add_subs_file(p, true): it joins the track list and becomes the one that shows, as
  `sb.addFile(selectedFile, true)` does at Main.qml:676.
- load_subtitle_file() now routes through add_subs_file(p, true) too, so a file picked from QuickPanel joins the
  list instead of replacing the subtitle that was showing.
- Evidence: TI1 (the dialog open, filter "Subtitles"), TJ4 (three tracks - clip3 (compressed).en, clip3
  (compressed), clip2 - with the check on clip2, the file just picked; Off unchecked). Measured on TJ4: Off's check
  column 0 lit pixels, the clip2 row's 17, the two earlier rows 0.
- Difference, not yet fixed: the reference sets `subDlg.currentFolder` to the folder of what plays (Main.qml:685),
  and the port passes that folder to rfd with set_directory, but the GTK dialog opened on "Recent" with an empty
  list (TI1). The folder hint is not taking effect in this dialog.

## 0.8.193 - subtitle menu rows that stay dead, and canSync
- Start live subtitles, Spoken language, Translate into English: all three are drawn at the reference's 0.4 and
  stay dead, because live (Whisper) subtitles are not ported. The reference disables only the first, and only on
  `!current` (Main.qml:701); Spoken language and Translate into English are never disabled there - they write
  Settings liveLang and liveTranslate (Main.qml:702-703). This is a missing feature, not a state: the rows stay
  dimmed until the live engine exists, with this line as the reason.
- Sync automatically is dimmed unconditionally. The reference gates it on
  `!sb.canSync && !sb.syncing` (Main.qml:707), where `canSync` is `active >= 0 && !!tracks[active] &&
  !tracks[active].live && !tracks[active].bitmap && (tracks[active].cues || []).length > 0`
  (Subtitles.qml:197). The port does not compute canSync at all, so for a loaded external .srt the reference would
  enable the row and the port does not. Not fixed yet; it needs the active track's cue count in the menu state.

## 0.8.194 - the subtitle dialog's starting folder, and the drop's queue
- Main.qml:685 `subDlg.currentFolder` is built from the playing file's own path, so the reference's "Add subtitle
  file" dialog opens where the subtitles are. The port passes that folder to rfd with `set_directory`
  (main_window.rs ask_subtitle_file), and the dialog still opens on "Recent" with an empty list - TI1.
  Why: rfd 0.15.4's GTK backend creates a `GtkFileChooserNative`
  (rfd-0.15.4/src/backend/gtk3/file_dialog/dialog_ffi.rs:29, `gtk_file_chooser_native_new`), and a current folder
  set on a native chooser is not honoured; the dialog keeps its own default. No desktop portal is running in this
  environment (`pgrep xdg-desktop-portal` empty, no session bus), so it is GTK's own chooser showing Recent.
  Not fixed: honouring it would mean building a plain `GtkFileChooserDialog` instead of rfd's native one, which is
  a different dialog from the one every other file picker in the port uses. The call stays, with that reason here.
- The drop branch now clears the queued list the way Main.qml:1351 does: `win.queueList = null; win.addSources(all,
  true)` - main_window.rs sets `queue_list = None` before add_sources_full. Code-only evidence: a drag cannot be
  finished in this sandbox (docs/next-drag.md).
- Sync automatically is no longer dimmed unconditionally. Subtitles.qml:197 `canSync` is now computed as
  "a file track is active and it has cues" (`subs_active >= 0 && !subs.is_empty()`), and Main.qml:707's gate
  `!sb.canSync && !sb.syncing` is applied to the row. Evidence: TK1 (an .en track active, the row lit) and TK2
  (Off chosen, the row dim again).

## 0.8.195 - Off turns a file track off, and one track is active at a time
- Found while proving canSync: choosing Off left the file track showing. Subtitles.qml:88-95 select(i) is one list
  for every track, so -1 is "off" for the file tracks too. The port's Off row sent -1 to libVLC only
  (`SpuTrack(-1)` -> `set_spu(-1)`) and left `subs_active` alone; the frame showed Off unchecked with the file
  track still checked and still painting its cue.
- Fixed: `Action::SpuTrack(id)` now also calls `select_subs_track(-1)`, and `Action::SubsFile(i)` calls
  `set_spu(-1)` before selecting the file track - Subtitles.qml:88-95 keeps exactly one track active, whether it
  is the video's own or one from a file.
- Evidence, measured: TL1 (a file track active) Sync label 544 lit pixels, Off's check column 0, the .en row's 19.
  TL2, after choosing Off: Sync label 285 (dimmed), Off's check column 17, the .en row 0. So Off checks itself,
  unchecks the file track, and Sync automatically goes back to dim.

## 0.8.195, corrected - Sync automatically stays dim
- The 0.8.195 build enabled Sync automatically whenever canSync held. That was wrong: `autoSync()` is not ported,
  so the row became an enabled control whose click did nothing - the drawn-but-dead case. canSync is still
  computed (`subs_active >= 0 && !subs.is_empty()`, Subtitles.qml:197); the row is dim again until
  `syncOffset`/`syncSegs` exist (Subtitles.qml:200-260).

## 0.8.196 - the settings search field

The field took the keys and filtered, but it showed nothing that said so: SettingsWindow.qml:49 draws
`border.color: input.activeFocus ? Theme.accent : "transparent"` and the Qt TextField draws a caret, and this port
drew neither, so a click on the field changed nothing visible. Now drawn: the accent border while the field has the
keys, the 1px blinking caret after the typed text. Also SettingsWindow.qml's `onClosed: SettingsSearch.q = ""` -
closing now empties the search and releases the focus (before, a closed window kept the query, so the next open came
back on a stale search with the field still focused). Frames TN1 (multi-category match), TN2 (Nothing found.),
TN3_1 (focused, caret, empty).

**Still different, not fixed:** DialogBox.qml sets `closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside`.
Escape closes the settings window here (TN4), a press outside does not (TN5 and TN6 pixel-identical after a press on
the rail). Every dialog of this port inherits the same omission; to be fixed in one pass with its own frame.

## 0.8.196 - Sync automatically

0.8.195 had it enabled while autoSync() is unported - an enabled row that does nothing. Reverted to the reference's
dim row (menu.rs, `Action::None, true`); canSync is still computed. **Frame owed:** the player would not open from a
card in the capture harness this run, so there is no frame with a file track active and the row dim.

### 0.8.198: a field's text model, and the base direction of a mixed line

**A text field's caret and selection.** The reference gets them from Qt's `TextInput`; the port's fields are drawn
by hand and took only `Event::Text` and Backspace. `src/ui/text_model.rs` is that model: `Sel { caret, anchor }`,
Left/Right (the way the eye moves in a right-to-left run), Home/End, Shift with any of them, Ctrl+A/C/X/V
(`arboard`, already a dependency), Backspace, Delete, a click that places the caret, a drag that selects, and a
double click that takes a word. Wired so far: the library search and the settings search.
Where a caret or a selection edge sits is measured on the shaped run - the string is shaped once and the
boundaries are its glyph advance edges - so an edge cannot fall inside a joined letter.
*Not yet:* the reference's right-click menu (`controls/EditMenu.qml:20-24`), and the other fields (network, add
channels, OpenSubtitles, convert, bookmarks). The selected characters are drawn in the field's normal colour; the
reference takes that colour from Qt's palette, so it should become a theme value.

**The settings search field's drawing.** It drew its text with `t_elided(LEFT_CENTER)` while the caret counted a
right-to-left run from the field's right edge, so the two sat a whole field apart. It now draws through `t_field`,
the call the library field already used.

**The base direction of a mixed line.** `shape.rs` forced a right-to-left paragraph whenever the string held one
Arabic letter, so `Search: "ع"` put the Latin after the Arabic - the settings window's title showed exactly that.
It now takes the base direction from the first strong character, which is Qt's `LayoutDirectionAuto`. Every mixed
string in the app is affected: card and row names, "%1 selected", the queue, the subtitle results, tooltips.

**The queue row's x** now carries the reference's tip, "Remove from queue" (`QueuePanel.qml:122`).

### 0.8.198: the field's right-click menu (controls/EditMenu.qml)

The reference gives a text field a four-item menu - Cut, Copy, Paste, Select all - and the port now draws it with its
own popup (`menu::show`), built by `ui::text_model::edit_menu`. The rules are the reference's: on a read-only field
Cut and Paste are absent; Cut and Copy are dead with nothing selected; Paste is dead when the clipboard holds no text;
Select all is dead on an empty field; a password field has no menu. A chosen item runs through the same
`text_model::apply` the keys use, so a menu Cut leaves the field in the same state as Ctrl+X.

Port-only defects found and fixed: the popup first drew inside the toolbar's own clip rect and was cut off at the bar's
height, and then it was painted before the panels that follow the library, so the queue panel's scrollbar landed on
its right edge. The reference's ContextMenu is a window-level popup, so the port now draws it at the end of the frame
(after every panel) and lets its placement rule clamp it inside the window, as ContextMenu.qml:38-41 does.

Wired: the library search field and the settings search field. Not yet wired: the network dialog's URL box (it wraps,
so its caret and selection need wrapped geometry first), add channels, the OpenSubtitles fields, and the two
`egui::TextEdit` fields (`convert.rs:428`, `bookmarks.rs:126`); those keep today's behaviour.

## 0.8.200 - the network box's wrapped field, and two defects it exposed

`dialogs/Network.qml` is the only field in the reference that is a Qt `TextEdit` rather than a `TextInput`: the URL
box holds several links, `wrapMode: TextEdit.WrapAnywhere` breaks them at the field's own width, and it sits in a
`Flickable` that scrolls when the content is taller than the 110px box. The port drew that box by hand from a single
`String`, split it into lines with a measuring loop and took only `Event::Text`, Backspace and Enter. `text_model.rs`
now carries the TextEdit half of the field model beside the TextInput half: `wrap`, `line_of`, `ml_caret`,
`ml_index_at`, `ml_draw_selection`, `ml_keys`, `ml_mouse`. The box uses it, so it has a caret, a selection (a click
places it, a drag selects across lines, a double click takes a word), Home/End per line, Ctrl+Home/End for the whole
text, Enter for a new line, and the wheel scrolls the box the way the Flickable does. The dialog's playlist name and
synchronous path now go through the same single-line model as the library's and the settings' search fields; they
were the last two fields drawn and typed by hand.

Two defects came out of it, both port-only (the reference gets both from Qt, so neither is an original bug to keep):

1. **Ctrl+C, Ctrl+X and Ctrl+V never worked in any field of this port.** The platform layer turns those three
   shortcuts into `Event::Copy`, `Event::Cut` and `Event::Paste` instead of key presses, and every field in the port
   only listened for `Key` events with `ctrl`. So Cut, Copy and Paste worked from the right-click menu (which calls
   the clipboard directly) and were dead from the keyboard, in the library's search field and the settings' search
   field as much as here. `text_model::keys` and `ml_keys` now handle the three events; the port keeps its `secret`
   guard on Copy and Cut for the fields that hold a secret.
2. **A selection longer than the visible lines painted outside its field.** `ml_draw_selection` drew each line's band
   with the dialog's own painter, so a ten-line selection drew seven bands below the box, across the dialog body.
   The bands are now clipped to the field's text rectangle.

Still owed on this dialog: `EditMenu.qml` is attached to the reference's URL box (`Network.qml:36`), so a right
click there should open Cut/Copy/Paste/Select all. The port's box has no menu yet.

## 0.8.200 - Add channels: the dialog the port skipped

`ChannelsView.qml:30 addList()` opens `dialogs/AddChannels.qml` and the port went straight to a native file picker:
both entry points that call it (the toolbar's "+" at `ChannelsView.qml:79` and the empty state's "Add a channel list"
button at `:203`) went to `ask_channels()`, so the dialog never appeared and a link could only be typed nowhere. Both
now open the dialog, whose own Browse button is what opens the picker.

The dialog's fields were also drawn and typed by hand. They go through `text_model.rs` now (caret, selection, the
clipboard keys, Home/End, Delete), the Browse button is `Button.qml`'s ghost (transparent until hovered, Theme.text2
label), Enter submits only when the link is not blank (`onAccepted: if (text.trim()) dlg.done(...)` - the port
submitted on any Enter), and `open_now()` does `onOpened`: a clipboard link matching `/^https?:\/\/\S*\.m3u\S*$/i` is
put in the link field and selected, so the first thing typed replaces it.

## 0.8.200 - the TV empty state's second button, and the keys it let through

`ChannelsView.qml:191-205` is a Column (spacing 14, `width: Math.min(460, parent.width - 40)`, centred with
verticalCenterOffset 20) holding the 64px view_tv icon, the title, the wrapped line, and a Grid of two buttons
(spacing 8, `columns: root.ctl.phone ? 1 : 2` - the reference's desktop build has no phone layout, so they sit side
by side). The port drew the icon, the title, the line and one 180x36 button at a fixed offset, and it took the wrap
width as `min(body, 460) - 40`, 40px narrower than the reference. Now: both buttons, each sized the way Button.qml
sizes itself (label + 32, 32 tall), the primary accent with its label in the bold face, the secondary panel2 with a
1px line and its label in Theme.text, and the line wraps at the reference's own width. "Open Extensions" opens
Settings → Extensions, the same page the list's menu opens.

Two defects came out of framing it:

- **The window behind an open dialog kept its keys.** Typing "nope" into the link field also ran the player's
  shortcuts - n -> next, o, p -> prev, e - and the last file started under the dialog, so the frame showed the
  player instead of the error line. `handle_keys` had a guard for the ask, the playlist name and the settings
  window, but none for Add channels; it returns there now, and the dialog's own Escape stays in its `show()`.
- **The Enter that submits the link reached the window too.** The same event was read by the dialog and by the
  key filter. The dialog consumes Enter and Escape now, which is what a QML popup does with the key it takes.

Framed: the empty state with both buttons (OA1), Settings → Extensions from "Open Extensions" (OB1), the error line
over the empty state after Add with a link that is neither a link nor a file (OE1), and a real list added from a
file path - 3 channels, the picker on "probe", All channels 3 / News 2 / Films 1 (OF1).

## 0.8.200 - the OpenSubtitles dialog's four fields (code, not yet framed)

SearchSubs.qml has four TextFields: the title, the languages, the user and the password (`input.echoMode:
TextInput.Password`). The port drew all four by hand with append-only typing - no caret, no selection, no clipboard,
no Home/End/Delete - and a placeholder that ignored the model. They go through `text_model.rs` now, each with its own
`Sel`: the selection band in accentSoft, the caret at the model's position, Ctrl+C/X/V, Home/End, Delete and the arrow
keys, and the password field masks with one dot per character, measures the caret and the selection against that
masked text, and has the model's copy and menu turned off (`secret`), which is what echoMode Password does.

Framed (PB0, PC0): the title field with Ctrl+A selecting the whole of it - the selection band in accentSoft under the
text, measured at 75 tinted pixels in a 439px row through the field against 0 after typing replaced it - and the same
field holding a typed title. The dialog is reached the way she reaches it: the control bar's settings cell (x 1118,
y 786 - the bar's cells sit at y 786 in a 1203x800 window, not at 735, which is why the first five attempts hit
nothing), the quick panel's Subtitles tab, then "Search online".

One defect came out of it: **this dialog let the window keep its keys too.** Typing a title also ran n -> next,
Space -> playPause and l -> library, so the file changed under the dialog while the title was being typed. The guard
is in `handle_keys` beside the Add channels one now. The first attempt at that guard was inserted into the wrong
`if self.add_channels.open` - there is one in the Channels file-picker result too - and the second build showed the
leak still there; the third build shows no key line in the log while the field takes the text.


## 0.8.201 - the quality badge: the label live, the file OSD framed, the stream menu still not drawn

(0.8.227 audit: the stream menu was built in 0.8.205, further down - `open_quality_menu`, main_window.rs:2277. This
heading is kept as the log entry it is.)

ControlBar.qml:44-80 draws a pill left of the length while `ctl.quality && !ctl.audioOnly`, and clicking it opens a
menu of the stream's qualities. The old note called it "not ported yet, and not drawn rather than drawn dead", and
that reason is why the menu is still absent: a badge whose menu could not list anything would be a control that
answers a click with nothing, which is the one thing this port does not ship. The label was the part that could be
true today, so it is drawn now.

What is drawn: `crate::ui::playback::quality_label(w, h)` (Playback.qml:17-28, the same thresholds: 2160p "4K",
1440p QHD, 1080p Full HD, 720p HD, 480p SD, 360p, 240p, 144p SD, anything else the bare height) and the pill at the
reference's metrics: 18 tall, radius 4, a 1px line that goes to muted under the pointer, the label at 11px going from
muted to text, the width the label plus 12, left of the length with the 6px gap. The tip is the reference's two:
"Quality" when what plays is a stream, "Video: W x H" otherwise (ControlBar.qml:56).

Framed (PK0, PM0): a local 192x144 clip with the pill reading "144p SD"; then the same pill hovered, line and label
in the hover colours, and the OSD "Video: 192 x 144" after the click, which is the reference's non-choosable branch.

Not drawn, and the reason measured rather than assumed: this port's engine has no `readQualities` or `streamQuality`
call at all, so a stream click could only ever produce one row, and one row is not a menu. To see whether the stream
side could supply more, a local HLS master playlist was built the way the parent described (three EXT-X-STREAM-INF
variants, 640x360, 1280x720 and 1920x1080, all pointing at one local segment) and served over http. It plays: libVLC
3.0.16 picks a variant and the picture comes up under the title "master.m3u8". But the port learns no picture size for
it, the probe reads `hls 0.0s 0x0`, so `quality_label` has nothing to say and no pill is drawn at all (PN5, PN6). The
reference's own probe reports the same 0x0 for an HLS source, so that is the reference's behaviour and not a port
defect: a stream shows no badge here, as it shows none in the reference unless the engine has reported a quality.

### What reads the picture's size today, and what each of them does at zero

The reference's `player.videoSize` has three readers in this port, and no fourth:

1. `control_bar.rs:285`, the quality pill. `quality_label(0, 0)` returns the empty string, and the pill is drawn only
   when the label is not empty, so at 0x0 the pill is absent and the row closes up by its own width plus the 6px gap.
   That is what an HLS source looks like here today (PN5, PN6): the probe reports `hls 0.0s 0x0`.
2. `main_window.rs:1345`, the pill's click. For a file it shows the OSD "Video: W x H" (the reference's
   non-choosable branch, ControlBar.qml:50-56); at 0x0 that reads "Video: 0 x 0", which is what the reference would
   print too, since it prints `sz.width`/`sz.height` from the same value. For a stream it logs the line about the
   missing engine call and draws nothing.
3. `main_window.rs:2968`, fitWindow (Main.qml:530-548). It runs only when `vw > 0 && vh > 0` and leaves `fit_done`
   false otherwise, so it retries every frame until a size arrives and never fires for a source that has none: with
   "Resize window to the video" on, an HLS stream keeps whatever size the window has.

The reference's other size reader, `lockAspect` (Main.qml:392, applied at 405: the window keeps the video's shape while
you drag it), has no port yet, so nothing else here depends on the size.

The point of writing it down: when the quality badge starts reading a stream's heights out of its master playlist, that
is a separate value from the picture's size. A stream can have three qualities in the menu and still be 0x0 to
everything above, and the pill's label for a stream should come from the chosen height the reader knows, not from a
size the demuxer never reported.

## 0.8.202 - her instruction: the interface font follows the system, Arabic included (2026-12-22)

Her words, 2026-12-22: «خلي الخط يتبع النظام... في الويندوز 11 الخط لي في البرنامج، الإعدادات، البحث، الواجهة كلها
بSegoe UI». This is her decision and it overrides what the port did before.

What it was: the interface face was already the system's (SegUIVar.ttf then segoeui.ttf on Windows, DejaVu on Linux,
SFNS on macOS), but the Arabic slot was a list of Noto/GeezaPro faces with `C:\Windows\Fonts\trado.ttf` last, so on
her Windows 11 box every Arabic string was drawn in Traditional Arabic while the Latin was Segoe UI.

What it is now: one rule for every system, the face chosen by coverage and never by name. src/shape.rs maps the
shaper's glyph ids back to Arabic Presentation Forms-B codepoints through the face's own reverse cmap (shape.rs:54-90),
so a face without U+FE70-FEFF would draw unjoined letters: putting segoeui.ttf in the list by name would have been the
obvious fix and the wrong one. `pick_arabic_face()` reads each candidate's cmap and takes the first face holding at
least one codepoint in U+0600-06FF and at least one in U+FE70-FEFF, in this order: the system's own UI face
(SegUIVar.ttf then segoeui.ttf), then tahoma.ttf, then trado.ttf as the last resort on Windows; on Linux and macOS the
same rule with the faces those systems have (DejaVu, Liberation, Noto, then Noto Sans/Naskh Arabic; SFNS, Geeza Pro,
Arial Unicode). The bytes it picks go to egui's "arabic" slot and to the shaper, so the codepoints shaped are the ones
drawn, and the log names the face and its coverage: `font: <path> covers N in U+0600-06FF and M in U+FE70-FEFF`, then
`font: arabic face is <path>`, plus `font: interface face is <path>` for the Latin.

Framed on Linux (PN10, uncropped desktop capture; PN11 is the same text at 5x to read the joining): a library folder
named أفلام in the sidebar and as a card title, drawn in DejaVuSans.ttf, which is this system's UI face and the first
candidate the rule accepted (log: `covers 660 in U+0600-06FF and 564 in U+FE70-FEFF`). The joining is visible where it
should be: the hamza-alef stands alone, ف joins ل into the lam-alef ligature, and the م that follows is isolated, which
is what that word's letters do.

Not proven here, and said plainly: no Segoe UI on this box, so the Windows path is untested. On her machine the same
log line will say which face Windows picked; if SegUIVar.ttf covers the presentation forms the Arabic is Segoe UI, and
if it does not the rule falls to segoeui.ttf, then Tahoma, then Traditional Arabic, with the coverage counts in the log
saying why.

## 0.8.197 - a press outside a dialog closes it, except while Convert is working

Qt gives a Popup `CloseOnEscape | CloseOnPressOutside` by default, so every dialog in the reference closes when you
press outside it. Only three places change that: Convert.qml:30 `closePolicy: job.busy ? C.Popup.NoAutoClose :
C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside`, its `beforeClose` at :31 which asks to stop the job first
(`askStop(); return false`), and the two conversion windows (ConvertApp.qml:38, ConvertWindow.qml:46), which never
auto-close. The port drew its dialogs as overlays with no outside press at all, so a click beside a dialog did nothing.
A press outside now closes the dialog, and Convert keeps its own rule: while a job runs the press is refused and the
same question is asked, which is what `beforeClose` does.

## 0.8.199 - the focus ring was one frame late (a defect in the build shipped minutes before)

Browser.qml:64 binds the search field's border to the field's own focus: `border.color: input.activeFocus ?
Theme.accent : "transparent"`. A binding has no delay, so in the reference the ring is there in the frame of the press.
The port drew the field before the click had been applied to its flag, so a search field you clicked showed no ring
until you typed a character or moved the mouse, which reads as a dead field. The flag is set before the field is drawn
now, so the ring lands in the same frame as the press. This was a defect in 0.8.198, cut and shipped minutes earlier;
0.8.199 is that one fix and nothing else.

## 0.8.203 - the shaper dropped the characters of a ligature cluster (her bug, 2026-12-22; the frame shows the joining, the Noto test shows the cluster)

Her report: «الحمد لله» draws as «الحمد ل» (222253925). It is a real defect in src/shape.rs, not a font quirk.

What happened: a face that builds the Allah ligature returns ONE glyph for the three letters of "لله", and that glyph id
is not in the face's reverse cmap, so the fallback ran. It pushed only the first character of the cluster, and because
the character iterator was shared across the loop, the two it skipped were consumed and could never be emitted for a
later glyph either. Two characters disappeared from the end of the word.

What it does now: for every glyph the shaper takes its cluster's byte range (this glyph's cluster start up to the next
glyph's, or the end of the text) and emits every character in it, reversed, because the run is drawn left to right and
the cluster's characters are logical order. A single character whose glyph the cmap names still takes that glyph's
presentation form, so joined text stays joined. Nothing can disappear: the clusters partition the text, so the count is
the count of the input.

Tests: `a_ligature_keeps_every_character` asserts the character count survives for «الحمد لله», «الله», «لا»,
«إن شاء الله» and «بسم الله الرحمن الرحيم», and `a_face_that_builds_the_allah_ligature_keeps_every_character` shapes
them with Noto Naskh Arabic's own bytes, after asserting that face really does build the ligature (fewer glyphs than
characters), so the test cannot pass by the ligature quietly going away.

Did her font instruction make it worse? No, and the measurements say so: with DejaVuSans (this system's UI face, chosen
by the coverage rule) «الحمد لله» shapes to 9 glyphs for 9 characters, so no ligature is built and the old fallback
never fired here; «لا» is one glyph for two characters, which is the lam-alef case. Noto Naskh Arabic, the face the
port used on Linux before her instruction, builds the Allah ligature (7 glyphs for 9 characters), so the bug was
visible on Linux before the change too, and Windows faces that build it show it the same way. The font rule changed
which face draws, not whether the shaper loses characters.

Framed (PN13, uncropped desktop capture at v0.8.203; PN14 the same strings at 4x): a library whose files are named
«الحمد لله», «الله», «لا» and «إن شاء الله», drawn in the interface at its own size and weight, every character of each
name present. The cluster case itself is proven by the Noto Naskh test rather than by that frame, because the face this
Linux box picks builds no Allah ligature: the frame shows the lam-alef and the ordinary joining, the test shows the
cluster.

Also in this build, two messages that carry a name (her ghost report):
- library.cpp:544: a hand-opened file FFmpeg cannot open now says `Cannot play this file: <name>` instead of the bare
  line. Framed at PN15: a library item for a file that no longer exists, and the OSD naming it as the probe fails.
- Playback.qml:238 `onFailed()`: a channel says `<name> can't be played now. It may be off the air, or not available in
  your country.`, anything else says `Cannot play this file`. That is the player's own message, and it is a different
  line from the one above: clicking the ghost opens the player on it (PN18, the title bar names it) and at 1.6 s there
  was no player OSD and no libVLC error in the log yet, so the click does not produce the name-carrying message in the
  reference either - that line belongs to the library's probe. The reference also drops the item unless it is the one
  playing (library.cpp:545). **Done since, in 0.8.204:** `library.rs` `remove_unplayable()` returns false for the item
that is playing (:1297-1300) and drops any other, and the probe path calls it for a file that cannot be read
(`main_window.rs:519`), so a file deleted on disk stops being listed instead of staying there as a ghost.

## 0.8.192 - the subtitle menu's Off row, its empty section, and the rows that are drawn disabled

The subtitle menu's "Off" row was checked whenever no track was active in the wrong sense: it now tests
`c.spu_track < 0`, which is the reference's `sb.active < 0`, where active means across the embedded tracks and the
files together. So Off is checked only when nothing at all is playing as a subtitle. The tracks section shows the
files when there are any and "None in this video" when there are none, and the rows' disabled states came in with it:
"Add file…" disabled while nothing plays, "Sync automatically" disabled unless canSync, and "Spoken language" and
"Translate into English" never disabled because they are settings rather than actions.

"Add file…" stayed dim in this round on purpose: its wiring was held back at the time and landed in 0.8.193, so the
log should not read as if the row was broken here and fixed there. Framed as TH5 (title bar 0.8.192): Off unchecked
with two tracks listed and one of them checked.

## 0.8.204 - a file that is gone leaves the library (her ghost report)

She reported files she deleted still listed (222246081). My first answer to main said the reference keeps them; that was
wrong, and this entry is the correction. library.cpp:541-547, inside `probed()`: when FFmpeg cannot open an item and it
is not remote, a hand-opened item gets the message `Cannot play this file: %1` with its name, and then `if (src !=
m_playing) { remove({ src }); return; }` - the item leaves the library. The port's `apply_probe` returned on an empty
result and removed nothing, so a deleted file stayed drawn as a row with an empty picture.

Now, on an empty probe result, not remote and FFmpeg present: the manual item gets its named message, and
`library.remove_unplayable()` drops the item unless it is the one playing, which the reference keeps as well. Framed as
a pair from one session (PN23, PN24, title bar v0.8.204): a hand-opened item for a file that exists, then the file
deleted and F5 - the row is gone and the OSD names it. Log: `probe: nothing readable in ...`, `library: cannot play this
file: ...`, `library: ... is gone, removed from the library`.

One wiring this needed: the port's rescan action only re-read the folders. Main.qml refresh() scans and then probes what
the cache does not answer for, so `"rescan"` now calls `start_probe()` as well. Without it a hand-opened ghost stayed
until the app was restarted, which is not what a rescan means.

A file inside a watched folder does not reach that path, and does not need to: the scan itself drops it, because
library.cpp:461's retain keeps only what the folder still holds (plus the manual items and the one playing). It leaves
silently, as the reference's does, with no message - the message belongs to the hand-opened case.

## 0.8.205 - the stream quality menu (Engine.qml:63-87, ControlBar.qml:63-83)

Her «أكمل» set this as the next slice: the badge's menu, the last visible parity gap. What is in the build:

- `read_qualities()` (Engine.qml:69-79): an HTTP GET of the link with ureq (the client Channels.cpp:177-190 already
  uses here: 30 s, the VLC user agent, a cap on the reply), on a thread of its own, because the reference's
  XMLHttpRequest never blocks its GUI either. `parse_qualities()` reads only the `#EXT-X-STREAM-INF ... RESOLUTION=WxH`
  lines, keeps the distinct heights and sorts them highest first: a row can only be one the playlist names.
- `is_m3u8()` is the reference's `^https?:\/\/[^?#]*\.m3u8$` test, and it matters that it is the whole URL: a link
  carrying a query or a fragment does not match, which is what the regex says.
- Two maps on the window, `quality_list` (heights per link, read once) and `stream_q` (the chosen height, 0 is Auto),
  session-only as the reference keeps them.
- The menu: `menu::quality_items()` builds the reference's rows - the "Quality" header, "Auto" checked while nothing is
  chosen, then "4K (h p)" from 2160 and "h p" below it - and it opens at the badge's own rect, `p.x - 40,
  p.y - 12 - 34 * items.length` (ControlBar.qml:73-82).
- `set_stream_quality()` (Engine.qml:81-87) records the height and opens the same media again from where it is
  (vlcplayer.cpp:459-464 `reopen()`: from the current position, or from the start if the stream had ended), and
  `open_options_len()` now carries the reference's options: `:adaptive-maxheight`, `:preferred-resolution` and
  `:adaptive-logic=highest` for a chosen height, and the ceiling from Settings when none is chosen.
- Settings → Playback → "Maximum stream quality" is live (PlaybackPage.qml:18, Best available / 1080p / 720p / 480p /
  360p) instead of the dead row it was.

Proven in this build: the parser and the link test by unit tests (`the_heights_come_from_the_playlist_and_nowhere_else`
turns the three-variant fixture into [1080, 720, 360], de-duplicates a repeated height, and reads a media playlist as
no heights at all; `only_a_playlist_link_is_choosable` pins the query-and-fragment case), and the settings row framed
with its options open (PN32, PN33).

NOT proven here, and the reason: the badge's menu cannot be reached on this box, because a stream never reports a
picture size in it. The local fixture plays and its segments are fetched, but the port's frame counters stay at
`pictures delivered 0`, so no video output ever starts, `videoSize` stays 0x0 and ControlBar's `label !== ""` keeps the
pill off the bar. That is the same value the reference's badge depends on, so this is not a difference in the port's
logic: it is this sandbox's HLS playback. What the slice needed from that was one change, and it is in: `video_size()`
now reads the size libVLC asked the video callbacks for (`onFormat`, the same place vlcplayer.cpp's videoSizeChanged
comes from) before falling back to `libvlc_video_get_size`, which answers 0 for a source the adaptive module feeds.

The three branches of ControlBar.qml:66-83 are implemented as the reference has them: a badge that is not choosable
says the picture's size (framed earlier, PN9), an m3u8 whose playlist lists no heights says "This stream has one
quality: W x H", and a link through yt-dlp with no heights would get the fixed 2160/1440/1080/720/480/360 list. That
last one cannot happen in this port at all: it has no yt-dlp web links, so `web` is always false, and the branch is
ported but unreachable - said here rather than framed, because a frame would have had to invent the link.

The ordinary path is intact, and that was checked before the pair was cut rather than assumed: PN35 is a local
320x240 file playing at v0.8.205 with the pill reading "240p SD", the same reading PN7 gave at 0.8.201, and the frame
counters show the pictures flowing (`delivered 134 shown 134`). The HLS side was tried once more with a media playlist
of local MPEG-TS segments (`#EXT-X-TARGETDURATION`, `#EXTINF`, `#EXT-X-ENDLIST`) instead of the fMP4 one, and it still
delivers no pictures in this sandbox: `pictures delivered 0`, so the badge still has no size to show and the menu stays
unframed here. That is the last word on it from this box; on her machine the badge and the menu are hers to check.

Two corrections to the pill's own path, both against the reference's own lines:
- `is_m3u8()` was stricter than ControlBar.qml:65 and Engine.qml:70. Their test is `/^https?:\/\/[^?#]*\.m3u8/i`, and
  it is unanchored at the end, so the ".m3u8" only has to sit in the part before the first ? or #: a channel link with a
  token in its query - the usual shape of an IPTV link - is choosable. The first version rejected any link carrying a
  query at all, which would have left her TV channels with no quality menu, and its unit test asserted the wrong answer.
  The test now asserts true for `live.m3u8?token=1` and `a.m3u8#t=10`, and false for a .mp4, for a link whose .m3u8
  appears only after the query, and for a local path.
- The pill's tip used "is this link remote", where ControlBar.qml:56 uses `quality.choosable`. On a remote link that
  offers no qualities the tip said "Quality" and the click then said the size. Both now take the same `choosable`
  value, worked out once where the bar is drawn.

## 0.8.206 - the three settings rows that were still marked not read

All three exist in the reference and are read there, so leaving them dead was a gap in the port, not a choice. They
are live now, with the reference's own label, info text and options:

- **Fast seek** (PlaybackPage.qml:8, Engine.qml:13-21). A player property, not a media option: `set_fast_seek()` puts
  `input-fast-seek` on the media player through libvlccore's `var_Create`/`var_SetChecked`, the same route the port
  already uses for the stereo mode (vlcplayer.h:126, vlcplayer.cpp:439). It is applied to the player that exists the
  moment the setting changes, and to every player that opens after it, which is what the reference's `applyAll()` and
  its `onChanged` connection do together. Log: `fastSeek: on (input-fast-seek on the media player)`.
- **Network buffer** (PlaybackPage.qml:12, Engine.qml:136-141). 0 Default, 1, 3, 5, 10, 30, 60 seconds. In
  `open_options_len()`: above zero it adds `:network-caching=<ms>`, and from 30 seconds on it also adds
  `:adaptive-livedelay=<ms>` and `:adaptive-maxbuffer=<ms*2>`, because HLS and DASH keep their own buffer and do not
  follow network-caching. It goes in before the user's own options, as the reference's comment says, so those still win.
- **Extra VLC options** (PlaybackPage.qml:16, Engine.qml:31-38). `extra_args()` parses the field the way the reference's
  regex does: a name of letters, digits and dashes after one or two dashes at a word boundary, an optional value that may
  be quoted (the quotes go, the spaces inside stay), everything else ignored. The options go to libVLC at the start as
  `--name=value`, which is why they need a restart, and to every media as `:name=value`. A name VLC does not know is
  ignored by VLC, which is the reference's stated behaviour.

Proven: the three rows in their new state and the whole Playback page (PN37, v0.8.206, none of the five Engine rows
dimmed), the Fast seek toggle in both positions (PN39 on, PN40 off), and the log line above showing the variable going
onto the media player when the setting changes and again on the next player that opens. `extra_args()` has its own
test (`the_users_own_vlc_options_are_parsed_the_reference_way`): `--network-caching=60000`, one-dash options, quoted
values keeping their spaces, and a bare word in the field being ignored.

Not proven here: that libVLC's seek really lands on the keyframe with the variable set. It is the variable the
reference sets and the reference relies on libVLC for the rest; this box has no way to measure keyframe alignment.

## 0.8.207 - hardware decoding and the subtitle character set

Two more rows that existed in the reference and were dead here.

**Hardware decoding** (PerformancePage.qml:10-14, Engine.qml:118-127). Its info text carries the reference's Linux
sentence from 0.8.208 on, under `cfg!(target_os = "linux")`. Live, with the reference's own list per
platform: Windows Automatic / Direct3D 11 / DXVA2 / Off, Linux Automatic / VA-API / Off, everywhere else Automatic /
Off. In `open_options_len()` the reference's split exactly: "off" gives `:avcodec-hw=none`; on Windows anything else
asks for `d3d11va`, or `dxva2` by name; on Linux it is `vaapi` on request and `none` for Automatic, because libVLC's
own choice there is VA-API and its pictures are copied back from the card (a Steam Deck stuttered on 4K HEVC that way).
Framed as the Performance page (PN41) and proven in the option list: with VA-API chosen in the row, the log reads
`open: options :no-avcodec-corrupted :avcodec-hw=vaapi` (PN45 is the row being changed).

**Graphics card** (PerformancePage.qml:15-19). The reference shows this row on Windows only
(`shown: Qt.platform.os === "windows" && !System.store`), and there it writes Windows' own per-app GPU preference into
`HKCU` (`System::setGpuPreference`, system.cpp:206-215). This port does not write that registry value, so the row is
kept dead on Windows with that reason and is not drawn at all elsewhere - which is what the reference does on a
platform that has no such setting.

**Character set of subtitle files** (SubtitlesPage.qml:15-16). Live with the reference's eleven choices. One mechanism
difference, stated plainly: the reference decodes a subtitle file itself (`subtitles.cpp:104-138`: UTF-16 by its mark
or by the zero bytes, then strict UTF-8, then the chosen code page, else cp1252). This port's reader is FFmpeg, so the
choice goes to it as the input's charset (`-sub_charenc windows-1256` and the like) and "Automatic" leaves FFmpeg to
its own detection instead of the reference's ladder. The effect is the same for the files that matter here, and it is
proven on her case rather than argued: a `.srt` written in cp1256 opens with the row set to Arabic (1256), the log says
`subtitles: reading /tmp/sub1/movie.srt as windows-1256` and two cues come out, and the picture shows the Arabic line
correctly (PN46). The options are framed open (PN43) and the Subtitles page as a whole is PN42.

## 0.8.208 - the Player controls rows, and the volume cone

The five Player controls rows that were marked not read are live, with the reference's labels, options and info texts
(InterfacePage.qml:39-51): Previous / next, The buttons beside play (Previous / next file / Skip), Skip seconds, Video
quality and Volume bar shape (Bar / Cone). The control bar already read all five settings except the shape, so the work
was the rows and the cone:

- ControlBar.qml:94-120: `volShape` "cone" draws the volume as a 90x24 wedge, narrow on the left (38 % of the height)
  and full on the right, with the same Theme.vol1 -> Theme.vol2 gradient, clipped at the volume and at 0.35 while muted.
  "bar" stays the 90x18 radius-4 bar. Drawn here as a convex polygon plus a gradient mesh, since epaint has no Shape
  path of the reference's kind.

Framed as the thing each row changes rather than as a settings page:
- PN48: Previous / next off, Volume bar shape Cone, Video quality off, in one frame - the bar begins at play with no
  buttons beside it, the volume is the wedge, and there is no quality pill next to the length.
- PN49 with PN50 (3x on the bar): The buttons beside play set to Skip - the two buttons become the circular
  replay/forward arrows, and P and N still change file, as the row's own info says.
- PN47: the Interface page with the Player controls rows in their new state.

Still marked not read, and the next piece: the Layout group (Sidebar with labels, Clean up titles, Window at start,
Picture-in-picture button in the title bar, Call the music section "Audio", Queue beside the video, Show preview when
hovering the timeline, Waveform in the timeline for music, Show details when pointing at a file, Dim watched items) and
the Music player group (Background, Background dimming, Cover size). Each needs its own effect on screen, which is why
they are not in this build.

## 0.8.209 - the Layout group, first three rows: Sidebar with labels, "Audio", Dim watched items

Three rows of InterfacePage.qml's Layout group are live, each with the reference's own label and default, and each
proven by what it changes on screen rather than by a frame of the settings page.

**Sidebar with labels** (`navExpanded`, Rail.qml:12-14, Main.qml:1082). Off (the default) the rail is the 52px column
it has always been. On, it is 200px wide on `Theme.bg2` with an 8px radius, and an 8px square strip on its left so
that corner stays square, exactly as Rail.qml:15-17 has it; the 1px `Theme.edge` line on its right is only drawn
while it is narrow. The rows keep their 38px height and 4px gaps in a 12px inset, the icon keeps its x 11 and 18px
size, and the name is drawn 12px after the icon at the reference's 13px, in `Theme.text` on the view that is showing
and `Theme.text2` on the rest. The row takes `Theme.panel2` on hover and, while expanded, on the showing view. The
hover tip is suppressed while expanded (Rail.qml:52 `show: ra.containsMouse && !root.expanded`). And Main.qml:1082
puts `Settings.values.navExpanded` in the SidePanel's width, so the library column is 0 while the rail is expanded -
framed: PN59 against PN57, same library, the rail 200 wide with every view named and the library column gone.

**Call the music section "Audio"** (`audioLabel`, Rail.qml:32). With the rail expanded, the music view's name reads
"Audio" instead of "Music"; the icon and the view id do not change, which is what the reference does. Framed: PN60
against PN59, the fourth row down.

**Dim watched items** (`dimWatched`, Card.qml:114, ListRow.qml:47/54). The card already read this setting for its
name; the row itself was the missing piece, and one more place needed it: the list row's name (playing, then
selected, then `Theme.dim` while the setting is on, then `Theme.text2`) and its 0.75 picture. The picture dim of a
watched item is NOT behind the setting - Card.qml:46 and ListRow.qml:20-22 have `opacity: watched ? 0.75 : 1` - so it
stays in both states, which is the reference's behaviour and not an omission here. Framed: PN57 against PN58, the
names of the watched files in `Theme.dim` and then back to `Theme.text2` (vid4.mp4's name measures 0.141 against
0.182 in grey levels, the pictures identical at 0.335 in both).

Two mechanism differences, stated plainly. The reference animates the rail's width over 180ms and the names' opacity
over 150ms (`Behavior on width`, `Behavior on opacity`); this port draws both at their end state with no tween,
because the frame is redrawn immediately on the settings change. And the names' elide: the reference's `T` has no
width limit inside the rail, so a name longer than the 200px rail would run past it; this port draws it the same way.

Still marked not read in the Layout group, in the reference's order: Clean up titles, Window at start,
Picture-in-picture button in the title bar, Queue beside the video, Show preview when hovering the timeline,
Waveform in the timeline for music, Show details when pointing at a file. Then the Music player group's Background,
Background dimming and Cover size.

## 0.8.210 - Clean up titles, Show details when pointing at a file, Queue beside the video

Three more rows of the Layout group are live, each framed as the thing it changes, in pairs that differ only in the
setting.

**Clean up titles** (`cleanTitles`, library.cpp:62-100). `itemName()` for a local file is `cleanTitle(completeBaseName)`
unless the user renamed it, and `setCleanNames` reads every name again when the row changes. The reference does this
with four QRegularExpressions; this crate has no regex engine and no way to fetch one, so `src/clean.rs` matches the
same four patterns by hand in the reference's order: `[...]`, `{...}` and a `(...)` that holds a quality word are
removed; a website name is removed; dots and underscores become spaces; the first tag word (1080p, WEB-DL, x265, DTS-HD,
… the reference's own list) cuts the title; an episode code is written `S01E02` with the title after it; and a four-digit
year at the end goes in parentheses. The reference's own `[Ss](\d{1,2})[ ]?[Ee](\d{1,3})` and `(\d{1,2})x(\d{2,3})`
forms are both there, and the port's unit test pins eleven names to their results. Framed: PN63 against PN64, the same
library and the same scroll with the row off and on - "big (compressed) (2).mp4" becomes "big (compressed) (2)", and
the title bar of a playing file says "big (compressed) (2)" (PN68) instead of the file name.

**Show details when pointing at a file** (`cardInfo`, Card.qml:22-32, 121). The label appears once the mouse has rested
on a card for 800ms, and says the whole title, then the length, the height, the size and the date, "  ·  " apart
(Card.qml:26). Drawn as Tip.qml draws it: `Theme.panel3`, radius 5, a 1px `Theme.line` border, 8/8/4/5 padding, 12px
`Theme.text` wrapped at 360, 6 below the card or above it near the bottom of the window. Two mechanism differences:
the reference asks `System.fileFacts` for the size and date in the background (system.cpp:232) while this port reads
them when the label is about to be drawn, which is the same moment; and the date is the numeric short form
`day/month/year`, since there is no Qt locale here to take `Locale.ShortFormat` from. Framed: PN65 against PN66, the
pointer on the same card in the same window - "clip2 / 0:08 · 240p · 30 KB · 20/12/2026" against no label,
2,204 pixels of difference.

**Queue beside the video** (`queueBeside`, Main.qml:1113, #110). With the row on and the queue open, the player's right
edge stops `queuePanel.width + 24` short of the window and the video is letterboxed inside it; with it off, or in full
screen, the queue lies over the video. Framed: PN67 against PN68, the same file playing and the queue open - 242,707
pixels of difference, the picture's right edge at 838 against 1203.

Still marked not read in the Layout group, in the reference's order: Window at start, Picture-in-picture button in the
title bar, Show preview when hovering the timeline, Waveform in the timeline for music. Then the Music player group's
Background, Background dimming and Cover size, whose settings the player already reads (`audioBg`, `audioBgDim`,
`coverSize`) but whose rows are not live yet.

## 0.8.211 - Window at start

InterfacePage.qml:15-16 (#148): "As last time", "Maximized", "Normal size". The reference keeps the window's rect in
`winRect` and whether it was maximised in `winMaximized`, and on start (Main.qml:751-765) takes that rect only when the
place is still on a screen and the size is at least 400x300; otherwise it uses its own start size. This port now
records `winRect` (x,y,w,h) and `winMaximized` whenever the window's rect changes, and starts from them.

Framed and measured, the same launch twice with only the row changed:
- PN71: the row on As last time with a record of 900x640 at 100,80 - the window comes up 900x640 at 100,80
  (`xdotool getwindowgeometry` says the same), against PN72 with the row on Normal size - 1203x800 at 0,0, which is
  this port's own start size. 199,670 pixels of difference between the two frames.
- Normal size keeps the port's 1280x800 (clamped to 92% of a small screen, 1203x800 here) rather than the reference's
  1600x1000, which is the user's own instruction about the size the app opens with.

**Unproven, and stated as such: the Maximized choice.** Maximising a window is a window-manager operation, and this
build is tested in a box that runs without a window manager: with the row on Maximized, and with As last time plus a
maximised record, the window opens at 1203x800 at 0,0, exactly as Normal does. The setting is read and passed to the
window layer (`ViewportBuilder::with_maximized`), and on Windows that is the platform's own call, but nothing in this
box can show it. It is shipped live with this note rather than left dead, because As last time and Normal size are
real, measured behaviour.

**A defect this change found and fixed: a default that overwrote a restored value.** The port clamps the window to
92% of the screen on its first frame so its own title bar and control bar cannot end up off-screen. It did that with a
hardcoded "wanted size" of 1280x800, so on every launch it sent that size to the window - and a window restored from
`winRect` was resized straight back to the default on the first frame. Before: a saved 900x640 came back as 1203x800
(measured, `winRect` 100,80,900,640 read at start, window 1203x800 after the first frame). After: the clamp reads the
size the window actually came up at, and only shrinks it when it is larger than the screen - the same launch gives
900x640 at 100,80. A frame of a fresh launch never showed this, which is why it was only found by restarting into a
saved rect.

## 0.8.212 - the Window at start row on the page, and the Music player group

**Window at start** was read by the window at launch but the page still drew it as a row nothing reads - the page
telling her a setting does nothing while it worked. It is a live Select now, with InterfacePage.qml:15-16's own three
options and default: As last time, Maximized, Normal size. The behaviour behind it is framed in 0.8.211 by PN71 and
PN72; a frame of the row itself in its new state is not captured yet (the click path used here lands on the quick panel,
not on the settings window) and is owed before this row is called framed.

**Background** (`audioBg`, PlayerView.qml:190-216), **Background dimming** (`audioBgDim`, PlayerView.qml:215) and
**Cover size** (`coverSize`, PlayerView.qml:223) are live. The player already read all three; the rows were the
missing piece. Framed on one song with a red/blue cover (`evening-light.mp3`), the player full width:
- PN73 Black against PN74 Gradient: the background is flat black against two colours of the cover (mean brightness
  0.036 against 0.123).
- PN75 Blur against PN74 Gradient: the cover itself blurred, at 0.3 saturation, against the two-colour line.
- PN76 dimming 0% against PN74 dimming 65%: the same gradient undimmed (0.285 against 0.123).
- PN77 Cover size 80% against PN74 40%: the cover square twice the size (0.174 against 0.123).

Not in this build: Show preview when hovering the timeline and Waveform in the timeline for music. Both are the
reference's Frames object (frames.cpp: a storyboard of small JPEGs across the file with an exact frame grabbed when the
pointer slows, and 600 RMS bars from FFmpeg's mono samples). The reading is done; the writing is next.

## 0.8.213 - Show preview when hovering the timeline, Waveform in the timeline for music

The last two rows of the Layout group are live, with the reference's Frames object (frames.cpp) behind them. The
reference keeps both in one QObject with thread pools, a JPEG cache and QML signals; this port has no QML, so
`src/ui/frames.rs` does the same work with std::thread: a read starts once, the interface polls it while it draws, and
the files land in `frames/<hash of path and modified time>/` under the user data - the reference's own cache shape.

**Waveform** (`waveform`, SeekBar.qml:17-46, frames.cpp:113-178). FFmpeg decodes the first audio track to mono 16-bit at
4000 Hz; the RMS of 600 equal parts becomes one byte each, taken to the power 0.7 against the loudest part so quiet
parts stay visible; the timeline draws them as 3px bars on a 6px pitch, accent for the played part and dim for the rest,
and the plain played fill is not drawn while the bars are there, exactly as `visible: !root.waveOn` has it. Measured:
decoding an 18-second song takes 29 ms. Framed on a song: PN79 with the row on against PN80 with it off - the track's
standard deviation goes from 0.052 (a flat fill) to 0.100 (bars), and 1,931 pixels differ (the bars are 3px wide, which
is why the count is small for a change that reads as the whole track).

**Show preview when hovering the timeline** (`seekPreview`, SeekBar.qml:102-166, frames.cpp:48-115). The storyboard is
24 to 160 frames across the file (one every 3 seconds), made coarse to fine - every 64th first, then every 32nd, and so
on - three at a time, so the whole timeline is covered quickly; each is a 240px JPEG from `-ss` before `-i`, the way the
reference grabs it. Hovering shows the nearest frame that exists; the exact frame at the pointer's moment (320px) is
grabbed when the pointer settles, and the card shows it with the chapter or bookmark name when there is one and the
time under it. The card is the reference's: 236 wide, radius 18, #191919, a 216x122 picture box with the frame fitted
inside it, the name centred above and the time below. A song shows only the plain time tip unless it has a named chapter
(SeekBar.qml:115 `cardMode`). Measured in this box: the exact grab takes 44 ms cold and 12-15 ms warm, so it lands well
inside a frame; the storyboard's first frames arrive within about a second of the file opening. Framed: PN81 with the
row on, the pointer on the timeline at 21 seconds of a 40-second file, the card showing that frame and "00:00:21",
against PN82 with the row off - 73,260 pixels of difference.

One mechanism difference: the reference waits 160 ms before the card appears (`showT.interval = root.dragging ? 0 : 160`)
and keeps it 250 ms after the pointer leaves; this port draws it on the frame the pointer moves, since the frames are
already in the cache. Nothing else about the card or the bars is changed.

## 0.8.214 - Remember recently played, Play only the file you choose

Two rows off the Interface page, both read by the player now.

**Remember recently played** (`rememberRecent`, PrivacyPage.qml:11, Playback.qml:68). On by default: what plays goes to
the front of Recent, and a scan never drops it. With the row off nothing is added, which is what Playback.qml:68's
`if (Settings.values.rememberRecent && !i.channel) library.addRecent(i.src)` says. Framed on a fresh Recent list: PN83
with the row off after playing a file - "Nothing played yet", 0 items - against PN84 with it on, the same file listed,
15,598 pixels of difference.

**Play only the file you choose** (`playOne`, PlaybackPage.qml:31, Main.qml:118). On, the queue holds that one file and
nothing after it; off, the queue is the list it was chosen from, which this port works out from the view that is
showing. Framed with the queue open on a file played from the library grid: PN85 with the row off - "27 items" - against
PN86 with it on - "1 item", the file alone, 67,750 pixels of difference. One thing this found: the queue was being
cleared inside `open_in_player`, which runs after the row had set it, so the row did nothing until the order was fixed.
The reference has the list passed into `playItem`, so the queue is set after the file opens.

## 0.8.215 - Maximum volume

**Maximum volume** (`maxVolume`, AudioPage.qml:30-31, #139) is live: No limit (200 %), or 100, 90, 80, 70, 60, 50 %.
The reference's own order of operations is what is implemented, and the order matters:

- Playback.qml:247 `maxOut = Math.max(0.1, Math.min(2, (maxVolume || 200) / 100))` - the ceiling, clamped to 0.1…2.
- Playback.qml:253 `outLevel = Math.min(maxOut, volume * (gain || 100) / 100)` - the boost is applied first and the
  ceiling after it, so a capped app cannot be pushed past its cap by the boost.
- Playback.qml:248 `volTop = Math.min(1, maxOut * 100 / (gain || 100))` - the highest the volume bar goes, which is
  where the boost meets the ceiling; the bar, the wheel and the keys all stop there.
- Playback.qml:249 binds the player to `Math.round(Math.min(maxOut, volume * gain / 100) * duck * 100)`, and
  vlcplayer.cpp:506 keeps libVLC's own 0…200 clamp.

Framed: PN87 with No limit and the volume bar clicked at about 82 % of its width, against PN88 with the ceiling at 50 %
and the same click at the same place - the bar stops at half, 65,175 pixels of difference. (Corrected: the click was
not at the far right of the bar; it was at roughly 82 %, so both frames show the same click.) This box has no audio device, so nothing here claims a
heard difference: what is proven is that the level handed to libVLC and the bar's own range follow the setting.

**Volume boost** stays dead, and this is the reason: the reference applies it to the level the engine gets, and shows it
to the reader as the boosted output percentage in the quick panel's volume label (Playback.qml:253-255, `outLevel` and
its "capped" state). This port draws no such label, so the row would change nothing a person can see here - and a row
that cannot be shown is not shipped as if it worked. It comes back with that label.

**Fullscreen rows** (Hide the mouse cursor, Hide cursor and controls after): both are live and read at
main_window.rs:3222-3261, but their effect cannot be framed in this box - the cursor and the bars only hide while the
window is in full screen, and this box runs without a window manager, so the full-screen request is ignored and the
window never leaves its normal size. Stated plainly rather than claimed.

### 0.8.217: the rest of the Filters block - Reset video filters, Hue, Grayscale, and the colour effects (QuickPanel.qml:151-176, VideoPage.qml:28-38, defaults.json:93-119)

- **Reset video filters** is a live Action row on the settings window's Video page, in the reference's own place (the
  last row of that page's Filters section, VideoPage.qml:28-38). It sets every `vf.*` key back to the value
  defaults.json:93-119 gives it - upscale false, hue 0, brightness 100, contrast 100, saturate 100, gamma 1, sharpen 0,
  grain 0, negate false, posterize false, gray false, sepia 0, crop t/b/l/r 0, rotate 0, zoom 1, mirror false - then
  the OSD "Video filters reset" and one log line, the same shape Main.qml:359's resetVideoFilters has.
- **Hue** (-180…180°, `vf.hue`) is now a row of the quick panel's Filters section, and so is **Grayscale**
  (`vf.gray`). Both were already applied by this port's picture chain (0.8.110); what was missing was the control. They
  sit where the reference puts them: Hue first in the group the reference keeps under a Collapse (Hue, Gamma, Sharpen,
  Film grain), Grayscale in the "Color effects" group, and Sepia intensity moved to the end of that group to match.
- **Negative** and **Posterize** are drawn at the reference's 0.4 and dead, with their reason: videofx.frag:66's invert
  and videofx.frag:88's quantise are not in this port's chain yet. They are the only two rows of that block that are not
  live.
- **Correction to what 0.8.110 recorded.** That entry said `negate` and `posterize` "have no row in the reference's quick
  panel". They do: QuickPanel.qml:172-176 draws Negative, Posterize, Grayscale and Sepia intensity in the Color effects
  group. The gap was this port's, not the reference's, and the rows are drawn now.
- **Structure, logged:** the reference folds the Hue/Gamma/Sharpen/Film grain group and the Color effects group behind
  two Collapse headers. This port has no Collapse control, so the rows are inline in the reference's order - the same
  choice 0.8.103 recorded for the first four of them.
- The sliders themselves are the reference's shader chain, not libVLC's adjust filters: PlayerView.qml:91-112 drives
  shaders/videofx.frag on the GPU, and this port applies the same maths in the same order on the CPU
  (src/ui/player_view.rs:225-260). So there is nothing to hand to `--video-filter=adjust`; the values are this port's
  own, and the frames below are the proof they reach the picture.
- Measured, one paused frame, window 1308x878, clip3.mp4 at 00:00:34, state /tmp/ydata80, v0.8.217 in each title bar.
  Every frame in the set carries the same elapsed-time pixels, so the four are the same frame. Region sampled: the
  picture's left part, x 0-790, y 30-640 (clear of the panel and the subtitles).
  - u_off.png: mean luma 93.5, mean chroma 168.8; pixel (300,400) 255,0,254 (magenta bar), (200,300) 0,254,255 (cyan).
  - u_hue.png with Hue dragged to **+89°** (u_panel_hue.png shows the slider at +89°): mean luma 125.5, mean chroma
    157.1; (300,400) 0,255,255, (200,300) 0,255,0 - the magenta bar comes out cyan and the cyan bar green, the
    rotation videofx.frag:75-80 works. 56.6 mean levels of difference over the region.
  - u_gray.png with **Grayscale** on (u_panel_gray.png shows the switch at ON): mean chroma **0.0** - every pixel has
    R = G = B, e.g. (300,400) 246,246,246 - and mean luma 147.8. 45.6 mean levels of difference.
  - u_after.png after **Reset video filters** on the same paused frame: **pixel-identical to u_off.png**
    (`np.array_equal` true, mean luma 93.5, chroma 168.8, the same sample pixels). The row puts every `vf.*` key back
    and the picture comes back exactly.
- Not framed here, and not claimed: Brightness, Contrast, Saturation, Gamma and Sharpen pairs. Their chain is the one
  0.8.92 and 0.8.103 verified with pixel samples (sat 0 against sat 200 on the bars), and the rows are unchanged; but
  this run produced no fresh pair for them, so no number is claimed for them at 0.8.217.
- What a picture cannot show, said plainly: the sound. This box has no audio device; the Filters work has no audio part
  anyway.

### The five Filters rows, proven at 0.8.217 (quick panel, same paused frame, window 1308x878)

The rows have been live since 0.8.103 (and Saturation, Brightness and Contrast since 0.8.92) without a before/after
pair of their own. Measured in the shipped 0.8.217, v0.8.217 in every title bar, clip3.mp4 paused, two runs; within a
run every frame carries the same elapsed-time pixels, so each pair is the same frame. Region: the picture's left part
x 0-790, y 30-640, and for Brightness and Contrast the mid-tone gradient band x 200-760, y 568-620 (the bars are at 255
already, so a multiply has nothing to lift there and the band is where those two show).

- **Brightness 195 %** (v_panel_bright.png): band mean luma **176.0 → 200.0**, band mean RGB **121.8/203.6/62.1 →
  144.5/227.8/88.0**, pixels with a channel at or above 250 **86.9 % → 99.1 %**. Whole-picture luma only 100.7 → 103.3,
  which is the pattern's clipping, not the filter.
- **Contrast 195 %**: band channel std R/G/B **110.2/77.5/85.3 → 118.6/88.6/96.0**; pixels with a channel at or below 5
  **84.8 % → 94.0 %**, at or above 250 **86.9 % → 95.7 %**; band luma range 14.3/234.9 → 12.3/236.6. Both ends push out.
- **Saturation 6 %** (v_panel_sat.png): whole-picture mean chroma **167.3 → 10.2** with band mean luma **176.0 → 176.0**
  - the matrix keeps luma, the property 0.8.92 checked on the bars, still true here.
- **Gamma 2.48** (w_panel_gamma.png): band mean luma **92.6 → 113.7** (+21.1), picture luma 94.3 → 97.0. The dark end
  lifts and the bright end does not.
- **Sharpen 1.95** (w_panel_sharpen.png): mean horizontal gradient over the picture **0.96 → 1.05** (+9.4 %) while
  picture luma stays **94.3** and the smooth band stays **92.6** - an edge-only change, the unsharp's signature rather
  than a level shift.
- Frames: v_off / v_bright / v_contrast / v_sat (one run), w_off / w_gamma / w_sharpen (the other), all uncropped.

### A property of this sandbox, not of the build: no keystrokes, and therefore no key binding, can be tested here

This box runs the app on Xvfb with no window manager. With no window manager there is no focused window, so X delivers
the app no key events at all: `xdotool key r` and even `xdotool key ctrl+p` do nothing, while mouse clicks work
normally. That makes **every** keyboard binding in this port unprovable in the sandbox - R for Record included - and it
is also why the Fullscreen pair cannot be framed here (the full-screen request is ignored and the window never leaves
its normal size). Both are properties of the box, not of the port, and both must be checked on her machine.

What can be proven here, and is the honest substitute: the menu row and the key map call the same action, and the
action does the work. Frames of the menu row firing the action are the evidence; the keystroke itself is stated as
untested here rather than claimed.

One incident, recorded so it is not misread later as a crash in the port: `xdotool key --window <id>` (delivering a key
straight to the window id, which is what one reaches for when there is no focus) segfaulted the app once. The same
build ran normally under plain `xdotool key`, so the crash belongs to that delivery method in this box, not to the
port's key handling.

A second habit of this box, kept here beside it because it fakes a crash the same way: a process launched from a shell
call is terminated when that call ends. So an app started in one call and screenshotted in the next shows a dead window,
and a black frame in that pattern is the harness, not the port. Every capture in this document is taken inside the same
call that launched the app. The same rule applies to any "the app vanished while recording" observation: it was checked
against this and withdrawn (0.8.220).

A third artefact, same family, and this one produced a wrong conclusion that reached the user before it was caught:
`pgrep -c -f 'yplayer$'` does not measure whether the app is alive. It counts every process whose command line ends in
that word, which in this box includes the shell that launched it and the harness's own wrappers; it returned 31 to 37
on runs where the app was already dead. A black window was therefore read as a hang with a live process, and reported as
one, when the app had in fact segfaulted (dmesg showed it in libvlccore). Measure liveness by the pid you launched
(`cmd & echo $! > /tmp/app.pid`, then `kill -0 $(cat /tmp/app.pid)`), never by a name pattern that the harness also
matches. The general shape: a measurement that can be satisfied by something other than the thing you are measuring is
not evidence.

### 0.8.219: Recording - what works, what does not, and why the video case is refused

Recording is libVLC's own (Engine.qml:151-167, vlcplayer.cpp:757-765): `input-record-path` on the media player, then
the input's `record` bool, found through `vlc_list_children` the way the reference's `holdChild` finds it. The Record
menu row now fires the real action (it was `Action::None`, and `Item::row`'s fifth argument is `disabled`, not
`enabled`), the OSD strings and refusals are the reference's, and the Recording page's folder row is live (`recDir`,
falling back to the OS Movies folder + "/yPlayer" - the same own-name choice the snapshot folder already made).

- **Works, proven:** an MP3 recorded to the chosen folder as libVLC's own name, 87,353 bytes, `mp3, 44100 Hz, mono,
  128 kb/s, 5.46 s` by the bundled ffmpeg's probe, and the file opens and plays in the app (rec-test, 0:04 of 0:05).
- **Does not work, and is now refused:** a video. libVLC's own log (hooked through `libvlc_log_set`, debug behind
  `YPLAYER_VLC_LOG=1`) shows the difference exactly:
  - through this port's FFmpeg pipe (the `imem` access the "Always play with FFmpeg" setting gives mp4), the record
    chain is built - `using sout chain=record{dst-prefix='<folder>/vlc-record-...'}` and `using sout stream module
    "record"` - and then **no muxer is ever created**: no elementary stream reaches it and no file appears;
  - with libVLC's own file access (the FFmpeg setting off), the mp4 muxer does open and write, and then the chain
    closes at once with `no more input streams for this mux`: a 677-byte empty container and nothing more;
  - and on a 120-second video played for 12 seconds before Record, the record sout does receive the streams -
    `using packetizer module "h264"`, `found NAL_SPS`, `running MPEG4 audio packetizer`, `adding a new sout input for
    mp4a` - and the app **segfaults at that moment**, before any mux is opened. So the first reading ("the sout gets no
    streams") was wrong: the streams arrive and the process dies as they are added.
  - mp4, mkv and ts behave the same way, so it is not the container. Detaching this port's video callbacks changes
    nothing either, so it is not the frame path.
- The record sout receives the input's elementary streams and the process dies as they are added, on every video tried.
  Until that is understood, the Record action **refuses before touching libVLC** when the file is playing through the
  FFmpeg pipe: it says "Recording not possible" and logs the reason. A refusal is a shippable state; the crash is not.
- The segfault: with the video cases the app has gone down more than once around the moment record starts, with the
  frame path attached and detached. It is why the refusal exists and why Record is not live for video.
- The key path is untested here for the reason recorded above: this box delivers the app no key events at all, so R
  itself is unproven in the sandbox; the menu row, which calls the same action, is the evidence.
- The refusal keys on the library's own kind for the file that is playing, so **recording works for library audio only**
  for now: a sound file opened outside the library (Open files, or a folder that is not indexed) is refused as if it
  carried a picture. That is the safe direction - the refusal is wrong rather than the crash returning - and it is the
  limitation to lift when the video case is understood.

**The timeline, and the configuration that decides it.** Record a video: the flag is accepted (`record: start ... ->
ok`), the record chain is built with this port's folder (`using sout chain=record{dst-prefix='<folder>/vlc-record-...'}`,
`using sout stream module "record"`), the packetizers are built (`h264`, `mpeg4audio`), the elementary streams are added
(`adding a new sout input for h264`, `adding a new sout input for mp4a`) - and the process segfaults there, before any
mux is opened. On an audio file the same path runs to completion and writes a playable file.

The purest configuration this box can make - the 120-second video, this port's picture callbacks detached
(`YPLAYER_NOVIDEO=1`), the FFmpeg route off so libVLC opens the file itself - behaves identically: the two sout inputs
are added and the process dies. Nothing of this port is in the pipeline at that point except the record calls
themselves. That is the evidence the row's reason rests on: **libVLC's record sout takes the video input's streams and
the process goes down as they are added, on this box's libVLC**, while the same path records an audio file to the same
folder.

Consequence: Record is refused for video (the action says "Recording not possible" and logs it, before touching
libVLC), and it stays that way until the crash is understood. The refusal is the part that ships.

**0.8.223: the refusal covers every file, and the reason is the record sout itself.** After 0.8.219 shipped, the sound
path was measured again with a watchdog that names the phase the main loop is in (inert unless `YPLAYER_WATCHDOG` is
set). A sound file records, and then the process goes down inside libvlccore: the kernel recorded
`yplayer[5186]: segfault at 7f42d2147121 ip 00007f47abbb0d46 ... error 4 in libvlccore.so.9.0.0[5bd46,...]` and a
second one for pid 8891, both with a recording running, both on the same instruction. The app's log stops mid-tick with
no panic and no shutdown, which is what a segfault looks like from inside. It is not every run - one confirmation run
kept the app alive 22 s past the record start and left a valid file - so it is a crash that is reachable, not a crash
that always happens.

The reference's own recording cannot be exercised on this box at all (there is no Qt build of it here), so the question
"does the reference crash the same way on this libVLC" has no measurement behind it and is not answered here either
way. What is measured is narrower and enough: on this box's libVLC, the record sout takes libvlccore down for a video
input as its streams are added and for a sound input while it plays. Record is therefore refused for every file, before
anything touches libVLC, and the refusal ends the function - the create-folder, set_record_path, record(true) and the
toggle_play behind it are gone from that path until the crash is understood. The row stays drawn live, as the reference
draws it, so the refusal can say why.

Revisit this if the port ever runs against a different libVLC build. The measurement tree used for these runs is a copy
of this source with the refusal behind `YPLAYER_RECORD` and the watchdog behind `YPLAYER_WATCHDOG`; nothing in it ships.

### The startup stall in the library scan: observed, not reproducible on demand (0.8.223)

Twice in one evening the window drew and then ignored every click while the library filled in. Both times the
watchdog (`src/watchdog.rs`, inert unless `YPLAYER_WATCHDOG` is set) reported the main loop held in the tick phase:

- `1797987519.511 watchdog: main loop moved again after being stuck on tick (13504 ms idle before this tick)` -
  the 32-item library in `/tmp/lib2`, warm profile, with a 120 s mp4, an mkv and a ts in it.
- `1797987713.401 watchdog: main loop has not moved for 2000 ms, last phase: tick (phase 0)` - 64 fresh mp3s on a
  fresh profile, no recovery inside the 40 s window it was given.

What it looks like from outside: the window is drawn and shows the library, and it does not respond. Frames at 2 s,
6 s and 36 s are pixel-identical where it matters (background 15,15,15, title bar 20,20,20, play button 242,140,27),
so nothing is blank - it is frozen, not empty.

It does not reproduce on demand. After the phase marks went in, four launches on fresh profiles against the same 64
files - one held for 45 s and three for 17 s each - produced no stall at all: 65 probes logged, the once-a-second
state line unbroken. So the cause is unnamed, and this is written as what it is: observed twice with timestamps,
not reproducible in four tries, phase marks in place.

What was ruled out along the way, because it is the obvious first guess:
- Not a missing probe cache. The reference keeps one (`probe-cache.json`, key `"v3:" + size + ":" + lastModified`,
  library.cpp:285-289, checked in `probe()` :474-477) and this port has the same one (`load_probe_cache`,
  `save_probe_cache`, `apply_cached_probes`, library.rs:863-965).
- Not a probe on the UI thread. The reference probes in `ProbeJob` worker threads and returns results through a
  queued call (library.cpp:114-221); this port has a worker pool of up to 8 with a results channel drained by
  `poll_probe` (probe.rs:493-516, main_window.rs:452-458).
- Not lazy thumbnails to be invented. The reference makes the cover or the video frame eagerly inside the probe job
  and caches it on disk at `thumbs/<md5 of path + mtime + "/3">` (library.cpp:196-220); this port does the same in
  `make_thumb` (probe.rs:139, called from the worker at :527). Making it lazy would be behaviour the reference does
  not have.

When it happens again, the phase marks name the call: 8 library scan, 9 apply_cached_probes, 10 start_probe,
11 poll_probe, 12 apply_probe (thumbnail), 0 the tick itself. A watchdog line with one of those names, plus the
figure, is the missing piece. Nothing about the library's contents, order or look is to change when it is fixed.

### `thumbs` and `showThumbs`: two settings the port had merged (0.8.224)

Found while passing over the Performance page. The page's "Generate thumbnails" row was drawn dead with the note that
the port read `showThumbs` instead, and that note was the defect stated as an excuse: the reference has both settings
and they answer different questions.

- `thumbs` - defaults.json:187, handed to the library by Main.qml:583 (`thumbs: Settings.values.thumbs !== false`),
  stored as `Library::m_thumbs`, and passed into every `ProbeJob` (library.cpp:494, 523). It decides whether a picture
  is made at all: `if (!info.isEmpty() && thumbs && ...)` guards the cover and frame extraction (:196).
- `showThumbs` - InterfacePage.qml:27. It decides whether a picture that already exists is drawn: Card.qml:20 reads it
  into `showThumbs`, Card.qml:45 uses it for the image source and the placeholder's `visible` is
  `!showThumbs || !it.thumb`; ListRow.qml:32/36 do the same in the list.

The port read `showThumbs` where the reference reads `thumbs`, so the Performance row could not work and the Interface
row was silently doing two jobs. Now: `thumbs` gates the probe (main_window.rs:424, 433), the Performance row is a live
toggle on it, and `showThumbs` gates the drawing in card.rs, set from the settings each tick so the toggle takes effect
at once, as the reference's binding does.

Proven both ways on 0.8.224, a folder of 8 files that all carry cover art, 32 s each on a fresh profile:
- `thumbs` off: 0 picture files in the profile's thumbs folder. `thumbs` on: 8 picture files.
- `showThumbs` off with those 8 pictures on disk: the card shows the placeholder tile. `showThumbs` on: the card shows
  the cover. Same files on disk in both cases, so the difference is drawing, not making.

This is the class of divergence to look for elsewhere: a row that does nothing is a symptom, and the cause is often a
setting whose name is close to another one. Reading the reference's own reader is what settles it, not the row.

### Extensions: the channel lists, the id, and what a card says when nothing consumes it (0.8.225)

**Channel lists come from extensions, and the reference's own view reads them.** ChannelsView.qml:16 syncs on
completion and :19 on every change of Extensions: `Channels.syncExtensions(Extensions.channels)`. `Channels::syncExtensions`
(channels.cpp:228-240) adds a wanted list only when no list with that id exists ("there, or you added it yourself"),
marks it with the id of the extension that brought it (`ext`), and removes only lists that carry an `ext` and are no
longer wanted. The port now does the same (`Channels::sync_extensions`, called from the window's setup and whenever the
extensions are reloaded), with `ext` on `List` and saved to channels.json - without that field a list would come back
after a restart looking hand-added and could never be taken away again.

Proven on 0.8.225, three launches reading channels.json back: extension plus a hand-added list of the same url gives one
entry (the hand-added one, no duplicate); deleting the extension leaves the hand-added list; extension only gives its
list, and deleting the extension empties the lists array.

**The id is FNV-1a 64, not SHA-1, on purpose.** channels.cpp:21 `idOf()` uses the first 16 hex characters of the SHA-1 of
the url; this port has no hash dependency and uses FNV-1a 64 in hex behind an `x`. The property that matters is a stable
id per url, and the ids never have to match the reference's because the two apps keep separate data folders. Do not
"fix" this into a dependency for a hash nobody can see.

**A type with no consumer says so on the card.** Fonts (which feed the subtitle font list) and SoundFonts (which feed
MIDI) have no consumer in this port yet, so an extension of either type installs, is listed, and its card carries
"Fonts: this port does not use that type yet." / "SoundFonts: this port does not use that type yet." in the muted
colour - the same discipline as a row drawn dead, applied to a card. Channels stopped needing the line when the sync
landed; themes and stations never needed it (General's "Theme from an extension" and `syncExtensions()` for stations).

Each card's switch and its Remove act on `e.id`, the extension that card is showing, and the switch's interaction id is
keyed by that id too, so a list of cards cannot act on the wrong one.

## 0.8.227 - settings pages: About head, About links, catalog error, network history

- **About head platform.** The head read a constant, so a Linux build said "Windows".
  It now comes from `cfg!(target_os = ...)`: the build decides, not a string someone typed.
- **About head libVLC line.** It read the player's version, which is empty before an
  instance exists, so the page could say "libVLC not loaded" while the player behind the
  same window was playing. New `VlcPlayer::loaded_version()` does what the loader does -
  dlopen the library and call `libvlc_get_version` - without creating an instance, and
  the page falls back to the player's copy when it has one. Read at the moment the page
  draws.
- **About links.** The three Links and the two Credit links were drawn dead. They now go
  through `Outcome::open_url` + `crate::open_path` with the reference's own addresses
  (AboutPage.qml:70-74).
- **Malformed catalog.** `parse_catalog` returned an empty list for a missing or invalid
  `extensions` array, so a broken catalog rendered as "no extensions". It now returns a
  `Result` and the page says "The list of extensions could not be loaded" with a
  "Try again" row - the reference's state, not a special case.
- **Network page history.** NetworkPage.qml:39-58 draws the stream history. Added a
  `Kind::Streams` row reading `settings.get_str_list("networkHistory")`, 36px rows with
  the link icon, middle-elided address and a play button that closes settings and opens
  the address in the player; "No streams opened yet." when the list is empty.
- **yt-dlp: deliberately not ported. Her decision, 23 December 2026, not an omission.** The three rows it would feed
  (Network: "Links to video sites", "yt-dlp", "Sign in with the cookies of") stay drawn dead at the reference's 0.4
  with the reason they already carry, and a link to a video site stays unplayable. Her word was "ميتة". The reason it
  is hers and not ours: the reference's own way is to download a third-party binary from GitHub on first use (about
  18 MB, checked against SHA2-256SUMS, then self-updating once a week by running `yt-dlp -U`), which means fetching and
  running a program on her machine. The relay that makes YouTube work (webrelay.cpp, 172 lines) would have had to be
  built too, so it was an architecture decision as much as a download. Do not re-open it, do not propose it, and do not
  build any of it, including the downloader.
- A debug log line ("network page: N streams in the history") is kept in this build; it
  logs once per visit when the list changes and is the only way to see the read from the
  app log.

## 0.8.227 - audit of this document against the tree

This file is what someone reads instead of the code, so every line that says "not read", "not possible", "unproven",
"not drawn", "not wired" or names a defect was checked against the 0.8.227 tree. Method, said plainly: the marker
lines were pulled out with grep (28 lines for the unproven/not-read family, 54 for the drawn-dead family) and each was
opened in the code it talks about. This was not a line-by-line read of all 4,400 lines.

Twelve lines were stale and are corrected where they stand, each marked "Corrected in the 0.8.227 audit":
- the table's row 40: the subtitle presets are drawn and applied, and the `sub*` keys are read;
- the table's row 42: the Speed row is live and the rate reaches libVLC through `set_rate`;
- a channel list given as a link: the stated reason (no HTTP client) is no longer true, the behaviour still is;
- the network dialog's clipboard fill: it is read (`open_network`);
- dropping files onto the window: it is in the tree, only its proof is missing;
- the item menu's "Always play .%1 files with FFmpeg" row: drawn and live;
- the ⓘ popovers: drawn, in the converter dialog and on the settings pages;
- the channel view's paragraph of "not ported yet" items: the search field, the add-list button, the "More" menu, the
  logo images and a list given as a link are all in the tree;
- the playlist page's "drawn disabled for want of an engine": Create playlist and Import playlist are live;
- the table's row 33: the ⓘ and its explanation panel are drawn, with 116 texts carried;
- the title menu's list of rows that "need parts the port has not built": nine of them are live, and only
  Picture-in-picture and Move to the Trash are still dead;
- the channel view's three greyed rows: all three work now.

**What these corrections are, and are not.** Every one of them was checked against the code in the 0.8.227 tree, not
against a fresh run. So a corrected line means the document now matches what the code does; it does not mean a frame
proves it. Where a proof exists it is named in the entry; where it does not, the line still says so.
One heading got a pointer: the 0.8.201 note that the stream quality menu is not drawn, which 0.8.205 built.

Re-read and still true, so left alone: the HDR-to-SDR map (#154) is code without a proof; the subtitle "Load file"
pick, the drop's release, the OpenSubtitles key paths, the converter's Start and its jobs pill, and Maximized are
unproven on this box for the reasons each entry gives; the recording section's intermittent segfaults; the startup
stall that was seen twice and not reproduced; the SoundFont rows with no consumer; the stream badge's menu being
unreachable here; the Windows-only font path.

Leftovers the audit exposed in the code rather than in this document: the `R_SPEED` reason constants
(quick_panel.rs:59, settings_window.rs:415) were unused once the row went live and came out in 0.8.228; and a comment
above the channel list's menu still says "there is no extensions page" (main_window.rs:4729) while the row below it
opens that page. That comment comes out in the next build.

**Install from file.** Proven through the catalogue's local-file path: a real `.velaext` (the sf extension's manifest
and its soft.sf2), a catalogue with its sha256 and a `file://` download, the reference's own `VLCR_EXT_CATALOG`
override, and a profile without that extension. The card appears under "Get extensions", Install moves it into
Installed with its ON toggle, the message reads "Studio SoundFont installed", the catalogue card says "Installed", and
the files land in `<data>/extensions/sf/`. The native file dialog behind "Install from file…" is **not** proven here:
this box has no desktop portal (no xdg-desktop-portal, no DBus session) and rfd goes through the portal on Linux, so
the dialog cannot appear and the button is a no-op in this box. On Windows rfd uses the native dialog. Untested here,
not broken - and not claimed.

## 0.8.229 - the audit pass: panics, poisoned locks, dead stores, and 35 warnings to none

Her request (23 December 2026): one pass over the whole program for errors, vulnerabilities, dead code and cleanup.
This entry is the account of it. The behaviour is unchanged: every change below is either a panic path made safe or
code that the compiler proved was never read.

**Panic paths removed.** Six `.lock().unwrap()` calls could panic the whole app if any thread panicked while holding
the lock (probe.rs:505/541, vlc_player.rs:1211, vsync.rs:266/277, probe.rs:510's `wait_timeout`): they now recover the
guard with `unwrap_or_else(|e| e.into_inner())`, the pattern the rest of the code already used. `CString::new(...).unwrap()`
on libVLC's option strings would panic on an interior NUL; such an option is now dropped instead (vlc_player.rs:536).
`ink('W').unwrap()` in the cat's drawing falls back to a default colour rather than panicking (pixel_cat.rs:228). The
two `pointer_interact_pos().unwrap()` calls (control_bar.rs:276, settings_window.rs:1257) were checked and left: both
are guarded by an `is_some()` on the same frame, so neither can panic.

**Dead code and dead stores.** `let mut target = rect` in player_view.rs was overwritten before any read; the dead
initial value is gone. `right_w -= 6.0 + 70.0` in control_bar.rs:152 assigned a variable nothing read afterwards; the
`show_length = false` beside it stays. A duplicated `"rtp"` arm in channels.rs's protocol list is gone. Nine `unsafe`
blocks nested inside an outer `unsafe` block (the libVLC symbol lookups, vlc_player.rs:490-496 and 547-548) are gone;
the unsafe operation still sits under the same outer block.

**The compiler's own list.** 35 warnings before, 0 after: 23 applied by `cargo fix` (unused imports, unneeded `mut`,
`1.0` written where `1.0_f32` was meant - six of those would become hard errors in a future Rust), and the 12 that
`cargo fix` cannot do, by hand (the nine nested `unsafe` blocks, the two dead stores, the duplicate arm).

**A comment that had been lying for three versions.** main_window.rs:4729 said the channel list's menu had three rows
that could not work and that "there is no extensions page". All three work; the comment now says so.

**Found and deliberately not changed.** ffmpeg is given the source as `-i <path>` (probe.rs:98/202, converter.rs:116/
309/413). A file whose name starts with `-` would be read by ffmpeg as an option rather than a file. The reference
passes its arguments the same way (vlcplayer.cpp/probe with `-i`, the path next), so this is the original's behaviour,
not the port's: it stays, as the rule says, and is recorded here instead of being fixed. Nothing else turned up that
looked like a vulnerability: the extension unpacker already refuses `..` and symlinks and caps sizes, the catalogue
accepts only https or a local file, and every `Command::new` passes its arguments as separate argv entries, never
through a shell.

## 0.8.230 - the log's ceiling: 2 MB, then it goes

Her instruction (23 December 2026), in her words: "الملف ملي بيفوت 2 ميغا يتمسح" - when the file passes 2 MB, it is
deleted. Not rotated and kept: removed, and a fresh file starts in its place.

- The check is one `fstat` on the open handle before each line, and it only fires when that line would take the file
  past 2 MiB (`log.rs`, `MAX_BYTES`). Nothing else about the log changed: same path next to the exe, same per-event
  lines, same flush after each one, same fallback to the temp folder when the exe's folder cannot be written.
- The new file's first line says what happened - `log: the previous log was removed at the 2 MB ceiling` - so a
  reader is never puzzled by the gap. The event that crossed the ceiling is written after that line, not lost.
- Proven on this build, not by reading the code: a 2,121,000-byte `yplayer.log` was put beside the exe, the app was
  started, and the file came back at 3,762 bytes with the ceiling line first and the run's own lines after it.

## 0.8.231 - yPlayerRTL: the first Arabic, right-to-left build

Her request (23 December 2026): a second variant named yPlayerRTL with Arabic and the correct direction. Her words on
the layout: "كلشي يتقلب من اليمين لليسار" - everything flips, no exceptions. The Arabic wording is ours; the reference
is English-only and has no Arabic anywhere, so there is nothing to copy for the words. The direction is not invented in
the same way: Qt mirrors a QML layout by itself under an RTL locale, so a mirrored layout is what the reference would
produce, and this build reimplements that behaviour rather than designing a new one.

**How the variant is made.** One source tree, one `rtl` cargo feature, off by default. The normal build compiles the
same code with the feature off and is unchanged: `i18n::rtl()` is a `cfg!` constant the compiler folds away, and
`i18n::tr()` hands every string straight back. The variant is the same tree built with `--features rtl`, and its exe is
named `yPlayerRTL-<version>-<hash>.exe`. There is no fork and no second source copy to drift.

**The strings.** `src/i18n.rs` holds an English → Arabic table and one lookup. A line that is not in the table is drawn
in English, so an untranslated screen reads as English rather than as a blank or a key. `APP_NAME` is `yPlayerRTL` in
this build, so the title bar and the About page carry the variant's name; the version line is the same number.

**What is mirrored in this build, and checked by frame:**
- The rail moves to the window's right edge, its square-corner strip to its right side and the 1px edge to its left;
  the icon sits 11 in from the row's right edge and the label is anchored on its right, 12 left of the icon. Its eight
  labels are Arabic: الرئيسية، الفيديوهات، الموسيقى، الشبكة، قنوات التلفاز، قوائم التشغيل، الأخيرة، إضافة عنصر.
- The control bar's two clusters swap ends: the leading one (previous, play, next, the time) starts from the right edge
  and reads right to left, the trailing one (library, queue, settings, subtitles, audio, volume, length) starts from
  the left edge, and the seek bar takes the free span between them whichever side each is on.
- The seek bar's playhead and the volume bar's fill both run from the right, and the pointer is read the same way, so
  a click at the right end is the start of the file and the top of the volume.

**What is not mirrored or not Arabic yet, said plainly:** the title bar's own controls (minimise, maximise, close) are
still at the right; the header row above the grid is still left to right and English ("Videos", the search field, the
sort); the grid still flows left to right; the menus, dialogs, settings pages and the player's overlays are still
English and left to right. Every one of those is the next slice; none of them is claimed here.

## 0.8.232 - the title bar mirrored, on her word

Her correction after 0.8.231 (23 December 2026): "شريط العنوان خاص يكون rtl" - the title bar has to be RTL. Done in
this build, before the header row and the grid.

- The four window buttons (close, full screen, maximise/restore, minimise) move to the window's left edge, in the same
  order from that edge that they had from the right one.
- The leading cluster moves to the right edge and grows leftwards: the logo at the far right, then the menu button, the
  separator, the sidebar toggle, the folder crumb, and the page's title to its left.
- The page's title is Arabic now, taken from the same table as the rail's labels: الفيديوهات on the videos view.
- The name and the version stay centred, and the span they are laid out in is measured between the two clusters
  whichever side each of them is on, so the version still gives way first when the window is narrow.
- The converting pill follows the buttons to the left edge.

**What the reference hard-codes here, and what I did.** The reference's title bar (Main.qml:909-949) is a QML Row of
anchored items, so under an RTL locale Qt mirrors it without any of those positions being written twice - there is no
mirrored version in the reference to copy. What is hard-coded there is the order of the four window buttons and the
fact that the title bar is drawn by the application rather than by the window manager; both are kept exactly, and only
the side they are laid out from follows the build's direction.

## 0.8.233 - the glyphs that point somewhere flip, and the grid draws again

Two things, both from her: "الايقونات أيضا تقلب" (the icons flip too), and the grid, which was drawing nothing at all
in the RTL build.

**The grid bug, first, because it was mine.** The side panel and the main area were measured from `rail_rect.right()`.
With the rail on the window's right edge that edge is the window's own, so the main area came out empty and the body
drew black - the rail, the bars and the title bar were all correct, and the library was invisible. They are now
measured from the rail's other side in this build. The frame shows 29 cards.

**The directional glyphs.** A glyph is mirrored when its meaning has a side: prevBtn, nextBtn, replay, forward,
navBack, navFwd, sideToggle, crumbs, the rail's playlist rows, queueBtn/queue, the chevron and arrow marks, fsExit, and
the play triangle. The mirror is done where the SVG is rasterised - one transform, `from_scale(-scale, scale)` with the
translate that puts it back in the square - so the path data stays the reference's and only the picture is flipped.
Left alone, and not as a dodge: the gear, the speaker, the clock, the waveform, home, the folder, the music note, the
network arcs and the trash. Flipping those would add noise and no meaning.

**The play triangle is a judgment call, and it is hers.** Several Arabic players keep it pointing right. It is mirrored
here because everything else is, and it is one line to put back.

## 0.8.234 - the grid fills from the right

The cards' columns are laid out from the right edge in this build: the first item of a row is the rightmost, and a row
reads right to left, which is what "كلشي يتقلب من اليمين لليسار" asks for. One expression in the grid's placement
(browser.rs): the column index is counted from the other end. The frame shows 29 cards with the first item at the right
of its row and the row order reversed from the left-to-right build.

Not yet: the card's own inside - its name, its size line and its count badge still read from the card's left edge.
That is the next piece of the grid, and it is not claimed here.

## 0.8.235 - the card's own inside, right to left

The card was the last thing in the grid still reading from its left edge. In this build: the name under the picture is
anchored on its right, the file's size line under that, the folder's count badge ("2 items") sits 6 in from the
picture's right edge, the duration badge ("0:08") from its left, the selected card's check disc from the right corner,
the drop indicator swaps sides, and the placeholder card's name and badge follow the same rule. The frame shows 29
cards with every one of those on the side a right-to-left reader expects.

## 0.8.236 - the menus, right to left

A menu in this build opens with its right edge at the pointer instead of its left, and every row inside it mirrors: the
icon sits 10 in from the row's right edge, the label is anchored on its right, the shortcut ("Ctrl + click") and the
submenu chevron are on the left, the section headers are right-aligned, and the chevron itself is drawn flipped because
its meaning is a direction. The frame shows a card's own menu: Play, Add to playlist…, Mark as watched, Show in folder,
Media information, Compress or convert…, Always play .mp4 files with FFmpeg, Select, Remove from library - labels right,
icons right, shortcut and chevron left.

One defect found and fixed while framing this: the label's box was measured with the left-to-right padding, so the
longest row ("Always play .mp4 files with FFmpeg") lost its first letter at the edge. The box now takes the room the
icon and the shortcut leave on their own sides.

## 0.8.237 - the settings window, right to left

The window's own shape first: the pages list moves to the window's right edge and the body takes the rest from the left,
so the search field, the page rows and the About row are all on the right where a right-to-left reader looks for them.
Then the rows: each row's control is anchored on the row's left edge, the label takes what the control leaves and is
anchored on its right, the ⓘ sits beside the label on that side, the toggle's track is on the control's side, and the
slider rows put the label on the right and the value on the left.

Framed on the Subtitles page: "Load subtitles automatically" with its toggle on the left, "Character set of subtitle
files", "Font", "Size" with 100% on the left, "Background opacity" with 60% on the left, "Drop shadow", "Language",
"Translate into English" - every label on the right, every control on the left, the pages list on the right, the close
X at the window's top left.

Not yet: the strings. Every row label, section heading and page name in that frame is still English, because `tr()`
takes a `&'static str` and the settings rows carry their labels as runtime strings. The next slice changes that and
fills the Arabic table for the pages.

## 0.8.238 - the settings window in Arabic

The shape was 0.8.237; this is the words. `tr()` now takes the string it is given rather than only a compile-time one,
because a settings row carries its label as a field, and the settings window's own table sits beside the rail's: every
page name and page title, the three group headings, all 39 section headings and every row label - 233 entries. A line
the table misses still draws its English, so a half-filled table reads as English rather than as a blank.

Read from the right, in the same order the reference reads it from the left: the page list's icon at the row's right
edge with the name beside it, the group headings and About on that side too, the section headings inside a page, the
select field's value on the field's right with its chevron on the left and its options right-aligned with the check on
their left, and the window's title bar heading on the right with the close button moved to the window's left. The
slider labels go through the same table; a slider's value stays the number it is.

Still English in this build, and named here so the gap is not mistaken for an oversight: the long sentence under a
disabled row, the explanation behind the ⓘ, the About page's body, the extensions and library pages' own text, the
dialogs (network, add channels, ask/rename, convert, subtitles, search online) and the player's overlays.

## 0.8.239 - the disabled controls, and the tanween that still draws wrong

A disabled row's own control now reads the same way a live one does: the value on the row's side with the chevron on the
other, its text through the same table. That is what turns the interface language row's field and the log level's
"Errors only" into Arabic and puts them on the right of their row; a disabled button's caption goes through the table
too.

The mark defect she found in 0.8.238's frame - "القراءة بصوت عالٍ" drawn as "عاليل", the kasratan drawn as a letter -
is NOT fixed here. Two changes were made to the shaper and neither moved the picture: the reverse cmap now ranks a
combining mark above the presentation forms, and a cluster that is nothing but marks is handed back as the mark itself
rather than through the cmap. The frame still shows the same shape, so the fault is somewhere else - most likely the
mark never arrives as its own cluster, and epaint then draws whatever codepoint the reverse lookup gave for the mark's
glyph. Recorded here rather than papered over by dropping the tanween from the strings, which is her instruction.

## 0.8.240 - the extra letter is gone, the mark itself is still missing

The tanween defect is half fixed and the half that is fixed is the visible wrong half: "عالٍ" no longer draws an extra
letter. The cause was the cluster, exactly as the frame suggested - a lam and the tanween on it are two glyphs of one
cluster, and the shaper pushed that cluster's whole text once per glyph, so the cluster drew twice. A cluster is now
written once, when its first glyph arrives.

What is still wrong: the mark itself does not draw. The word reads "عال" where it should read "عالٍ" - the duplicate is
gone, the kasratan with it. The next step is to stop leaving the mark to the codepoint round-trip: shape it, and draw
it at the position rustybuzz gives for it, on top of the letter it belongs to, rather than as a character in the run.

This build also carries what 0.8.239 held, which was cut but never shipped: a disabled row's own control now reads the
way a live one does - value on the row's side, chevron on the other, text through the same table - which is what puts
the subtitle language field, the log level and the interface language field in Arabic and on the right of their rows.

## 0.8.241 - the mark is painted on its letter

The tanween now draws. The cause of the two earlier attempts failing was the same thing twice: the port turned the
shaped run back into a flat string of presentation forms and let epaint draw it one advance at a time, and a haraka
has no advance of its own, so it landed wherever the pen happened to be. rustybuzz had the answer all along - the
mark's glyph and the offset it should be drawn at from the pen after its letter.

So the shaper now hands back two things: the run, without its marks, and a short list of marks - the mark's own
character, the character of the run it sits on, and the offset. The painter draws the run, then paints each mark on
its own, at that letter's own position. When the face carries no mark positioning (DejaVu gives the harakat no
offsets at all) the mark goes in the middle of its letter's advance instead, which is where a mark belongs.

Framed on the same row that showed the defect: "القراءة بصوت عالٍ" now carries its kasratan under the lam, where
before it read "عال" and before that "عاليل". A test pins it: the run holds three letters, the mark comes back with
the kasratan and the lam's index, and no mark is left in the string the painter gets.

## 0.8.242 - the sentences under the disabled rows, in Arabic

The line a disabled row carries - "No Whisper engine: live subtitles are not ported." and the twenty-eight others -
now draws through the same table as every other string, so the reason a control cannot work is written in the same
language as the row it belongs to. The paragraph draw itself goes through the shaper as well, so the Arabic in it
joins and reads in the right order, including a Latin name inside an Arabic sentence ("Whisper" stays where the
sentence puts it).

One thing this build does NOT do, recorded here so it is not mistaken for done: a paragraph still starts at the left
edge of its box. Every other string in the window is anchored on the right, but a paragraph is laid out as one block
by epaint, and the first attempt at right-aligning the block (halign RIGHT on the layout job) drew nothing at all -
the frame came back with the lines missing, which is worse than the wrong edge. It was reverted the same run. The
lines are Arabic now and read correctly; putting them on the right edge needs the block drawn line by line, which is
the next step.

## 0.8.244 - the Subtitles page, finished

The paragraph draw now ends at the right edge, line by line. epaint lays a paragraph out as one block and cannot put
its rows against the right edge (halign RIGHT on the job dropped the lines entirely in 0.8.242), so each line is read
back out of the laid-out block - the shaped characters it is made of - and drawn again with its right edge on the
box's right edge, which is where the row labels above it end. The reason sentence under a disabled row and the
explanation panel behind the info dot both go through it.

The Subtitles page is the first finished one: every row label and section heading in Arabic, the page title, the
selects and sliders on the side a right-to-left reader looks for them, the reason sentences in Arabic on the right
edge, and all eleven explanations behind the info dots in Arabic on the right edge too - including the long one about
character sets, which wraps to two lines and ends flush with the labels.

## One data folder, both builds (stated, not inferred)

yPlayer and yPlayerRTL read and write the same folder: `data_dir()` is `%APPDATA%\yPlayer` on Windows and
`$XDG_DATA_HOME/yPlayer` (else the home directory's data path) elsewhere, and nothing in that path is keyed to the
binary. So these are one set for both builds: `settings.json`, `library.json`, `probe-cache.json`, `channels.json`,
the saved queue, the thumbnail cache, and the extensions folder.

The RTL build forces its language and its direction at compile time (`i18n::rtl()` and the `rtl` feature), not from
settings, so sharing settings cannot switch the normal build to Arabic - it has no Arabic table in it at all. What a
change in one build does carry to the other is the shared state: volume, theme, accent colour, window size and
position, the last page, and the library itself with its folders, names and watched marks.

This is her decision, not a default: asked whether the two builds should share one profile or have one each, she
chose shared - one player in another language, and one library between them. So `data_dir()` stays as it is and
nothing is migrated or copied.
Also in this build: a disabled button now takes the row's control cell, so it no longer runs under the label - in
yPlayerRTL the label is on the same side it was drawn at. That is what put "Sign in" and "Add font file…" back on the
left, in Arabic, clear of their labels.

## 0.8.245 - the Interface page, and a wrapped paragraph that reads top-down

The Interface page is finished: every row label and section heading in Arabic, the page title, the selects, toggles
and sliders on the side a right-to-left reader looks for them, the 22 explanations behind the info dots in Arabic on
the right edge, and the disabled rows' reasons in Arabic.

Two defects found by zooming a frame, both fixed here:

- A wrapped right-to-left paragraph came back with its rows in reverse logical order - the paragraph is reordered as
  a whole before epaint wraps it, so the row at the top was the sentence's last line. `settings_window::wrapped` now
  draws row i at the y of row n-1-i, which puts the first line on top. Seen on the Subtitles page's character-set
  explanation, which wraps to two lines.
- A row whose control is a fixed value (`Kind::Value`) drew that value right-aligned in the right-hand 220 px in both
  builds, so in yPlayerRTL it printed over the mirrored label. It now draws in the left-hand column, left-aligned,
  and goes through `tr()`: "Set by Windows" reads "يُضبط من ويندوز".

Also Arabic now: the "Window at start" select's own values ("As last time", "Maximized", "Normal size") and the
text-field placeholder "e.g. en, nl" ("مثال: en, nl" - the language codes stay Latin, as a code must).

## 0.8.246 - the interface language is a setting, not a build

Her words: "مادام دمجتي الانجليزيه مع العربية، خاصك تفعل خيار تغيير اللغة". She is right, and it is the real fix for a
half-translated screen: Settings → General → Interface language is now a live row, العربية / English, where the
reference has its dead English-only select.

- `i18n::rtl()` was a compile-time constant; it reads a flag now, and the Arabic tables are compiled into every build
  instead of only the `rtl` one. The feature only decides the starting language (`i18n::DEFAULT_LANG`): the yPlayerRTL
  build starts in Arabic, the normal build in English.
- The switch is live, not on restart. Everything that draws asks `rtl()` per frame, so picking a language lays the
  next frame out the other way round: the side list, the rows, the control column, the icons that point, the bars that
  fill. The title bar's name follows too ("yPlayerRTL" in Arabic, "yPlayer" in English).
- The picker's own two options are never translated: a language is written in itself ("العربية", "English").
- The chosen language is saved as `uiLang` and read at startup, before the first frame.

Also in this build: the dead "Start onboarding" button on General reads "ابدأ الجولة التعريفية" - the dead-button
caption goes through `tr()` now, like every other drawn string.

## 0.8.247 - the accent-colour row in Arabic

In the Arabic frame of General the accent row had no label: the box of colour squares stayed at the row's right edge -
which is the label column once the window reads right to left - and covered "لون التمييز" instead of moving. It is
the one row on that page that draws its own control box rather than a select, toggle or slider, so the mirror the
other rows get had not reached it.

Swatches now sit in the row's control column (left in the Arabic layout) and the squares read from the box's leading
edge, so the row is a labelled row in both directions. Found by zooming the Arabic frame, not by reading the code.

## 0.8.248 - the Privacy page

Finished: the page title, both section headings ("السجل", "البيانات"), all eight row labels, the two live toggles, the
three dead "Clear" buttons and the one live action in Arabic on the left, and the page's note - "لا يجمع yPlayer أي
بيانات. كل شيء محفوظ محليًا على هذا الجهاز." - on the right edge as a wrapped paragraph. The three dead rows carry
their reasons in Arabic behind the info dot, and the privacy-policy row keeps the reference's own reason for having
no browser opener.

## 0.8.248 - a letter carrying a mark lost its shape to the mark

The codepoint path asked the face's cmap which character a shaped glyph draws, and took the answer for the letter.
In a cluster of one letter and its mark the shaper returns two glyphs and the mark comes first (advance 0), so the
answer was the mark's codepoint: the letter drew as a mark and vanished. That is how "محليًا" became "محلا" - the
final yaa was replaced by its own fathatan. Any letter carrying a mark in its own cluster could lose its shape the
same way; this was a class of bug, not one word.

The form now comes from the letter and its joining position (src/arabic_forms.rs, from the Unicode database's
decompositions of U+FE70-FEFF, 36 letters x isolated/final/initial/medial), and the cmap is only asked for a
character the table does not carry. Two further faults found by the same dump and fixed with it: U+FEFC (lam with
alef, final) decomposes to two letters and had overwritten the lam's own final form U+FEDE; and in a cluster of
several letters the joining flags were read from the wrong end, so the lam of "كل" took the initial form and drew as
a bare stroke that reads as an extra alef ("كلا شيء").

## 0.8.249 - the Controls page

Finished: the page title, both section headings ("اختصارات لوحة المفاتيح", "الفأرة"), all 48 shortcut labels, the
shortcut note, "إعادة الضبط إلى الافتراضي", the five mouse rows with their values, "سرعة التمرير" and the mouse note,
all in Arabic on the right edge.

Layout, found by framing the page rather than by reading it: ControlsPage.qml anchors each row's Row of key caps and
its Change button to the row's right, and this port drew it there in both directions - in Arabic that is the side the
label sits on, so the Change button and the caps drew under the label. The row's control now sits at its left in
Arabic, the caps after the Change button, and the caps themselves are mirrored with their separators rebuilt, since a
Qt Row reverses under a right-to-left layout and a carried-over separator lands in front of the first cap. Two drawn
words were still English on this page because they never went through the table: the Change button and Reset to
defaults.

## 0.8.250 - the Playback page

Finished: both section headings ("المحرك", "الافتراضيات"), all eleven row labels, the two example placeholders, every
value drawn in the left column (the select readings "افتراضي", "الأفضل المتاح", "إيقاف", "دائمًا", "10 ثوان", the two
toggle states, and the two example fields), the select popup's seven items, and the seven info-panel paragraphs, all in
Arabic on the right edge with the controls mirrored to the left.

Layout: the rows on this page follow the same shape as Controls - the reference anchors the row's control to the right,
so the control is laid out by direction here and sits at the row's left in Arabic. The select popup opens under its
select box, right edges aligned, its check mark on the left, and its items right-aligned. The info panel opens under
the row it belongs to and its Arabic prose is right-aligned inside the same width as the row.

## 0.8.251 - the Playback page's prose, written as Arabic

The page itself (0.8.250) was accepted: rows laid out by direction, controls at the row's left, labels right, the
select popup under its box with the check on the left and its items right-aligned, every value Arabic.

The seven info-panel paragraphs were carried across from the English word by word, and it showed: "الملف على هذا الحاسب
الذي يُشغَّل حتى نهايته" left the file with no verb, and "التراجع" (undo) stood where the reference means repeat. All
seven are rewritten as sentences an Arabic reader would write - same facts, nothing added or dropped - with the meaning
kept to the reference: the file goes to the Recycle Bin or Trash when it plays to its end and leaves the library,
repeat brings it back, streams and links are never touched.

## 0.8.252 - three words in the Playback prose

Held 0.8.251 for two faults in the rewritten paragraphs, both naming rather than style: the prose called this app فيلا,
the reference's own name for its player, where the rest of the app says yPlayer (the buffer and the VLC-options
paragraphs), and "عند الإيقاف" in "Play only the file you choose" reads as playback stopping rather than the setting
being off, so it is now "وعند إيقافه". The same name fault was still in the Video page's black-bars paragraph, not yet
shipped, and is fixed there too. Nothing else changed.

## 0.8.253 - the info dot sits on its own label

Third fault of the same family as 0.8.249's Change button: the row's ⓘ was placed from the width of the row's English
label, which in Arabic is not the width of what is drawn, so on rows whose Arabic is wider or shorter the dot landed
inside the text or away from it while the reader clicked where the label ends. The dot is now measured from the label
as it is drawn (the translated string, clamped to the label's own rect) in both directions, and drawing and hit area
stay the one rect, so what the reader sees is what answers.

## 0.8.254 - the Video page

Finished: the page title ("وضع التشغيل"), both section headings ("اللقطات", "المرشحات"), all nine row labels, every
value (الافتراضي، تلقائي، PNG، إيقاف، تشغيل), the folder row's two buttons, and the six info paragraphs, all Arabic on
the right edge with the controls laid out to the left.

Two faults found by framing the page. The folder row's field, Browse and Open were placed from the row's right edge
while the label is also drawn at the right in Arabic, so the three controls ran under the label and Open disappeared
behind it; the block now starts at the row's left in Arabic, which is the mirror of the reference's own order (field,
Browse, Open, label). And Browse and Open were never in the string table: the words are now تصفح and فتح, and the
button width is measured from the translated word, since a width taken from the English one sizes a button for text it
never draws.

One difference from the reference, logged rather than invented: VideoPage.qml puts a ProLock line over the Filters
section ("Video filters and 360° video are part of Vela Player Pro"). This port has no Pro tier, so the section draws
its rows with the lock line absent rather than claiming a product it does not have.

## 0.8.256 - the Audio page, and written Arabic everywhere

The page: the equalizer's preset names (all nineteen), the eleven band labels, and the note under المؤثرات, in Arabic
with the rows around them mirrored. The frequency axis stays left to right - preamp first, 60 Hz to 16 KHz ascending -
because a frequency scale is read as a scale, not as a sentence; the rows above and below it mirror, the axis does not.

The first band label elided to "مسبق التضخ" in a column too narrow for it, so it is "التضخيم".

The preferred-language field took no typing in the harness, and the cause was the harness, not the field: with no
window manager the X keyboard focus never lands on the window, so no key events reach it at all. Given focus the text
lands and the value is stored (settings.json audioLang "ar"). The field now also takes the keyboard through egui's own
focus when it is clicked, which is what the search box does, so the caret and the keys belong to the same widget.

A standing rule from her, applied here: no Darija in the interface, Modern Standard Arabic only. Seven strings on
pages already shipped read as spoken rather than written and were rewritten: "أريح للعين" to "أكثر راحة للعين", the
title-bar sentence to "يظهر Vela Player في شريط العنوان وشريط المهام فقط", "وهل كانت مكبَّرة" to "وحالة التكبير",
"الكلمات كبيرة" to "الكلمات بحجم كبير", "100% هي سرعة نظامك نفسها" to "100% تعني سرعة نظامك نفسها", the buttons row to
"مقدار الرجوع والتقدّم لأزرار بجانب التشغيل", and "يطابق النافذة مع شكل الفيديو" to "يضبط النافذة على شكل الفيديو".

## 0.8.257 - the program's name, and the shortcut character

Every string that names the program now says yPlayer, in Arabic and in English: "يظهر yPlayer في شريط العنوان وشريط
المهام فقط", "يعيدك إلى مظاهر yPlayer نفسها", and the English info notes that said "Vela loads a link again once a
day", "not in Vela", "Vela finds them in the first seconds", "Vela never plays louder than this", "which one Vela
uses", "About Vela Player", "Left out by Vela", "This extension needs Vela Player {min} or newer", "The extension
adds nothing Vela knows", "Not a Vela Player extension". This is the one place the port deliberately differs from the
reference, which is Vela Player's own program and says so everywhere.

Left as they are, because they are data the reference defines and not prose: the .velaext extension format and its
minVela key, and the User-Agent the subtitle search sends (not drawn anywhere, and changing it changes what a server
sees). The snapshot and recording folders were already yPlayer's own, not the reference's.

Also in this build: KeyFilter::name's last branch. A printable character the key table does not name is now the
character itself, so a key that produces ، or ؛ on an Arabic layout binds and shows as what was typed instead of
capturing nothing.

## 0.8.258 - the Library page, and the extension filter's name

The page: "مجلدات الوسائط" as its title, the empty-state sentence, "إضافة مجلد" and "إعادة الفحص", all Arabic on the
right edge, with the two buttons starting from the right and Rescan to the left of Add folder. A folder row mirrors
too - the folder icon at its right, the path right-aligned inside it, Open and Remove at its left - but this build
could not show a row: the page had no folders to draw, so that part is written and not yet seen.

The extension dialog's file-type filter said "Vela Player extensions" while the extension itself stays .velaext; the
filter's label is drawn in the dialog, so it says "yPlayer extensions" now. My earlier name sweep missed it because I
grepped the string table and the drawing functions but not the arguments of the dialog calls; the sweep now covers
every argument too.

## 0.8.259 - the Network page, and every tip

The page: "مواقع الفيديو", "روابط مواقع الفيديو", "yt-dlp", "تسجيل الدخول بملفات تعريف الارتباط من", "البثوث",
"فتح بث شبكي" and its "فتح…" button, the streams opened before and their note "لم يُفتح أي بث بعد." - all Arabic, and
the three explanations behind the ⓘ in Arabic as the reference writes them. The yt-dlp rows stay disabled as before:
this port has no yt-dlp, and that is the owner's decision, recorded. A row's control cell follows the direction now:
the "فتح…" button had been drawn at the row's right edge, over the label that sits on that side in Arabic. The
stream rows mirror as the reference's do: the link icon and the address start at the row's right, the play button is
on the left, and the address is cut at its far end so the beginning stays readable.

The tips: the reference draws every tip with Tip.qml - its own label, 500ms after the mouse rests, above the button
or under it near the top of the window, 12px on panel3 with a line border, 360 at most. This port had used the
framework's own tooltip, which draws with its own text engine and never reaches the shaper: the first Arabic tip came
out with its letters unjoined and in the wrong order. src/controls/tip.rs draws it now, the way Tip.qml does, and
every icon button and the title bar's folder go through it. The tips themselves go through the translation table,
once, at that one place.

Seen while framing the title bar's tip, not fixed here: the browser window's header draws its location label twice,
one over the other ("الفيديوهاتالفيديوهات"). The browser page has not had its pass yet; it is written down so that pass
starts from it.

## 0.8.260 - every tip really, and the Performance page

The five places that still handed their tip to the framework's own tooltip now draw it through tip.rs: the rail's
icons (beside the icon, Tip.qml's `side`), the transport buttons, the quality pill, the queue's × and the mini
player's picture. The rail's tip was the one drawing Arabic that way, so it was unreadable; the other four were
English literals, and they are in the table now ("إيقاف مؤقت (مسافة)", "السابق (P)", "رجوع %1 ث", "الجودة",
"إزالة من القائمة", "الرجوع إلى المشغّل" and the rest). A tip above the transport row opens upward, as Tip.qml's
does when there is room above; the frame proves it.

The Performance page: "فك ترميز الفيديو", "فك الترميز بالعتاد" with its value, "المكتبة", "إنشاء صور مصغرة", the
graphics-card row as before (Windows only, disabled), and the two explanations in Arabic behind the ⓘ.

Seen and not fixed: an open explanation in Arabic draws one stray word at its top right corner, above the first line
(the Performance frame carries it). The paragraph is laid out by wrapped() in settings_window.rs, which reads each
row back out of the galley and draws it against the right edge; that path is shared by every explanation panel in the
program, and it is the same code that has been drawing them since 0.8.257. It needs a careful look rather than a
quick patch, so it is written down here and taken first next.

## 0.8.261 - the explanation panel's lines

The panel drew its first word alone above the paragraph, on every explanation in the program, since 0.8.257. The
paragraph was shaped and reordered as a whole and handed to epaint to wrap, so the line breaks were decided on the
reversed sentence rather than on the one she reads; each row was then read back out of the galley as a string of
characters already in visual order and drawn again, which shaped it a second time. One row came out wrong.

The break is now decided once, on the sentence itself: wrap_lines() fills a line word by word, measuring each
candidate after shaping, and wrapped() shapes each finished line once and lays it against the edge its direction
reads from. The height a panel reserves comes from the same list of lines (wrapped_h), so the panel and its text
cannot disagree about how many lines there are - they had been computed by two different wrapping decisions.

Second fault found while framing the fix, and fixed with it: the label was centred in the row's whole height, the open
panel included, so a label sat on the panel's top edge with its bottom half cut away. It is centred in the row's own
content height now (row_content_h), which is also what the panel's own offset uses.

What the frames show, on three pages: Interface's "إظهار اسم الملف في شريط العنوان", Performance's hardware decoding
and Network's yt-dlp. No panel starts with an orphaned word. Performance's panel ends with a one-word last line
("الرسوميات."), which is where the width runs out for that sentence - a word wrapper, QML's Text included, breaks
there; it is not the orphan, and it is left as it falls.

## 0.8.262 - the Recording page

The page's own words: the note under the rows ("اضغط R (أو Shift+R) أثناء التشغيل للتسجيل.") and the line behind the ⓘ
on the dead row, which in the reference is the reason the switch does nothing ("المرجع يعلن recAudio ولا يقرأه في أي
موضع، لذا لا يغيّر المفتاح شيئًا هناك ولا هنا.").

Three faults the page showed, all of them in the shared row machinery rather than on this page alone:

1. FolderRow.qml is a Row of field, Browse, Open, anchored to the row's right; Qt mirrors that Row under an RTL
   locale, so the field stands nearest the label and the two buttons run leftwards from it. Drawn unmirrored, the two
   buttons sat between the label and its own path. The field's read-only text now takes the field's own side as Qt
   aligns it under the same direction.
2. A dead row's reason is drawn behind the ⓘ, but the page's height was planned from the written explanations only, so
   a dead row reserved nothing for its panel and the panel opened over the row below it - on this page, over the note.
   plan() now takes the same fallback draw_row does. The click also asks for the frame the new height needs; without it
   the panel drew once at the old height and the window went idle.
3. The ⓘ was centred in the row's whole rect, panel included, so once its panel opened the dot fell inside the panel
   and the panel was drawn over it. It sits in the row's own content height now.

Left alone, as the reference has them: the switch stays dead (`recAudio` is declared and read nowhere in the
reference) and the folder falls back to the recordings folder.

## 0.8.263 - a control is centred in its row, not in its panel

0.8.262 fixed the label and the ⓘ and left the control behind: toggle() is handed the row's whole rect and centres on
its middle, so on a row whose explanation is open the switch moved down onto the panel's top edge and the panel painted
over it - the switch disappeared. Every row whose control is a switch had it, live or dead, on every page. The control
is handed the row's own content height now (row_content_h), the same height the label and the dot use.

The Add-ons page's Arabic is written and its table entries are in src/i18n.rs, but the page is switched off from it
(i18n::ADDONS_PORTED): its cards still lay their description under the button once the side row moves to the card's
left, so it opens exactly as it did before. One constant turns the page's translation and its direction back on when
the column is fixed.

## 0.8.264 - the Add-ons page

The page's words: its two section headings, the empty state, the two ghost buttons, the catalog's Install / Update /
Installed / Installing… / Loading… / Try again, the type names on every card, the note at the foot, and the line this
port adds to a card whose type it has no consumer for. ADDONS_PORTED is true now, so the page draws in Arabic and
right to left.

The card column is the fault that held 0.8.263: the description and the type line were laid out across the whole card,
which was right while the side row stood at the card's right, and wrong the moment mirroring put the switch and the
trash at its left - the text ran under them. The column now starts where the side row ends (switch, trash and the
card's own 12px in from the left for an installed card; the button and 12px for a catalog one) and keeps its right edge
at the card's 12px, and the height the card reserves comes from that same width, so the card and its text agree.

Mirrored with the rest: the headings and the card text at the page's right, the side row and the Install button at the
card's left, the two ghost buttons swapped (Find more extensions at the right edge, Install from file… to its left),
the note and the description right-aligned.

The reference's own behaviour is unchanged: the catalog is fetched on open, a card's button says Install, Update or
Installed by version, and the dead-by-reference rows of the other pages stay dead.

## 0.8.265 - the About page

- AboutPage.qml ported element by element into `ABOUT` (settings_window.rs) and `draw_about_head`:
  - `.about-head`: the app's own icon at 64 (`assets/icon/icon-64.png`, the frames she drew, through the icon
    cache), then the name and the version line in a column centred on it. The icon was missing from the port
    before this version; it is drawn in both builds, and in the right-to-left build the head starts at the
    page's right, the icon at the right edge and the name and version line right-aligned to its left.
  - The version line is `Version %1 · platform · Qt %2 · libVLC %3` in the reference. This port is not Qt, so
    the token is `Rust` (recorded in 0.8.4); the platform comes from the build and libVLC's version from the
    library itself, never a typed constant.
  - `.about-note` (the libVLC / VideoLAN paragraph), the three sections Updates, Credits and Links, the
    Credits values (Design, Code with `MIT license`, MIDI, Built with) and the closing Note (the VLC
    trademark) all draw as the reference has them. The note wraps through `wrapped()`, so the right-to-left
    build wraps it on the sentence and shapes it once per line.
  - `qsTr` strings added to src/i18n.rs: the libVLC note, the trademark note, the updater reason
    ("No updater: this port is built and shipped by hand."), "MIT license" inside the © line, and the
    version line as a template. The rows the page shares with other pages (Updates, Credits, Links, Design,
    Code, MIDI, Built with, Check for updates automatically, Check for updates, What's new, Watch the video,
    Figma file, Website, Report a problem, About) were already in the table.
  - Left as the reference has them: the update status line under Updates (empty, since this port has no
    updater - its reason is drawn on the dead rows), the Credits and Links LinkButtons opening the
    reference's own addresses, and the reference's elided value column (the value is anchored at the row's
    far edge, so in the right-to-left build it sits at the row's left edge and elides at the right, the
    mirror of the Latin build).

### 0.8.266 - the About head scrolls with the page

- AboutPage.qml is one Column inside the page's Flickable, so its head scrolls with its rows. The port drew the
  head pinned at the page's top and the rows scrolled up over it: at the bottom of the page the التحديثات heading
  crossed the app icon. The head now takes the same scroll offset as the rows (`body.top() - st.scroll`), so it
  goes up and out with them and the two never draw across each other.
- Credits → Code: the value is `رخصة MIT · © 2026 Stan Otermans` in Arabic, the license first, so the row's
  elision at the far edge cannot cut the license's name.

### 0.8.267 - the head is an offset, and the dot measures what is drawn

- About: the rows' area was a fixed inset 86px down the page, so the plan's own culling (`y + h > area.top()`)
  dropped any row that had scrolled above that line, and the page opened a gap under the title bar with a
  separator floating in it. `draw_plan` now takes the inset as an offset that scrolls with the rows and the
  height the scrollbar measures, so the About page draws its rows into `body` (the same clip every other page
  uses), the first row still lands 86px down at rest, and content leaves through the page's top edge.
- The ⓘ dot's distance from its label is now measured on the string that is drawn. `layout_no_wrap` was
  handed the raw translated label while `t_elided` drew the shaped one; the unshaped Arabic measures wider,
  so the dot drifted left in proportion to the label (94px on one row, 8 on another, the same on every page
  that has an explanation). Both now go through `shape()`, so the dot sits the same 8px from every label.

## 0.8.268 - the dialogs: Media information, Chapters and bookmarks

- dialogs/MediaInfo.qml: the title, the seven row labels, the value column and the Close button are drawn from
  the table; in yPlayerRTL the head puts the title at its right and the close button at its left, each row puts
  its label at the row's right with the value starting at the row's left, and the foot's single button moves to
  the foot's left. The values are not translated (a path, a size, a codec list).
- dialogs/Bookmarks.qml: the title, the section headings, the empty states, the Chapter %1 fallback, the Add
  button, the Name placeholder and the closing note are drawn from the table; the note and the empty bookmarks
  line wrap through the page's own wrapper so their lines end at the right. Each row mirrors: the time button at
  the column's right edge, the chapter's name, the name field and the remove button running leftwards from it.
- Not reachable in this build, and not changed here: the port's menu draws no submenus, so the reference's
  Playback submenu - which carries "Chapters and bookmarks…" - is missing, and the shortcut table maps Ctrl+B to
  opening the list where the reference has it adding a bookmark (keys.rs). The dialog is ported and drawn, but
  no route opens it yet; wiring the menu's submenus and the shortcut table is its own slice.

## 0.8.269 - the player's menus

- The player menu (Main.qml playerMenu(), menu.rs player_items) draws its rows through the table now, so every
  label and every submenu label is Arabic; the panel itself was already mirrored - it opens with its other edge
  at the pointer, the label at the row's right, the shortcut at its left, the icon at its right, the check in
  place of the icon and the chevron at its left, and a submenu opens to the left of its row. A caption
  (ContextMenu.qml's header, `qsTr(header).toUpperCase()`) is drawn as the table has it in yPlayerRTL, since an
  Arabic caption has no upper case.
- Translated: the player's own rows (تشغيل، إيقاف مؤقت، إيقاف، السابق، التالي، تسجيل، إخفاء الواجهة), the seven
  submenus' rows and headers, and the four submenu titles. The dynamic rows that carry a number - "{} s
  forward", "{} s back" - go through the table as templates now.
- Entry points that were missing are reachable: the Playback submenu carries "الفصول والعلامات المرجعية…", which
  opens dialogs/Bookmarks.qml (the reference's own route: `{ label: qsTr("Chapters and bookmarks…"), kbd:
  "Ctrl + Shift + B", action: () => bookmarksPanel() }`).
- keys.rs already matched the reference - `Ctrl+b` adds a bookmark at the current place, `Ctrl+B` (the capital
  is the shift, as keys.rs documents) opens the list - and it was not changed. The earlier report's claim that
  the table had them the wrong way round was wrong: it was read off the displayed labels, not the binding.
- Not translated yet, and logged: the title-bar menu (Main.qml titleMenu) and the library's own menus
  (playlist, selection, browser) are separate item lists and keep their English labels for now.

## 0.8.270 - the dialogs: Keyboard shortcuts

- dialogs/Shortcuts.qml: the title, the Close button and every row's label are drawn from the table, and the
  dialog mirrors in yPlayerRTL - the title at the head's right with the close button at its left, the Close
  button at the foot's left, the grid's first column at the body's right (the reference's Grid runs its columns
  left to right), each item's label at its right with the caps at its left, and the caps of one action read in
  order so the first cap is the rightmost of its group.
- The rows are the reference's own: `pb.actions` with `keysFor` in Playback.qml's order, then its `fixed` list.
  New table entries: Open files, Open folder, Open network stream, Settings, Jump to 0–90%, the Library row and
  Faster.
- The dialog is opened from the title-bar menu (اختصارات لوحة المفاتيح); F1 does not open it in this port, and
  that binding is the reference's own (`["shortcuts", …]` in Playback.qml:416 is Ctrl+B's neighbour, F1 comes
  from Main.qml's titleMenu), so it is logged here rather than changed.

### 0.8.271 - the Shortcuts dialog: two caps

- The sync row read `Shift + SHIFT + G`. Playback.qml:405 writes `["subSync", "Sync subtitles automatically", ["G"], …]`
  - the capital letter is the shift, which is how this table writes every shifted key - so `Shift+G` in keys.rs was
  a slip and is now `G`, and the row draws `SHIFT` once with `G`.
- The play/pause cap (KeyCaps.qml `names.MediaPlayPause: "⏯"`, drawn there in DejaVu Sans because Qt would take
  the colour emoji font) came out as an empty box: this port's font has ⏭ ⏮ ⏹ but not U+23EF. That one cap is
  drawn from the icon set instead - the same play and pause marks the menu uses - so it reads on every platform.
- Logged, not changed: this port carries two actions the reference's list does not have, `subDelayDown` and
  `subDelayUp` ("Delay -0.1 s" / "Delay +0.1 s"), wired in main_window.rs and rebindable from Settings. Their
  default keys are the capitals G and H, so G is claimed twice - by them and by `subSync` - and both rows draw
  SHIFT + G. The reference's own delay keys are `subMinus` "g" and `subPlus` "h" (and its audio delay is
  `audioEarlier` "j" / `audioLater` "J"). Which keys these two should hold, or whether they should exist at all,
  is her call.

### 0.8.272 - the reference's own delay keys
- `subMinus` / `subPlus` now carry the subtitle-delay effect with the reference's own step: Subtitles.qml:128 `nudge(d)` -> `delay = +(delay + d).toFixed(2)`, so +/-0.10 s per press, with the reference's own OSD text "Subtitle delay %1 s". Until now both actions were listed in keys.rs with no handler at all.
- `subDelayDown` / `subDelayUp` (this port's own invention) removed from keys.rs and from the Settings shortcut list. The SHIFT+G collision is gone: the sync row is the only holder of G, the delay rows hold H and G alone.
- Title-bar menu and library-menu labels now go through `i18n::tr` like the rest of the interface (13 new entries: About yPlayer {}, {} selected, Always play .{ext}..., Add {} items..., Remove {} items..., Compress or convert..., Hide sidebar, Live (Whisper), Mark as watched, Move to the Trash, Settings..., Timing).

### 0.8.273 - the menu is as wide as the drawn row
- `menu::natural_width` measured the source label and the menu then drew `i18n::tr(label)`, so every Arabic row was wider than the panel it sat in and was cut at the key's edge ("اختصارات لوحة المفاتي…", "Player 0.8.272 حول"). It now measures the drawn string, header rows included, which is the rule the rest of the interface already follows.

### 0.8.274 - two Arabic strings, two reference facts recorded
- The card menu's Select row hint reads "Ctrl + نقرة". Key names stay Latin (Ctrl, Shift, F1); the mouse word is Arabic, where Main.qml:227 has the English "Ctrl + click".
- The per-extension FFmpeg row isolates the extension with a left-to-right mark, so it draws as "شغّل ملفات .mp4 دائمًا بواسطة FFmpeg" with the dot on the file type instead of trailing it (Main.qml:226 and Engine.qml:99 setByFfmpeg()).
- Two reference facts are now recorded in the code where the rows are built, so a later pass does not "correct" either: Main.qml:1216 gives "Set point B" no kbd while Main.qml:1215 gives "Set point A" `kbd: "A"` (menu.rs), and Playback.qml:415 binds abRepeat to lowercase "a" while Main.qml:1215 draws the hint as "A" (keys.rs).

### 0.8.275 - the library panel moves left, and the count speaks Arabic
- yPlayerRTL: the library panel (SidePanel.qml - the page title, the count, the folders and playlists) docks on the LEFT edge, with the grid between it and the rail, instead of sitting beside the rail on the right. Its header mirrors as a row: the back control at the panel's right edge, the three dots at its left, and the sort control and the count mirroring with them. The doubled page title was the panel's own title and the content area's crumb, the same page name, sitting in rects that touched; with the panel on the other side of the window they are separated, which is how the reference keeps them.
- The panel's back control draws the same glyph the content bar's back control draws in Arabic, so the two point the same way; the panel's rows start from their right edge (icon at the right of the label, both 10 in), for folders, playlists and action rows alike, and the action rows' names go through i18n.
- The item count is Arabic through one helper, `i18n::count_label`: عنصر واحد for one, عنصران for two, the plural عناصر from three up, the digit kept Latin and a leading RLM so it stays on the right of the word. The header, the side panel, the selection label and the folder cards all use it, so the app has one counter and not four.
- The scrollbar moves to the left edge of whatever it scrolls, in every surface, from the one function all of them share (`scrollbar::draw`): the grid, the side panel, the settings window's lists, the queue panel, the quick panel, the dialogs and the channels view.
- Parenthesised Latin inside an Arabic string is isolated (LRI/PDI) in 28 entries, so a tooltip like كتم (M) keeps its brackets where they belong instead of mirroring them around the Latin key.

### 0.8.276 - the seek bar mirrors as one thing
- The played part of the timeline grew from the track's left edge while the handle was placed by `bar_x`, which
  mirrors in Arabic: with playback at 89% the handle sat at 11%, the two halves of one position disagreeing. The fill
  now grows from the right edge in RTL, the unfilled track stays to its left, and the handle rides the fill's end.
  The waveform bars were already mirrored, so they agree with both.

### 0.8.277 - the speaker faces left
- The mute and volume glyphs join the directional list, so in Arabic the speaker's body sits on the right and its
  waves open to the left. Her call; the reference has no mirrored layout at all (ControlBar.qml carries no
  LayoutMirroring), so its own speaker keeps its side and this one follows her.
- Nothing else in that row moved: the reference has ONE speaker, the mute button (ControlBar.qml:104), which sits
  before the volume bar, and the button after the bar is the Audio button with the reference's own equalizer path
  (Icons.js "ln" and "n" are the same five bars), which at 16px can be mistaken for a second speaker. The row keeps
  the reference's order and the equalizer keeps the reference's shape.
- The seek bar's fraction is correct and was never wrong: an instrumented run prints now=6.150 length=20.000
  fraction=0.3075 and the fill measures 185 of 600 px on the drawn track. The frame I read as a mismatch had the
  length 00:00:20, which I had read as 00:00:02.

### 0.8.278 - the playlists panel speaks Arabic
- "Create playlist" and "Import playlist…" go through the table at every site that draws them: the side panel's two
  action rows, the two cards of the page body, and the title of the native dialog the import opens. The row widths are
  measured from the drawn (translated) string, so the Arabic row is as wide as its own words.

### 0.8.279 - an empty playlist says so
- `i18n::count_label(0)` returned an empty string, so a folder or a playlist with nothing in it drew an empty dark chip.
  Card.qml:68 has no special case for nothing: it draws "0 items" like any other plural. The chip now reads 0 عناصر.


### 0.8.280 - the page title stops at the seam

Browser.qml's breadcrumb is given the gap the toolbar's right cluster leaves it. In RTL that cluster grows
from the bar's LEFT edge and the nav buttons sit at the bar's right edge, so the stop taken from the trailing
row's cursor (`right_edge`) landed 60px outside the bar: the content bar's page title was drawn over the
panel's own title at the top right - "الفيديوهات" twice, on top of itself. The RTL stop is now the mirror of
the LTR one, measured from the cluster's own width, and clamped to the bar it belongs to. Reference unchanged:
`layout::Row` still hands the title the room the buttons leave.

### 0.8.281 - the three repository links on About are disabled

Her decision: About keeps its three Links rows - GitHub, Website, Report a problem - with their labels and their
place, but they are disabled: drawn with the port's own disabled treatment, no hover, no click, and `open_url`
stays None for them. AboutPage.qml:70-74 has them live; the video and the Figma design links are not repository
links and stay live. Her reason: the project's own repository does not exist yet.

### probe-cache.json does not store a failed probe

Checked, because a negative entry would have survived ffmpeg arriving later and left the durations at 0:00.
`apply_probe` (library.rs:983) returns before touching the cache when `Info::is_empty()` - a probe that produced
no output, which is what an absent ffmpeg gives - so nothing is written for it. Tested: a library probed with
ffmpeg unreachable writes `{}`, and the same library probed again with ffmpeg present fills in duration, size,
codec and thumbnail. Successful entries are keyed `v4:<size>:<mtime>` and reused only while that key matches.

### 0.8.282 - the Credits values read in full

AboutPage.qml writes each Credits value against the far edge of its control column. The RTL build gave that column
a fixed 220 and the copyright row came out "رخصة MIT · © 2026 Stan Oter…", the MIT notice cutting the holder's
name. The column now takes the width its own string measures, capped so the row's label keeps its share; the
copyright, MIDI and Built with rows all read to the end. Rows that already fitted are unchanged.

### 0.8.283 - four of her faults in one build

- The Quickpanel's scrollbar sits hard against the panel's own left edge, no inset: it is drawn against the panel's
  rect instead of the body's 18px inset, and the shared page renderer no longer draws a second bar 18px inside it.
- The control bar's tips are held above the row they belong to (IconButton::tip_floor), so «كتم (M)» can no longer
  land on the volume slider at any window size.
- «Open advanced settings» in the Quickpanel's foot goes through the table: «فتح الإعدادات المتقدمة».
- A submenu opens BESIDE its parent menu, on the reading side (left in Arabic, right in English). The old line put it
  to the parent's right and only fell back on overflow, which in RTL drew it on top of the parent's own rows.

### 0.8.284 - the submenu's other side, and the tip with media playing

- A submenu now opens beside the parent on the reading side (left in Arabic), and takes the parent's right side only
  when the left has no room - an RTL parent already against the window's left edge used to push the submenu back
  over itself. Same rule the other way round in English.
- The control bar's tip was re-checked with a video playing at 1203x800: it sits entirely above the bar, so it clears
  the filled seek bar as well as the volume slider.
- Measured, then proven: the open path works (on_sub=Some(7), open_sub=Some(7), the submenu drawn at [340..742] for a
  parent at [750..1000]). The earlier "no submenu" reading was mine: the panel was outside the crop I looked at. With
  a 402-wide submenu and a parent at x 350 there is no room on the left, so the fallback puts it on the parent's right;
  with the parent at x 750 it opens on the left, beside the hovered row, 8px away, no overlap.
- A submenu taller than the window is pulled up to the top edge (y=6) - ContextMenu.qml's own rule, not a new one.
- Known mismatch, kept as the reference has it: the chevron always points the reading direction (left in Arabic) even
  when the no-room fallback opens the submenu on the other side.

### 0.8.286 - Show in folder, and the arrows in Arabic

- **Show in folder did nothing** («إظهار في المجلد ، لا تعمل»): `explorer.exe` was handed one argument,
  `/select,C:\Users\X Y\a.mp4`. Rust quotes any argument that holds a space, so Explorer received
  `"/select,C:\Users\X Y\a.mp4"` and read the leading quote as the path - no switch, no target, no window. The call
  now builds the argument by hand with `raw_arg`: `/select,"<native>"` for a file and `"<native>"` for a folder, and
  writes one line to the log, `library: reveal spawn explorer.exe <arg> (exists=<bool>)`, so the next report has
  something to read.
- **A file that moved or was deleted** still opens the place it used to be in: `reveal_target()` walks up from the
  path to the deepest folder that still exists (library.cpp passes `QFileInfo(path).absolutePath()`, which is a
  parent folder that may itself be gone).
- **A stream has no folder**: Main.qml:222-223 writes the row as `!it.remote ? {...} : null`, so it is *left out* for
  a remote source, not greyed - and Main.qml:224 gates «Compress or convert…» the same way. Both rows are now left
  out for a remote source, and `reveal()` itself returns early with a log line if a stale caller reaches it.
- **The horizontal arrows run with the text in Arabic** (her instruction, 23 December 2026: «الأسهم في الكيبورد، يجب
  عكس عملهما»): in the RTL build the physical Left arrow is `seekFwd` and the physical Right arrow is `seekBack`, at
  every step - plain, Shift, Ctrl, Alt. `keys::arrow_swap` is applied where a key arrives (`name_of`) and where a key
  is drawn (`cap_name` in the shortcuts dialog and in Settings → Controls, and the jump rows' glyphs), so a row can
  never advertise a key that does something else. Vertical arrows are untouched, and the caret in a text field
  (text_model.rs) is untouched: a caret moves the way the text runs.
- **The two characters swap as well** (her decision, 23 December 2026: «بدلهم»): `>` is Previous and `<` is Next in
  the RTL build, the same mirroring as the arrows - the character that points left moves forward. The glyphs follow:
  «التالي» shows `<` and «السابق» shows `>`. Everything else about the ten bindings stays as the reference has it.
- Log, from the RTL build, pressing the physical keys in order Left, Right, Shift+Left, Shift+Right, Ctrl+Left,
  Ctrl+Right, Alt+Left, Alt+Right, Shift+. , Shift+,:
  `key ArrowRight -> seekFwd`, `key ArrowLeft -> seekBack`, `key Shift+ArrowRight -> seekFwdShort`,
  `key Shift+ArrowLeft -> seekBackShort`, `key Ctrl+ArrowRight -> seekFwdMin`, `key Ctrl+ArrowLeft -> seekBackMin`,
  `key Alt+ArrowRight -> seekFwd5Min`, `key Alt+ArrowLeft -> seekBack5Min`, `key < -> prev`, `key > -> next`.

### 0.8.287 - the cat in all three places

- MiniPlayer.qml:27 and SeekBar.qml:169 draw the same pixel cat the player view already had: the mini player's
  picture area shows it where the `ph_video` / `ph_audio` icons used to stand (visible when there is no video frame
  and no album art, 26 % of the area's width, centred), and the seek bar's preview box shows it on the stage while the
  preview frame is not ready (42 % of the box's height wide, its bottom on the floor at 68 % of the box's height).
  `PixelCat::show` now takes the call site (`Spot::PlayerPanel`, `MiniCanvas`, `PreviewBox`) and derives the size and
  place from it, so each of the reference's three formulas lives in one place.
- The two new cats are not clickable, exactly as the reference has them: only the player view's cat has a MouseArea.
- The «Meow!» bubble goes through the table in the RTL build («مياو!») and is shaped before it is laid out.
- **Not done, waiting on her word: the meow's sound.** The reference plays `assets/meow.wav` through Qt's SoundEffect
  at `min(1, volume) × 0.5`, silent when muted. This port's only audio path is the libVLC player that plays the video,
  so a faithful sound needs a second libVLC instance; that is her decision, not mine, and until she makes it the trick
  runs silent and the log says `cat: trick meow`.

### 0.8.288 - the hand everywhere, and the doc pass

- **The cursor was a hand everywhere** (her report, 23 December 2026: on buttons, on the window's resize edges, over
  the video). `title_bar()` asked for `PointingHand` whenever the player was open - `if self.in_player`, while the
  hover test it had just computed (`hot`) was never used for the cursor. Because the title bar is drawn after the
  window's resize edges (MainWindow::update draws the edges at the end of its own body, the title bar inside the UI
  closure), that one line won the frame: the hand over the whole window, and never a resize cursor on an edge. It is
  now `if hot`, so the crumb that is actually under the pointer keeps its hand and everything else gets its own
  cursor back. The other `set_cursor_icon` calls were checked: the resize edges (inside `edge_at`), the full-screen
  hide (`CursorIcon::None`, inside its own condition) and the mini player's picture (`hovered()`) are all conditional.
- **The cursor is now readable in the log**: `cursor: <name>` is written when the icon the pointer was asked to be
  changes, and once after any key press - the pointer can be held still on the video, on an edge or on a button and
  the icon read out with a key instead of a screenshot, since a screenshot carries no cursor.

### 0.8.289 - the machine stays awake while it plays, and the cat goes

- **The screen turned off while a video played** (her report, 23 December 2026). This was not a new feature to invent:
  the reference has the call and the port had never carried it. `System::keepAwake(int level)` (system.cpp:508-517)
  sets `ES_CONTINUOUS | (level >= 1 ? ES_SYSTEM_REQUIRED : 0) | (level >= 2 ? ES_DISPLAY_REQUIRED : 0)` and returns
  at once when the level has not changed (`if (level == m_awake) return;`), and Main.qml:1335-1337 computes the level:
  `player.playing ? (current && current.type === "audio" ? 1 : 2) : 0` - 2 for a video (the screen stays on too),
  1 for a song (the machine stays awake, the screen may sleep), 0 when nothing plays. `src/keep_awake.rs` is that
  function, with the same three levels, the same guard and the same place in the frame; it is called from
  `MainWindow::update` on the UI thread, and released from `eframe::App::on_exit` when the window closes. One log line
  each way: `keepAwake: level <n> (0x<flags>) …`.
- **The cat is gone** (her decision, 23 December 2026: «حيد القطة»). It no longer draws in the player panel, the mini
  player or the seek bar's preview box; each of the three is back to what it drew before it - the panel's empty stage
  with its floor, the mini player's `ph_video` / `ph_audio` placeholder, and the preview box's empty black frame. No
  trick, no bubble, no meow. `src/ui/pixel_cat.rs` stays in the tree, dormant and marked `#[allow(dead_code)]`, so
  bringing it back is one call per place and nothing has to be rebuilt from `PixelCat.qml`.

### 0.8.290 - the settings search in Arabic

- `SettingsSearch.qml`'s `match(label)` is `qsTr(label).toLowerCase().indexOf(q) >= 0`: the search looks at the label
  the row draws. This port's `plan()` filtered on the English label in the table, so in the RTL build a row reading
  «الترجمة» was not found by typing «الترجمة» - the search answered "Nothing found." while the row sat one page away.
  The filter is now `crate::i18n::tr(row.label)`, which is the drawn label in both languages (in English `tr` returns
  the same string, so nothing changes there).

### 0.8.290 (continued) - the measurement aid

- `YPLAYER_FPS=1` adds one line a second to the log: how many frames the UI drew, what one `update()` cost, and how
  many pictures libVLC delivered in the same time. It is off unless the variable is set; it exists so a CPU report
  can be answered with numbers instead of a theory, the same way `cursor:` answers a cursor report.

### 0.8.291 - the picture path, moved off the thread that draws

- **The swizzle left the UI thread.** `Frame` used to carry libVLC's raw BGRA bytes; the UI thread cloned them and ran
  a per-pixel BGRA->RGB loop into a fresh `Vec<Color32>` for every frame, then uploaded. Now `display()` (libVLC's own
  callback thread) converts into a buffer that is kept and reused - resized only when the dimensions change - and the
  UI thread only builds the `ColorImage` from those pixels and uploads them. Measured on this box, 1280x720 @ 30 fps:
  `update()` **7.06 ms -> 1.41 ms** per drawn frame, drawn frames **10.1/s -> 31.8/s** (the video now keeps up with its
  own 30 fps; before, two of every three pictures were never drawn).
- **The raw buffer is no longer copied** on the normal path: `frame()` clones only the converted pixels, and copies
  libVLC's bytes only while the bars are being sampled (`crop_on`), which is the one thing that needs them.
- **The repaint follows the pictures.** `if self.in_player { ctx.request_repaint() }` drew 50 times a second for a
  25 fps video; the vmem callback now asks for one repaint per delivered picture (`Shared::ctx`, attached once a frame
  from `MainWindow::update`), and the 60 ms floor is kept only while nothing is arriving, so a paused player still
  moves its clock. At 720p the drawn rate is now the video's own rate (31.8/s for 30 fps).

## 0.8.347 - the quick settings panel closes on a press outside it

- Main.qml:1303-1310 is a passive `PointHandler`: it closes the panel and lets the press through. egui has no
  passive handler to copy, so `main_window.rs` reads `pointer.any_pressed()` and the pointer's position without
  allocating an interactive area - reading input claims nothing, which is the same effect the PointHandler has.
- The "its own buttons" strip is mirrored with the bar. The reference tests `point.position.x > win.width - 200`
  because its control bar carries its buttons at the right end; an Arabic window mirrors the bar, so that same
  cluster stands at the left end and the strip is the left 200px. This is the one coordinate in the rule that is
  deliberately not copied as-is, and the reason is the same as everywhere else in a reference with no
  right-to-left mode: its right is where its own buttons are, and in yPlayerRTL that is the left.
- `skipClick` is kept exactly as PlayerView.qml:264 has it: set on the press, cleared only by the click it
  swallows (`if (skipClick) { skipClick = false; return; }`). A press released off the picture therefore leaves the
  flag set and swallows the next click on the picture. That is the reference's own behaviour, not a defect of this
  port, so it is kept and recorded here rather than fixed.
- `win.dialogs === 0` becomes the port's in-window dialogs: the ask, the dialog box and the new-playlist dialog.
  The settings window is a window of its own and does not count, as it does not in the reference.

## 0.8.348 - the menus take the keyboard

- ~~The keys are the reference's own, not mirrored.~~ Superseded on 25 December 2026: see 0.8.349 below.
- The keys are handed to `menu::keys()` while a menu is open instead of reaching `keys::action_for`. In the reference
  the menu is a Popup holding the focus, so the player's bindings never see them; egui has no focus chain to borrow,
  so the port says the same thing by handing those seven keys over first.
- Two things of ContextMenu.qml are still not drawn, and are logged here rather than approximated: the 90ms opacity
  fade as a menu opens (`enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 90 } }`),
  because egui draws the panel at once and a fade would have to be timed against frames; and MenuItem.qml's #174 tip,
  which shows the whole name on hover (500ms) when a long label has been cut. The port cuts the label and shows no tip,
  so a long file name in a menu is only partly readable there. Both are the reference's own drawing, so neither is
  replaced with something similar.

## 0.8.349 - the menu keys follow the language, by her decision

- A deliberate divergence from ContextMenu.qml:65-74, not a defect of this port. Her words, 25 December 2026:
  «قلب مع جهة اللغة». ContextMenu.qml opens a submenu to the right and gives Right the key that enters it and Left
  the key that comes back out. An Arabic window draws that submenu on the left, so in Arabic Left enters it and Right
  comes back out, and the English interface keeps the reference's own keys. Down and Up are untouched: the rows of a
  menu run the same way in both.
- The rule is applied where a horizontal key moves between surfaces, and nowhere else. A search of the tree finds no
  other pane, panel or page that a horizontal key moves between: the only other Left and Right in the port are the
  text caret in `text_model.rs`, which follows the text's own direction inside one field and is not a move between
  surfaces, and the seek bindings in `keys.rs`, which are listed for her rather than changed (below).
- The seek keys are not an open question and were not touched: `keys.rs arrow_swap` already exchanges the horizontal
  arrows at every step in Arabic, by her decision of 23 December 2026 («بدلهم»), applied both to the key that arrives
  and to the key a menu row shows - which is why the Arabic menu prints ← beside «10 ث للأمام». The menu was the one
  place that read the raw keys and decided for itself; it now asks `arrow_swap` like everything else, so the two
  cannot disagree.

## Security fixes from her audit of 2026-12-23 (deviations from the reference, kept deliberately)

The reference loads libVLC by bare name and would have the same hazards; these are her findings and her fixes, so
they stay in the port even where the reference does it the other way. Each entry names the finding it closes.

- **The two loaders (her finding 1 and 2).** libVLC is now found only in folders we name - `YPLAYER_VLC`, the exe's
  own folder, `vlc/`, `lib/`, `vlc/lib/`, and the installers' own paths (`%ProgramFiles%\VideoLAN\VLC`,
  `%ProgramFiles(x86)%\VideoLAN\VLC`, `/Applications/VLC.app/Contents/MacOS/lib`, the usual `/usr/lib*` and
  `/usr/local/lib*` on Linux) - and loaded by its **absolute path**. The bare-name fallback is deleted, not guarded:
  `libvlc.dll` loaded by name goes through the Windows search order, which starts in the current directory, and the
  current directory is wherever she opened the video from. `libvlccore` is loaded from the same folder as libVLC, by
  absolute path, before libVLC on Windows with the DLL's own folder searched (as the reference's `main.cpp` does).
  If neither is where we expect it, the player says so and does not start; it does not search.
- **A logo address is http(s) or nothing (her finding 3).** The reference hands `tvg-logo` to QML's `Image`, which will
  happily open `file://` and, on Windows, a UNC path - and a UNC path makes Windows authenticate to whatever server it
  names. `logos::load` now fetches http and https only and refuses everything else before it reaches the filesystem.
  The channel list was already gated (`channels.rs` `is_web`), so nothing reachable changed; the guard is now also at
  the point of use.
- **The extension install reads through a cap (her finding 4, first half).** `read_to_end` trusted the archive's own
  declared size; it now reads through `take(MAX_FILE + 1)` and refuses the extension if the real bytes exceed the cap.
- **The channel list's entries follow where the list came from (her finding 3, second half).** A list fetched from an
  address may not hand Windows a path: `file:`, `\\server\x` and `//server/x` entries are dropped by `parse_from`,
  which the fetch paths call with `remote = true`. A list opened from a file on this machine is parsed as before, so a
  share the user put there himself still plays. The extensions index gets the same rule: an index fetched over the
  network may only download over https; an index read from a local file keeps the reference's rule.
- **The extension install does not trust a declared size (her finding 4, second half).** `read_to_end` became
  `take(MAX_FILE + 1)` and a real length over the cap refuses the extension. An index entry with no checksum is
  still installed - the add-ons index publishes none - but the catalog row says so before the button is pressed and
  the log names the entry, so the absence is visible rather than silent.
- **The log redacts at the point of writing (her finding 5).** `log::redact` runs inside `log::line`, so every line
  passes through it: the user and password inside a URL, the value of a query parameter that names a secret, a JWT
  and anything after `Bearer `. Four tests cover it, including an Arabic line that must come out byte-for-byte.
- **The three leaks (her list).** The FFmpeg stream's arguments are freed in `stop()`, which is where the media
  player that owns the media is released; the refresh thread's handle is dropped when it is replaced; the logo
  pictures are capped at 512 with at most 6 fetches in flight.
- **The eight correctness items (her list).** One clock for the refresh grid (`OnceLock<Instant>`), the converter's
  log cut on a character boundary, `proc::hidden` on every FFmpeg child in frames.rs, converter.rs and tc_source.rs,
  quitting sets `probe::QUITTING` and stops the conversion and the trial, `stats()` refuses a null player, the
  picture's pitch and line count are padded to 32 bytes, a newer estimate kills the running trial and writes its own
  temp file, and the library, the settings and the channel lists are written through `proc::write_atomic`.
- **The OpenSubtitles token stays in plain text on disk - her decision, 23 December 2026 (message 236082434: «خليه»).**
  `opensubtitles.json` in the data folder holds the session token as text, exactly as the reference does. This was put
  to her as the one thing her audit left open (the token is a credential sitting in a file, and her finding named it)
  and she was shown the choice and declined it. **Do not encrypt it.** It is recorded here so the next person to read
  that file does not "fix" it: this is a deviation she chose, not an oversight of the port. If she ever asks for it,
  that is a new decision and it gets its own line and its own date.
- **A deferred picture asks for its own repaint (her finding, 2026-12-23).** `frame()` returning None left the
  interface with no reason to draw again until the next picture arrived; it now calls `request_repaint_after` with
  exactly the wait it computed, and the refresh target is worked out once per picture (`pace_target`) instead of on
  every attempt. The log says `pace: picture N deferred ...` and `pace: picture N shown after K deferred`.
- **The seek is counted once (her finding).** On the FFmpeg path the media no longer gets `:start-time` as well as
  FFmpeg's `-ss`; the option is skipped when `tc` is set.
- **FFmpeg's stderr is kept and a read error is not an end (her finding).** `tc_open` pipes stderr to a reader that
  logs each line as `ffmpeg stream: ...`, and `tc_read` returns -1 on an error where it used to return 0.
- **The picture buffers go with the player (her finding).** `stop()` clears `Shared`'s buffers, converted pixels and
  size, so a 4K file no longer leaves ~200 MB taken for the session.
- **Full screen repaints only when something moves (her finding).** `if fullscreen { request_repaint() }` became: draw
  while the bars are sliding, otherwise ask for the single moment they hide.
- **The storyboard finishes (her finding).** `Board` counts the pictures its workers answered - failed ones included -
  so `done()` is true for an empty board and for one with a failed picture; the 120 ms tick also stays while a song
  plays, because that is what moves the audio progress bar.
- **Two of the three copies are gone (her finding, 2026-12-23).** autoCrop used to clone the whole raw buffer every
  frame; it now samples the picture inside the lock it already holds. And the plain path in player_view hands the
  frame's own buffer to the texture instead of copying it into a second Vec. Measured on hd1080.mp4 (1920x1080 @ 30),
  same harness, 20 s after 13 s warm-up: **10.63 ms per drawn frame before, 4.80-7.45 ms after**, drawn 25.0/s ->
  29.5/s of the 30 the file carries. The last copy, `Shared::pixels` -> the texture, stays: egui's `ColorImage` owns
  its pixels, so removing it means either an allocation per frame or handing the buffer back and forth through an
  `Arc`. It is worth about 1 ms at 1080p and is left for a change with a measurement of its own.
- **The plain library name is back on Unix only (her findings 1 and 2, revised).** Loading only by absolute path on
  every platform broke a Linux install that relies on `LD_LIBRARY_PATH` or a custom prefix: "libVLC: NOT FOUND" on a
  machine that had it. The Windows hazard is the Windows search order, which starts in the current directory; the
  Unix and macOS loaders never search the current directory, so the named load is kept there as the last resort.
  Windows still loads by absolute path only, and refuses rather than searching.
- **The FFmpeg seek and its failures are in the log (her findings, 2026-12-23), and both were run.** `open()` writes
  `ffmpeg: starting at Xs (-ss only, no start-time option)` and `seek()` writes `seek: asked N ms, FFmpeg path starts
  at M ms`. Run on this box, clip3.mp4 through the FFmpeg path (settings `classicTypes: mp4`): the log reads
  **`seek: asked 22323 ms, FFmpeg path starts at 22323 ms`** and the player's own clock right after reads **00:00:22**
  of a 40 s file - one application of the seek, not two (two would have been 44.6 s, past the end). A broken file
  through the same path logs **`ffmpeg stream: /tmp/lib2/broken.mp4: Invalid data found when processing input`**.
- **The FFmpeg path copies when it can (her finding, 2026-12-23).** `probe::mp4_copy_ok` reads the file's own codecs
  (h264/hevc video, aac/mp3 or no sound) and `open()` uses `-c copy` for those, the libx264/aac chain for everything
  else; one log line names the choice and the reason. Time to the first picture on this box, 720p: **4977 ms with the
  re-encode, 637 ms with the copy**; an mpeg4 file (no fit) still re-encodes, 5789 ms, and says why. One earlier run
  of the same file delivered no picture at all within 17 s through the re-encode, which is what made this urgent.
- **`-c copy` on the FFmpeg path was built on 2026-12-24 and taken out again the same night. Do not repeat it blindly.**
  It does what it says for the first picture (720p: 4977 ms re-encoding, 637 ms copying) but a copied stream cannot be
  paced from our side of the pipe: the picture ran 33 s ahead of the clock in one run out of three (burn-in 00:00:43.7
  against a clock of 00:00:11), and aligned in the other two. What was tried and what it gave:
  - `-copyts`: nothing. big.mp4 already starts at 0.000000, and the same file muxed plain, with `-copyts` and with
    `-reset_timestamps 1` all report start 0.000000 - the container was never the problem.
  - pacing in `tc_read` against the file's average rate with a one-second lead: not enough; one run still showed the
    picture 8 s ahead (00:00:19.5 against 00:00:11).
  - `-re` before `-i`: the clock becomes honest but the first picture arrives after 8.7 s and then the picture sits on
    its first frame while the clock runs. `-re` after `-i` is an output option and FFmpeg refuses to start (0 pictures).
  The path is back to the reference's re-encode, and the reader pacing stays behind `YPLAYER_PACE` for whoever tries
  again. For reference: on this box the re-encode cannot keep up with 720p in real time, so its picture trails the
  clock by a few seconds - that is the price the copy was meant to remove, and it is still there.
- **The MPEG-TS attempt (2026-12-24, the second and last of the night).** Copying the streams and carrying them as
  MPEG-TS instead of fragmented mp4: the first picture arrived in 574-650 ms, but it decoded as garbage - blocks and
  smears, no picture at all. Stopped there, as agreed: the branch is out again and the path re-encodes.
- **File facts from libVLC (her direction, 2026-12-24).** `src/vlc_facts.rs` reads length, size and codecs through
  `libvlc_media_parse_with_options` (asynchronous, `MediaParsedChanged` on the media's own event manager, libVLC's
  timeout plus one second of grace) on a quiet instance of its own. The scan uses it first and falls back to the
  ffmpeg probe when the answer has no length or no codecs, and logs which answered. Comparison over seven files:
  six equal (2-20 ms against 100 ms), one worse - a stream with no duration in its header, where libVLC answers
  0.0 s and nothing else and ffmpeg reads 8.1 s, h264 + aac. Chapters, the HDR tag and the card pictures still come
  from ffmpeg, and a thumbnail still starts a process per file.
- **Subtitles read in-process (her direction).** `.srt` is parsed here (`parse_srt`, the same cues as `parse_vtt`):
  UTF-8 first, then Windows-1256 through a table taken from ffmpeg's own decoder (bytes 0x80..0xFF run through
  `-sub_charenc windows-1256` and read back), and only if the result holds Arabic letters. Everything else, and any
  file that is neither, still goes to ffmpeg. `add_slave` was not used: the interface draws the subtitles here, so
  handing them to libVLC would mean two renderers and the player's own delay and speed would stop applying.
- **The last frame copy stays, and here is the measurement that decided it (2026-12-24).** `Shared::pixels` -> the
  texture is one memcpy per frame. Measured on this box, 1080p, same harness and file: **0.47-0.49 ms per drawn frame
  with one copy, 0.69-0.72 ms with a second copy added**, so one copy costs ~0.22 ms - and an 8.3 MB memcpy on its own
  measures 0.18 ms (46 GB/s). Against a 33 ms frame at 30 fps that is under one percent. Removing it would mean either
  an allocation per frame or an `Arc` passed back and forth through the upload, in the hot path, for that. Left as it is.
- **The HDR/filters shader: written, wired, OFF, and not yet proven (2026-12-24).** `src/ui/video_shader.rs` carries the
  same arithmetic as the per-pixel path - PQ/HLG to nits, the Reinhard roll-off, BT.2020 to BT.709, the sRGB curve,
  gamma, sharpen (four neighbours), brightness, contrast, saturation, hue, sepia, grey and grain - as a fragment shader
  egui's own glow backend runs, drawn into the same rectangle as the picture. It is reachable only with
  `YPLAYER_SHADER=1`; without it the per-pixel path runs exactly as before, and the first version drew the picture
  upside down (fixed: the texture's first row is the top, GL's v = 0 is the bottom).
  **The numeric comparison is done (28 December 2026): identical.** With `gpuFilters` on, the shader path and the
  per-pixel path are compared on the first frame of each size and the log carries the result; on the still picture
  (160x120, 19,200 pixels) it reads `max channel difference 0, mean 0.000/0.000/0.000, pixels differing at all: 0`.
  It still ships **off** (`gpuFilters` defaults to false and `YPLAYER_SHADER` can force it either way), because off is
  what the reference does without a graphics card worth asking. The older attempts, kept below for the record:
  screenshots compared two different video frames - pausing and seeking through the UI is not deterministic - and a
  number from those would be meaningless. The harness it needs: with the shader on, render the same frame into an
  offscreen framebuffer at the picture's own size, read it back with `glReadPixels`, and compare it against the CPU
  result of the same frame, in the same process, reporting max and mean per channel and the count above one step.
- **The shader's comparison harness, and what it says (2026-12-24).** With `YPLAYER_SHADER=1` the module now renders the
  same decoded frame offscreen at the picture's own size, reads it back with `glReadPixels` and diffs it against the
  per-pixel result computed from the identical buffer in the same frame. First numbers, 720p, this box (software GL):
  **max channel difference 255, mean 7.3/6.7/4.6, and 99 233-200 370 of 944 640 pixels differing by more than one
  step**. Not identical, so the shader stays off. Two leads, neither chased yet: (a) an sRGB mismatch - egui's
  framebuffer is sRGB, and the shader's output is written into it without the same treatment the CPU path's bytes get;
  (b) the comparison counts 944 640 pixels for a 1280x720 file, i.e. 1312x720, so the picture arrives 32 columns wider
  than the file says - worth understanding on its own, independently of the shader.
- **The picture reaches the screen 2.5 % taller than its aspect, and the reference does not (2026-12-24).** libVLC asks
  for the decoder's size, then asks again a few rows taller (1280x720 -> 1280x738, 320x240 -> 320x258,
  1920x1088 -> 1920x1090), and it stretches the picture to whatever size is answered. This port answers with the size
  libVLC asked, so the frame arrives at 1280x738 - and the quad's aspect is `tex.size_vec2()`, the texture's own size,
  i.e. that same 738 - so the picture is drawn at 1.7344 instead of 1.7778. The width is never padded: the pitch is
  exactly width x 4 (5120 at 720p, 1280 at 320p), so the "32 columns" read out of 944 640 pixels was 1280 x 738, i.e.
  18 rows of height. A file whose only coloured row is its last one puts that row at buffer rows 735-737 of 738, so the
  rows are real picture (libVLC scaled it), not padding. The reference does not have this: its `onFormat`
  (qt/src/vlcplayer.cpp:980-989) asks `trackOf()` for the video track's own size and answers with that - "the frames
  are asked at the picture's own size (the video track's), so nothing is stretched and no rows are cut off below"
  (#167). That lookup is a behaviour this port never carried. The fix belongs in `on_format` (answer with the track's
  size), not in the drawing code; it is not made yet.
- **The shader's comparison harness was measuring itself, and now it does not (2026-12-24).** Two bugs, both in the
  comparison and neither in the shader: it rendered into the very texture it sampled (a framebuffer feedback loop,
  undefined in GL), and it inherited egui's scissor rectangle, so only part of the offscreen target was ever written.
  With a separate target texture and the scissor, blending and the depth test turned off for that render (and put
  back), a flat grey frame through both paths reads **max 0, mean 0.000, 0 pixels above one step** - and so does a real
  720p frame of colour bars, both with nothing on and with the whole filter chain on (gamma 1.2, brightness 110,
  contrast 110, saturate 120, sepia 20, hue 10). The numbers reported before this (max 255, mean 7.3) were the
  harness. One difference is left: film grain, whose hash is `sin()` on the CPU and in GLSL, and the two disagree at
  0.03 % of pixels (up to 26 steps). Grain defaults to 0. This is a known difference of the shader path, not a bug
  to chase: `sin()` on the CPU and in GLSL will never agree bit for bit. The shader itself stays off until she has
  seen it.
- **The shader path: what it does, what it does not, and why it sits behind a switch (2026-12-24).** With the shader up, the per-pixel work
  is skipped (`player_view.rs`: `skip_cpu`, when the texture is already the picture's size); the first frame of each
  size still runs it, because that is where the texture gets its size - the aspect comes from it - and that is the
  frame the comparison is made on. The colours are identical, proven offscreen: a flat grey frame reads max 0, mean
  0.000, 0 pixels differing at 720p; a real 720p frame the same; at 4K, 16 pixels of 8 294 400 differ by one step.
  **On screen the two are not pixel-identical while the picture is scaled**: the per-pixel path filters the finished
  picture (egui samples the texture it was given), the shader filters the decoded picture and processes the samples,
  and at a sharp edge those two orders disagree - 6 507 of 962 400 pixels (0.68 %), up to 40 steps, in a narrow band
  at a colour bar's edge with a 1280-wide picture drawn at 1107. Two causes were found and fixed on the way, both
  real: the rectangle was placed by the rounded viewport instead of its own float corners (68 356 pixels), and the
  texture repeated instead of clamping, so the picture's top row blended with its bottom one (max 232 -> 40).
  What is left is the filter/process order, which exists only while the picture is scaled.
- **And the shader is not faster on this box, because this box has no graphics card (2026-12-24).** GL_RENDERER is
  llvmpipe, so the "GPU" path runs on the processor too: at 4K with the filters on, 1.2 drawn/s with the shader against
  2.5 without; at 720p with the filters on, 10.6 against 22.7. A GLSL fragment shader on llvmpipe is slower than the
  hand-written loop, and the picture is copied into a byte buffer for the upload on top of that. The gain can only be
  measured on hardware GL, which this box does not have - the number she would care about (her own machine) is not
  one this box can give.
- **So it is behind a switch, off, and she flips it (2026-12-24).** `settings.json` carries `"gpuFilters": false`,
  written there once so the key can be found; `true` hands the colour work to the shader, `false` (and any file
  without the key) leaves the per-pixel path exactly as it was. There is no interface element for it, so there is no
  string to translate and nothing new to look at. `YPLAYER_SHADER=1` / `=0` still overrides the file, which is how the
  two paths are compared here. What the person who turns it on is trading: the colours are identical (a grey frame and
  a real 720p frame both 0/0/0; at 4K 16 pixels of 8 294 400 by one step), while a scaled picture can differ by up to
  40 steps on 0.68 % of pixels at sharp edges, because the per-pixel path filters the finished picture and the shader
  filters the decoded one and processes the result. And it costs one copy of the picture per frame for the upload -
  33 MB a frame at 4K - on top of the drawing itself, which on a machine without a graphics card (software GL) makes
  the filters slower rather than faster.
- **Lyrics: a .lrc is read and drawn, and two of the three rows are live (2026-12-24).** The bug was one test: `open`
  asked the *library* whether the file was audio (main_window.rs:1073), so a file opened from the command line never
  got its .lrc at all. It now asks the file itself - `library::is_audio`, the same test that decides a library row's
  kind (library.rs:1375) - so the two agree. Proof, in the log and on screen: an .mp3 with a three-line .lrc beside it,
  opened, "y" twice -> `lyrics: 3 line(s), synced from /tmp/lyr/song.lrc`, `key y -> lyrics`, `lyrics: screen off`,
  `lyrics: screen on`, and the frame shows the three lines with the one playing at 0:08 brightened. With `lrcAuto` off
  the log carries no `lyrics:` line at all, so the toggle does what it says. "Lyrics text size" stays dead: the view
  draws at one size and there is no setting behind the row yet (its own reason line says so).
- **"What's new" stays dead, and this is what stopped it (2026-12-24).** The panel and the action both exist:
  `ui/whatsnew.rs` draws the parts of CHANGELOG.md after `since`, and `Action::WhatsNew` (main_window.rs:4441) opens it
  with the whole file. The only way in is the title bar's "…" button, and this session could not open that menu by
  clicking - (962,18) did nothing, (1037,18) is the sidebar toggle and its tooltip came up instead. The frames taken
  are in this session's captures. A row is only made live on a panel actually seen open, so it stays dead until
  someone opens it and takes that frame.
- **The length badge was drawn in the wrong branch (2026-12-24).** It lived inside `placeholder()`, the card that
  has no picture, so a file whose thumbnail was ready showed no length and a broken file showed one. Moved into
  `card.rs::show()`, where every non-folder card with a length gets it: shaped text, a 10 wide by 2 tall inset,
  radius 3, alpha 187, 11 px white, 6 in from the picture's corner and on the left in an Arabic layout, exactly the
  reference's numbers (Card.qml:73-79 with `shortFmt`, Lib.js:23-27). This is a fix of a drawing that was in the
  wrong branch, not a feature the port never had.
- **The scrollbar hugs the left edge in an Arabic layout (2026-12-24).** Her finding, from the shortcuts dialog: 2 px
  of padding at an 18 px inset reads as a hairline border, not as a bar. Every surface that scrolls comes through
  `scrollbar::draw`, which now draws hard against its rect's left edge when the layout is Arabic; the library panel's
  own list asks for the right-hand edge by name and keeps it (her call, 0.8.280). Proven on the shortcuts dialog
  (thumb x 166 -> 146), the browser's grid (thumb at x 30, the panel's own edge), the browser's list with 30 rows
  (x 37) beside the library list still on the right (x 1035), and the settings window's body (x 64, the dialog's
  edge). Not yet seen with its own frame: the queue panel (its ten rows fit, so no bar appears), the channels view
  and the menus (no scrolling content staged). They come through the same function.
- **Sharp upscaling is wired to the texture (2026-12-24).** `vf.upscale` sets the picture's texture to
  `TextureOptions::NEAREST` instead of the smoothed default, on the same libVLC/egui path the reference uses
  (Playback.qml `upscale`). A row in the settings window and in the queue panel's menu, with the check state and the
  message on screen; the dead `R_VFILTER` string is gone.
- **Volume boost is a slider, not a switch (2026-12-24).** The port drew the reference's `volumeBoost` as a switch
  while the level handed to libVLC stopped at 100, so the switch had nothing behind it. Both rows - the quick
  panel's and the settings window's - are sliders from 0 to 200 % now, and `out_level`/`vol_top` (which already
  existed in playback.rs) carry the number to the library. The dead `R_GAIN` and `R_GAINROW` strings are gone.
- **Nine comments pointed at the wrong line (2026-12-24).** PlayerView, Menu (twice), MainWindow (694, 2244),
  Channels, Extensions and Card (15, 181) named QML that does not say what they claim or named nothing at all; each
  now names the line it describes. `R_SNAP` was a string nothing read and is gone. Comments only.
- **A file goes to the trash through the `trash` crate, not through Qt (2026-12-24).** Her decision: both platforms,
  through the crate, which wraps `IFileOperation` with `FOF_ALLOWUNDO` on Windows and the freedesktop trash on Linux -
  the same two jobs `QFile::moveToTrash` does for the reference (qt/src/system.cpp:249). The reference's shape is kept:
  `canTrash()` is the port's `trash::can_trash` (a real file, not a stream, not a link, not empty), the label carries
  the platform's name ("Recycle Bin" on Windows, "Trash" elsewhere), the file waits for the player to let go of it
  (400 ms, twelve tries, then the message "Could not move %1 to the %2"), and a success removes it from the library
  and keeps `{src, name}` for Undo, which finds the item by its original path and restores it.
- **What guards the call, and why (2026-12-24).** Her conditions: no `remove_file` fallback - a row that says Move to
  the Trash and then deletes is the one outcome that must not exist - and check the path first. `trash::refuse`
  answers, before anything happens: empty, a link (`://`, `file:`), a network path (`\\server\share`, `//server/share`),
  a drive root, a folder, a system folder (`\Windows`, `\Program Files`, `\ProgramData`, `/etc/`, `/usr/`, `/bin/`,
  `/sbin/`, `/boot/`, `/sys/`, `/proc/`, `/dev/`). Proven on a table of thirteen paths: the share, the root, the
  system folder and the link are all refused with their reason, and a real file in /tmp passes.
- **The call runs on its own thread (2026-12-24).** Her note: a known panic comes from a thread whose COM apartment was
  initialised differently, so `trash::move_to_trash` spawns a thread and joins it, and a panic there comes back as an
  error rather than taking the interface with it.
- **What is proven and what is not (2026-12-24).** Proven on this box, Linux: a one-second file played to its end with
  `trashAfter` on - the log reads `libVLC: ended` then `trashed /tmp/throw3/gone.mp4`, the file left its folder and is
  in `~/.local/share/Trash/files`. The guard table above. Not proven here: the Windows side, because this box has no
  Windows to run it on - the crate's `IFileOperation` path is compiled into the exe but never executed; and the cases
  she named that do not go to the trash at all (a file too large for the bin, a share, some USB drives) were not staged
  beyond the share being refused before the call.
- **Sound only (`:no-video`) ends the input on this box's libVLC, and that is the library, not the port (2026-12-24).**
  Measured with a bare libVLC and no program around it, on the bundled 3.0.16: `:no-video` on a media ends it at once
  (state 6, time 0, every half second for four seconds), while the same file with no option plays (state 3, the clock
  climbing) and with `:aout=dummy` alone plays too - so it is not the sound card and not the program's vmem callbacks.
  `:vout=dummy` plays and keeps the clock, and with `:start-time=10.65` it starts at 10.64 s. The reference's own
  `Engine.qml:121` pushes `:no-video`; this port keeps that option unchanged, so "Sound only" stays greyed out here
  until it can be proven - either on a machine whose libVLC keeps the input alive, or by a decision to use
  `:vout=dummy` instead, which costs the decoding `:no-video` saves.
- **A reopen begins at the place it was opened at (2026-12-24).** Two faults, both fixed in `VlcPlayer`: `open()` set
  `last_time` before `stop()`, and `stop()` clears it, so every reopen began at 00:00:00; and `time()` took libVLC's 0
  while a reopened media has no time of its own yet, throwing the position away a second time. The first assignment is
  after the stop now, and a time of 0 is only taken when the file really is at its start. Log after the fix:
  `reopen +0.00s: state 0 time 10651` - the clock reads the opened position from the first frame - and the position
  carries on (10 650 ms asked, 10 900 ms read a third of a second later).
- **The control bar's narrow behaviour is the reference's `squeeze`, and the reference itself crosses below ~525 px
  (2026-12-24).** Ported from `ControlBar.qml:16-30` with its own visibility conditions: the speed cell, then the
  quality pill, then the volume bar give way (squeeze < 1, < 2, < 3); the mute button keeps its own condition
  (`c.volume !== false`, line 100) and both time cells never hide; the timeline is a pure fill with no minimum
  (`left: leftCtl.right, right: rightCtl.left`, lines 169-173), so it is what shrinks, and it disappears when the two
  rows cross. The formula needs 645 px for the 120 px the reference's comment promises the timeline. Measured in the
  port: at 480 px the bar holds the five buttons, the mute and the length on one side and the time and the three
  transport buttons on the other, with a 50 px gap and no timeline; at 360 px the elapsed-time cell and the length cell
  are drawn over each other, which is what the same arithmetic does in the reference - `compact` (the phone bar,
  `Main.qml:382`: `Theme.mobile || Settings.values.compactTest`) is never width-driven, so the desktop bar has no
  further fallback. Whether the port keeps that crossing, hides the elapsed time below it, or switches to the phone bar
  there is an open decision; it is not settled in this tree. Two port defects found on the way and fixed: the mute was
  hidden together with the volume bar (which is why at 480 px the length was drawn over the last icon), and the
  timeline's free span was computed the LTR way in an RTL bar, so it was drawn across the items it had run into.
- **Below 484 px wide the bar takes the reference's compact shape, and that switch is this port's own (2026-12-24).**
  The reference never switches by width: `compact` is `Theme.mobile || Settings.values.compactTest` (`Main.qml:382`),
  a phone, not a narrow window. Its wide bar therefore crosses itself below ~525 px, where its two rows have no room
  left for the timeline they promise 120 px. Her decision (2026-12-24) was to take the reference's compact bar - the
  same component in its own compact shape, not a third layout - and switch to it at the crossing. The port switches
  when the window is narrower than 484 px, which is where the wide bar's drawn widths meet: 279 px from the left edge
  for the five buttons, the mute and the length, 204 px from the right for the three transport buttons and the elapsed
  time. In the compact shape the bar is 60 px tall, the play button is 56x36 with radius 8, the length is 56 px wide,
  the elapsed time, the mute, the volume bar, the quality pill, the speed cell, the audio, subtitles and queue buttons
  and the divider line are all gone (their keys keep working), and the settings and library buttons stay - exactly the
  items `ControlBar.qml`'s `!root.compact` conditions remove. Measured in the port: 480 and 360 px draw the compact bar
  with no two items touching, 525 and 900 px draw the wide one unchanged.
- **Undo for the trash, and one thing it exposed about the window going idle (2026-12-24).** Ported from
  `Main.qml:1153-1170` (the bar: "%1 moved to the %2", an Undo button, a close button, ten seconds, over the OSD) and
  `Playback.qml:218-224` (undoTrash: the file goes back where it was, and the bar says so or says it could not). The
  reference's `System::restoreFromTrash` renames the item back and refuses when the original path is taken; the port's
  `trash::restore` asks the trash for the item whose original path is this one and restores it, which refuses the same
  way. Proven on this box: a one-second file played to its end with `trashAfter` on - the log reads
  `trashed /tmp/throwB/gone.mp4`, the bar draws with the file's name and the platform's own word for where it went,
  a click on Undo logs `restored /tmp/throwB/gone.mp4` and the file is back in its folder, and the OSD says
  "عاد gone.mp4". The bar's English words ("Undo", "Trash", "Recycle Bin", "%1 moved to the %2", "%1 is back", the
  failure line) are all in the Arabic table.
  The finding: the window stops repainting once the picture stops coming, and nothing wakes it - a file whose last
  frame arrives before its end event (a one-second clip: frames stop at 1 s, the end arrives later) never reaches
  `onEnded` until the mouse moves over the window. Three runs sat idle at 20 s without the end; the same run with the
  mouse moving trashed the file at once. That is the port's repaint cadence, not this feature, and it is not fixed
  here: it wants the libVLC event callback to ask for a repaint the way a new frame does.
- **Sound only (#126): the picture is not drawn, and the reference's `:no-video` cannot do it in this port (2026-12-24).**
  The reference pushes `:no-video` (`Engine.qml:112-116`) and libVLC then decodes no picture at all. This port hands
  libVLC a memory-video output (vmem callbacks), and that output takes precedence over both `:no-video` and
  `:vout=dummy`: the frames keep arriving and the option changes nothing. Measured here: with `:vout=dummy` on the
  media the log shows the option in `open: options` and still counts the pictures it was handed. So the port does what
  the reference's PlayerView does when there is no picture - it draws the stage and keeps drawing subtitles over it -
  and simply does not show the frames that arrive: `player_view.rs` treats sound only as "no picture" for the stage
  and skips the picture mesh. Proven on Linux: a 40-second clip with `audioOnly` on, the stage empty, the subtitle
  drawn over it, and the clock at 00:00:12. The Windows build keeps pushing the reference's `:no-video`, as decided,
  but nobody has run it on Windows: there the vmem callbacks may swallow the option the way they do here, or the input
  may end the way bare libVLC ended it in the sandbox. Until she runs it there, the row stays dead in the interface
  with that reason written under it, and the setting still works from `settings.json` (`"audioOnly": true`).
- **The settings dialog sits in the body, not over the title bar (2026-12-24).** The reference creates it on
  `C.Overlay.overlay` (`Main.qml:348`), which covers the whole content item of a frameless Qt window - the title bar
  included. This port draws its own title bar (36 px) instead of the system's, so the dialog laid over it hid the
  window's own close, minimise and title, and its own close sat on top of the window's (her finding). It is placed in
  the body now: below the title bar, above the control bar - the same area the reference's panels use, and the shape
  of the reference's dialog is untouched. Measured: the dialog's top edge moved from y=25 to y=61 on a 736 px window,
  with the title bar reading "yPlayerRTL v0.8.305" above it.
- **The drawer's sliders fill left to right, and their scales read left to right with them (2026-12-24).** Checked
  against the seek bar, which fills from the right in RTL by her own call: the settings and quick panel sliders are
  not that control. `slider_ticks` maps the pointer and the fill from `track.left()` outwards, exactly as Slider.qml
  does, and the scale under the delay row draws its first mark on the band's left edge and its last on the right, so
  the two agree - dragging toward `+10 ث` on the right grows the fill to the right, and a centred slider fills from
  its zero mark out to the value. Both are the reference's own behaviour and neither was mirrored, so nothing was
  changed here; if she wants this drawer mirrored the way the seek bar is, it is `slider_ticks`'s uses of
  `track.left()` and the scale's two edges, and the marks' order with them.

- **The controls page's reset button is mirrored (2026-12-24).** ControlsPage.qml draws its "Reset to defaults" ghost
  button at the leading edge of its own row, which in the reference is the left: it has no RTL mode, so its left is
  the only coordinate it ever states. This port's rows mirror - a row's label takes the reading edge and its control
  the other - so in an Arabic window the button is at the row's right, the same intent expressed in the other
  direction. It is the one row where a coordinate is deliberately not copied, and the reason is that a reference
  without a right-to-left mode cannot tell us what its own left means there.
- **Home's cards have no remove button (2026-12-24).** Lib.js home() builds its two rows from the same `{kind:'item'}`
  cards the library uses, and that card carries no x in any row. The port had added one, and it cleared the resume
  position from wherever it was pressed. It is gone; a card's right click opens the item's own menu, which is where
  the reference puts "Remove from Continue watching" if a place is to be dropped.

### 0.8.365 - a file on the command line joins the library before it plays

`qt/qml/Main.qml:783` opens the startup paths through `addSources(opened)`, and `addSources` (`Main.qml:271-277`) is
`library.addSources(srcs, true, keepLists)` and then `playItem(added[0], …)`: the file joins the library first and the
first of it plays. The port played it straight away (`main_window.rs:489` called `open_in_player`, which is playItem's
work, and no `addSources` ran), so a file opened from the command line or by a double-click played with the library
still empty - the videos page read «0 عناصر». The startup path now does what the reference does: `library.add_sources_full`
with `manual: true` and `keepLists` when one of the sources is a playlist file, then the first of what it added plays.

### 0.8.366 - the crumb separator turns in Arabic, the folder crumb walks back, and chapters come back

`qt/qml/library/Browser.qml:39` draws the mark between two crumbs as a plain `"▶"`, and QML does not mirror a text
glyph, so the reference's arrow points right in Arabic too while the chain runs right to left. Her rule (2026-12-25)
is that every icon flips in an Arabic window, with `check`, `ph_audio` and `view_music` the only exemptions, so the
mark is drawn by one function, `browser.rs crumb_sep(rtl)`, and points left in RTL. This is a deliberate divergence
from the reference, recorded here.

`qt/qml/library/Browser.qml:33-45` makes every crumb but the last one clickable, and clicking one goes back to that
folder. The port registered a hit only on the view's own crumb, and only when a playlist or a search was open, so
inside a folder the crumb did nothing (`main_window.rs crumbs()` marked it not clickable, and `draw_crumbs` registers
an interaction only for a clickable crumb). `library.rs folder_chain_dirs()` now gives the directory behind each
crumb, `crumbs()` marks every ancestor clickable, and `main_window.rs` sends index 0 back to the view's root and a
deeper index to that folder - the reference's own behaviour.

`qt/src/library.cpp:140` reads the file's chapters out of ffmpeg's own text, and `qt/qml/player/Playback.qml:299`
(`function chapters() { return (info && info.chapters) || [] }`) feeds them to `SeekBar.qml:57` and to the chapters
dialog. The port asks libVLC first for a file's facts (her direction, 2026-12-24) and libVLC 3 does not report
chapters (`vlc_facts.rs:221`), so no chapter ever reached the seek bar. The chapters are now asked of ffmpeg for a
local file when the libVLC answer has none - the reference's own source for that fact, not a second design.

Not ported, and why: the buffered bar (`SeekBar.qml:37-42`, `pb.buffered`) is filled in the reference only by YtDlp
(`Playback.qml:226-228`), which the port does not run, so there is no buffered value to draw. The bar stays absent
until that dependency exists; nothing is invented in its place.

### 0.8.367 - the shuffle button, the slider's value box, and every OSD line in Arabic

`qt/qml/library/Browser.qml:55` puts a shuffle button in the toolbar between the sort button and the count, shown
when `canShuffle` (`Main.qml:109`) and the page has items, and `Main.qml:96` `shufflePlay()` takes the page's items,
keeps one entry per source, shuffles them once with Fisher-Yates and plays the first with the whole order as the
queue. The port had the button nowhere and the function only behind the playlist menu; both are here now, the
toolbar button going through the same code path (`main_window.rs`, `browser.rs`).

`qt/qml/controls/Slider.qml:41-64` and `#58` (a click on a slider's value opens a 110-wide box, Enter sets the number
typed, Escape puts the old one back), `:71-74` (the track takes the focus and the arrow keys step by `step`) and
`:101` (a double click puts a centred slider back to 0) were all missing from the port's one slider function. They
are in it now, so every slider that uses it has them - the settings pages, the quick panel and the horizontal effect
rows. `box: true` (`QuickPanel.qml:102, 213, 218, 219` and `pages/EffectRows.qml:37`) is passed at those five rows
only, as the reference declares it. The control bar's volume is not a `Slider` in the reference
(`ControlBar.qml:104-131`: a plain bar with no value text), so it has no value entry, as in the reference.

Every line the port shows over the picture, and the tray's, now goes through `i18n::tr` or `i18n::fill` and has an
Arabic row. Her finding (2026-12-25): the speed line read `Speed 1.25×` in Latin script while the volume line read
`مستوى الصوت 21%`. Fixed at the source (`settings_window.rs`, the quick panel's own OSD), and the same pass covered
`Playlist exported`, `Could not write the playlist`, `Snapshot saved`, `Snapshot failed`, `Sharp upscaling on/off`,
`Interface hidden/visible`, the A-B repeat lines built with `format!`, the channel errors, the repeat cycle's three
lines, the playlist import messages, the subtitle search's status lines and the convert dialog's own lines.

Her decision, 2026-12-25: the program is **yPlayer** in both builds, so `APP_NAME` no longer reads `yPlayerRTL` in
the Arabic one and the `("yPlayer", "yPlayerRTL")` row is gone. The data folder does not move with it: `data_dir()`
(`settings.rs:158`) builds `%APPDATA%\yPlayer` on Windows and `$XDG_DATA_HOME/yPlayer` elsewhere from a literal,
never from the package or product name, so `settings.json`, `library.json` and `probe-cache.json` stay where they are
and no migration is needed.

### 0.8.368 - the 2x badge, the dimmed nav arrows and the sidebar's own menu

`qt/qml/player/PlayerView.qml:328-337` `#fastBadge` draws a pill at the top of the picture while the play key is held
at 2x: `max(2, speed) + "×"` in 15px bold and the filled `fast` glyph, `#aa000000`, radius 16. The port had `pb.fast`
and the rate change but no badge. It is drawn now, after the picture so it is not covered by it, and `fast` joins the
icon table from `Icons.js:9` - the port was missing that glyph. The reference's 150ms fade and its 12→18 slide are
not animated here: the badge is drawn while it is on, which is the state that animation ends in.

`qt/qml/library/Browser.qml:25-26` fades a nav button that cannot act to `opacity: 0.35`. The port drew both arrows at
full strength always. `IconButton` takes an `alpha` now and the two nav buttons pass it - 1 when there is somewhere to
go, 0.35 when not - so the whole button, hover background included, fades as in the reference.

`qt/qml/Main.qml:195-201` `sideMenu()` is three rows: `Show queue` / `Show library` (named for what it switches to,
`Q`), `Sidebar with labels` (checked from `navExpanded`) and `Hide sidebar`. The port had only the third. The two are
in, with `Main.qml:203-210` `toggleQueue()` behind them: inside the player the row moves the queue panel, outside it
the sidebar switches between the library and the queue and closes the labels, exactly as the reference does.

The REC badge (`PlayerView.qml:176-188`) is **still not drawn** (checked 28 December 2026: no "REC" in the drawing
code), but the reason this note used to give is out of date - recording itself works (0.8.219 and since: `record: started,
writing /home/sandbox/Videos/yPlayer/dyn30b.wav` in a 0.9.50 run). So the badge is a small piece on its own, not
something waiting for the feature: it draws while `player.recording` is true, in the reference's own shape.

### 0.8.369 - the arrow keys on a slider step on every press

`Slider.qml:71-74`: the track takes the focus on a press and keeps it until another control takes it, and Left/Down
and Right/Up step the value by `step`. Here the first arrow press stepped and the ones after it stepped nothing - two
presses on the subtitle size moved 100% to 101% instead of 102%, three would not have reached 103%. The track was
focused by the click and the page's text fields took egui's focus back between presses, so the second press found the
track unfocused. The track now remembers the press that landed on it, takes the focus back while it steps, and lets go
when a press lands elsewhere - the reference's "until another control takes it", kept by the port because egui's own
focus chain is not stable across a page that holds text fields.

### the rec-test Windows build (throwaway, not a version)

`--features rec-experiment` leaves Record open: `toggle_record` creates the folder, sets `input-record-path`, flips the
input's `record` flag and logs `record-experiment: start dir=… playing=… ok=…`, with libVLC's own log hook on without
an environment variable. Nothing else changes and the feature is off by default, so the shipped build keeps the
refusal. Its title bar reads `v0.8.369+rec-test`, and its log is `yplayer.log` next to the exe. It exists for one
measurement - an audio and a video recording on her libVLC, with the log - and the refusal stays in the normal build
until she says otherwise.

### 0.8.370 - a disc opens as a disc (Playback.qml:36-41)

`Playback.qml:36-41 dvdMrl()` turns an item into the MRL libVLC wants for a disc: the `.iso` itself, or the folder that
holds `VIDEO_TS`, with `#<title>` when the item names one, and `mrl()` (`:42`) sends every item whose path ends in
`.iso` or `VIDEO_TS.IFO` through it. `vlcplayer.cpp:442` then sets `m_dvd` from `src.startsWith("dvd:")`, and that flag
is what `isDvd` reports (`vlcplayer.h:84`) and what the DVD menu row and keys hang on. The port had neither: a disc
folder was a library item with a name (`library.rs:461-470`) but `open()` handed libVLC the raw path, so nothing was
ever a disc. `src/dvd.rs` is that function, and `VlcPlayer::open` runs the item through it before anything else, with
`self.dvd` set from the result. The regex is written by hand because Rust's standard library has none; the six tests
beside it are the reference's own cases, the Windows path and the title tail included.

Not yet, and needed before a disc plays: `Engine.qml:108` keeps a disc off the FFmpeg pipe and `:128` adds
`:avcodec-hw=none` (a disc's menus are drawn into the picture by libVLC, which the hardware decoder cannot do). That is
the next measured step, not part of this one.

### 0.8.370 - the disc's menu, its keys, its titles and its mouse

- `vlcplayer.cpp:749-753 dvdMenu()`: the menu is the input's own `menu-title` trigger, **not** a navigate call. Ported
  as `dvd_menu()`, through `var_Trigger` on the child input `hold_child` finds.
- `vlcplayer.cpp:747 navigate(mode)` + `Engine.qml:185`: `libvlc_media_player_navigate` with Enter 0, Up 1, Down 2,
  Left 3, Right 4. `Main.qml:1418`: inside the player a key **without a modifier** goes to `dvdKey` before any other
  binding - so the arrows and Enter work the menu's buttons while it is up, and nowhere else.
- `vlcplayer.cpp:759-765 titles()` + `Engine.qml:178-182 dvdMenu`: `get_full_title_descriptions` gives each title's
  flags (bit 1 `menu`, bit 2 `interactive`); the menu is active when the disc is open, the input is on a title, and
  that title is 0 or one of those two. The port reads the same three things.
- `vlcplayer.cpp:766-779 dvdMouse()`: `mouse-moved` on every video-output child, `mouse-clicked` too on a click, with
  the point as `VAR_COORDS` (`vlcplayer.cpp:129`: 0xA0). `PlayerView.qml:114-121`: that mouse area only exists in a
  disc's menu and it swallows the click, so a click on the menu does not also toggle play/pause. Ported in
  `player_view.rs`, mapping the picture's own box to the video's pixels (`Engine.qml:188-191`).
- `Main.qml:1220-1221`: the "DVD" header, the "DVD menu" row and one row per title (checked on the current one) are
  drawn only for a disc, in the Playback submenu, where the reference draws them.
- The key: `Playback.qml:417` binds `["M"]` and `:390` binds `["m"]` to the mute, so the capital is the shifted one and
  the row's "Shift + M" label is the key itself. The port had `keys.rs:61` right and the row's label was the only
  thing missing.

Verified here: the builder (six tests, the reference's own cases), and the wiring for the non-disc side - Shift+M on a
playing file shows the reference's own line, `dvd2-1-nodvd.png` ("لا يوجد قرص DVD قيد التشغيل", from
`Engine.qml:183`). **Not verified**: the disc side itself (menu, navigate, mouse, titles), because this box has no way
to author a DVD - no dvdauthor, genisoimage, mkisofs or xorriso - so it waits for a real disc in her hands.

### 0.8.371 - a disc takes the processor, not the card, and no FFmpeg pipe

`Engine.qml:108 hwOn()` is false for a disc (`!ctl.pb.dvdRe.test(src)`), and `:128` puts `:avcodec-hw=none` in its
place, with `:no-videotoolbox` on macOS: a disc's menus and its image subtitles are drawn into the picture by libVLC,
which it cannot do with the graphics card's own pictures (the reference's #174). The same `dvdRe` test keeps a disc off
`:vlcr-ffmpeg=` - the FFmpeg pipe is chosen for a file whose extension is on the list, and the reference's own callers
guard that with `dvdRe` (`Main.qml:225`). The port asked neither question: a disc would have gone through the card's
decoder where the setting asked for one, and through this port's own FFmpeg stream when its extension was on the list,
and in both cases the disc's menu would not have been drawn. `open_options_len` asks `dvd::is_disc(src)` now, before the
hardware choice and around the FFmpeg option.

Measured here: the test `a_disc_gets_no_hardware_decoder_and_no_ffmpeg_pipe` reads the real options for
`/films/x.iso` - `:avcodec-hw=none` is there and `:vlcr-ffmpeg=` is not. The disc itself still cannot be played on this
box: there is no way to author one here.

### 0.9.0 - the MVP milestone: her four decisions

Her words, 26 December 2026: "yplayer-mvp: ماشي نسخة مشطوبة" - the current state is frozen as the MVP, nothing is
removed from the code, and `docs/MVP-0.9.0.md` says what works, what is missing and what waits on a measurement.

- **The toggle reads the state**: "«مفعّل» / «متوقف» — الحالة ماشي الفعل، وماشي ON/OFF". `i18n.rs`'s `ON` and `OFF`
  rows were «تشغيل» and «إيقاف», which are the verbs; they are «مفعّل» and «متوقف» now.
- **The queue mode in the sidebar**: "وضع الطابور فالسايدبار: دابا". `Main.qml:41`'s `sideMode: "view" // or "queue"`
  and `:54`'s `Lib.side(..., nav.sideMode === "queue" ? pb.queue() : null)`: in queue mode the panel lists what plays
  next under its own title and count. `side_mode` and the toggle were already in the port; the panel kept drawing the
  view's entries, which it no longer does.
- **2× on a long press**: "2×: ضغط مطول. الضغط العادي كيحل قائمة السرعة، والمطول كيبدل 2×". The reference has no such
  gesture (`ControlBar.qml` has no press-and-hold on the speed cell), so this is her decision over the reference: a
  press held past 450ms - the same threshold the reference's own 2× hold uses - toggles 2×, and a plain click still
  opens the choices. A press starts its own clock even when the release before it was never drawn, which is what made
  a plain click read as a hold on the first try.
- **The selection bar inside the width**: "شريط التحديد: قيّدو فالعرض". `Browser.qml:175` sizes the bar to its content
  with no clamp, so a narrow window let it hang over the panel's edges (recorded here as the reference's own
  behaviour). It is held inside the browser's width now and the row is clipped to the panel.

Measured here: the long press (frame `it19-1-hold.png`: the cell reads 2.00× and the OSD «السرعة ×2», from one
1.1-second press), and the log's two toggles for two holds with none for the plain click that followed. The queue mode
in the sidebar and the selection bar at both widths have their own frames since 0.9.1: `fz4-3-queue.png` (the sidebar
titled «قائمة الانتظار», «عنصر واحد», the row `long`), `fz5-1-bar.png` (the bar in a 1230-wide window: every chip
placed, the row clipped at the panel's left edge, which is the clamp's own behaviour when the content is wider than
the window) and `fz5-2-narrow.png` (the same selection in a 520-wide window: the bar inside the panel, the label and
the play chip kept, the rest clipped).

### 0.9.1 - two labels for the side menu's mode row
 **The queue row says what it shows.** `Main.qml:197` draws the row that switches the side panel between the library
and the queue; the port's string for it was «إظهار القائمة» in 0.9.0, which does not name which list it shows. It is
«إظهار قائمة الانتظار» now, and the row that switches back has its own Arabic string («إظهار المكتبة») instead of
reusing the library's own label. Two rows in `i18n.rs` (297-298), no drawing change: the reference's own two labels
are English literals, so the pair is a translation of them, not a divergence.

### 0.9.2 - the selection bar drops a chip instead of cutting its label, and the speed tooltip loses its symbol
 **The bar's row is never cut through a word.** Her decision (26 December 2026), after the 1230-wide frame showed
 the last chip as «تحديد ال» with the rest of the word gone: a chip is drawn only when its whole width still fits
 inside the panel, and the chips after it are dropped with it. `chip_fits` holds the test (the panel's 10 px inset
 on the leading edge) and two unit tests cover it; the painter's clip stays as a safety net that should never bite.
 Measured on the frames: 1230 wide, the row ends at «إزالة عنصر واحد من المكتبة» with «تحديد الكل» and «إزالة
 التحديد» dropped, every drawn chip whole; 700 wide, the row keeps «تشغيل» and «تحديد الكل»; 560 wide, only the
 count and «تشغيل». Nothing is cut mid-word at any of the three.
 **The speed tooltip says the speed, not a symbol.** `ControlBar.qml` has no tooltip on the speed cell; the port's
 own string read «السرعة (مرّر للتغيير، والنقر الأوسط لـ 1×)» and the LTR isolate made the «1×» read as «×1» inside
 an Arabic sentence. Her decision: drop the symbol and name the speed - «السرعة (مرّر للتغيير، والنقر الأوسط للسرعة
 العادية)», with the isolate marks gone too, since no Latin character is left inside them.

### 0.9.3 - a ghost button's word is bold, and the seek tip names the chapter
 **A ghost button's word is DemiBold.** `Button.qml:37` `font.weight: root.kind === "" ? Font.Normal :
 Font.DemiBold`: every kind but the plain one draws its word in the bold face, a ghost included. The port drew
 every ghost in the regular face, so «تغيير» and «إعادة الضبط إلى الافتراضي» on the Controls page read as plain
 row labels and the button looked dead. Measured first: the button worked - Change on the first row and `j` set the
 caps to «J» and turned the row's title accent (`ControlsPage.qml:11`), and Reset cleared the overrides and wrote
 `keys: {}` (`ControlsPage.qml:53`). `t::font_bold` / `t::t_bold` now draw the bold family at T's own size,
 `ghost_w` measures with it, and the seven ghosts follow: Change, Reset to defaults, Browse and Open in the folder
 row, Rescan (through `ghost_button`), Browse in the Add channels dialog, Log out in the subtitle search dialog.
 Frames `kc4-1-top.png` / `kc4-2-bottom.png` (v0.9.2, regular) against `kc6-1-top.png` / `kc6-2-bottom.png`
 (v0.9.3, bold).
 **The seek tip names the chapter.** `SeekBar.qml:104-105`: `lb ? lb + " · " + fmt(at) : fmt(at)`, where `lb` is
 `Playback.qml:321-329 markLabel(at)` - a bookmark within 1 % of the length wins, else the last chapter starting at
 or before the pointer, its title or "Chapter N". The port wrote the time alone. `seek_bar::tip_text` is that
 expression now and `mark_label` is the reference's function; the box is as wide as its own text plus 12
 (`SeekBar.qml:103`) instead of a fixed 56, kept inside the bar, and the preview card's title takes the same
 `markLabel`. Measured on `chap.mp4` (8 s, chapters Intro / One / Two): frame `kc7-1-tip-chapter.png` reads
 «One · 00:00:03» at v0.9.3. Four unit tests cover the name, the unnamed chapter, the bookmark's 1 % reach and
 the empty case.
 **The buffer bar is not drawn, and there is no source for it.** `SeekBar.qml:37-42` fills the track up to
 `pb.buffered`, and `Playback.qml:226-228` fills that from `YtDlp.buffered(pb.webUrl)` every 500 ms while
 `webUrl !== ""`; `webrelay.cpp:160-164` is the yt-dlp relay's downloaded fraction. This port has no yt-dlp
 (`settings_window.rs`: "No yt-dlp: links to video sites are not resolved by this port"), so in the reference's own
 terms `buffered` is 0 here and `SeekBar.qml:40 visible: b > root.f` never shows the bar. Taking the value from
 libVLC's own buffering event would be a source the reference never reads and would flash the bar on every local
 file that opens. Her decision, 26 December 2026: leave it out and record it here.

 **The seek tip is the reference's black box.** `SeekBar.qml:102-107` draws `#seekTip` as `color: "#000000"` with
 white text at 11px, `width: tip.implicitWidth + 12`, `height: tip.implicitHeight + 4`, and `y: -28 - height + 18`,
 which puts its base 10 px above the Item's top - 12 px above the track, the track sitting 2 in. The port drew
 panel3 with `theme.text` in a fixed 56x22 box 9 px above the track. It is the reference's box now, measured on the
 frame: `kc8-1-tip-chapter.png` (v0.9.4) has the black box 18 tall (the 11px line + 4) whose base reads 12 px above
 the track top at x 700, against `kc7-1-tip-chapter.png` (v0.9.3) where the panel3 box sat 9 px above it.

### 0.9.4 - the folded groups (Collapse) in the quick panel's video tab
 **`controls/Collapse.qml` is ported.** The head is 40 tall with the label 12 in from the leading edge in the muted
 colour and a chevron 12 in from the other edge, turned a quarter once the group is open (rotation 90, the 150 ms
 animation is not drawn - the port has no rotation tween and the frame settles), and the whole band toggles the
 group. The body is a Column 12 in from the page's edges inside a `radius: 8`, `Theme.alpha(Theme.panel2, 0.5)` box,
 and the group's height is the head plus the body plus 10 when it is open, which is where the box's bottom edge
 sits. `PanelState.groups` holds what the reader chose per group id, `Row.group` tags the rows a Collapse folds,
 and a search opens every group, as `searching` does in the reference. The video tab carries its two groups:
 `QuickPanel.qml:159` (Hue, Gamma, Sharpen, Film grain) and `QuickPanel.qml:166` (Negative, Posterize, Grayscale,
 Sepia intensity, with 8 px above its head from `QuickPanel.qml:165`). Their four labels are in `i18n.rs`.
 Measured on `kc16-2-closed.png` (v0.9.4): the video tab ends at the two heads «إظهار الإعدادات» and «مؤثرات
 الألوان», 48 apart, no filter row under them; `kc16-3-open.png`: a click on the first head turns it to «طي
 الإعدادات», the chevron turns, and «تدرج اللون» with its slider is drawn inside the group.
 **Found while capturing, not fixed:** in the player view a click on any of the quick panel's four tabs closes the
 panel instead of switching it (`kc10-0-panel.png` shows it open, `kc10-1-video.png`, `kc11-1-video.png`,
 `kc12-1-click78.png` and `kc13-2-closed.png` show it gone after clicks at y 72, 78 and 96). The same click works
 in the browser view, where these frames were taken. The panel's close check tests `quick_rect.contains(press)`
 and the press in the tab strip is being read as outside; that is its own row.

### 0.9.4 (2) - the quick panel's tabs, and the folded effect rows
 **A press on the quick panel no longer closes it in the player.** `PlayerView.qml:262-266` (#98) closes the quick
 settings on a press on the picture, and the port tested that press against the picture's rect alone - which spans
 the whole window in the player, under the panel. The reference's panel is a popup above the picture, so the
 picture's MouseArea never sees a press that lands on it. `quick_panel_rect()` is now one function used by both the
 drawing and that handler, the press inside it is left to the panel, and the panel's own `toggle` is untouched:
 `QuickPanel.qml:15` `toggle(t)` closes on the same tab and switches on another, which is what the port already
 did. Measured: `kc17-1-videotab.png` (v0.9.4) - in the player, a click on «الفيديو» switches the panel to the
 video tab and it stays open; `kc10-1-video.png` and `kc11-1-video.png` are the same click before the fix, with
 the panel gone.
 **The equalizer, the compressor, the reverb and the widening are folded.** `EffectRows.qml:21-41`, `:42-47`,
 `:48-53` and `:54-59` put each set of sliders in a Collapse: the switches stay outside, the sliders fold. In the
 quick panel's Audio tab the equalizer's eleven bands, the compressor's six, the reverb's five and the widening's
 four start closed, with the reference's own labels (`vertical: false` gives "Expand settings" / "Collapse
 settings"); on the settings page's Audio page the equalizer is the upright eleven in a Collapse that starts open,
 "Close equalizer" / "Open equalizer" (`vertical: true`). Measured on `kc19-1-audio-closed.png` and
 `kc19-2-audio-open.png` (v0.9.4): closed, the Audio tab shows the «موازن الصوت» switch and the head «إظهار
 الإعدادات» with no band under it; a click on the head turns it to «طي الإعدادات» and draws the eleven bands
 (Preamp 12.0 dB, 60 Hz, 170 Hz, 310 Hz, 600 Hz, …) inside the group's box, which spans the panel's 12 px inset.
 The head is a row of its own group (`g(n, …)`, not `r(…)`): the group's default open state is read from the head,
 and the head carries the box's top corners. `kc20-1-effects-closed.png` (v0.9.4) shows the Audio tab's three
 Effects heads closed with their boxes, and `kc20-2-settings-audio.png` the settings Audio page's equalizer open
 by default («إغلاق المعادل», the eleven upright sliders inside the box).

### 0.9.5 - "Sound only" is a live row
 **VideoPage.qml:19 `Toggle { path: "audioOnly" }`.** The row was drawn dead (`settings_window.rs:648`), but the two
 halves behind it were already in the port: `open_options_len` pushes the reference's own `:no-video` on Windows
 (`:vout=dummy` on Linux, her decision of 24 December, because this box's libVLC 3.0.16 ends the input on
 `:no-video`), `opts_watch` reopens what plays when it changes (`Engine.qml:103`), `player_view.rs:66-67` leaves the
 picture out (`PlayerView.qml:17 showVideo`), and the quality pill now hides with it (`ControlBar.qml:67`
 `&& !Settings.values.audioOnly`, `main_window.rs:1689`). Only the row was missing, so it is `Kind::Toggle` now.
 Measured: `kc22-1-soundonly-on.png` (v0.9.4 tree, the row live in Settings → Video) and `kc22-2-player.png` - with
 it on, `long.mp4` plays with no picture, the stage colour showing (#d9d8d6 in the light theme, as
 `PlayerView.qml:20` draws it), the timeline at 00:00:25 and the pause button still there.

### 0.9.6 - the graphics card row
 **PerformancePage.qml:15-19.** The row was drawn dead (`settings_window.rs:736`, `R_GPU`). It is the reference's
 own: `Select { options: [[0,"Let Windows decide"],[1,"Power saving"],[2,"High performance"]]; value:
 System.gpuPreference(); onPicked: v => { if (System.setGpuPreference(v)) { value = v; ctl.osd("Applies after a
 restart of Vela") } } }`, and `System::setGpuPreference` / `System::gpuPreference` (`qt/src/system.cpp:203-224`)
 write and read `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`, one string value named by the program's own
 path and holding `GpuPreference=1;` (power saving) or `GpuPreference=2;` (high performance); 0, "Let Windows
 decide", deletes that value. The port now does the same, in `src/gpu.rs`, through `RegSetKeyValueW` /
 `RegDeleteKeyValueW` / `RegGetValueW` on the same key, with the same `GpuPreference=(\d)` read back, and the row is
 `Kind::Gpu` (`settings_window.rs:739`), which shows the value Windows holds and, when a pick is written, shows the
 reference's own line over the window through `out.osd`. The reference's `shown: Qt.platform.os === "windows" &&
 !System.store` is the row's `#[cfg(target_os = "windows")]`: it is in the Windows exe and not in a build for
 another system, which is what the reference does too. Off Windows `setGpuPreference` returns false there and here
 (`system.cpp:214`), so a pick changes nothing and says nothing.
 **Not measured here: the write itself.** This box has no Windows registry, so the registry value this row writes
 and reads back could not be exercised; what was measured is that the port builds for Windows with the row in it
 and that the rest of the tree is unchanged (64 tests, 0 fail, 2 ignored). She runs Windows and will see it there.

### 0.9.8 - the fonts you add, and three engines recorded
 **SubtitlesPage.qml:113-140 "Your fonts" is live.** The section was a note and a dead button. The reference keeps
 `customFonts` as a list of `{ name, file }`, copies every added file into the app ("They are copied into the app, so
 you can delete the originals."), lists one 36px row per font on `Theme.track` with a subtitle icon, the name, and a
 trash button whose tip is "Remove", and puts the first added font in `subFont`. The port does the same:
 `fonts::add_files` reads the family out of the file's own name table (`fonts.rs:78`) and copies it to
 `<data>/fonts/`, the setting holds `name<TAB>path` per entry, `fonts::file_for` and `fonts::options` look there
 first (FontSelect.qml:9-15 lists the added fonts before the defaults - the port had its defaults first, which is
 fixed here too), the list is `Kind::CustomFonts`, the file picker is rfd with the reference's own filter
 (`.ttf .otf .woff .woff2`), and a file that is not a font gives the reference's "Not a valid font file: %1".
 Measured on `kc32-1-fonts-empty.png` (v0.9.7 tree): the section shows the reference's note and «إضافة ملف خط…»;
 and `kc32-2-fonts-added.png`: one row with the trash button, «DejaVu Sans» and the subtitle icon, with the button
 under it.
 **One difference kept:** the reference draws the name *in its own face* (`font.family: modelData.name`), a preview
 of the font; the port draws it in the interface face. The name is the same and the row is the same; the preview is
 not drawn yet.
 **Recorded as engines, not rows (her decision of 26 December):** «التحقق من التحديثات» - `System.checkUpdates(true)`
 (`AboutPage.qml:36-42`) downloads, installs and restarts the program; and the three clears on the privacy page -
 recent items, the thumbnail cache and the network log (`PrivacyPage.qml:13-27`) - each needs the list, the cache or
 the log the port does not keep, so each is a feature before it is a button. None of the four is a row that can be
 wired.
 **The OpenSubtitles token is kept in the clear, as the reference keeps it.** `opensubtitles.json` holds the base
 URL, the user's name and the session token, never the password (`open_subs.rs:154-163`); the password stays in the
 dialog's field and is cleared once the login succeeds (`search_subs.rs:264`). Her decision of 26 December: leave it
 as the reference has it.
 **The OpenSubtitles account is a block on the page, as the reference draws it.** `SubtitlesPage.qml:104-107`
 `OsAccount { subs: page.ctl.subs }` was a dead row with a "Sign in" button. `OsAccount.qml` is a paragraph that
 changes with the state ("not available in this build", "Logged in to OpenSubtitles as %1", or the invitation to
 sign in), then either Username and Password with a primary "Log in" (Enter in the password signs in too) or a ghost
 "Log out" once signed in, and the answer under them. The port draws that block (`Kind::OsAccount`,
 `settings_window.rs`), sharing one state with the search dialog (`search_subs::SearchSubs`) and the same fields and
 login (`search_subs::field`, `search_subs::start_login`); the login runs on a thread as it does there, and
 `SearchSubs::poll_login` takes its answer where the block is drawn. Measured on `kc45-fonts.png` (v0.9.8) with a
 key set: the paragraph, «اسم المستخدم» and «كلمة المرور» and the primary «تسجيل الدخول».
 **"Set as default player" opens the system's own page and answers, as the reference does.** `GeneralPage.qml:27-28`
 puts `ctl.setDefaultPlayer()`'s sentence under the row; `system.cpp:305-336` registers nothing. `src/default_player.rs`
 keeps the reference's three branches: Windows opens `ms-settings:defaultapps` and gives its "not registered" answer
 (this port is portable, so the reference's own second sentence applies), macOS gives the Finder instructions, and
 Linux looks for the app's `.desktop` file and runs `xdg-mime default` on its types. Measured on
 `kc44-default-note.png` (v0.9.8): the button is live and the Linux answer is drawn under it in Arabic.
 **The off state reads «معطّل» everywhere, by her decision of 26 December.** The toggle label under every switch
 (`i18n.rs:217`, drawn at `settings_window.rs:1079`) and the "Off" option of every select (`i18n.rs:201`) are
 «معطّل»; the prose that names that option follows («و«معطّل» يوفّر طاقة المعالجة», «أما «معطّل»: المعالج وحده»,
 «عند التعطيل:» in seven explanations), and the two OSD lines about repeat read «التكرار: معطّل» and «تكرار أ-ب:
 معطّل». «إيقاف» stays where the word is a command rather than a state: Stop, Pause, Stop recording, "Stop
 converting?", the third step of the A-B repeat shortcut, and the four shortcut names that describe what the key does
 ("Live subtitles on / off" and its three like it). The reference has no Arabic at all - its languages are en, nl,
 de, fr, es, it, pt and pl (`qt/src/i18n.cpp:10-13`, translations loaded from `:/qt/qml/VLCR/lang/<code>.json`) - so
 every Arabic word here is the port's, not a translation to match.

### 0.9.9 - sharp upscaling (Catmull-Rom, then RCAS)

**The chain is the reference's two shaders, line for line.** `PlayerView.qml:124-146` puts a `ShaderEffectSource` over
the picture and runs `shaders/upscale.frag` into a second texture, then `shaders/rcas.frag` over that with
`sharpness: 0.1` (:141); `PlayerView.qml:42-45` is the condition it runs under - `upscaling && videoWidth > 0 &&
item.width / videoWidth >= 1.05`, i.e. only when the picture is drawn at least 5% larger than its own width. The port
does the same two passes in `src/ui/upscale.rs`: `upscale.frag`'s nine texel reads and its weights (:1-40) and
`rcas.frag`'s four-tap contrast-adaptive sharpen with `SHARPNESS = 0.1` (:1-46), the first pass into an offscreen
texture the size of the picture's rect, the second over the same clip rect `video_shader.rs` draws the picture in. The
GLSL is kept as GLSL through `egui_glow`'s painter; nothing is re-derived on the CPU. The condition is the port's own
copy of the reference's arithmetic (`upscale::wanted`), and the picture path that does not use the shader keeps its
per-pixel work as it was, with the sampler's filter changed from NEAREST to LINEAR so the two paths draw the same
picture when the chain is off (the reference samples LINEAR too).
**The row is where the reference draws it.** `QuickPanel.qml:154` is `Filters { }` inside the video tab's flicker,
with «رفع الدقة الحاد» as its first row and the three sliders (السطوع, التباين, التشبع) under it; the port had the row
inside the folded group (`g(1, ...)`) and moved it out, so the switch is on the page with the sliders below it, as the
reference has it. Measured on `kc50-2-after.png` (v0.9.9): the switch is on and the picture under it is the sharpened
one.
**Difference 1, closed 28 December 2026: the chain and `gpuFilters` run together.** `PlayerView.qml:92` puts the
picture's own `ShaderEffect` on when any of the colour filters is set, and the upscale's `ShaderEffectSource` sits over
that same picture, so in the reference the filters' output feeds the upscale. The port used to draw one at a time
(`shader_on = video_shader::wanted(...) && !upscale_on`), and a picture that was both filtered and upscaled came out
unfiltered. The chain now carries the colour filters in its own pass 0 and `video_shader` stands down while it runs,
which is the reference's order. Measured (sepia 100, still picture, glyph box 293..650 x 246..436): filters only edge
4.99, filters with the sharp upscaling 5.71 (+14%), colour unchanged (R-B 38.56 -> 38.80), 12,066 pixels of the glyphs
different.
**Difference 2, closed 28 December 2026: the chain follows rotation, zoom and mirror.** The reference's
`ShaderEffectSource` covers the picture item and the transform is applied to the item, so the upscale follows the
rotation, the zoom and the mirror. The port's `upscale::draw_quad()` was written for that in 0.9.45 and never switched
on: the note here said its third pass "draws nothing at all", measured with a solid red fragment shader. That note was
wrong for this build. Measured again on a still picture (160x120, "0.9" in 44px, held 30 s) turned 90 degrees:
- upscaling off: whole-frame edge strength **1.64**; on: **1.70**, and the 3x crop of the "0" shows the soft grey edge
  of the before against the hard stroke of the after (`rot_sharp_pair.png`, before on top).
- the same pair on a moving pattern (320x240 test card): **2.09** -> **2.25**.
The picture is drawn in the right place and the right way round at 90 degrees, and the sharpening rides on it. The
upright path was measured the same day as the control: **1.75** -> **1.86**, so the chain is not a no-op that happens
to look sharp.

**The frames, and what the earlier pair did not show.** `kc48-1-before.png` and `kc48-2-after.png` were taken on a
moving video at 00:00:19 and 00:00:22 - different content, so the numbers taken from them (4.48 -> 4.69) measured two
different pictures and proved nothing. The pair shipped here is `kc50-1-before.png` and `kc50-2-after.png`, both from
one still video (`still.mp4`, a single 160x120 picture held for 60 s), so the content is identical and the only thing
that changes is the switch. Measured on the same box (418,30)-(640,130) of both: mean edge strength 10.03 -> 10.78,
max 244 -> 255, and the zoomed crops (`kc50-1-before-crop.png`, `kc50-2-after-crop.png`, the same box at 4x) show the
soft grey edge of the "0.9" in the before and the hard dark stroke in the after.
**The first pass draws the picture the other way up.** The offscreen texture's first row is its bottom, so with the
same orientation in both passes the picture came out upside down (measured on `kc49-2-after.png`, v0.9.9, where «0.9.9»
sat at the bottom of the stage). The first pass now draws it flipped and the second reads it back the right way round.

### 0.9.10 - the reader's engine is SAPI, the reference's is WinRT

**Her decision of 26 December, and what it costs.** The reference asks Qt TextToSpeech and leaves the engine to Qt
(`ReadAloud.qml:26` `engine: ttsEngine`, which is null unless `VLCR_TTS_ENGINE` is set, `main.cpp:207`). Qt's own
default on Windows is the WinRT engine - `Windows.Media.SpeechSynthesis`, priority 80 in Qt's plugin metadata, the
narrator voices - and SAPI only when Qt itself is built with MinGW (doc.qt.io/qt-6/qttexttospeech-engines.html). This
port calls SAPI (`ISpVoice`) directly: the same voice names on a Windows 10/11 machine, because the OneCore voices are
registered for SAPI as well, but at SAPI's own quality, which Qt describes as "a limited selection of voices, with
reduced quality compared to the winrt engine". It is recorded here as a difference, not as the reference's behaviour;
if the voice turns out to be poor in her ear the WinRT engine is its own cut, not a change to this one.
**One row drawn where the reference hides it - closed 28 December 2026.** SubtitlesPage.qml:95 gives the Voice row `shown: !!readSec.ra`; this port drew it always, with the one entry «افتراضي النظام» and a reason note under it. The row is now left out of the plan when the run has no speech engine (`tts::engine_available()`), which is the reference's own `shown`, and the frame of Settings → Subtitles on a machine with no engine starts at «قراءة الترجمة بصوت عال».

## Picture-in-picture (#143) and the slider's axis

- **PiP, the main window.** `Main.qml:627` `videoSink: win.pipOpen ? null : playerView.video.videoSink` and
  `Main.qml:630` `extraSink: win.pipOpen ? pip.video.videoSink : …`: with PiP open the main window is sent no frames and
  the small window draws them. `qt/qml/player/PlayerView.qml:165-174` is the panel the main window shows instead - a
  black rectangle over the picture, a centred column, `Playing in picture-in-picture` at 15px `#ffffff`, 14px gap,
  then a default Button (`Back to this window`) that calls `togglePip()`. The port painted the picture there whatever
  `pip.open` was, so the film ran in both windows; 0.9.33 draws the reference's panel and its button closes PiP.
- **The title-bar PiP button is gone, at the user's request.** The reference offers it (`Main.qml:1016-1031`, with the
  `titlePip` setting); the port now draws no button there. The right-click menu row (`Main.qml:1251/1298`) and the
  `I` key (`Playback.qml:426`) still open it, and the `titlePip` setting is untouched.
- **A slider with `box: true` had no track.** Slider.qml keeps the track under the box; the port's value-box path
  returned before drawing it, so the subtitle delay, speed and duration sliders showed a box and nothing to drag.
  Measured before the fix: every pixel where the track belongs was `#1e1e1e` (the panel), with not one `#0a0a0a`.
- **The slider's axis is not mirrored in Arabic.** Slider.qml:87-91 places the thumb at
  `x: 2 + (track.width - 4) * p - width / 2` and Slider.qml:96-99 reads a press as
  `min + clamp((x - 2) / (width - 4)) * (max - min)`, in the item's own coordinates; nothing in qt/qml sets
  LayoutMirroring. The port had put the low end on the right for RTL. 0.9.33 reads the file: -60 sits at the left end
  (thumb x 22-29 of a 24-393 track), +60 at the right (x 388-393), and a drag to the right raises the value.

## Subtitle sync (#174)

- **The detector is the reference's.** `qt/src/subsync.h`/`subsync.cpp` load Silero v6.2.0 in whisper.cpp's GGML form
  (`qt/CMakeLists.txt:101-102`, the model embedded as `:/vad/silero.bin`). The port does the same through `whisper-rs`
  (`WhisperVadContext`), with the same model file embedded in the exe and written to a temp file on first use - the
  package is still one exe and one source folder, with no side files to install.
- **The thread count is the reference's, and it is not a detail.** `subsync.cpp:126` sets
  `n_threads = clamp(idealThreadCount / 4, 1, 2)`. Measured here: ten windows take 1 ms on one thread and 750 ms on
  two, on a machine with one core - ggml's pool spins with no core to run on. With the reference's count the detector
  runs at ~48x realtime on a single core.
- **Where the delay lands is the reference's own path.** `Subtitles.qml:199-215` sets `sb.delay` and nothing else;
  it does not call `player.setSpuDelay`, so the port does not either. The delay is read where the cues are picked
  (`Subtitles.qml:232`, `t = player.time / 1000 - delay`), which is the quick panel's delay slider as well.
- **The fit is `best_fit()` line for line**: `BIN` 0.05 s, `filled()`, the radix-2 FFT with the reference's own twiddle
  table, `C *= conj(S)`, the ±60 s window (±600 s for half an hour or more), the onsets tie-break, the six rates
  (`1.001`, `1/1.001`, `25/23.976`, `23.976/25`, `25/24`, `24/25`) and the same acceptance
  (`r >= 0.25 && r >= other*1.25 + 0.02`, or `r >= 0.13 && z >= 5.5` for a whole film).
- **Not ported yet: the four-way split.** `subsync.cpp:196-214` listens in up to four ffmpeg parts at once; the port
  reads one stream in order. Same sound, same spans, less parallelism - it matters on a many-core machine, not in the
  result.
- **Measured end to end**: a 48 s speech file whose cues sit 2.5 s late comes back as `-2.1 s` (r 0.611, z 4.35). The
  missing 0.4 s is the detector announcing a speech block a few tenths after it starts, which the reference reads the
  same way.

### 0.9.37 - the added font's own name in its own face

**SubtitlesPage.qml:123 `font.family: modelData.name`.** 0.9.8 recorded this as the one difference kept in "Your
fonts": the row drew the font's name in the interface face instead of the font's own. The row now asks
`theme::ensure_preview_font` for a family built from the file itself - the added face in front, the interface's own
list behind it, so a glyph the added font lacks still comes out - and draws the name in it, elided inside the row's
text box. The atlas is rebuilt only when the row's font changes, never per frame. A file that cannot be read as a
font falls back to the interface face, which is what the row drew before.
**Measured 28 December 2026, and the first shape of it was wrong.** The single "preview" family was re-installed for
each row, and with two fonts on the page both rows came out in the second font's face (a Quicksand row drawn in DejaVu
Serif - `v_font_zoom.png` of that frame). It is now one family per font (`preview:<name>`), every added font built in
one atlas before the first row is drawn: the frame shows «Quicksand» in Quicksand and «DejaVu Serif» in DejaVu Serif
beside it.

### 0.9.38 - the picture that never arrived with the VLC that ships

**Her report, 27 December 2026 (0.9.36):** with the bundled VLC, a file opened and played its sound and showed no
picture at all - the picture area showed the cat. Reproduced and closed on Linux with the same code and a real
libVLC (3.0.16, unpacked from Ubuntu's own packages, `YPLAYER_VLC` pointing at it): there the file plays, the first
picture arrives 271-448 ms after the open, and three frames taken 1 s, 3 s and 5 s in differ (RMSE 0.240 and 0.239).
So the port's own path is sound; the difference is the Windows decoder.

**Two changes, both recorded as departures from the reference.**
1. `plugins/d3d11/libdirect3d11_filters_plugin.dll` (and `d3d9/libdirect3d9_filters_plugin.dll`) join the shipped
   set. VLC's hardware decoder hands its surfaces to a filter module, and that module was not in the folder, so
   `:avcodec-hw=d3d11va` - the reference's own option on Windows - had no way to deliver a picture to the vmem vout.
2. A way back that does not need her to change anything: when a file was opened with hardware decoding asked for,
   three seconds have passed, and not one picture has arrived, `poll_player_state()` opens the same file at the same
   place again with `:avcodec-hw=none` and writes `video: no picture after N s with hardware decoding - reopening ...
   on the processor` to the log. It happens once per open, never when a picture is coming, and it is the one place
   the port decides something the reference does not.

**Not yet measured on Windows.** What is measured here: the Linux build plays the same file with a real libVLC
(frames above), and the Windows build of 0.9.38 compiles with both changes in it.

### 0.9.41 - decoding on the processor by default, and the timings that find the block

**Her decision of 27 December 2026:** this port decodes into memory (vmem, RV32), so every picture reaches the
processor in the end; asking the graphics card for it only adds a GPU -> CPU step with nothing gained. Automatic is
now the processor on Windows (`:avcodec-hw=none`); `d3d11va` and `dxva2` stay, asked for by name in Settings ->
Playback -> Decoding, as the experiment they are. `:avcodec-threads=1` still rides with them, as the reference has it.

**Four modules the set was missing**, found by reading the modules a real run loads (libVLC's own log,
`YPLAYER_VLC_LOG=1`): `video_chroma/libyuvp_plugin.dll` (the yuvp converter), `stream_filter/libcache_read_plugin.dll`
(the input's read cache), `stream_filter/librecord_plugin.dll` (the port's own recording) and `meta/libtaglib_plugin.dll`
(the tags the reference reads). The rest of the loaded set - avcodec, vmem, swscale, freetype, mp4, filesystem - was
already in the folder.

**The timings that are meant to find the block she sees on Windows** (a file that starts playing after about 20 s, and
a window that stops for 12): `open: the whole open took N ms`, `vmem: the display callback took N ms` when it passes
30 ms, `picture: the texture upload took N ms` when it passes 30 ms, and once a second `vmem: N locks, M displays`,
which tells a picture that stopped arriving from one the window stopped uploading. On Linux with the same code and a
real libVLC the same lines read: whole open 13 ms, first picture 456 ms, 25 locks and 25 displays a second, and
neither warning.

### 0.9.42 - the count that says whether the window takes the pictures

Her log of 0.9.41 (Windows) shows libVLC handing over 670 pictures in fifty seconds and the window drawing none of
them after the first. Two counts now go to the log once a second:

    draw: N pictures taken by the window, M handed over by libVLC

`N` counts the pictures `player.frame()` has a new one waiting for (`frame_pending()`, which reads the same
generation `frame()` compares), `M` is `vmem_counts()`'s display count. On Linux with the same code they read 113 and
113, 138 and 138, 164 and 163 - the window takes every picture libVLC hands over - and the frames taken 4 s and 7 s
in differ (RMSE 0.270). A machine where `M` climbs and `N` stands still has the fault in the handover between the
callback and the draw, not in libVLC.

### 0.9.43 - the frame the grid kept rejecting, and the window that would not close

**Her log of 0.9.42 (Windows):** `draw: 918 pictures taken by the window, 507 handed over by libVLC` while the
picture stood still, and the window not closing at all after the click on X.

1. `frame()` returned `None` every time even though a newer picture was waiting: with a refresh grid known, the
   frames are released by their own refresh, and a grid that keeps rejecting them - a refresh measured wrong, or a
   vsync thread that has stopped - leaves the newest picture waiting for ever. The quarter-second rule the reference
   has only ever looked at the frames queued in `due`. It now applies to the newest picture too: past 250 ms it is
   shown whatever refresh was worked out for it, and the first time it happens the log says
   `pace: the grid rejected every frame for N ms - the newest picture is shown anyway`. That is a departure from the
   reference's `deliver()` and it is here on purpose: a frozen picture is worse than one shown at the wrong moment.
2. **Closing** waited on libVLC: `on_exit` dropped the player on the window's own thread, and shutting libVLC down
   waits for its picture callbacks, which can be waiting for that very thread. The player is now handed to a thread
   of its own (`exit: libVLC is being shut down on a thread of its own`, and `exit: libVLC is down (N ms)` when it
   returns) and the window goes without waiting for the answer.

Measured on Linux with the same code and a real libVLC: 25 pictures a second, `draw: 165 ... , 166` (the window
takes every picture handed over), frames taken 4 s and 7 s apart differ (RMSE 0.271), and the process exits cleanly
on SIGTERM with no wait.

### 0.9.45 (2) - the added font's name in its own face, measured

Difference #8 of the 0.9.8 round is closed. `theme::ensure_preview_font` builds an egui family from the added file
itself (the added face in front, the interface's own list behind it, so a glyph it lacks still comes out) and the row
draws the name in it, elided inside its box; the atlas is rebuilt only when the row's font changes. Measured on a
frame of Settings -> Subtitles -> Your fonts with two fonts added (`t4.png`, the rows cropped and enlarged 3x in
`fontzoom.png`): "DejaVu Sans" is drawn in a sans face and "Liberation Serif" in a serif one - the serifs on the L,
the i, the b and the S are visible at 3x - so each name carries its own font and not the interface's.
**Test hook, not behaviour:** `YPLAYER_OPEN_SETTINGS=<page>` opens the settings window on that page at start-up, so a
frame of a page can be taken on a machine with no window manager to click with. Nothing reads it unless it is set.

### 0.9.45 (3) - sharp upscaling on a turned picture: written in 0.9.46, switched on in 0.9.47

Difference #1 of the 0.9.9 round (the chain stands down with rotation, zoom or mirror) has its code: `upscale::draw_quad`
runs the same two passes into a second target and reads it back through four corners with a third small program.
The note here said it was **not switched on** because the callback drew nothing and the picture came out black
(`upscale quad: callback for 1344x1176 ...`, framebuffer complete, no GL error). **That reading was wrong for the build
in hand: switched on in 0.9.47, the chain draws the turned picture correctly.** Measured on a still picture turned 90
degrees: whole-frame edge strength 1.64 with the upscaling off and 1.70 with it on, the same pair on a moving test card
2.09 -> 2.25, and the upright control 1.75 -> 1.86.
**Next step:** the third pass is the suspect - either its program's state or the target it writes to. The alternative
that avoids a third program entirely: hand the sharpened texture to egui (`register_native_texture`) and draw it with
the same mesh the unsharpened picture uses.

**0.9.45 (3), second measurement.** The third pass was given a fragment shader that outputs solid red, and no red
appeared anywhere: the draw call itself is not rasterising, so the fault is the state the quad is drawn with (its
VAO/attribute setup or the target), not the sampling of `mid2`. The wiring stays off. The next cut is to build the
quad's buffer and attribute state inside the draw, on the VAO the working passes use, and to log one pixel of the
screen after each of the three passes.

**0.9.45 (3), third measurement - the pipeline works.** The third pass, given fixed corners (10..210 px) and a solid
red fragment shader, paints red where those corners say. So the draw call, the VAO, the program and the framebuffer
are all sound (`fbo 0`, viewport `[0, 0, 1178, 736]`, `info.screen_size_px` the same). What fails is the four
transformed corners: with them the quad paints nothing, while the mesh path draws the same corners correctly. The
next cut is to log the four NDC vertices the callback builds beside the mesh's own vertex positions for the same
frame, and to check the callback's clip rect against them (egui scissors a paint callback to its `rect`).

**0.9.45 (3), fourth measurement - it draws, and the cause was two things.** With the real corners the quad painted
nothing until `CULL_FACE` was turned off and the two triangles were given as a, b, c / a, c, d: a turned box winds its
corners either way round depending on the angle, so culling threw the polygon away. The pass then still came out black
because `draw_quad` never set the source texture's filters: GL's default minification filter is mipmap-based and the
texture has no mipmaps, so it was incomplete and every sample read black - `draw` sets those four parameters and
`draw_quad` did not. With both fixed the sharpened picture follows the transform (measured on `still.mp4` at 20 deg and
zoom 1.3: 22351 pixels differ from the mesh path inside the picture's box x 307..934, y 216..719, and steep edges (over
60 levels) rise from 896 to 1633 across and from 1678 to 2615 down; at 200 deg and at mirror + 15 deg the picture is
drawn turned and mirrored with the text the right way round). Switched on in 0.9.46.

### 0.9.46 (1) - the Voice row in the subtitle settings says why it has nothing (difference #11)

The speech engine is ported (`src/tts.rs`: speech-dispatcher on Linux, SAPI on Windows), but the "Voice" row of
Read aloud was a live select drawn from `voice_options()`. On a machine whose engine has no voices that is an empty
box with nothing to say for itself, which is what #11 saw. The row now asks the engine (`tts::engine_has_voices()`):
with voices it is the reference's own Select, without them it is the same field drawn disabled (the port's shape for
a control with no engine) and its reason sits behind the row's ⓘ - "No voice engine on this system: there are no
voices to choose, so reading aloud stays off." The old table row that claimed reading aloud was not ported at all is
gone: it was no longer true.

SAPI's voice list is read from every place Windows 10 and 11 keep one - `HKLM\SOFTWARE\Microsoft\Speech\Voices\
Tokens`, `HKLM\SOFTWARE\Microsoft\Speech_OneCore\Voices\Tokens`, the 32-bit view of the first, and the same two under
`HKCU`, where a language pack installs them - instead of the first two only. Measured here (no speech-dispatcher on
this box): the row is drawn disabled and its ⓘ shows the sentence, frame `sub_info2.png`. **Not measured on Windows:** this box
cannot run the Windows build, so the number of voices SAPI answers with there is still unmeasured - the log line
`tts: SAPI, N voices` is where it will show - and if it is zero the row says so honestly instead of standing empty.
The 32-bit view (`HKLM\SOFTWARE\WOW6432Node\Microsoft\Speech\Voices\Tokens`, where 32-bit installers put their
voices) is read too, with the other four places.

### 0.9.46 (2) - the chain and the colour filters: the plan, which 0.9.48 turned into code (closed, see difference 1)

The reference runs both: `PlayerView.qml:92` colours the picture, and the upscale's `ShaderEffectSource` sits over the
coloured item, so the sharpening reads a picture that has already been through the filters. The port must not
approximate that order (colour per Catmull-Rom tap, or colour after the reconstruction, are both different pictures),
so the chain gains one pass at the source's own size:

    pass 0  the source, coloured by videofx.frag's own arithmetic, into a source-size texture
    pass 1  Catmull-Rom from that texture into the box  (as now, from g.src)
    pass 2  RCAS                                        (as now)
    pass 3  the four corners                            (as now, works since 0.9.46)

Pass 0 reuses `video_shader`'s program and uniforms - the same shader the per-pixel path is checked against - so the
colours cannot drift between the two paths, and it costs one draw at source size (320x240 on the test still, 1920x1080
on a film) against a box-size pass. `player_view.rs` then stops excluding the two: with `gpuFilters` on and the chain
wanted, the chain draws and `video_shader` does not draw on top of it. Proof owed, on `still.mp4` with a strong
contrast and saturation set: four frames - neither, filters only, chain only, both - where "both" must equal "filters
only" sharpened, and the coloured-but-unsharpened frame must show the same colours as the per-pixel path within the
step measured before (0.68 % of pixels, up to 40 steps, at scaled sharp edges only).

**0.9.46 (2), first measurement - the colour filters work on both paths, and the first reading of the frames was
wrong.** With `vf.sepia` 100 and everything else neutral, on a still colourful picture (`colourstill.mp4`, one testsrc2
frame held 20 s), the picture's mean colour in the picture's box is 158.1 / 146.4 / 115.2 - red over green over blue -
against 160.9 / 171.6 / 136.3 unfiltered, and the same two numbers with `gpuFilters` off and on. That is the two paths
agreeing, as they were built to. An earlier reading here claimed the filters did nothing: it compared `gpuFilters` on
against off, and both frames were filtered, because the per-pixel path applies the filters whether or not the shader is
on. The corrected reading is that the port colours a rotated picture exactly as the reference does - the colour work
happens before the picture is placed, so rotation cannot affect it.

**The one defect that measurement did find was in pass 0's own gate.** It asked `video_shader::up()`, which only
becomes true once that module has built its program, and the module only builds inside `draw()`. When the chain is the
one drawing the picture, nothing calls `draw()`, so the gate stayed false and pass 0 never ran - which is why "both"
equalled "chain" in the four frames of the first attempt. The gate has to try to build, not ask whether it already has.

**0.9.46 (2), closed: the chain colours the picture, measured.** With pass 0 in place and its gate fixed, the four
frames on `colourstill.mp4` (rotation 20, zoom 1.3, so the picture is drawn through its four corners) read, in the
picture's box:

    plain  (no filters, chain off)   mean 125.7 / 107.7 / 138.8
    filt   (filters, chain off)      mean 147.4 / 139.0 / 109.7
    chain  (no filters, chain on)    mean 125.6 / 107.7 / 138.8
    both   (filters, chain on)       mean 147.2 / 138.8 / 109.6

`both` matches `filt` to within 0.2 of a level in every channel, and differs from `chain` on 293 904 pixels - so the
colour is applied by the chain itself, and it is applied before the sharpening, not after: 6 731 pixels of 315 381
(2.1 %) differ between `both` and `filt` by more than 8 levels, and they are the sharpened edges and their halo (half
of them sit on a gradient of 8 or more in the unsharpened picture, the rest are the halo of a stroke). The filters
therefore colour the picture and the chain sharpens the coloured one, which is the reference's order
(`PlayerView.qml:92` then the `ShaderEffectSource`), and the two no longer exclude each other.

Two defects found and fixed on the way, both real: pass 0 was gated on `video_shader::up()`, which is false until that
module has built its program inside `draw()` - with the chain drawing, nothing built it, so pass 0 could never run; and
the chain was being handed the per-pixel path's already-coloured pixels, so the colour would have been applied twice
(measured before the fix: `both` mean 161.6 / 152.3 / 128.4 against `filt` 147.4 / 139.0 / 109.7). The chain now takes
the picture as it came when it colours it itself.

### 0.9.46 (3) - the audio effects are applied at open, not as the sliders move (#4, plan)

What the port already has: the Compressor, Spatial audio and Stereo widening rows with the reference's ranges, steps
and defaults (0.8.109), the filter list and every value handed to libVLC as media options at open, and the surround
switch (`surround`, `set_stereo` on the player, applied at open and when the switch is flipped).

The difference that is left: **the reference applies the audio effects to the running player.** `Engine.qml:23`
`applyFx()` calls `player.setAudioFx(...)`, and `vlcplayer.cpp:755` sets the variables on the instance and on its
`audio output` child (`var_SetChecked`, then `var_Create` + `var_SetChecked` when it does not exist yet), so moving a
slider is heard at once. The port passes the same values as `:audio-filter=…` / `:compressor-…=` media options, which
only take effect when the file is opened again. That is a real difference from the reference, and it is the substance
of #4.

What closing it takes, and why it is not small:
- libvlc.dll does not export the variable functions; they are in libvlccore (`var_Create`, `var_SetChecked`,
  `var_SetString`, `var_SetFloat`). The port would have to load libvlccore from the same place it finds libvlc - beside
  the program, in `exe\Vlc`, in `exe\vlc`, then the system - and degrade to today's behaviour with one log line when
  it is not there, so a package without it still plays.
- The instance pointer libVLC returns is a `libvlc_instance_t *` whose first member is the `libvlc_int_t` the
  reference casts to; the audio output child is found by name on that object (`vlc_object_find_name`), and the
  variables are set on both, exactly as `applyStereo()` already does for `stereo-mode`.
- The values have to be re-applied on every slider change and on every open, which means the effects block in
  `main_window.rs` grows a second entry point beside the media options.

How it will be proven without a sound card (this box has none): the log line naming each variable as it is set, and a
read-back of the same variables from the running player, which shows libVLC accepted them - the same standard the
0.8.109 measurement used, where the option string was the evidence.

### 0.9.46 (4) - the glitch at the start of the first video: the idle cat, fixed

Reproduced on `colourstill.mp4`, screenshots every 350 ms from launch: the first showed the pixel cat on the empty
stage, the second and every one after it the picture. The log put the first picture 399 ms after the open
(`first picture after 399 ms`), so what she saw was the idle art standing there for about four tenths of a second
until the first frame arrived. The cat itself stays - her decision of 23 December was revised and the cat and its meow
came back in 0.9.29 and 0.9.30 - so the fix is only about when it is drawn.

`player_view::show` now takes `opening`, which is `main_window`'s `opened_at.is_some()`: true from the moment a file is
opened until the first picture arrives (that is exactly the instant the existing log line fires and clears it). The cat
is not drawn while `opening` is true, and every other case is untouched - the idle stage, the mini player and the
preview box draw it as before.

Measured after the change, screenshots every 120 ms from launch on the same file: the player's stage is empty while the
file opens (no cat, title already the file's name) and the picture lands on the fourth shot; the log reads
`first picture after 297 ms`. Before the change the same window showed the cat.

**0.9.46 (5) - the first attempt at live audio effects, and why it is not in the tree.** `vlc_player::set_audio_fx`
was written the way `vlcplayer.cpp:748-760` does it - the filter list and every setting as `VAR_FLOAT` / `VAR_STRING`
variables on the media player, then again on its `audio output` child, which the port already finds with
`hold_child("audio output")` - and it ran once per frame, guarded by a signature so nothing is pushed twice. On this
box it did reach libVLC: the log reads `hold_child: 3 children`, `hold_child: matched "audio output"`, and
`audio fx: "compressor:spatializer" and 22 settings set on the player and its audio output` - and then the program
**segfaulted**. So the variables are accepted and something after them is not safe: the likeliest is the audio output
rebuilding its filters at that moment on a machine with no sound card (this box has none), and the next suspect is the
object lifetime - the reference holds the player object it was handed, while this call reaches the player from the UI
thread with no hold of its own.

The change was reverted, the tree is back to the committed state (0.9.46 plus the cat fix), the build is clean and
playback is unaffected (measured after the revert: `first picture after 324 ms`). Closing #4 needs a session that can
watch this properly: hold the objects before touching them, apply on the open path rather than every frame, and try the
audio output only when the machine has one. Not to be shipped until it has run without a crash.

**0.9.46 (6) - #4 narrowed to one call, and it is the audio output child.** After the first crash the attempt was
rebuilt with the corrections: the filter chain joined with a comma (libvlccore reads `compressor,spatializer`; the
reference's colon is one unknown name), `--aout=dummy` so an audio output exists on a machine with no sound card, the
values pushed only when they change, and finally a delay of about a second and a half so the audio output is not being
rebuilt at the moment its variables are written. Every variant crashed the same way, and the crash is always *after*
the write, in the audio output's own thread:

    compressor alone, dummy aout   -> segfault
    spatializer alone, dummy aout  -> segfault
    settings on the child, no filter list at all -> segfault
    the player object only, no child -> no crash (the run survives)
    delayed ~1.5 s after playback is steady -> segfault, a few seconds later

So the fault is not the filter list, not the values, and not the timing: **any variable write on the `audio output`
child from this port's thread takes the process down afterwards.** The player object itself is safe to write, and the
port already does that for `input-fast-seek` and `stereo-mode`.

What that means for #4: the effects stay as they are (media options at open, which work - measured in 0.8.109), and the
live application needs a different route than the reference's: either the write has to happen on libVLC's own thread
(the reference calls it from the Qt thread too, so this may be a difference between VLC builds), or the audio output
must be left alone and the filters changed through a public libVLC call, of which VLC 3 has none for the aout filter
chain. Removed from the tree, nothing shipped.

**0.9.46 (7) - #4 carried out the safe way: the file is reopened with the new effects.** The hypothesis that the port
ends up with two copies of libvlccore was checked on this box first: loading libvlc and then the core by its absolute
path, and then the same file again, leaves **one** mapping in `/proc/self/maps` - the loader dedups by file, so on Linux
there is no second copy, and the crash was reproduced with that single copy. (On Windows the same check cannot be made
here; the port already loads the core from the directory libVLC itself came from, by absolute path, which is the case
that cannot produce a second copy either.) So the crash is not the two-copies kind, and writing the audio output's
variables stays off the table.

What is in its place, and it is what the reference's effect amounts to: a change to the compressor, the spatial audio
or the widening settles for about a second, and then the file is reopened at the place it is at with the new options
(`audio fx: reopened <file> at <ms> with the new effects`). Measured on `test20.mp4` with `--aout=dummy`, the
compressor switched on 3 s into playback: `hook: compOn turned on` at 295.155, `audio fx: reopened /tmp/test20.mp4 at
17650 ms with the new effects` at 301.380, no crash, the picture carries on, and the queue moved to the next file when
the first ended. The cost is the second the reopen takes, which is the trade the difference is worth.

Also corrected: the filter chain handed to libVLC is now comma separated (`compressor,spatializer`). libvlccore reads
`audio-filter` as a comma-separated list (`var_InheritString` then `vlc_split` on ','), so the colon the reference uses
is one name nobody has - which means the port's own audio filters may never have been built at all. Whether the
reference's filters work is not something this box can hear; it is written down as the reason for the change.

### 0.9.46 (8) - #168, the bars while the window grows: not a flash in this port, but a different behaviour

The reference's commit `7730196` (Full screen: the mouse shows no bars while the window still grows, #168) guards the
mouse-edge trigger for 400 ms (1100 ms on macOS) after entering full screen. What it guards against exists only because
of how the reference enters full screen: `Main.qml` `onFsModeChanged` sets `fsTop = fsBottom = false`, so the bars go
away at once, and then the `HoverHandler` (Main.qml:1340-1352) brings them back the moment the pointer is within 60 px
of the top edge or 90 px of the bottom - and while the window is still growing, a pointer that happens to sit near an
edge does exactly that, twice, which is the flash.

This port does not do that. `main_window.rs` keeps `fs_hide_at` and pushes it forward on every frame that is not full
screen, so the first full-screen frame finds it still in the future: the bars are shown when full screen starts and stay
for `hideCursorDelay` (2.5 s by default) before sliding away. A pointer at an edge inside the first 500 ms only extends
that time; nothing is hidden yet, so nothing can flash. **No guard was added**, because in this behaviour it would be
dead code.

**Closed in the same round, at her word ("بحال الأصل"):** the port now does what the reference does. Entering full
screen hides both bars at once, the edge trigger is ignored for 400 ms (1100 ms on macOS) while the window grows, and
after that the pointer near the top edge (60 px) or the bottom one (90 px) brings them back, staying `hideCursorDelay`
after it leaves. The decision lives in one function, `fs_bars`, and a unit test prints the state table - 100 ms steps,
three pointers, entering full screen at t = 0, `hideCursorDelay` 2.5 s:

    -- pointer in the middle, never moves
       t = 0.0 s   at edge: false   top bar: false   bottom bar: false
    -- pointer at the top edge during the first 200 ms (the case #168 is about)
       t = 0.0 s   at edge: true    top bar: false   bottom bar: false
    -- pointer at the top edge from 1.0 s to 1.5 s, then away
       t = 0.0 s   at edge: false   top bar: false   bottom bar: false
       t = 1.0 s   at edge: true    top bar: true    bottom bar: true
       t = 3.9 s   at edge: false   top bar: false   bottom bar: false

No row anywhere shows a bar appearing before the guard has passed, which is the proof #168 asks for. (`cargo test
fs_bars_tests -- --nocapture` prints it.)

**Each bar on its own edge, as the reference has it.** `fsTop` and `fsBottom` are separate there, and they are
separate here now: two hide times, the guard applies to both, and the pointer at the top brings the top bar only. The
state table, from the same test (`cargo test fs_bars_tests -- --nocapture`):

    -- pointer in the middle, never moves
       t = 0.0   top false bottom false   ->  top bar: false  bottom bar: false
    -- pointer at the top edge during the first 200 ms (the case #168 is about)
       t = 0.0   top true  bottom false   ->  top bar: false  bottom bar: false
    -- top edge 1.0-1.5 s, then away
       t = 0.0   top false bottom false   ->  false  false
       t = 1.0   top true  bottom false   ->  true   false
       t = 3.9   top false bottom false   ->  false  false
    -- bottom edge 1.0-1.5 s, then away
       t = 0.0   top false bottom false   ->  false  false
       t = 1.0   top false bottom true    ->  false  true
       t = 3.9   top false bottom false   ->  false  false
    -- top 1.0-1.2 s, then bottom 1.6-1.8 s
       t = 0.0   top false bottom false   ->  false  false
       t = 1.0   top true  bottom false   ->  true   false
       t = 1.6   top false bottom true    ->  true   true
       t = 3.6   top false bottom false   ->  false  true
       t = 4.2   top false bottom false   ->  false  false

Each bar appears only while its own edge is held (or within `hideCursorDelay` of leaving it), and each hides on its own
clock: in the last row the top bar goes at 3.6 s and the bottom one at 4.2 s, 2.5 s after each edge was left. No row
shows anything before the 400 ms guard has passed.

Not measured on screen: this sandbox cannot enter full screen at all (Xvfb with no window manager: winit's full-screen
request does nothing, checked with a `YPLAYER_FULLSCREEN` hook - the window stayed windowed, the title bar kept its
place, and every frame of the first second was identical). The evidence is the state table above, run from the same
function the player calls, not frames.

### 0.9.46 (9) - live subtitles: the reader, the overlay and the rows (#132)

`src/livesubs.rs` follows `livesubs.cpp`: ffmpeg pulls 16 kHz mono from the playback position, a worker transcribes
piece by piece with the port's own whisper-rs (first 8 s, then 15 s, never more than 28 s, never more than 75 s ahead
of playback), a piece keeps only the sentences ending a second before its end, segments Whisper is unsure about
(`no_speech_probability` over 0.6) and the model's descriptions ("[Music]") are dropped, and a seek past what is done
restarts the reader there with `abort_callback` set so the piece read for the place we left is thrown away.

Measured on a 40 s file made here (a still picture and 5 s of the JFK sample from whisper.cpp, then silence), model
`ggml-tiny.en`, language `en`, `--` on a box with **one core**:
- the reader starts, ffmpeg is pulled from 0.0 s, whisper runs with 2 threads of 1;
- the piece of 8 s is transcribed in about 22 s and gives two lines: `0.0s -> 3.0s And so am I fellow Americans.` and
  `3.0s -> 5.0s Ask not.` (the reference's own sample text, close but not perfect with the tiny model);
- the frame at 00:00:02, playback paused at 2.5 s, shows the first line drawn where a subtitle goes;
- a seek to 16.5 s logs `live subs: the reader starts again at 16.5s`, the pass in flight is aborted (whisper answers
  -6) and no stale line is emitted.

The rows are live: the Language list, Translate into English, and the model file. The V key starts and stops the
reader (`run_action`, the "liveSubs" action that existed in the table with nothing behind it). Not done yet: the model
download (size before, SHA-1 checked, `.part` then rename) and a browser for the model file - the setting is a path
for now.

**0.9.46 (10) - the model: where it goes, and the download (#132).** The models live in the user's own settings
folder, never beside the program: `%APPDATA%\yPlayer\whisper\ggml-<id>.bin` on Windows
(`C:\Users\<name>\AppData\Roaming\yPlayer\whisper\`) and `~/.local/share/yPlayer/whisper/ggml-<id>.bin` elsewhere -
the same folder that holds `settings.json`, through `settings::data_dir()`.

`livesubs::download` fetches from the same place the reference does
(`https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-<id>.bin`) into `<name>.bin.part`, hashing as it
arrives, and only renames when the SHA-1 matches whisper.cpp's published one; a cancel or any error removes the part
file and leaves nothing behind. The SHA-1 is this port's own (FIPS 180-4, checked against the two published vectors);
a crate for it would have been a dependency for forty lines. Measured end to end on this box: the `tiny` model
downloaded to `~/.local/share/yPlayer/whisper/ggml-tiny.bin`, 77 691 713 bytes, `sha1sum` `bd577a11…4ba92b5f` - the
table's own hash - and whisper.cpp loaded it (`whisper_model_load: type = 1 (tiny)`).

The rows: Model (the five of the reference with their sizes, the size in the label before anything is fetched),
Download the model, Choose a model file (the file picker, `.bin`), and the path box kept as the advanced option.

## OpenSubtitles: what was and was not run (2026-12-27)

The network was up on this box during this work (cargo fetched crates and the whisper model downloaded over
HTTPS), but there is no OpenSubtitles API key here: neither `OPENSUBTITLES_API_KEY` nor a `keys.json` beside the
binary. So the real search was **not** tried, and no download was tried either (a download needs an account on top
of the key).

What is proven instead: `tests/data/opensubtitles-search.json` is a recorded `/subtitles` answer, and
`open_subs::search_fixture_tests::the_recorded_answer_becomes_the_rows_the_dialog_shows` checks that the parser
turns it into the rows `SearchSubs.qml` draws — language, name (release, else file name), downloads, title, year
(number or string), the hash match, the hearing-impaired flag, and the file id a download needs.

The key rule is the reference's own (`subtitles.cpp:58-70`): the key comes from `OPENSUBTITLES_API_KEY`, else from
`keys.json` beside the program under the field `opensubtitles`. The reference's release workflow writes that file
from a GitHub secret, so its published build has a key; ours has no file, and the dialog says so in the reference's
own words ("Online subtitle search is not available in this build."). Nothing is broken by its absence: the rest of
the subtitles page works, and dropping a `keys.json` beside `yplayer.exe` turns search on.

## OpenSubtitles, a real run (2026-12-27, network up)

The search ran against the live API from inside the program with the key in `keys.json`: "Inception", languages `en`,
50 rows back, drawn in the dialog in Arabic and RTL (frame `os2`). Headers sent are the reference's own
(`subtitles.cpp:302-303`): `Api-Key` and `User-Agent: Vela Player v<version>`. Note for whoever asks for
`yPlayer v<version>`: the reference sends **Vela Player**, and the port copies it, as `بحال الأصل` says.

The download stops at the reference's own gate: `subtitles.cpp` `download()` returns `{"error":"login"}` when there
is no session token, and the port does the same, so the dialog says "Log in with a free OpenSubtitles.com account to
download subtitles." (frame `os3`). The API itself would allow a download with only the `Api-Key` (a direct POST to
`/download` answered 200 with a link and `remaining: 4`), so this is the reference's choice, not a limit of the
service. It stays as the reference has it, and is logged here rather than changed.

What the file looks like once it is there: the real Inception `.srt` that link gave, applied to a picture, is frame
`os5` — the cue at 1:13 reads "Hey! Come here! We have a man on the shore!" at 00:01:15.

The results list had no height of its own: it drew every row past the dialog's edge, over the account block and the
Close button. `SearchSubs.qml:74-76` gives the ListView `Math.min(contentHeight, Math.min(460, parent.height*0.45))`
and `clip: true`; the port now clips to that height, scrolls with the wheel and draws the reference's thin scroll
bar.

## Extensions (2026-12-27)

Installing, listing, switching off and removing all worked; the theme an extension brings took effect (frame `g1`,
mean RGB of the page 73.7/54.2/40.5, warm) and **stayed on after the switch was turned off** until the next start,
because the theme was only built when a setting changed. `Theme.qml` reads the extension themes as a binding, so the
reference loses the colours the moment the switch goes off; the port now builds the theme again in
`sync_extensions()` — same run, after the switch, the page is back to 43.6/41.3/38.8 (frame `g2`).

The page's messages were English on an Arabic page; the extension messages now have Arabic rows and are drawn
through `i18n::tr` (frame `g6`). Messages that carry a file name or a version inside them
("A SoundFont file is missing: x.sf2") are still English: their rows need the placeholder form.

A `.velaext` holding `../../escape-proof.txt` is refused before anything is written ("The extension holds a file
outside its folder", frame `g5`), and nothing lands outside `<data>/extensions` (checked: no `escape-proof.txt`
anywhere under the user data folder).

## The catalog's Install, and the version wall (2026-12-27)

The catalog loads and its Install button runs the reference's own path: the entry's `download` is fetched, the
`.velaext` unpacked under the same rules as a file, and the manifest checked. Every entry in the live catalog is
refused at that last check, by the reference's own rule: `extensions.cpp:75` refuses an extension whose `minVela` is
newer than the application's version, and the catalog's extensions say they need Vela Player **3.2.38** while this
build calls itself **0.9.46**. The port's version is its own numbering, the reference's is 3.2.x, so the comparison
mixes two schemes. It is not changed here: mapping the port's version onto the reference's (or dropping `minVela`)
changes what the user is told about compatibility, and that is the user's call.

## The version used for `minVela` (2026-12-27, the user's decision)

`extensions.rs` now carries `REFERENCE_VERSION = "3.2.52"`, and the `minVela` check compares against it instead of
the port's own number. The port calls itself **3.2.52 when it checks whether an extension is compatible**, because
the reference's catalog is written against the reference's releases (3.2.x); comparing it with 0.9.46 refused every
extension the reference accepts. The title bar keeps the port's own version, 0.9.46. A catalog asking for 4.x is
still refused, as the reference would refuse it.

With that, the catalog's own Install button works end to end: entry downloaded, unpacked under the same rules as a
file, installed, the card appears in "Installed", and its colour themes are there to pick — frame `ext_c5.png`
(Vela colour themes installed from the catalog, the window in its Plum theme, "تم تثبيت Vela colour themes").

The messages that carry a name or a version inside them are Arabic now too (`This extension needs yPlayer %1 or
newer`, `Theme %1: %2 is not a colour`, `A SoundFont file is missing: %1`, …), as are the install messages from
both the file and the catalog.

## The OpenSubtitles key is compiled in (2026-12-27, the user's decision)

The reference's release workflow writes `keys.json` beside the program from a GitHub secret, so its package carries a
key file. This package is a single `yplayer.exe`, so the key lives in the binary: `open_subs::DEFAULT_KEY`, with the
reference's own order kept on top of it — `OPENSUBTITLES_API_KEY`, then a `keys.json` beside the program, then the
compiled key. A `keys.json` is now an optional override, not a requirement; with none beside the exe the search still
answers (frame `os7.png`: no `keys.json` in the folder, "Inception", "تم إيجاد 50 ترجمة").

## Audio output and volume boost (2026-12-27)

**There is no audio output device chooser in the reference.** `qml/pages/AudioPage.qml` holds Effects, Speakers
(surround, passthrough), Tracks and languages, Volume (boost, maximum), Audio sync and MIDI, and no device list; a
grep over `qml/` and `src/` finds nothing that picks an output device (only `Screen.devicePixelRatio` and the
`--mmdevice-passthrough` option). The port has the same sections and no device list either. Nothing was added:
`بحال الأصل` says a device picker would be a new feature, not a port.

**Volume boost** is the reference's: `Slider { label: "Volume boost"; min: 0; max: 200; path: "gain" }`, with the
`Maximum volume` ceiling beside it (`Playback.qml:248-249`), and the port passes libVLC the same number the reference
computes — `Math.round(min(maxOut, volume * gain / 100) * duck * 100)` (`Playback::libvlc_volume`).

Measured, not assumed (null PulseAudio sink, `parec` on its monitor, a 1 kHz sine at −41.1 dBFS peak, the app's
volume bar at 80 %):

| boost | libVLC volume | recorded peak |
|---|---|---|
| 50 % | 40 | −64.7 dBFS |
| 100 % | 80 | −46.8 dBFS |
| 150 % | 120 | −36.3 dBFS |
| 200 % | 160 | −28.8 dBFS |

100 % → 200 % is **+18.0 dB** (8× amplitude), and 50 % → 100 % is −17.9 dB. That is not the port tripling anything:
libVLC's own volume curve is cubic (0.8³ = 0.512, 1.6³ = 4.096, a ratio of 8), and the log line
`volume: bar 0.80 x boost 200% = libVLC 160` shows the port handing over 160 where 100 % hands over 80.

A select's option labels now go through `i18n::tr` like every other line, so `No limit` reads "بلا حد" (the reference
leaves that label untranslated; the Arabic interface rule wins).

## Hardware decoding (the decoder choice), 2026-12-27

Where it is in the reference: `qml/pages/PerformancePage.qml:9-13` — Section "Video decoding", row "Hardware
decoding", `Select { path: "hwDecode" }` with the options per platform (Windows: Automatic / Direct3D 11 / DXVA2 /
Off; Linux: Automatic / VA-API / Off; other: Automatic / Off). It is applied in `qml/player/Engine.qml:125-134`
(`:avcodec-hw=...`, plus `:avcodec-threads=1` on Windows), and `Engine.qml:103` reopens what plays when the choice
changes.

The port has the same page, the same row and the same options per platform (`settings_window.rs:656-660`), pushes
the same options (`main_window.rs:6840-6858`) and reopens at the position on a change (`opts_watch`). Arabic list:
تلقائي / VA-API / معطّل on Linux, تلقائي / Direct3D 11 / DXVA2 / معطّل on Windows.

What the change does to libVLC is in the log, from two runs of the same file: with Automatic the option list ends
`:avcodec-hw=none` (the reference's Linux rule: libVLC's own choice there is VA-API, and its pictures are copied back
from the card, which stuttered on a Steam Deck), with VA-API it ends `:avcodec-hw=vaapi`. Honest limit: this box has
no graphics card, so VA-API cannot engage here and the picture is still decoded on the processor — what is proven is
that the option reaches libVLC and the file is reopened with it, not that a card decoded anything on this machine.
On Windows the same choice yields `:avcodec-hw=d3d11va` or `:avcodec-hw=dxva2` with `:avcodec-threads=1`.

## Housekeeping screens, what exists (2026-12-27)

**What's new** — ported already (`src/ui/whatsnew.rs`), and the one piece that was missing is now in: `Main.qml:795-799`
opens it once after an update, `since` being the version installed before, and a fresh install gets nothing (the
reference gives that install the onboarding instead). The versions in `CHANGELOG.md` are the reference's (3.2.x), so
the comparison uses `REFERENCE_VERSION` — the same rule as `minVela` — while the title bar keeps 0.9.46. Proof:
`lastVersion` = 3.2.45 → the dialog opens on start with the 3.2.47 and 3.2.46 entries; the run after that (lastVersion
now 3.2.52) opens nothing.

A defect was visible in that frame and is **fixed in 0.9.46**: the body text was clipped at the left edge of the panel —
the first character of every line ("Version 3.2.47" showed as "ersion 3.2.47") and the ends of wrapped lines were cut.
The cause was the scroll bar: it sits on the left in Arabic and the body started at the flickable's own edge, so the bar
drew over the first letters. The body now starts 12 in from that edge, as `WhatsNew.qml:26` reserves it, and the frame
shows whole lines.

**Welcome screen (onboarding)** — not in the port. The reference's is `qml/Onboarding.qml`, 232 lines, opened at
`Main.qml:794` when `!Settings.values.onboarded`, and it is what sets `onboarded`. The port says so in Settings →
Startup ("No welcome screen: this port has no onboarding.").

**Update banner** — not in the port. The reference's is `qml/UpdateBanner.qml` (30 lines) over `System.update`
(`src/system.cpp`): an automatic check at start, then install / download / open the download page, with a "Later".
Nothing of that check exists here, so the banner has no data to show.

**Crash log** — partly. The reference writes `crash.log` in the data folder from a Windows unhandled-exception filter
(`src/crashlog.cpp`, 50 lines: exception code, address, then up to 40 stack frames with module and symbol). The port
writes Rust panics into `yplayer.log` as one `PANIC:` line (`src/log.rs:32`), and has no filter for a native crash
(an access violation in libVLC or the graphics driver leaves nothing).

## Where the OpenSubtitles key lives (2026-12-27, the user's decision)

Not in the source. `open_subs::DEFAULT_KEY` is `option_env!("YPLAYER_OS_KEY")`, so the key is handed to the compiler
at build time (`YPLAYER_OS_KEY=... ./scripts/build-windows.sh`), and a source tree — the tarball that stays with her,
or anything she shares — carries no key at all. Checked both ways after the build: `rg` over the tree finds the key
nowhere, `strings` over `yplayer.exe` finds it exactly once. A build without the variable still works and the dialog
says the search is not available, as it did before.

Order of precedence is unchanged from the reference plus the build: `OPENSUBTITLES_API_KEY`, then a `keys.json` beside
the program, then the compiled-in key.

## "What's new": the clipping, and the release notes in Arabic (2026-12-27)

**The clipping.** The scroll bar sits flush on the left in Arabic (`scrollbar::draw`), and the Markdown body started
at the flickable's own left edge, so the bar drew over the first letters of every line ("ersion 3.2.47"). The
reference reserves that room: `WhatsNew.qml:26` is `T { width: parent.width - 12 }` inside the Flickable. The body now
starts 12 in from the bar's side, and the frame shows whole lines.

**The Arabic release notes.** `CHANGELOG.md` stays the reference's file, and `CHANGELOG.ar.md` holds a version's
notes in Arabic. The dialog reads the Arabic body for a version when that file has one and falls back to the
reference's English for every version it does not, so nothing is ever missing from the list. The heading goes
through `i18n::tr("Version %1")` ("الإصدار %1") and the body through `shape()`, without which the Arabic letters came
out unjoined and in the wrong order (egui lays text out in logical order).

Her decision of 27 December 2026: this is not a translation of the old notes. There is no Arabic text for the
versions before this port's own work, and there is not going to be one - a new version's notes are written in Arabic
as they are written, and everything older falls back to the reference's English. The versions translated while the
question was open (0.9.34 to 0.9.29) stay in the file; they cost nothing and they read correctly.

## The crash log (2026-12-27)

`src/crashlog.rs` is `src/crashlog.cpp`: on Windows a `SetUnhandledExceptionFilter` writes `crash.log` in the app's
data folder with the exception code, the address, the local time, and up to 40 stack frames as
`#00 module!function+0x1f` (or `#00 module+0x1f` where DbgHelp has no symbol), then a blank line. Several crashes are
appended, as the reference opens the file in "a" mode. The Windows calls are declared in the module itself
(`kernel32`, `dbghelp`: `StackWalk64`, `SymInitialize`, `SymFromAddr`, `SymGetModuleBase64`, `GetModuleFileNameA`),
with the Win64 layouts and the CONTEXT offsets for Rip/Rsp/Rbp.

Rust panics stay where they were: one `PANIC:` line in `yplayer.log` (`src/log.rs:32`).

What is proven and what is not: the report's text and the appending are unit-tested on this box
(`crashlog::tests`), and the whole module compiles into the Windows build (`scripts/build-windows.sh`, green). A real
crash was **not** produced here — there is no Windows machine in this box, and a Windows-only filter cannot be
exercised from Linux. The first real check will be a crash on her machine, or a Windows box.

## The onboarding wizard (2026-12-27)

`qml/Onboarding.qml` is `src/ui/onboarding.rs`: five steps - language, welcome and media folder, theme and accent,
default player, keyboard shortcuts - over the window below the title bar, the progress dots at the bottom and the Nav
(Back / Continue / Finish) at the physical right, where the file anchors it (`anchors.right` does not mirror). Each
step is a Column centred in its parent, as `anchors.centerIn` says, so the logo's height follows the step's own
content; the paragraphs are `lineHeight: 1.7` and hug the right edge in Arabic, which is Qt mirroring AlignLeft
(qquicktext.cpp, effectiveHorizontalAlignment).

Ported from the file: the language cards (name 18 from the left, code 18 from the right, 255x50, 10 apart) with a
double click advancing; the welcome step's field and Browse (a QML Row mirrors, so the field keeps the right edge and
Browse takes the left); the theme step's miniature player - the app's mark and three window dots in its title bar,
the prev / play / next plates, the elapsed time, the 8 % track with its accent line, the remaining time, the volume
bar in Theme.vol1 (#9cc12b) and the three menu marks - the three theme cards with the system one drawn as the two
themes side by side, the ten accent dots 18 apart; the default-player step's centred lead and its result line; the
twelve shortcuts in two columns with KeyCaps, the same component the shortcuts dialog draws.

`finish()` is the file's: `onboarded = true`, and the chosen folder is added to the media folders. The field starts
with the first media folder, or the OS Movies folder when there is none (`Library::videosDir()`, library.cpp:712),
which is Onboarding.qml's own `folder` property.

What differs, and why:

* **Two languages, not eight.** The file's grid lists the eight the reference carries (en, nl, de, fr, es, it, pt,
  pl); this port carries Arabic and English, so the grid is one row.
* **The interface starts in Arabic.** The reference preselects the system's language at first run (`I18n.detect()`);
  this port starts in Arabic, which is the instruction it is built to.
* **No light face.** The three big headings are `font.weight: Font.Light` in the reference; this port has the one
  interface face, so they are drawn in it.
* **The third theme card writes "auto".** The reference's onboarding sets `theme: "system"`; this port's name for
  the system's own choice is `"auto"` (her decision of 24 December 2026), so the card writes that and reads as
  chosen when that is the setting.
* **Desktop only.** The file's phone and tablet branches (`narrow`, no default-player or keyboard steps, the Pro
  themes) are not ported: this is the desktop build.

## An Arabic paragraph in "What's new" (2026-12-27, fixed)

The dialog's body shaped a whole paragraph and let egui wrap it. Shaping turns the paragraph into visual order, and
the wrapper then chops that visual string at the box's width: the words of a drawn line come from different places in
the paragraph, and the lines stack bottom-up. Her report of 27 December 2026 (`wn46.png`): the 0.9.46 notes could not
be read at all. An Arabic line is now broken in logical order (`text_break::paragraph`) and each of its lines shaped
on its own, one galley per line, with the bullet on the first. The frame shows Arabic with a file path, a version
number and an English word inside the sentence, reading correctly.

**Two numbering systems in one file.** `CHANGELOG.md` holds the reference's own releases (3.2.x, kept as the reference
wrote them) above this port's (0.9.x). The dialog compared them all against one stored version, so every reference
entry counted as newer than any port version and the dialog showed the reference's history instead of what changed in
yPlayer - and before that it compared the port's versions against `lastVersion`, which is kept in the reference's
numbering for `minVela`, so it opened empty. A version is now only "newer" against one of its own family, the dialog's
version lives in its own key (`changelogVersion`, the port's own number), and an install that has never stored one is
shown the entry the build in hand added (`whatsnew::previous_port_version`).

## A signed number keeps its sign (2026-12-27)

Her report of 27 December 2026: the 0.9.46 notes drew "-64.7" as "64.7-". The minus is a neutral to the bidi
algorithm, and the neutrals between two numbers form one right-to-left run, so a minus sitting at that run's end was
reversed away from its number. A trailing sign in such a run is now drawn last, which puts it immediately before its
own digits (`src/shape.rs`, both drawing paths, with `a_signed_number_keeps_its_sign_in_front`). A hyphen with a space
on either side is a separator and is left where the algorithm puts it. 92 tests, 0 fail, 4 ignored.

## The store, the updater and yt-dlp (her decisions, 2026-12-28)

* **No Pro, no paywall - every feature free.** The reference locks the equalizer, the video filters, the themes, 360°
  video and recording behind a one-time purchase, with a seven-day trial, "Unlock Pro" and "Restore purchase"
  (`controls/ProCard.qml`, `ProLock.qml`, `dialogs/ProDialog.qml`, the gates in `GeneralPage.qml:13`,
  `VideoPage.qml:32`, `PlayerView.qml:28`). This port has none of it and will not: everything those cards unlock is
  open here. Her words, 28 December 2026: «Pro: لا، أبداً». Nothing in the port may grow a lock, a trial or a
  purchase screen.
* **The update banner is deferred - it needs a releases URL.** `UpdateBanner.qml` and the check in
  `AboutPage.qml:31-32` ("Checking for updates…", "You have the latest version (%1)", "Version %1 is available")
  stay unbuilt until there is a releases feed to read and an installer to hand the file to. Not the version check
  either, until then.
* **yt-dlp is not planned.** `Playback.qml:83-140` fetches yt-dlp (about 18 MB) from GitHub and plays YouTube and
  other video sites with it. This port does not, and will not: her decision, 28 December 2026 («لا»). A video-site
  link is refused with the reference's own line, not downloaded.

## Recording (2026-12-27)

The reference's `record` is `VlcPlayer::record()` (vlcplayer.cpp:757-765): `input-record-path` on the media player,
then the input's own `record` flag, and VLC's record module writes the file. **That call takes this box's libVLC 3.0.16
down with it** - SIGSEGV the instant the flag is set, reproduced twice (with and without `input-record-path` set at
open time), nothing written. So the file is written by the chain VLC's own record module uses instead: the media is
opened again where it stands with `:sout=#std{access=file,mux=…,dst=…}`, and the streams are copied into the file -
nothing is re-encoded. Pressing R again opens the media once more without the chain.

Measured on a 320x240 H.264 + AAC clip, recording 2 s in: the recording is H.264 320x240 at 383,454 bps and AAC at
96,177 bps against the source's 383,613 and 96,258 - the same streams, not a re-encode - and it plays back in the port
(the frame shows it at 320x240, 9 s). A WAV source records as PCM 48 kHz stereo, a copy as well.

What differs from the reference:

* **The container is chosen by the port.** VLC's record module writes the input's own container. Here `mux=mp4` for
  everything and `mux=wav` for a WAV source, because those are the muxers that load on this libVLC (`ts` and `mkv` do
  not) and they carry H.264, HEVC, AAC, MP3 and PCM untouched.
* **The recording begins at the media's own beginning**, not at the moment R is pressed: the sout is created with the
  input, and `:start-time` moves the picture but not what the sout is given. VLC's record (which would start at the
  press) is the call that crashes.

  Measured on the 10 s clip, R pressed at 3.4 s (frame hashes, framemd5, 25 fps): the file is 248 frames, 9.92 s, and
  its first frame is the source's first frame. A seek to the press position as soon as the input runs (state 3 after
  19 ms) does not remove the head either - it makes it worse: 496 frames, 19.84 s, still starting at the source's
  first frame, then a stretch that no longer matches the source, then a second full copy from the start. The reason is
  the speed of the chain, not the timing of the seek: the sout reads the file at disk speed rather than at playback
  speed, so 3.4 s of content was already written in the first 19 ms, and the muxer cannot unwrite it - the seek only
  adds what comes next. Removing the head needs a remux of the finished file, which without ffmpeg in the package
  means an mp4 rewriter inside the port (read the atoms, drop the leading samples, fix stts/stco/stsz). Her decision,
  2026-12-27: not now - the reference never needs it because VLC's record module attaches to the input that is already
  playing instead of opening a new one.

## The harakat are drawn by the port, not by the layout engine (2026-12-28)

`src/shape.rs` turns a logical Arabic string into the presentation forms epaint can draw, and takes the combining
marks (fatha, damma, kasra, shadda, sukun, the three tanwin) out of the string: epaint gives a mark no advance of its
own, so inside the string it lands wherever the pen happened to be. `src/controls/t.rs` paints each one afterwards, at
the offset rustybuzz gave it from the pen after its letter (`Mark { base, ch, dx, dy }`).

The fault this fixes: only `t()` / `t_bold()` did that. Every other place that laid a line out itself - the OSD, the
dialog bodies, an elided label, a clipped label - called `shape()` and drew the result, so the mark was **not drawn at
all**. That is why «يُحذف» read «يحذف» and then «يحدف» to her.

Now: `t::t_left_top()` is the one place a line is drawn at a known position, with its marks; `t_elided`, `t_clipped`,
the OSD and `ask.rs`'s wrapped body go through it. Her decision of 28 December 2026: the marks stay in the text and
are drawn where they belong - the engine is fixed, the words are not stripped.

Swept the same day: `t::galley_marks()` puts a mark over its own letter in a line that was laid out somewhere else
(a wrapped paragraph, a lyric line, a value in a dialog, a subtitle). It reads the galley's own rows - one glyph per
character of the shaped string - and paints each mark at its base glyph, so the wrapping is untouched. Used by
`channels_view.rs`, `browser.rs`'s drag label, `media_info.rs`, `lyrics_view.rs`, `onboarding.rs` and
`player_view.rs`'s subtitles (a Qur'anic line is full of harakat).

**Closed 28 December 2026, 0.9.48:** `whatsnew.rs` now keeps each span's logical text beside the job and paints its
marks with `t::galley_marks_from`, so a mark lands on its own letter even in a line built span by span (measured: the
same notes with and without the fix, 397 pixels across 15 mark bands). `card.rs` measures a name's width with `shape()`
and draws it through `t_elided`, which has the marks.

## The OSD under the queue panel (2026-12-28)

With the queue panel open, an OSD line centred on the content area runs under the panel's own header («الفيديوهات»).
The reference has the same shape: the OSD is centred on the content item (`Main.qml:1142-1148`) and the queue panel is
a child drawn over it (`Main.qml:1102-1106`), so a long line meets the panel there too. Her decision, 28 December 2026:
leave it as the reference has it. Known visual overlap, matches the reference; the message itself stays readable.

**Difference 2, closed 28 December 2026: `gpuFilters` and the sharp upscaling run together, in the reference's order.**
The reference colours the picture in its shader and lifts the coloured picture with the sharp chain; the port ran one
at a time - `shader_on = video_shader::wanted(gpuFilters) && !upscale_on` - so a picture that was both filtered and
upscaled came out unfiltered (measured 0.9.47: sepia on with sharp upscaling on, the frame back grey, R-B 0.46 against
49.00 with the filter alone). The chain now carries the colour filters in its own pass 0 before Catmull-Rom and RCAS,
and the per-pixel path hands it the picture as it came so nothing is coloured twice. Measured on the still picture
(160x120, "0.9"), the glyph box 293..650 x 246..436, after the controls fade so the stage is at its full size:
- filters off: edge 4.29, upscaling on 5.08 (+18%);
- sepia 100 with the filters on the graphics card: edge 4.99, and with the sharp upscaling on 5.71 (+14%), colour
  unchanged (R-B 38.56 -> 38.80), 12,066 pixels of the glyphs changed.
A frame taken while the control bar is up cannot show this: the stage is smaller there, the picture is lifted by less
than the reference's 5%, and the chain stands down by its own rule - the same picture, captured with the bar up,
came out identical with the setting on and off.

**Difference 2, closed 28 December 2026 as the environment's, not the port's: the surround setting does not change the
channel count on this box.** VLC 3.0.16 itself, given the same 5.1 file and the same 6-channel null sink, also hands
PulseAudio **2 channels** (`s16le 2ch 44100Hz`), with `--stereo-mode=1` and without it, exactly as this port does. So
the stereo mode is reaching VLC in both and this machine's pulse output opens stereo either way; the port is not the
difference. Kept in the record because it was measured, and it is the same in the reference's own player.

**The measurement behind it (kept): the surround setting does not change the channel count here.** `Engine.qml:26`
wants `setStereo(surround === false)`, and `vlcplayer.cpp:834-839` sets VLC's `stereo-mode` on the libVLC instance and
again on the running `audio output` child. The port set it on the instance only; it now sets both, as the reference
does (`vlc_player.rs` `set_stereo`, with `hold_child`). Measured on a 5.1 file (six channels, 440 Hz) played into a
6-channel null sink: PulseAudio's stream is **2 channels** with the setting on, with it off, and after switching it off
mid-play (`set_stereo(true)` returned true). The reference's own behaviour could not be measured: this box has VLC's
libraries but no VLC player binary to run the same file through. What is left to check is whether libVLC's pulse output
opens six channels at all on this machine, or whether the downmix happens above the port.

**The compressor, 28 December 2026: not proven, and one question open about its makeup gain.** The reference's chain
(`Engine.qml:15-22`) pushes libVLC's `compressor` with six settings; this port does the same and the log shows them
arriving (`audio filter: compressor with :compressor-threshold=-50 :compressor-ratio=4 ... :compressor-makeup-gain=0`).
Whether the filter compresses inside the port could not be measured on this box: the capture from the null sink
delivers 8.48 s of audio for every 10 s of wall time with the compressor on **and** off (identical window patterns), so
the dropouts are the capture, not the audio. `--aout=afile`, which would record the output after the filters with no
PulseAudio in the way, is in this build (`libafile_plugin.so`) but refuses to run with every format string tried
(`wav`, `s16le`, `s16l`, `fl32`, `s16n`: `module not functional`, 0-byte file), and there is no `snd-aloop` here for an
ALSA loopback. What the one clean within-recording comparison did show (compressor switched on mid-file by the test
hook, threshold -50, ratio 4, `comp.makeup: "0"`): the quiet half and the loud half both rose by **7 dB** and the span
stayed at **30.0 dB** - which is the default makeup gain, not the 0 the setting asked for. So either `comp.makeup` is
not reaching the filter or the filter's makeup is not the option it looks like; that needs its own measurement before
the compressor can be called done.

**The compressor's makeup gain, 28 December 2026: VLC honours it 1:1, the port shows +7 dB, not confirmed.** VLC's own
options are `--compressor-threshold <float [-30 .. 0]>` and `--compressor-makeup-gain <float [0 .. 24]>`, so the
earlier runs at -50 and -40 were out of range and clamped to -30 - every number taken at those settings is void.
Measured again inside the ranges, on the same file (`dyn30b.wav`, 1 kHz at 0 dBFS for 5 s, at -30 dBFS for 5 s, three
times), threshold -30, ratio 4, makeup 0 against makeup 12:
- VLC 3.0.16 itself: **-36.5 -> -24.5 dBFS, exactly +12.0 dB**;
- this port: -35.5 -> -28.5 dBFS, **+7.0 dB** - but the makeup-0 run gave only 8 live windows out of 43 (the capture
  drops on this box), so the port's number is not solid, only the direction is.
The code paths look right (`open_options_len` builds `:compressor-makeup-gain=0` and the log shows that exact string
reaching libVLC), so what is left to check is whether the filter is built twice (once from the media options, once by
the reopen path the port uses for live effect changes) or whether the reopen re-applies a default.

**The audio filters' settings now go on the audio output object, as the reference writes them (28 December 2026).**
`Engine.qml:15-22` builds the filter chain and `vlcplayer.cpp`'s applyFx writes each value on the running **audio
output** (`setVar(a, "compressor-threshold", VAR_FLOAT, ...)`); this port passed the same values as media options
instead. Measured with three clean captures (47/47, 47/47 and 55/55 windows of 0.25 s, loud/quiet in dBFS): with the
compressor attached through the media options the audio was **identical to no filter at all** (-28.5 / -58.5 in every
case, makeup 0 and makeup 12 the same), so the filter ran with its own defaults and the settings never reached it. The
six values are now set on the audio output once per playback, the way the reference does it; the log shows
`fx: 6 of 6 values on the audio output` and the level moves (loud -35.5 in four runs against -28.5 before), but a clean
capture of the new path is still owed - the capture from the null sink drops windows on this box and the same -35.5
shows up in pre-fix captures that dropped, so the direction is measured and the magnitude is not. VLC 3.0.16 itself,
given the same filter and file, moves exactly +12 dB from makeup 0 to makeup 12.

**Writing the audio filters' settings on the audio output object crashes this port (28 December 2026).** The reference's
applyFx sets each value on the running `audio output` child (`vlcplayer.cpp:834-839`); tried here, one write per
playback is accepted (`fx: 6 of 6 values on the audio output`) and the level moves, but writing them repeatedly - the
only way to be sure a filter created later still gets them - **segfaults the process**: three runs out of three, with
the values written every half second for three seconds. This is the note at difference 4 confirmed with a stack-free
repro: the object write is not safe in this port. The values were therefore left on the media options, where they are
provably inert (see the entry above: three clean captures identical to no filter), and the safe path to a working
compressor is still open - most likely libVLC's own `set_audio_fx`-style route, or finding what makes the object write
crash before writing on it again.

**The audio filters' settings as media options are inert in VLC 3.0.16 itself (28 December 2026).** Decisive control:
VLC 3.0.16 given the same file and the same route the port uses - `:audio-filter=compressor :compressor-threshold=-30
:compressor-ratio=4 :compressor-makeup-gain=12` as input options - plays it at the same level as with no filter
(loud -28.1 dBFS, quiet -62.1), and its log never mentions the compressor. The same file through VLC's command line
options (`--audio-filter=compressor --compressor-threshold=-30 ... --compressor-makeup-gain=12`) moves +12 dB from
makeup 0 to 12. So the filter reads its settings from the module's configuration (the aout's own options/variables),
not from the input's media options, and the port's inert compressor is not the port's fault - it is what that route
does in this libVLC.

**`hold_child` released every child twice (fixed 28 December 2026).** `vlc_list_release` releases every object the list
holds and frees the list; `hold_child` also called `vlc_object_release` on each child before that, so each object lost
two references. The reference frees the list with libc's `free()` instead (`vlcplayer.cpp:791`, `core.free_(l->p_values);
core.free_(l)`), which is why its own per-child release is balanced. Measured: writing the audio filters' values on the
audio output object crashed the process on every run before this fix, and after it the same writes run clean (7 writes
in a run, no crash). Every `hold_child` caller is affected: `set_stereo`, `record`, the subtitle/input lookups.

**The blur behind a music cover, measured and accepted (28 December 2026).** `MiniPlayer.qml:25` asks for
`blurEnabled: true; blur: 1; blurMax: 48; opacity: 0.55`; `thumbs::blurred()` makes a 320px copy and runs three box
passes with the spread the radius gives at that scale, and the copy is drawn at 0.55 over the stage. Measured on a
cover built to keep detail after a 48px blur (600x600, 150px blocks and a white disc), in the card's own pixels:
- this port's backdrop: mean (88.4, 96.8, 95.9), std (13.2, 5.1, 8.2);
- the same cover at the canvas size, a Gaussian of radius 48 with mirror padding: mean (145.3, 144.7, 128.6), std
  (9.3, 11.6, 16.3) - and 0.55 of that over the stage is what the port draws.
The residual detail is in the same range, so no extra pass and no different radius: doubling the copy's resolution and
halving the radius were both tried and neither moved the numbers (std 2.4 -> 3.0 on a fine 20px pattern). Two earlier
readings were wrong and are recorded here so they are not repeated: a frame taken with the "What's new" dialog open is
dimmed by its scrim (57 instead of 117 for the same backdrop), and a Gaussian model without padding invents structure at
the edges (std 8.3 where a padded one gives what the table above shows).
