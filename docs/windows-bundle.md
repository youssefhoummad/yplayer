# The Windows bundle (how it is made, so it can be remade)

One download is 20 MB at most, so the bundle ships as three zips that all extract into the same `yPlayer`
folder. Explorer merges them; she double clicks `yPlayer-0.1.0-win64.exe` inside.

## 1. libVLC, VideoLAN's official build, trimmed

    VERSION=3.0.24
    curl -LO https://download.videolan.org/pub/videolan/vlc/$VERSION/win64/vlc-$VERSION-win64.zip
    curl -LO https://download.videolan.org/pub/videolan/vlc/$VERSION/win64/vlc-$VERSION-win64.zip.sha256
    sha256sum vlc-$VERSION-win64.zip     # must equal VideoLAN's
    unzip -q vlc-$VERSION-win64.zip

Trim (`/tmp/trim2.py` is the working copy):
- the reference's own trim (app/scripts/fetch-vlc.js): no gui, lua, control, visualization, video_splitter,
  services_discovery; stream_out only record/standard/es/dummy/duplicate; access_output only file; only .dll;
- plus what this port does not use yet: libaom libdcp libdmo libdvdnav libdvdread libimem liblibbluray libnfs
  librist libscreen libsftp libvnc libx264 libx26410b libx265.
Result: 83 MB of plugins instead of 140 MB; 42.4 MB zipped with the exe.

## 2. The exe

    PATH=$HOME/mingw/usr/bin:$PATH cargo build --release --target x86_64-pc-windows-gnu

The release profile (lto, codegen-units 1, strip) keeps it at ~6 MB. The mingw toolchain is the extracted
Ubuntu jammy debs in `$HOME/mingw` (binutils + gcc-mingw-w64-x86-64-posix + mingw-w64-x86-64-dev).

## 3. The three parts

    part 1  yPlayer-0.1.0-win64.exe, README.txt, vlc/{libvlc.dll, libvlccore.dll, COPYING.txt},
            vlc/plugins/* except codec, demux, access        (~17.5 MB zipped)
    part 2  vlc/plugins/codec                                   (~15.7 MB)
    part 3  vlc/plugins/demux, vlc/plugins/access               (~9.2 MB)

Layout the app expects: `yPlayer-0.1.0-win64.exe` and `vlc/` side by side. `load_library()` looks in the
exe's folder, its `vlc` and `lib` folders, then the system; it sets VLC_PLUGIN_PATH to `<dir>/plugins` or
`<dir>/vlc/plugins`; on Windows it preloads libvlccore.dll with LOAD_WITH_ALTERED_SEARCH_PATH first.
