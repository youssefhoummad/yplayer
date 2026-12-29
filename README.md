# yPlayer

A Rust port of [Vela Player 3](https://github.com/stanotermans/vlcmediaplayerv2) (`qt/`, C++/Qt + libVLC).

Ontwerp: Juxtopposed.

The port replaces the interface components one at a time and touches nothing else: the reference's own
structure, one Qt class or QML component to one Rust module of the same name, the same libVLC calls in the
same order, same options, same defaults, same event handling. `docs/port-map.md` has the full map and the
state of each module.

## Build and run

    cargo run --release

Needs Rust (stable) and, for the interface, a desktop with OpenGL. Chunk 1 (the shell: window, title bar,
rail) needs no libVLC; the player chunk adds it.

## Windows exe

A Windows build is cross-built from here with the GNU toolchain (mingw-w64) and shipped as
`yPlayer-<version>-win64.exe`: one file, no install, no DLLs beside it (it imports only Windows' own
DLLs). The version is in the file name, in the window title and in the exe's own version resource
(right click -> Properties -> Details).

That cross-build is a convenience for testing. A release build stays what BUILDING.md says: MSVC.
`cargo build --release --target x86_64-pc-windows-msvc` checks clean; only the link step needs MSVC.

## Version

The version is the package version in `Cargo.toml`; it is printed in the title bar and in the window title,
so two builds can be told apart.
