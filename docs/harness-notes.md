# Capture harness notes (how the frames are made, so they can be remade)

Not part of the port. Everything here is about the Linux box the frames are captured on.

## The build on one core

- The box has **one core**. The app crate with the release profile (fat LTO, codegen-units 1) takes about 85-120 s
  to compile and link. A bash call is capped at 120 s and **detached processes are killed when the call returns**,
  so a build cannot outlive a call and a killed attempt restarts that crate on the next try.
- **Kill the running player before building.** It decodes continuously and takes the core; with it running the
  build sat at 117 s+ and never finished, with it killed the same build linked in 1m25s (Linux) and 1m03s (Windows).
  This is the lever that made 0.8.197 possible in one call per target.
- One target per call: `cargo build --release` then `cargo build --release --target x86_64-pc-windows-gnu`.

## libVLC on this box

- Not installed by default and **not kept across a sandbox restart**. The symptom is
  `libVLC: NOT FOUND (set YPLAYER_VLC to the folder holding libvlc.dll)` in the app log, and a player that opens
  the file, stays on the grid and never shows a picture - which looks exactly like a port defect. It is not.
- Restore: the .debs are in /tmp/vlcdeb; `dpkg-deb -x` each into /tmp/vlcx, then run with
  `LD_LIBRARY_PATH=/tmp/vlcx/usr/lib/x86_64-linux-gnu YPLAYER_VLC=/tmp/vlcx/usr/lib/x86_64-linux-gnu`.
  (YPLAYER_VLC alone is not enough: libvlc.so.5 needs libvlccore.so.9 beside it on the loader path.)

## X and input

- `setsid Xvfb :99 -screen 0 1308x878x24` after any restart; the window clamps itself to 1203x800 on that screen.
- **There is no window manager**, so the app has no X keyboard focus by default and typed text goes nowhere:
  `xdotool windowfocus --sync $(xdotool search --name yPlayer | head -1)` before typing. Without it a working
  text field looks dead - that is what the settings search field looked like in the first attempt.
- `gtk-application-prefer-dark-theme=1` in ~/.config/gtk-3.0/settings.ini for the native file dialog.

## Library and coordinates

- `YPLAYER_USER_DATA=/tmp/ydata70` with a seeded `library.json` whose `library` array is a list of
  `{"src": ..., "added": 0}` items (not folders).
- In the library, the item's context menu (Play, Compress or convert..., Media information) opens on a right click
  **on a card**; a right click in the gap only shows the hover tooltip. In the player the context menu is a plain
  right click anywhere on the picture.

## Typing Arabic into a field with xdotool

`xdotool type` refuses multibyte text ("Invalid multi-byte sequence"), so Arabic goes in as Unicode keysyms:
`xdotool key U0641 U064A U062F`. One or two of those register reliably; a five-letter word drops characters
and the field then holds something shorter than intended, which reads in the app as "Nothing found". So a
harness "nothing found" is not evidence that a filter is broken - check what the field actually holds, or type
one letter. `xclip` and `xsel` are installed, so a clipboard paste is the other route.

## Two frames are not a pair until their hashes differ

Twice now a report has paired two frames that were byte-identical - TR4 earlier, WF0/WF2 in the 0.8.198 run - because
the second capture was taken while nothing had changed yet, or the change had already happened before the first.
Comparing them by eye is not enough: `sha256sum` both files first, and if they match, the "before" and "after" is one
frame and the claim built on it is empty. Compare the hash before the caption, not after.

## Measure a file where it lives, then check it against the send result

Twice now a report has carried a number that was not the file's. On 22 Dec the two queue frames went out with sizes
read from the wrong folder: the report said 139,091 and 142,028 bytes, the attachments were 142,456 and 145,369. The
sha256 values were right, so the frames were right; the sizes were invented by reading in the wrong place.

The rule: `stat -c '%s %n'` and `sha256sum` in the folder the file actually lives in, then compare both against the
`attachments[]` block the send returns (`byte_size`, and the file's own hash). The send result is the last place the
number can be checked, and it costs nothing.

## The control bar's cells are at y 786, not y 735

In a 1203x800 window the control bar's right-hand icons (audio, subtitles, settings, queue, list) sit at y 786; x 1055,
1088, 1118, 1153. Five clicks at y 735 hit the picture, not the bar, and I read "the quick panel does not open" off
them. Measure the bar before clicking it: the seek bar's own line is at y 764 and the icons' centres 22 below it.
From the panel: the tabs are at y 70 (Playback 830, Video 931, Audio 1030, Subtitles 1166), and the Subtitles tab's
"Search online" row is at (1068, 350).

## An edit anchor can match the wrong block

`if self.add_channels.open {` appears twice in main_window.rs - once in handle_keys and once in the Channels
file-picker result. A guard anchored on that line went into the picker handler, compiled, and did nothing; the build
after it still leaked keys and only the log line showed it. Anchor on a comment unique to the block, and check the
line number the edit landed on before building.
