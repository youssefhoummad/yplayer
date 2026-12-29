# 0.8.200 - what is in it and what is still owed

Done in the tree (Linux build captured, frame NK0.png, title bar v0.8.200):

- `dialogs/Network.qml`'s URL box is the reference's `TextEdit` with `WrapAnywhere` inside a Flickable:
  `text_model::{wrap, line_of, ml_caret, ml_index_at, ml_draw_selection, ml_keys, ml_mouse}`, used by
  `src/ui/network.rs`. Caret, selection across lines, Home/End per line, Ctrl+Home/End, Enter, wheel scroll.
- The dialog's playlist name and synchronous path go through the shared single-line model.
- `Event::Copy`/`Cut`/`Paste` handled in both key models: keyboard clipboard was dead in every field before this.
- `ml_draw_selection` clipped to the field (the ten-line selection painted seven bands outside the box).

Still owed for 0.8.200, in the order the parent set:

1. `dialogs/AddChannels.qml` - add channels. CODE DONE, NOT YET FRAMED: both fields go through text_model
   (caret, selection, Ctrl+A/C/X/V, Home/End, Delete), the Browse button is Button.qml's ghost (no background or
   border until hovered, Theme.text2 label), Enter submits only when the link is not blank
   (`onAccepted: if (text.trim()) dlg.done(...)`), and `open_now()` fills a clipboard `.m3u` link and selects it
   (`/^https?:\/\/\S*\.m3u\S*$/i`). Blocker for the frame: the TV channels view did not open from the rail in the
   harness (see the rail note below), so the dialog's own entry point could not be reached.
2. `dialogs/SearchSubs.qml` - the OpenSubtitles fields. The key comes from `OPENSUBTITLES_API_KEY` else `keys.json`;
   with neither, the nokey dialog state exactly as the reference draws it. Do not invent a key.
3. The two egui `TextEdit`s still drawn by hand: `convert.rs:428` and `bookmarks.rs:126`.
4. The selection colour as a theme value (the reference takes it from Qt's palette; the port hard-codes
   `Theme.accent` for TextInput and `accent_soft` for TextEdit - logged in differences.md).
5. The URL box's right-click `EditMenu` (`Network.qml:36` attaches one): Cut/Copy/Paste/Select all are keyboard-only
   there today.

## Corrected: the rail's TV row is not missing

An earlier note here claimed the rail drew seven icons for eight items and that the TV channels row was absent. It was
wrong. The rows are 38 high with a 4 gap from body top + 8, so they span y 40-78, 82-120, 124-162, 166-204, 208-246,
250-288, 292-330, 334-372; the scan behind the claim started at y 70 and so missed the home row's band, and the band
it read as "the row after Network" was the TV row itself. Non-background pixel counts per row are 100, 141, 154, 105,
113, 91, 128, 69 - every row draws. The TV icon is `view_tv`'s own path (rect 3 7 18 13, plus M8 3l4 4 4-4). Nothing
to fix in the icon cache and no skipped row.

What was actually unresolved was the click test only: a click at y 252 or 253 sits in the gap between the Network and
TV rows, and Playlists was the active view, so "nothing happened" was the wrong conclusion. Click the TV row at
y 237 and frame what opens.

## Add channels and the TV empty state (framed, in the tree)

- `ChannelsView.qml:30/79/203 addList()`: both callers open `dialogs/AddChannels.qml`; the port went to a native
  picker. Fixed - the dialog's own Browse is what opens the picker.
- The dialog: fields on the text model, ghost Browse, Enter only when the link is not blank, `open_now()` prefills
  and selects a clipboard `.m3u` link.
- The TV empty state: the reference's Column and Grid, both buttons, the wrap width fixed, "Open Extensions" live.
- The window no longer sees the keys of an open Add channels dialog, and the dialog consumes its Enter/Escape.
- Frames: OA1 (both buttons), OB1 (Settings -> Extensions), OE1 (the error line), OF1 (a real list, 3 channels).

## Next run: the URL box's EditMenu (lead located, nothing changed)

`text_model::edit_menu` (line 341) is written and has no caller except the library search field in `browser.rs:309`
(`open_on_right_click` + `edit_menu` with `menu::OWNER_BROWSER_FIELD`). Network.qml attaches an EditMenu to the URL
box, so that is the owed item: give `Network` the same `edit_menu: Option<(Pos2, Option<usize>)>` field, call
`open_on_right_click` after the box is drawn, and hand the popup to `text_model::edit_menu` with the box's own
`sel`, `read_only: false`, `secret: false`. Check `menu::OWNER_BROWSER_FIELD`'s type first: if the owner ids are a
closed list, the network box needs its own constant rather than borrowing the browser's.

## URL box EditMenu (wired and opening, disabled states unproven)

`Network` has `edit_menu: Option<(Pos2, Option<usize>)>`; `open_on_right_click` runs on the URL box's rect with
`menu::OWNER_NETWORK_FIELD` (3), and the popup is drawn from `show()` with the box's own `sel`. Frame PD0 shows the
four items. Still owed: a pair of frames that shows the disabled rules both ways (EditMenu.qml:20-24), since PD0's
popup does not settle whether the items grey out when the selection is empty or the clipboard is empty.

## Settling the EditMenu's disabled rules (the parent's test)

Measure, do not eyeball: MenuItem.qml:23 dims a disabled row to opacity 0.4, so a disabled label's brightest pixel
lands near 83 against an enabled 207. In PD0 all four labels measured 207, which is consistent with a live selection
and with the rule not applying here - the frame cannot tell them apart.

Two frames, each with the number for every label:
1. empty selection: click once in the box and confirm in that same frame that there is a caret and no tint band,
   then right-click without touching the text. Cut and Copy must measure about 83, Select all 207, Paste whatever
   the clipboard holds.
2. a selection present: Ctrl+A, right-click, all of Cut/Copy/Paste at 207 (with text on the clipboard).
