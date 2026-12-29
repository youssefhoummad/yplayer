# Parity sweep: the seven areas of the reference's interface

> **Status update (2026-12-24, yPlayerRTL 0.8.310).** Three verdicts below are out of date and are corrected
> here rather than edited in place, so the sweep keeps its evidence:
> - item 1, the text field's right-click menu: **present**. `src/ui/text_model.rs` draws Cut / Copy / Paste /
>   Select all with Ctrl+X / C / V / A over the port's own text model, so the fields that were hand-drawn then
>   are no longer the reason the menu could not exist.
> - item 2, the quality badge and its menu: **ported**. The pill draws from the picture's own size in
>   `src/ui/control_bar.rs:448-485`, the click is answered at `src/ui/main_window.rs:1587-1602`, and the stream
>   menu is `open_quality_menu` at `:2439`, matching `player/ControlBar.qml:44-96`. Proven by frame for a local
>   file (the "Video: 320 × 240" message); the stream menu has no frame yet because the sandbox has no HLS
>   source, so it is code-matched and unproven.
> - item 3, the queue row: the remove control carries its tooltip ("إزالة من القائمة") and works.
> Everything else below stands as written.

The question this file answers, for each part of the reference's interface: does the port **have** it,
is it **drawn but dead** (a control that shows and does nothing), or is it **missing**? Where a
difference is deliberate, the reason is one line, and `docs/differences.md` holds the full entry.

Method. Every `qsTr("…")` in the reference's QML for the area was extracted with its line, then looked
for as a literal in the port's module for that area and, failing that, anywhere in `src/`. Every miss was
then read by hand, because the port formats most of its text with `format!()` and a literal-only check
reports those as missing. So a "missing" below is a label that is genuinely absent after that second read.
Verdicts for interaction ("drawn but dead") come from reading the port's response handling for the same
control, not from the label.

Reference clone: `/tmp/ref` at `qt/qml/`. Port: `/downloads/yplayer/src/ui/`.

## The five that matter

1. **A text field's right-click menu is missing.** `controls/EditMenu.qml` (Cut, Copy, Paste, Select all,
   with their shortcuts and their disabled rules; `:20-24`) has no counterpart. Not from reading alone: it
   was proven twice.
   *The crate.* egui 0.32.3 draws no such menu itself: `src/widgets/text_edit/` holds no `context_menu`
   and no `secondary_clicked`, and `Response::context_menu` (`response.rs:940`) is a helper the
   application has to call, which no module in `src/ui` does.
   *The pixels.* Right-clicking the library's search field left its 220×55 region pixel-identical
   (0 of 12,100 pixels changed, `UA1h.png` before, `UA2.png` after), and right-clicking the Network URL
   dialog's field left the whole frame identical — the two files have the same sha256
   (`0fd275d1eefb63b2…`, `UA6h.png` and `UA7.png`).
   The reason it cannot simply be wired in: only two of the port's fields are `egui::TextEdit`
   (`bookmarks.rs:126`, `convert.rs:428`), and those two have a caret and a selection. Every other field —
   the library search (`browser.rs:296`), the network dialog (`network.rs:163`), add channels
   (`add_channels.rs:63`), the OpenSubtitles fields (`search_subs.rs:121`), the settings search
   (`settings_window.rs:1103`) — is drawn by hand and takes only `Event::Text` and Backspace: no caret, no
   arrows, no selection. So Cut and Copy would be permanently dead there and Select all meaningless, until
   those fields get a text model. That is the slice before the menu, not a corner of it.
   The shortcuts (Ctrl+C/X/V/A) still work in the two real fields; the menu does not exist anywhere. Not in
   `differences.md` until this sweep.
2. **The quality badge and its menu are missing.** `player/ControlBar.qml:44-80` — the "1080p Full HD"
   badge, its Auto / 2160 / 1080 / 720 list for an HLS stream, and the one-quality OSD. Already logged as
   deliberate at `differences.md:383` ("not ported yet, and not drawn rather than drawn dead"), so the
   settings row for it (`ctl.quality`) is drawn unread with that reason, `settings_window.rs:442`.
3. **The queue row's × has no tooltip.** `player/QueuePanel.qml:122` `tip: qsTr("Remove from queue")`; the
   port draws the × and its click removes the row (`queue_panel.rs:237-252`) but never calls
   `on_hover_text` with that text. Drawn, works, tip absent. Unrecorded until now.
4. **The Pro upsell dialog is not ported, and cannot appear.** `dialogs/ProDialog.qml` (7 strings:
   "Vela Player Pro", "Unlock Pro for %1", "Restore purchase", …). The reference's desktop build has no
   store, so `Store.pro` is always true and the dialog is unreachable there too
   (`differences.md:57`, `:1469`). Nothing a user can reach differs.
5. **Every other label in the seven areas is present.** After the hand read, the sidebar, header, cards and
   list, queue panel, player bar and menus have no missing label: the misses the mechanical pass reported
   were `format!()` strings that exist (`"Back {:.0} s"` `control_bar.rs:151`, `"{} subtitles found"`
   `search_subs.rs:244`, `"Chapter {}"` `bookmarks.rs:99`, `"Compressing {} to {}p"` `convert.rs:138`,
   `"n as {}."` `search_subs.rs`).

## 1. Sidebar

| Element | Reference | Port | Verdict |
| --- | --- | --- | --- |
| The rail's items (library, music, videos, TV channels, …) | `library/Rail.qml` (70 lines), "Audio" `:34`, "Add" `:46` | `rail.rs` (69 lines), items as data incl. `"TV channels"` `rail.rs:23` | exists |
| Rail width 52 / 200 expanded, icon 18 at x 11 | `Rail.qml` | `rail.rs` | exists (metrics in `differences.md`) |
| The panel's Back, More, Sort | `library/SidePanel.qml:18,21,30` | `side_panel.rs` (200 lines) | exists |

## 2. Header (the library's toolbar)

| Element | Reference | Port | Verdict |
| --- | --- | --- | --- |
| Back / Forward | `library/Browser.qml:24,26` | `browser.rs` | exists (Forward drops in the compact layout, `browser.rs:129`) |
| Shuffle play | `Browser.qml:55` | `menu.rs:363` (`PlaylistShuffle`) | exists |
| TV channels | `Browser.qml:56` | `channels_view.rs`, entered from `rail.rs:23` | exists |
| Sort / Search / Rescan / Grid-list | `Browser.qml:57-60` | `browser.rs` | exists |
| Settings (gear) | `Browser.qml:70` | `settings_window.rs` | exists |
| More | `Browser.qml:71` | `browser.rs` | exists |
| Open files / Add media folder / Network stream… | `Browser.qml:161-163` | `browser.rs` | exists |
| "%1 selected", Select all, Clear selection | `Browser.qml:182-188` | `browser.rs` | exists |

## 3. Cards and list rows

| Element | Reference | Port | Verdict |
| --- | --- | --- | --- |
| Thumbnail, name, length badge | `library/Card.qml` (155 lines) | `card.rs` (253 lines) | exists |
| Selection ring 3px + check badge | `Card.qml:17` | `card.rs:51` | exists |
| Folder count badge "%1 items" | `Card.qml:68` | `card.rs` (badge cells), `differences.md:1122` | exists |
| Picture, `.ph` fallback, folder's first picture dimmed | `Card.qml:43-52` | `card.rs`, `probe::make_thumb` | exists |
| Right click → the item menu | `Card.qml` → `ctl.entryMenu` | `card.rs:181`, `menu.rs` | exists |
| List row: name, length, More | `library/ListRow.qml` (107 lines), "More" `:63` | `browser.rs` (list mode) | exists |
| List row 40px, start y 138, drop mark 2px full width | `ListRow.qml` | `browser.rs` | exists |

## 4. Queue panel

| Element | Reference | Port | Verdict |
| --- | --- | --- | --- |
| Head: count + total time | `player/QueuePanel.qml:25` | `queue_panel.rs:79-83` (`span(total)`) | exists |
| Sort / Repeat / Shuffle / Clear queue / Add media / Hide queue (Q) | `QueuePanel.qml:38,50-56` | `queue_panel.rs` | exists |
| Repeat off/one/all labels | `QueuePanel.qml:38` | `queue_panel.rs` | exists |
| Rows: grip, name, time, drag to reorder | `QueuePanel.qml:110-124` | `queue_panel.rs:141-302` | exists |
| Row × | `QueuePanel.qml:120-122` | `queue_panel.rs:237-252` | exists, **tip missing** (finding 3) |
| Row right click → entry menu | `QueuePanel.qml:54` comment | `queue_panel.rs:54-55`, `menu.rs` | exists |
| "Nothing is playing" | `QueuePanel.qml:125` | `queue_panel.rs` | exists |
| Panel 340 wide, rows 40 | `QueuePanel.qml` | `queue_panel.rs` | exists |

## 5. Player bar

| Element | Reference | Port | Verdict |
| --- | --- | --- | --- |
| Previous / Next, and the skip-seconds form of both | `player/ControlBar.qml:28,41` | `control_bar.rs:151,177` (`"Back {:.0} s"`) | exists |
| Play / Pause, 46×26 accent | `ControlBar.qml:34` | `control_bar.rs` | exists |
| Time, and the click that switches to remaining | `ControlBar.qml:69` | `control_bar.rs`, `showRemaining` | exists |
| Quality badge + quality menu | `ControlBar.qml:44-80` | — | **missing** (finding 2, logged) |
| Mute / volume, 90×18 bar or 24px cone | `ControlBar.qml:91` | `control_bar.rs` | exists |
| Audio / Subtitles / Settings / Queue (Q) / Library (L) | `ControlBar.qml:122-127` | `control_bar.rs` | exists |
| The bar's cells 30×46×26, ends measured before drawing | `ControlBar.qml` | `control_bar.rs:120-140` | exists |
| Seek bar, its hover and its drag | `player/SeekBar.qml` (170 lines) | `seek_bar.rs` (82 lines) | exists |

## 6. Menus

| Element | Reference | Port | Verdict |
| --- | --- | --- | --- |
| Popup: 6px padding, 34px rows, 11px separator, 24px uppercase header | `controls/ContextMenu.qml` (105 lines), `controls/MenuItem.qml` (42 lines) | `menu.rs` (793 lines) | exists |
| Checked rows, disabled rows, accent rows | `MenuItem.qml` | `menu.rs` | exists |
| A text field's Cut / Copy / Paste / Select all | `controls/EditMenu.qml:20-24` | — | **missing** (finding 1) |
| The item menu, the playlist menu, the player menu, the player bar's menus | `Main.qml:236-250` and the entry menus | `menu.rs:357-472` | exists |
| Keyboard shortcuts shown in the rows | `MenuItem.qml` | `menu.rs` (shortcut measured, not flat 62px, `differences.md:232`) | exists |

## 7. Dialogs

Label coverage of `qt/qml/dialogs/*.qml`, 10 modules; every miss below was read by hand.

| Dialog | Reference labels | Port | Verdict |
| --- | --- | --- | --- |
| AddChannels | 7 | all present | exists |
| Ask | 0 (text built by the caller) | `ask.rs` | exists |
| Bookmarks | 8, "Chapter %1" `:34` | `bookmarks.rs:99` (`"Chapter {}"`) | exists |
| Convert | 35, incl. the busy rules `:30` | `convert.rs:138-197` | exists (busy close rule captured in TX7/TX8, 0.8.197) |
| MediaInfo | 0 (built from the probe) | `media_info.rs` | exists |
| Network | 10 | all present | exists |
| NewPlaylist | 9, "… and %1 more" `:63` | `new_playlist.rs` | exists (label built at run time) |
| OsAccount | 10, "Logged in to OpenSubtitles as %1." `:23` | `search_subs.rs` (`"n as {}."`) | exists |
| ProDialog | 7 | — | **missing, unreachable in the reference too** (finding 4) |
| SearchSubs | 26, "%1 subtitles found" `:44` | `search_subs.rs:244` | exists; the search, download and login paths cannot be exercised without an API key (parent owns asking her) |
| Shortcuts | 0 (rows from the key map) | `shortcuts.rs` | exists |
| WhatsNew | 1 | `whats_new.rs` | exists |

Outside press on every dialog: all 10 modules plus the settings window close on a press outside, which is
`DialogBox.qml:22`'s rule; Convert's busy exception is `Convert.qml:30` (`NoAutoClose` while the job runs).

## Drawn but dead, by area

- Settings: 41 rows are drawn at the reference's 0.4 with their reason under them (`dead()` in
  `settings_window.rs`), and 22 are drawn unread (`unread()`) — the reference's rows whose engine this
  port does not have. This is the reference's own treatment of a build without the store, and each row
  carries its reason in the interface.
- Everywhere else in these seven areas: none found in this pass. The rule from 0.8.195 (the Sync row was
  drawn enabled and did nothing) is what this section exists to catch, so it is stated as a result rather
  than assumed: no other control in these areas accepts a click without acting.

## Bidi and shaping: the rule every string in the app depends on

`src/shape.rs` turns a logical string into the one the painter draws left to right. Two rules, both of which a
future change can quietly break:

1. **The paragraph's base direction is its first strong character's**, which is what Qt does with
   `LayoutDirectionAuto` - the default of a QML `Text`. `BidiInfo::new(s, None)` takes it from the text; forcing
   `Some(Level::rtl())` whenever one Arabic letter was present laid every mixed string out right to left, so
   `Search: "ع"` put the Latin after the Arabic (found on the settings window's title in 0.8.198, fixed there).
   Digits and punctuation are not strong, so `5 ملفات` still has no strong left-to-right character before the
   Arabic and stays right-to-left based, with the number drawn last.
2. **A right-to-left run is shaped, not reversed.** rustybuzz gives the joined forms and they are mapped back to
   the presentation-form codepoints the face has; a run of digits inside an Arabic line is mirrored, not shaped.

Where it shows: every card and list-row name, "%1 selected", the queue's rows, the subtitle search results, the
tooltips, the settings title. Tests live at the bottom of `shape.rs`: `latin_is_untouched`, `arabic_letters_join`,
`numbers_inside_arabic_keep_their_order`, and `mixed_text_takes_its_base_direction_from_the_first_strong_character`
(which fails if the base direction is forced again).

## Not covered in this pass, named so the next run starts here

- `Browser.qml`'s controls were checked by their labels and their handlers, not one by one for their
  exact geometry (the geometry lives in `differences.md`'s metric list and in the port's own cell code).
- `Card.qml`'s hover and drag states, and `ListRow.qml`'s hover state, were read for the controls they
  carry, not pixel-compared.
- `ContextMenu.qml`'s keyboard navigation (arrows, Escape, the first row focused) was not exercised.
- The 10 dialog modules were checked for label coverage and for their close rules, not for every field's
  validation message.
