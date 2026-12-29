# Subtitle tracks (Subtitles.qml) - the model, and what the port needs

Read from /tmp/ref/qt/qml/player/Subtitles.qml (the tracks array, addFile, select) and the port's own menu
(src/ui/menu.rs:502-520) and subtitle loading (src/subtitles.rs, main_window's subs/subs_rx).

## The reference
- `property var tracks: []` - each `{ label, lang, src, idx (stream), bitmap, k, cues }` (Subtitles.qml:15).
- `property int active: -1` - which track shows.
- The file's own embedded tracks are prepended when a file opens (`tracks = list.concat(tracks)`), so embedded and added
  files live in one list (Subtitles.qml:80-81).
- `addFile(file, choose)`: an .lrc goes to the lyrics path instead; otherwise
  `tracks = tracks.concat([{ label: System.fileTrackLabel(file), src: file, idx: null }])` and, when choose,
  `select(tracks.length - 1)` (Subtitles.qml:83-87).
- `select(i)`: `player.setSpu(-1)` first (the embedded track goes off), then the chosen track's cues load; `active = i`,
  and -1 is "Subtitles off" (Subtitles.qml:88-95).
- The subtitle menu lists "Off", then "From a file" with the embedded tracks, then "Add file…" (a file dialog) and
  "Search online…" (the SearchSubs dialog).

## The port today
- One external subtitle at a time: `self.subs` (parsed cues) and `self.subs_rx` (the load in flight). No list.
- The menu (src/ui/menu.rs:502-520) already draws "From a file" with the player's spu tracks, then "Add file…" and
  "Search online…" - both drawn DISABLED, because nothing backs them yet.

## What to build
1. `pub subs_tracks: Vec<SubsTrack>` in main_window, `SubsTrack { label: String, src: PathBuf }`, and
   `pub subs_active: i32` (-1 = off). The embedded spu tracks stay where they are (they come from the player); the file
   tracks are this list.
2. `add_subs_file(&mut self, path: PathBuf, choose: bool)`: push `{ label: file name without extension, src }` and, when
   choose, set `subs_active` to the last index and load its cues through `subtitles::load_async`.
3. The drop's subtitle branch (main_window.rs:2975-2990) calls it for every dropped file instead of the loop that keeps
   only the last - that loop is a no-op today.
4. The menu: "From a file" lists the file tracks after the embedded ones, checked on `subs_active`; "Add file…" becomes
   live and opens the file dialog; picking one calls add_subs_file(path, true).
5. Selecting a file track: `subs_active = i`, `player.set_spu(-1)` for the embedded one, and the cues for that track load;
   selecting -1 ("Off") clears `subs`.
6. Frames: the menu with two dropped files listed and the second checked; and the same menu after selecting the first,
   with the first checked and its cues on screen.

## Note
"Add file…" and "Search online…" are drawn disabled in the port today. The reference has both working; "Add file…" is
this slice, "Search online…" is the SearchSubs dialog that is already built and wired to the quick panel.
