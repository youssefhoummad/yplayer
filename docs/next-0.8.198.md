# 0.8.198 - state at the end of the text-model run

**Correction:** the 0.8.198 exe and tarball that went to her (exe dd069176…, tarball abf41696…) were cut before the
focus-ring fix, so in her build a search field that takes the click shows no accent ring until something else forces
a repaint - the same "the field looks dead" symptom she reported before. 0.8.199 is that one fix and nothing else.

Version stays 0.8.198. Linux release built at 16:50 (14,454,456 bytes); Windows release built at 16:52
(10,211,840 bytes); tarball `yplayer-0.8.198-src.tar.gz`. Shipped to main, not yet to her. The rest of the slice is
0.8.199 - see next-0.8.199.md.

## In the tree

1. `src/ui/text_model.rs` (new): a field's caret and selection, once for every field. `Sel { caret, anchor }`,
   `keys()` (Left/Right, Home/End, Shift with any of them, Ctrl+A/C/X/V through `arboard` which is already a
   dependency, Backspace, Delete, Escape reported to the caller), `mouse()` (click places the caret, drag selects,
   double click takes a word), `draw_selection()`, `index_x()`/`index_at()`, `word_at()`.
   Positioning is on the shaped run: the whole string is shaped once and the boundaries are its glyph advance
   edges, so a boundary never falls inside a joined letter the way measuring `text[..i]` would.
2. Wired: the library search (`browser.rs`, `BrowserState::sel`) and the settings search (`settings_window.rs`).
   The settings field also changed from `t_elided(LEFT_CENTER)` to `t_field`, because the model counts a
   right-to-left run from the field's right edge and the old drawing put the text on the other side of the caret.
3. The queue row's x now shows the reference's tip, "Remove from queue" (`queue_panel.rs:247-248`).

## Two captions to keep straight

- In a right-to-left run Shift+Right extends toward the **start** of the run, so a selection made that way is the
  first logical characters ("فيد"), which are the rightmost ones on screen. The frame UC2 shows exactly that.
  The behaviour is right; a caption that calls them "the last three characters" is wrong.
- A caret blinks (250 ms half-period), so a single capture can miss it. Take two frames a quarter second apart
  and ship the one that shows it, or place the caret with a key press just before the capture.

## Still to do before delivery

- DONE: the reference's edit menu (`controls/EditMenu.qml`), built in `ui::text_model::edit_menu` with those rules,
  wired on the library search field and the settings search field, proven by a menu Paste that put the clipboard into
  the field (frames UJ2, UJ5); the popup draws in a foreground layer because the toolbar's clip cut it off.
- The other fields: network (`network.rs`), add channels (`add_channels.rs`), OpenSubtitles (`search_subs.rs`,
  its password flag), and the two `egui::TextEdit` fields (`convert.rs:428`, `bookmarks.rs:126`).
- The selected text is drawn in the field's normal colour; it should be a theme value (the reference takes it
  from Qt's palette) with a line in `differences.md`.
- The network dialog's URL box needs the text model with wrapped geometry before its menu can go on.
- Windows build, tarball with the corrected `parity-sweep.md`, `differences.md` entry, the queue x hover frame,
  the menu frames, and unsetting "Always play .mp4 files with FFmpeg" in `/tmp/ydata70`.
