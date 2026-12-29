#!/bin/sh
# The Windows build, as this box does it: mingw-w64 10 (unpacked in /tmp/mw10), the 12 headers, and the cmake
# toolchain whisper.cpp is configured with. Nothing here needs a network once /tmp/mw10 exists.
#
# The two things that are easy to get wrong, both learned the hard way:
#   - the compiler is x86_64-w64-mingw32-gcc (a symlink to -gcc-10-posix); there is no x86_64-w64-mingw32-gcc-10.
#   - bindgen (whisper-rs-sys) needs the mingw include paths, or it cannot find stdbool.h, silently falls back to
#     its bundled glibc bindings, and the build fails on _IO_FILE's size.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:/tmp/mw10/usr/bin:$PATH"
export LIBCLANG_PATH="${LIBCLANG_PATH:-$HOME/.local/lib/python3.10/site-packages/clang/native}"
export CMAKE_TOOLCHAIN_FILE=/tmp/mingw.cmake
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++
export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
export BINDGEN_EXTRA_CLANG_ARGS="--target=x86_64-w64-mingw32 -isystem /tmp/mw10/usr/lib/gcc/x86_64-w64-mingw32/10-posix/include -isystem /tmp/mw10/usr/x86_64-w64-mingw32/include -D_WIN32_WINNT=0x0A00"
# The OpenSubtitles key is compiled in from this variable, never from a file in the tree: without it the build still
# works and the search says it is not available. `YPLAYER_OS_KEY=... ./scripts/build-windows.sh`.
cargo build --release --features rtl --target x86_64-pc-windows-gnu "$@"
# whisper.cpp's cmake puts its static libraries in a per-build directory; the link wants them where cargo looks
for d in target/x86_64-pc-windows-gnu/release/build/whisper-rs-sys/*/out/build; do
    [ -d "$d" ] || continue
    for a in "$d"/ggml/src/libggml*.a "$d"/src/libwhisper.a; do
        [ -f "$a" ] && ln -sf "$a" "$(dirname "$a")/" 2>/dev/null || true
    done
done
echo "built: target/x86_64-pc-windows-gnu/release/yplayer.exe"
