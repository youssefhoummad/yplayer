# Next slice: the FFmpeg playback path (Engine.qml `byFfmpeg` + vlcplayer.cpp TcSource)

This is what the item menu's "Always play .%1 files with FFmpeg" row and Settings → Engine → "Always play with
FFmpeg" (classicTypes) are for. It is NOT a libVLC option: `:vlcr-ffmpeg=<seconds>` is the reference's own stream.

## The reference, line by line

Engine.qml:96-99
    ffmpegTypes(): Settings.values.classicTypes, lowercased, split on whitespace/comma/semicolon/dot, empties dropped
    byFfmpeg(src): the extension is non-empty, the file is not MIDI, and the extension is in ffmpegTypes()
    setByFfmpeg(e, on): classicTypes = the list without e, plus e when on, joined with ", "

Engine.qml:111 (the media options of an open)
    if (byFfmpeg(src)) options.push(":vlcr-ffmpeg=" + (library.item(src).duration || 0))

vlcplayer.cpp:351-371 (TcSource)
    struct TcSource { QStringList args; QProcess *p; }
    tcOpen:  start ffmpeg (ffmpegPath()) with args, ReadOnly; *size = UINT64_MAX (a stream of unknown length);
             return 0 only if it started within 5 s, else -1
    tcRead:  wait while no bytes are available (200 ms slices), return 0 at the end when the process is gone, else
             hand back what is buffered
    tcClose: kill the process, wait up to 2 s, delete both

vlcplayer.cpp:395-416 (open)
    opts: the ":vlcr-ffmpeg=" option is taken out of the list and its value is the length in seconds (tcLen)
    m_tc = tcLen >= 0 && the source is not a URL; m_tcOffset = startMs; m_tcLength = tcLen * 1000;
    m_tcPlayed = 0; the clock is invalidated
    the Ogg copy path is skipped while m_tc
    media = libvlc_media_new_callbacks(inst, tcOpen, tcRead, nullptr, tcClose, t) with
      args = -hide_banner -loglevel error -nostdin
             [-ss <startMs/1000 with 3 decimals>]
             -i <path> -map 0:v:0? -map 0:a:0?
             -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p
             -c:a aac -b:a 192k -ac 2
             -f mp4 -movflags frag_keyframe+empty_moov+default_base_moof pipe:1

vlcplayer.cpp:481-484 setKnownLength(seconds)
    only while m_tc and m_tcLength <= 0 and seconds > 0: m_tcLength = seconds * 1000, and the option is rewritten so
    a later seek carries the length too

vlcplayer.cpp:486-493 seek(ms)
    while m_tc: open(m_src, max(0, m_tcLength > 0 ? min(ms, m_tcLength - 300) : ms), m_opts), the pause remembered and
    re-applied (m_pauseWhenPlaying). libVLC's own seek is not used.

vlcplayer.cpp:597-605 poll()
    libVLC reports no time for the piped fragmented MP4, so the port keeps its own: while the state is playing (3),
    the elapsed clock time times the rate is added to m_tcPlayed; the clock is invalidated whenever it is not
    playing; time = m_tcOffset + m_tcPlayed, length = m_tcLength (>0) or -1, and time is clamped to length.

## What the port needs

1. `src/tc_source.rs`: the three callbacks over a `std::process::Child` (stdout piped, stderr null), with the
   lifetime the reference has (a Box passed as the opaque pointer, freed in close).
2. `vlc_player.rs`: `libvlc_media_new_callbacks` in the loaded API (it is in libvlc 3), the open path above, and the
   fields m_tc / m_tc_offset / m_tc_length / m_tc_played / m_tc_clock next to the existing media options; `time()`
   and `length()` answer from them while m_tc; `seek()` re-opens with -ss; `set_known_length()` for a late duration.
3. `main_window.rs`: `by_ffmpeg(src)` and the option pushed at open, `set_by_ffmpeg(ext, on)` writing classicTypes,
   the item-menu row (Main.qml:226) with its "Always play .%1 files with FFmpeg" label and its checkmark, and
   Settings → Engine's row turned from dead to live (settings_window.rs:514).
4. Proof: an .mkv in a folder, classicTypes set to mkv, play it, and the log should show the ffmpeg spawn with the
   reference's arguments while the picture plays and the timeline keeps counting (the port's own clock).
