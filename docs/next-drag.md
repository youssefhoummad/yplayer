# Drag and drop - what the reference actually has

Read from /tmp/ref/qt/qml before writing a line of it, because the scope the parent approved and the reference do not
match in one place.

## In the reference
1. Card.qml:121-155 - the drag is on the card's MouseArea: `drag.target: root.reorder && root.it ? ghost : null`,
   `drag.threshold: 6`, the cursor is an OpenHand while reorder is on, the ghost is a 1x1 Item that follows the pointer
   carrying `Drag.keys: ["vlcr-item"]` and `Drag.source: root`, `onReleased` calls `ghost.Drag.drop()`, and
   `drag.onActiveChanged` sets `ctl.dragging` (which suppresses hover tips and the hover ring).
   Its DropArea (Card.qml:146-155) is `enabled: root.reorder && !!root.it`, keys "vlcr-item": on a move it sets
   dropMark to "after" when the pointer is past the card's half width, else "before", and on a drop it calls
   `ctl.moveItem(d.source.it.src, root.it.src, after)`. The mark itself is Card.qml:117-120: a 3px accent bar at x -4
   ("before") or width + 1 ("after"), 1 from the top, thumb height - 2.
2. ListRow.qml:84-110 - the same source and the same DropArea for the list view.
3. Browser.qml:135-136 - both take `reorder: root.pg.reorder`, so a drag exists only inside one's own playlist, where
   reordering means something.
4. Main.qml:1340-1352 - a DropArea over the whole window for files dropped from outside (`text/uri-list`), enabled while
   no dialog is open: expandMedia, and if every path is a subtitle or lyric file it goes to the subtitles instead of the
   queue; otherwise `addSources(all, true)`.
5. NewPlaylist.qml:57 - files dropped onto the New playlist dialog are added to it.

## What is NOT in the reference
A drop target on the side panel's playlist rows. SidePanel.qml has no DropArea, no DragHandler and no drag keys, and
nothing in the reference adds to a playlist by dropping a card on it - that is done from the item menu's
"Add to playlist…" (Main.qml:220). So "drop a card on a playlist row to add it" would be an addition, not a port; it
needs her word before it exists. The approved slice is therefore the four points above, and the three frames become:
dragging a card inside a playlist with the mark showing "before" and "after", a drop that reorders, and the same in the
list view.

## The port side
- browser.rs already knows `pl_open` and the playlist index (main_window's `open_playlist_index()`), which is where
  `reorder` comes from; cards and list rows are drawn in browser.rs with `ui.interact(...)` on each card's rect.
- A drag is best kept in BrowserState: `drag: Option<(String src, egui::Pos2 at)>` and `drop_mark: Option<(String over,
  bool after)>`, with the pointer position read from egui and a 6px threshold from the press position.
- The ghost is a 1x1 invisible in Qt; in egui a small panel following the pointer reads better but would be an
  addition - the reference draws nothing under the cursor, so the port should draw nothing either.
- On release over another card: `library.move_playlist_item(pl, src, target, after)` - the same call the menu's Move up /
  Move down use (main_window.rs, menu::Action::PlaylistMoveUp/Down).
- Files dropped from outside (point 4) is a separate, bigger job (egui's dropped_files); it is worth its own slice.

## Where it stands after 0.8.183 (the second attempt)

Card.rs now gives the card `Sense::click_and_drag()` and reports egui's own `drag_started` / `dragged` / `drag_stopped`
through `Hit.drag`, browser.rs turns those into the drag state and the drop mark, and card.rs draws the mark
(Card.qml:117-120: 3px accent, x -4 before, width + 1 after, y 1, thumb.height - 2). main_window runs
`library.move_playlist_item` on the drop, the same call the menu uses, and logs it.
It still does not drag: with a continuous sweep from the first card onto the second (DG2 at 570, DG3 at 700) the two
frames are byte-identical, no mark appears, and the log has no playlist move line - so either egui reports no
`drag_started` on that card at all, or the drag never leaves the widget.
Next, in this order:
1. Log the three events: `log::line(&format!("card drag {src} started={} dragged={} stopped={} pos={:?}",
   resp.drag_started(), resp.dragged(), resp.drag_stopped(), ui.ctx().pointer_interact_pos()))` inside card::show when
   `pl_open`. That answers it in one run instead of guesses.
2. If `drag_started` never fires, the card's `ui.interact` may not be getting the press at all - the grid is drawn
   inside a clipped painter and the row may be registering its interaction with a different id per frame; check that the
   id is stable ("card", path) and that `rect` is the same rect the pointer is over.
3. If it fires but `dragged` does not, egui's drag threshold is in points, not pixels; the sweep must exceed it while
   the button is held.
The list view (ListRow.qml:84-110) still has no drag at all and must follow in the same slice.

## The synthetic drag source, and what is left

/tmp/dragsrc.py (workspace box) is a Gtk3 source that starts a `text/uri-list` drag after 2.5 s carrying
file:///tmp/lib2/clip2.mp4. With the app on the same :99 display it works as far as the overlay: DT2 (0.8.189) shows the
window in accentSoft with the 3px accent border and "Drop to add" centred, so the app's XDND enter and position are
live.
What it does not do is finish the drop: after `xdotool mouseup 1` the app logs no `dropped:` line and the frame is
unchanged. The release is not reaching the drag: a real Gtk drag owns the pointer grab, and this synthetic one started
with `drag_begin_with_coordinates` (TargetList of one text/uri-list entry) does not, so the button release goes to the
app window instead of ending the drag with an XdndDrop.
Next attempts, in order:
1. Keep the Gtk window in the drag and end it from the source: on a timer call `Gtk.drag_finish(ctx, True, False, 0)`
   (or `drag_end`) while the pointer is over the app, and see whether the app receives XdndDrop.
2. If not, drive a real drag: run a minimal file manager in the session (nothing installed) or use `xclip`-style
   selection plus Xdnd manually - neither is present, so this may simply be uncapturable in this harness, in which case
   say so and ask the parent to have her try it on her machine.
