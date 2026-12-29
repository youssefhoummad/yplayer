# The libmpv experiment

A separate binary, `yplayer-mpv`, behind the `mpv-experiment` feature (`Cargo.toml` `required-features`), so the
normal build never compiles it and nothing in the normal tree changes. libmpv is loaded at run time through
`libloading`, the same way `vlc_player.rs` loads libVLC: no link step and no DLL in the normal build.

Delivery decided by her (2026-12-25): the mpv experiment ships **three** files - the exe, `libmpv-2.dll` and the
source tarball, each clearly named. The normal build stays at two.

## Steps, in her order

1. **Open a file and play it, the frames in the texture.** Done, measured here on Linux: SW render
   (`MPV_RENDER_API_TYPE_SW`, `rgb0`, stride = width*4) into our own buffer, then `ColorImage` and the texture. Two
   frames of `/tmp/tests/long.mp4` two seconds apart carry the burnt-in counter `00:00:08.733` / `131` and
   `00:00:10.800` / `162`, so the picture advances. Window title reads `yPlayer v0.9.1+mpv-test`.
2. **Audio.** Done: `audio` is no longer disabled, and the path was measured with mpv's PCM sink (`ao=pcm`,
   `ao-pcm-file`) on `/tmp/tests/tone15.wav`: 2,646,016 bytes, `WAVE_FORMAT_EXTENSIBLE` (tag 65534), 2 channels,
   44100 Hz, 16-bit, 2,645,948 audio bytes = 14.998 s. The harness's own measurement was 2,646,000 bytes for the same
   tone. Not measured: a real sound device (the container has none) - the decode and the sink are what this shows.
3. **Transport.** Done: `cycle pause`, `seek 5 exact`, `add volume 5`, and the three properties read back into a
   line under the picture. Measured on `/tmp/tests/long.mp4`, paused between presses so playback cannot blur the
   number: `time-pos` 6.200000 -> 11.200000 -> 16.200000, exactly +5.000 a press. Her decision (2026-12-25) is
   `exact`, because the default keyframe seek jumped 8.33 s on this file and reads as wrong to a user; `exact` was
   Measured after her correction: `/tmp/tests/big4k.mp4` (3840x2160, 25 fps, 60 s, GOP 250 = a keyframe every
   10 s, 84,409,040 bytes), paused, five presses timed from the command to the frame whose `time-pos` reached the
   target: 40, 26, 24, 26, 28 ms, at 0.24 s and 5.24 s from the previous keyframe. Tens of milliseconds, not
   seconds; the worst case (a target 9.9 s from its keyframe) was not captured. Pause: the clock freezes (17.866667 in two captures 2.4 s apart). Volume: 100 ->
   105, with libmpv's own OSD «Volume: 105%» drawn through the same SW render. The pause flag is read with
   `mpv_get_property` and `MPV_FORMAT_FLAG`, not as a string, because a false flag comes back as an empty string.
4. **Chapters from libmpv.** Done: `chapter-list` is JSON and is parsed as JSON. On `/tmp/tests/chap.mp4` the line
   reads `chapter 2 of 3: Intro @ 0.0 | One @ 2.0 | Two @ 5.0`, the harness's own Intro/One/Two.
5. **Waveform.** Done: mpv's PCM sink writes the decoded audio (`YPLAYER_MPV_AO=pcm`, `YPLAYER_MPV_AO_PCM_FILE`),
   and once playback ends the file is read and a per-second peak taken from it - `read_peaks`, one bar per second
   along the top of the picture. On `/tmp/tests/tone15.wav`: 2,646,016 bytes in, **15 bars**, label
   `waveform: 15 s, peak 0.08`, the same 0.08 the harness measured.

## Open items

- **The picture is stretched to the window**, with no keep-aspect and no letterbox. Her word (2026-12-25): this
  belongs with the video layout, not with the mpv steps, and is logged here so it is not forgotten.
- The experiment draws no title bar of its own yet; the window title is the app's, `yPlayer v<ver>+mpv-test`.
- **A file with no chapters prints `chapter   of 0:`** - an empty index beside a zero count. Correct data, broken
  reading. Her word (2026-12-25): logged with the video layout, not fixed now.
- (Resolved) The pause word looked blank on `long.mp4` only because those frames were captured before the flag fix;
  `chap.mp4`'s frame, captured after it, reads `pause yes`. Check the frame archive before diagnosing a display
  fault.

## If we return to this path

Her decision (2026-12-25): **yPlayer stays on libVLC**. The interface is built on libVLC, and rebuilding it on mpv
would be rebuilding the application. The experiment answered the technical question and stops here. What a player on
this path would still need, in her words, logged so it is not lost:

1. The interface itself: this build is a window with the picture and a diagnostics line. No sidebar, no control bar,
   no menus, no library page - all of them are built on libVLC in the normal yPlayer.
2. The picture's aspect: keep-aspect and letterbox.
3. Our own OSD in Arabic, instead of libmpv's own (`Volume: 105%`).
4. Tracks: audio and subtitle selection, external subtitles.
5. The layout: the seek bar, full screen, window sizing, the thumbnails, the library, the log.
6. Windows: `libmpv-2.dll` in the package (her call: three files for the mpv experiment).
7. Recording: not measured on mpv at all; her open question about a disc or an `.iso` is still open.

## The Windows package: not shipped, and why

The experiment's Windows package was to be three files - the exe, `libmpv-2.dll` and the source tarball. It was
built (the cross-compiled `yplayer-mpv.exe` links nothing at build time and loads `libmpv-2.dll` from beside itself
on Windows) and then **stopped by her decision (2026-12-25)**, because the DLL is **123,267,584 bytes** (123 MB) from
shinchiro's `mpv-dev-x86_64-20261210-git-afd386480c` build, while the delivery channel carries **20 MB in total** per
message. Every alternative asked her to download a large third-party file herself, for a diagnostics window. The
experiment had already answered its question.

**Would a smaller static build help? (estimate, not a measurement)** No, not to the size that matters. mpv cannot be
built without FFmpeg inside - libavformat/libavcodec are how it demuxes and decodes - so "static without FFmpeg" is
not a build that exists. What the 123 MB is mostly made of is those same libraries. Trimming the optional parts
(libass, lua, scripting, the extra audio outputs and filters) realistically lands somewhere around 50-80 MB, still
well over a 20 MB channel, and it would also remove subtitles, which this player needs. A real delivery would be a
file host or a File with a link, not a smaller DLL.
