# Multi-select (#49) - the reference's model, and what to port

Read from /tmp/ref/qt/qml: Main.qml:126-160 (the selection state and its actions), Main.qml:212-216 and :227 (the entry
menu when several are selected, and the Select/Deselect row), Main.qml:1395-1405 (the keys), and
library/Browser.qml:167-196 (the selection bar). The port has none of it: `browser::Outcome` has no selection, the
card draws no check, and menu::entry_items takes no selection.

## State (Main.qml:126-128)
- `sel`: a map from src to true - a set, not a list.
- `selAnchor`: the src of the last single toggle, used as the start of a Shift range.
- `selectedItems`: `vis.filter(i => sel[i.src])` - the *visible* order, so the header count and the bulk actions always
  follow what the grid shows. Keep the port's own visible order (the same list the grid lays out).

## selectClick(it, range) (Main.qml:129-136)
- range and both anchor and item are in `vis`: every item between them inclusive gets selected (adds, never removes).
- otherwise: toggle that one item, and set the anchor to it.

## selectAll / clearSelection (Main.qml:137-138)
- selectAll: every visible item.
- clearSelection: the set empties and the anchor clears.

## selActions(list) (Main.qml:139-152), in this order
1. "Play" - accent, play icon: clears the selection, then plays the first item with the whole list as its queue.
2. "Add %1 items to a playlist…" - the count in the label.
3. "Mark as watched" / "Mark as unwatched" - one label for all: unwatched only when every item is already watched.
4. "Remove text from names…" (#125).
5. "Original names" - only when some item has a name of its own.
6. separator.
7. inside one's own playlist: "Remove %1 items from playlist", else "Remove %1 items from library" - danger, trash.
The port backs 1, 2, 3 and 7 today (play, add-to-playlist, watched, remove); 4 and 5 need the rename feature (#125),
which is not ported, so they are omitted rather than drawn dead - the same rule as everywhere else.

## The entry menu with a selection (Main.qml:215-216, :227)
- A card, more than one selected, and this card among them: the menu is a header "%1 selected" followed by
  selActions(selectedItems) - not the single-item rows.
- Otherwise the single-item rows stand, and a card gets a last row: "Select" or "Deselect" with icon check and
  kbd "Ctrl + click".
- The card's own click: Ctrl+click toggles (selectClick(it, false)), Shift+click ranges (selectClick(it, true)),
  a plain click plays as before.

## Keys (Main.qml:1395-1405)
- Ctrl+A selects all, Escape clears, Delete runs the last selAction (remove) - only while browsing and only with a
  selection; a dialog or menu open swallows them first.

## The selection bar (Browser.qml:167-196)
- A floating panel centred horizontally, `y = height - h - 22`, 150 ms fade and 150 ms slide up 20 px, width
  `row + 20`, height `row + 16`, radius 12, panel colour, 1px line border.
- Its row, 10 in and 8 down, 6 apart: "%1 selected" (DemiBold, 32 tall, 8 padding each side), then one compact Button
  per selAction that is not a separator, then "Select all", then "Clear selection" with the x icon.

## Frames to prove it
1. One card selected: the menu shows "Deselect" with kbd "Ctrl + click"; the bar shows "1 selected".
2. Two selected: the menu is the header "2 selected" plus the bulk rows; the bar shows "2 selected".
3. The bar itself, at rest, with its buttons (Select all, Clear selection).

## Open: the bar's centre is 37 px left (0.8.179)

The bar is centred on `ui.ctx().screen_rect()`, which is 1206 wide in this window, so it lands at 111..1096 instead of
the 146..1134 the window's own 1280 gives. The right source is the content area the reference's Browser fills
(Main.qml:1102 `Browser { anchors.fill: parent }`): in main_window that is `body`, the rect under the title bar, whose
centre is 640. It is not in scope inside browser::show, which only receives `main` (the grid area, centre 752), so:
- browser::show gains one parameter, `centre_x: f32`, used for `let left = centre_x - bar_w / 2.0`;
- main_window passes `body.center().x` at the call site (the same `body` used at main_window.rs:1487 to build `main`).
Then capture one frame and measure: the bar must span about 146..1134 with "Clear selection" whole.

## Open: the selection keys are unproven

Ctrl+A / Escape / Delete are built (Main.qml:1395-1405) and the Ctrl+A guard is fixed (it required a selection to start
one). The capture attempt sent the key while a menu was open, and a menu correctly takes its own keys first. Prove it
with the menu closed: launch, `xdotool windowactivate --sync <win>`, `key --window <win> --clearmodifiers ctrl+a`, one
frame with every card checked and the bar reading "N selected", then Escape and a frame with none.
