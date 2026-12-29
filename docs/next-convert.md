# Convert.qml against src/ui/convert.rs - the checklist

Read from /tmp/ref/qt/qml/dialogs/Convert.qml (164 lines) after the dialog became reachable in 0.8.171 (frame AE6).
The dialog itself is built; this is what to check row by row before the converter's job is called done. The rule is the
usual one: the QML decides, the port follows, and a difference that is the reference's own bug is logged, not fixed.

## Shell
- `maxWidth: 540`. In AE6 the dialog spans x 336-872 = 536 wide, so the width is right; confirm against the 540 cap when
  a long file name is shown.
- `property real most: 0` - the window only ever grows with the tab and the (i) popovers, never shrinks, and the buttons
  stay at the bottom. Check by switching Smaller -> Target size -> Audio only and back: the dialog must not jump shorter.
- `closePolicy: job.busy ? NoAutoClose : CloseOnEscape | CloseOnPressOutside`, `beforeClose` asks `askStop()` while busy:
  Ask.qml with "Stop converting?" / "%1 is still being made." / ok "Stop" / cancel "Keep going in the background".

## Tabs (Segmented)
- not audio: [["resolution","Smaller"],["size","Target size"],["video","Video format"],["audio","Audio only"]]
- audio: [["audio","Convert"],["size","Target size"]] - two tabs only, and mode defaults to "audio".
- The description line under the tabs, verbatim:
  resolution "A lower resolution: a much smaller file that still looks good on a phone or in a chat."
  size (not audio) "Under this size, for upload limits (Discord, WhatsApp, e-mail). The quality and resolution follow from the size and the length."
  size (audio) "Under this size, for upload limits (Discord, WhatsApp, e-mail). The sound quality follows from the size and the length."
  video "The same picture in another video format."
  audio (not audioOnly) "Only the sound, as an audio file."   audio (audioOnly) "The same sound in another audio format."

## Rows (every one is a SettingRow with popover: true, so it carries an (i))
- Resolution - shown in resolution mode. Options: [1080,720,480,360,240,144] filtered `!srcHeight || h < srcHeight`,
  label "240p" plus "  ·  ≈ 8.4 MB" when an estimate for that height exists. **The estimates are missing in the port**
  (AE6 shows a bare "144p"): they come from Converter.estimate, a short background trial, one per height, run when the
  mode, the item or the fps changes (`runEstimate`), and stopped when Start is pressed.
- Size (MB) - shown in size mode. A TextField, width 90, default "10", placeholder "10".
- Format (video) - shown in resolution, video, and size-when-not-audio. Options mp4/mkv/mov filtered by `fmts`.
- Frame rate - shown when !audioOnly and (video or resolution). Options: 0 "As it is", 24, 25, 30, 60.
- Format (audio) - shown in audio mode. Options mp3/m4a/flac/wav filtered.
- Format (size + audioOnly) - shown in size mode for an audio file. Options mp3/m4a only (no lossless target).
- The (i) texts are long and fixed; take them from the QML, do not write new ones.

## Progress and status
- A 6px bar, radius 3, colour Theme.track, fill Theme.accent, `visible: job.busy || made !== ""`, full width once made.
- One status line under it, colour: danger when failed, text when made, muted while working:
  failed -> the error; made -> summary + newline + the made file's name; busy -> "doing… NN%" where doing is
  "Compressing %1 to %2p" / "Compressing %1 to under %2 MB" / "Converting %1 to %2" / "Saving the sound of %1 as %2",
  plus " (two passes)" in size mode when not audioOnly.

## Buttons (right aligned, spacing 8)
- "Show in folder" (ghost) when made; "Minimize" and "Run in background" (ghost) while busy; "Stop" while busy else
  "Close" (ghost); "Again" when made else "Start" (primary, enabled only when format !== "").

## start()
- clears made/failed/summary, stops the estimate trial, builds { src, mode, duration, srcHeight, fps (0 in audio),
  format, height (resolution only), sizeMB }.
- "Type a size in MB" when size mode and the field is not > 0.
- "The file is already smaller than that (%1)" when sizeMB*1048576 >= srcBytes.
- a refused start shows job.error in the same status line.

## jobDone(ok, out, err)
- ok: made = out; summary "Done - compressed to %2p (%1)" / "Done - compressed to %1 (under %2 MB)" / "Done - converted to %1 (%2)".
- err === "Cancelled" is not a failure; anything else shows as failed.
- own window and ok -> ctl.alert(0) (taskbar flash).
- inBackground -> ctl.convertEnded(dialog, summary + " · " + name) as the OSD.

## Probe
- `probed`: a non-audio item with no duration or no height gets job.probe(src) for both, because a target size and the
  estimates need them. srcHeight = it.height || probed.height || 0, duration likewise.
