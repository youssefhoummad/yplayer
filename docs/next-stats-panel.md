# Next slice: StatsPanel (#171)

Reference: `qt/qml/player/StatsPanel.qml` (55 lines) and `qt/src/vlcplayer.cpp` `VlcPlayer::stats()` (line 878).

## The panel (QML, verbatim facts)
- A `Rectangle`, not a dialog: `width: col.implicitWidth + 24`, `height: col.implicitHeight + 20`, radius 8,
  `color: Qt.rgba(0,0,0,0.72)`, border 1px `Qt.rgba(1,1,1,0.12)`.
- Placed in Main.qml:1113 at `x: 16; y: 16; z: 4`, visible when `statsOn && inPlayer && !!current`.
- Column at x 12, y 10, spacing 3. Head row: "Statistics" 13px DemiBold white, then "×" 14px #bbbbbb which sets
  `ctl.statsOn = false`.
- Ten rows, each a Row with spacing 10: label `width: 130`, 12px, #bbbbbb; value 12px white, tabular figures.
- A 1000 ms timer calls `read()` on start and every second: `rate[k] = max(0, now[k] - before[k])` over the keys
  decoded, displayed, lost, fromVlc, toWindow, skipped, corrupted, lostAudio; `before` is cleared when hidden.
- `n(k)` prints "–" when the rate is undefined; `total(k)` appends "  (N)" from the current totals.

Rows, in order:
1. Video: `codec + "  " + frame + (fps ? "  " + fps(3dp, trailing zeros trimmed) + " fps" : "")`
2. Decoder output: chroma
3. Decoded: `n(decoded) + " /s" + total(decoded)`
4. Shown by libVLC: displayed
5. Lost (late): lost
6. To the window: toWindow
7. Left out by Vela: skipped
8. Damaged data: `corrupted + "  ·  audio lost " + lostAudio`
9. Input: `round(inputKbps) + " kb/s"` or "–"
10. Screen: `hz(1dp) + " Hz"` or "refreshes not known"

## Where the numbers come from (C++)
- `fromVlc`, `toWindow`, `skipped`: Vela's own atomic counters; `chroma`, `frame` ("W × H") from its frame sink;
  `hz` from the vsync grid (1e9 / period).
- libVLC, from the media object: `libvlc_media_get_stats` → decoded_video, displayed_pictures, lost_pictures,
  demux_corrupted, demux_discontinuity, lost_abuffers, input_bitrate (libVLC's unit is bytes/ms → × 8000 for kb/s),
  read_bytes.
- `libvlc_media_tracks_get` → the first video track: codec (4 bytes, trimmed) and fps = fr_num / fr_den.
- Menu rows to add: Main.qml:1248 (player menu) and :1272 (item menu) both have a "Statistics" row with the info
  icon, `checked: statsOn`, `disabled` when nothing plays, action toggling `statsOn`.

## What the port needs first
- The FFI table in `src/vlc_player.rs` is a `sym!` list; it has no `libvlc_media_get_stats`,
  `libvlc_media_player_get_media`, `libvlc_media_tracks_get` / `media_tracks_release`, and no `media_stats` or
  `media_track_t` layouts. The struct layouts must match libVLC 3 exactly — write them from `vlc/libvlc_media.h`
  in the bundled libVLC headers, field for field, and check the size before trusting the numbers.
- The port's frame callback already knows the decoded chroma and size (the sink is written in
  `src/vlc_player.rs`), and `src/vsync.rs` has the pacing grid the reference reads `hz` from.

## The API the port can actually call (libVLC 3 public headers, ~/vlc/usr/include/vlc)
The reference reads VLC's *internal* structs (`media_stats`, `video_track`); the public library exposes the same
numbers under different names. Map them like this:

- `int libvlc_media_get_stats(libvlc_media_t *, libvlc_media_stats_t *)`, with
  `libvlc_media_stats_t { int i_read_bytes; float f_input_bitrate; int i_demux_read_bytes; float f_demux_bitrate;
  int i_demux_corrupted; int i_demux_discontinuity; int i_decoded_video; int i_decoded_audio;
  int i_displayed_pictures; int i_lost_pictures; int i_played_abuffers; int i_lost_abuffers;
  int i_sent_packets; int i_sent_bytes; float f_send_bitrate; }` (fields in that order; ints and floats mixed,
  so `#[repr(C)]` with the same order is required).
  decoded = i_decoded_video · displayed = i_displayed_pictures · lost = i_lost_pictures ·
  corrupted = i_demux_corrupted · lostAudio = i_lost_abuffers · inputKbps = f_input_bitrate * 8000.
- `libvlc_media_t *libvlc_media_player_get_media(libvlc_media_player_t *)` — release with `libvlc_media_release`.
- `unsigned libvlc_media_tracks_get(libvlc_media_t *, libvlc_media_track_t ***)` and
  `void libvlc_media_tracks_release(libvlc_media_track_t **, unsigned)`.
  `libvlc_media_track_t { uint32_t i_codec; uint32_t i_original_fourcc; int i_id; libvlc_track_type_t i_type;
  int i_profile; int i_level; union { libvlc_audio_track_t *audio; libvlc_video_track_t *video;
  libvlc_subtitle_track_t *subtitle; }; unsigned i_bitrate; char *psz_language; char *psz_description; }`
  codec = the four bytes of i_codec trimmed · the first track with i_type == libvlc_track_video (1) gives
  fps = i_frame_rate_num / i_frame_rate_den, width/height from i_width/i_height.
- `hz` comes from the port's own pacing grid in `src/vsync.rs`, `chroma` and `frame` from the frame sink.
