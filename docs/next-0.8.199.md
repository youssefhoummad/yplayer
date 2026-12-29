# 0.8.199 - the rest of the text-model slice

0.8.198 ships with what is in the tree: the bidi base direction, the caret and selection in the two search fields,
the four-item right-click menu, and the queue x tip. 0.8.199 carries the fields that are not wired yet. Each one
ships on its own; none of them waits for the others.

## Order

1. The network dialog's URL box (`network.rs`). It is a hand-drawn, wrapped multi-line area with no caret today, so
   it needs the text model with wrapped geometry - the caret and selection must follow a line that breaks at the
   field's own edge - before its menu can go on. `Select all`, `Cut`, `Copy` and `Paste` follow the same
   `ui::text_model` code as the search fields once the geometry is in.
2. Add channels (`add_channels.rs`).
3. The OpenSubtitles fields (`search_subs.rs`, including its password flag: a secret field has no menu).
4. The two `egui::TextEdit` fields (`convert.rs:428`, `bookmarks.rs:126`), which carry egui's own menu today.
5. The selection's text colour as a theme value (the reference takes it from Qt's palette), with a line in
   `differences.md`.

## Not in either version yet

- The Windows build of 0.8.198 exists; the tarball ships with it.
- The queue x hover frame was not captured in the 0.8.198 run (the queue panel was not on screen); it is owed.
- Unsetting "Always play .mp4 files with FFmpeg" in the test profile `/tmp/ydata70`.

## Where the work is

`src/ui/text_model.rs` owns the model, the menu and the drawing helpers. A field is wired by giving its state a
`Sel`, an `edit_menu: Option<(Pos2, Option<usize>)>`, a `mouse()` call, a `keys()` call, `draw_selection()`, the
caret from `index_x()`, and one `show_menu()` call drawn at the end of the frame - the popup must be painted after
the panels, or a panel's scrollbar lands on top of it.
