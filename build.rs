// The Windows exe carries her icon as its own resource: assets/yplayer.ico (frames 16, 24, 32, 48, 64 as 32-bit
// bitmaps, 128 and 256 as PNG) is compiled by windres and linked in. Nothing is done for other targets.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.rc");
    println!("cargo:rerun-if-changed=assets/yplayer.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // the icon is held until the user has accepted the mark: without the feature the exe carries no resource
    if std::env::var_os("CARGO_FEATURE_ICON").is_none() {
        return;
    }
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let obj = format!("{out}/yplayer-icon.o");
    let windres = ["x86_64-w64-mingw32-windres", "windres"]
        .into_iter()
        .find(|w| Command::new(w).arg("--version").output().map(|o| o.status.success()).unwrap_or(false))
        .unwrap_or("windres");
    let status = Command::new(windres)
        .args(["assets/icon.rc", "-O", "coff", "-o", &obj])
        .status()
        .unwrap_or_else(|e| panic!("windres: {e}"));
    assert!(status.success(), "windres failed");
    println!("cargo:rustc-link-arg={obj}");
}
