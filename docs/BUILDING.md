# Building yPlayer for Windows (cross, from Linux)

The Windows build is a cross build from Linux with mingw-w64. The subtitle sync pulls whisper.cpp in, which needs a
C++ cross compiler and a newer mingw header set than the plain mingw-w64 10 ships.

## What the toolchain has to be

1. **libclang**, for the bindings `whisper-rs-sys` generates: `pip install libclang`, then
   `LIBCLANG_PATH=$(python3 -c "import site;print(site.getsitepackages()[0])")/clang/native`.
2. **mingw-w64 12 headers** over a gcc that runs here. Ubuntu 22.04's mingw is 10 and its `g++` link is broken; 24.04's
   gcc 13 needs glibc 2.36. The working mix: jammy `g++-mingw-w64-x86-64-posix` (gcc 10) with the header packages
   `mingw-w64-common_12.0.0-3_all.deb` and `mingw-w64-x86-64-dev_12.0.0-3_all.deb` unpacked over the same prefix.
   whisper.cpp's `ggml-cpu.c` uses `THREAD_POWER_THROTTLING_STATE`, which mingw 10 and 11 do not declare and 12 does.
3. **cmake** with a toolchain file pointing at those compilers.

## The command

```sh
export PATH=$HOME/.cargo/bin:$PREFIX/usr/bin:$PATH
export LIBCLANG_PATH=/path/to/clang/native
export CMAKE_TOOLCHAIN_FILE=/path/to/mingw.cmake      # CMAKE_SYSTEM_NAME Windows + the two compilers
export CC_x86_64_pc_windows_gnu=$PREFIX/usr/bin/x86_64-w64-mingw32-gcc
export CXX_x86_64_pc_windows_gnu=$PREFIX/usr/bin/x86_64-w64-mingw32-g++
export AR_x86_64_pc_windows_gnu=$PREFIX/usr/bin/x86_64-w64-mingw32-ar
export BINDGEN_EXTRA_CLANG_ARGS="--target=x86_64-w64-mingw32 \
  -isystem $PREFIX/usr/lib/gcc/x86_64-w64-mingw32/10-posix/include \
  -isystem $PREFIX/usr/x86_64-w64-mingw32/include"
# ggml reads the registry; the Rust link line has to name advapi32
export RUSTFLAGS="-C link-arg=-ladvapi32 -C link-arg=-lole32 -C link-arg=-luuid -C link-arg=-luser32 -C link-arg=-lkernel32"
cargo build --release --features rtl --target x86_64-pc-windows-gnu
```

### The ggml library names

whisper.cpp's cmake writes `ggml.a`, `ggml-base.a` and `ggml-cpu.a` without the `lib` prefix, and Rust's `-l ggml`
looks for `libggml.a`. After the first build of `whisper-rs-sys` fails on `ggml`, link them and build again (cmake is
incremental, so the second run only links):

```sh
B=target/x86_64-pc-windows-gnu/release/build/whisper-rs-sys/*/out/build
(cd $B && for n in ggml ggml-base ggml-cpu; do ln -sf ggml/src/$n.a lib$n.a; done && ln -sf src/libwhisper.a libwhisper.a)
cargo build --release --features rtl --target x86_64-pc-windows-gnu
```

## Notes

- **Threads.** whisper.cpp's VAD runs at the thread count the caller gives it; `subsync.rs` takes the reference's
  `clamp(cores/4, 1, 2)`. More threads than cores is far slower, not faster: ggml's pool spins.
- **SIMD.** whisper-rs-sys configures ggml with `-march=x86-64` and the SIMD options off. Turning AVX2 on changed the
  detector's speed by nothing measurable here, so the default is left as it is.
- **The speech model** is `assets/silero.bin` (885,098 B, the reference's own `for-tests-silero-v6.2.0-ggml.bin`) and
  is compiled into the exe with `include_bytes!`.

## The ffmpeg that ships

The app needs ffmpeg for the thumbnail probe, the converter and the subtitle sync's audio
(`-i <file> -vn -sn -dn -ac 1 -ar 16000 -f s16le -`). It is looked for in this order (`src/probe.rs`):
`VLCR_FFMPEG`, the exe's own folder, `<exe folder>/yplayer-src/`, then `PATH`.

The build in this package is **ffmpeg 9.1, gyan.dev's "essentials" static build** for win64
(`ffmpeg-release-essentials.zip`, https://www.gyan.dev/ffmpeg/builds/): `bin/ffmpeg.exe`,
110,590,976 bytes, sha256 `ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07`. It is the smallest official Windows build that carries the audio
decoders and the `s16le` output the sync needs; the full build is 174,765,056 bytes for the same work.

### 0.9.37 - the plugin that was missing

The set shipped in 0.9.36 had no `video_output/libvmem_plugin.dll`. This port hands libVLC no window: it decodes
straight into memory through `libvlc_video_set_callbacks` and asks for RV32 (`vlc_player.rs`), so libVLC's video
output module is vmem. Without that file libVLC still opens and plays the sound, and no frame ever arrives - the
picture area shows the cat, exactly what her run of 0.9.36 reported.

The set is now the union of the smallest playing set and the plugins `vlc_player.rs`'s own `WARM` list names, which
is the port's own statement of what it needs: vmem and yuv vouts, swscale and i420_nv12 chroma, d3d11va and dxva2
hardware decoding, the h264 and hevc packetizers, the es demuxer and scaletempo. 44 MB in 59 files.

`YPLAYER_VLC_LOG=1` in the environment puts libVLC's own lines (vout, decoder, errors) into `yplayer.log` beside the
program's own, which is how a missing module is named on a machine that is not this one.

### 0.9.38 - the d3d11 filter module

VLC's d3d11va decoder does not deliver pictures by itself: it hands its surfaces to a filter module,
`plugins/d3d11/libdirect3d11_filters_plugin.dll`, which was missing from the set shipped in 0.9.37 - the reason a
file played its sound with no picture on her machine. `d3d9/libdirect3d9_filters_plugin.dll` ships with it for the
dxva2 path. If a machine still shows no picture three seconds into a file, the program reopens it on the processor
once and says so in the log; see docs/differences.md.

### 0.9.44 - the whole VLC, not a chosen set

0.9.36-0.9.43 shipped a hand-picked set of VLC's plugins (65 files). Her machine had always run with the complete
VLC in `exe\vlc`, so the chosen set was the only thing that had changed when the picture stopped moving. 0.9.44
ships VLC 3.0.24 win64 as it comes - `libvlc.dll`, `libvlccore.dll`, the whole `plugins` folder, COPYING - with
only `gui`, `lua`, `stream_out` and `access_output` left out (the interface is yPlayer's own, and the two streaming
folders are for VLC as a server). 334 files, 111 MB, instead of 65 files and 46 MB. `vlc.exe` is not shipped: nothing
in the program runs it.
