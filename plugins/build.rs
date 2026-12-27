//! For all plugins of this project: on Windows a normal description of the exe.
include!("../build_windows.rs");

fn main() {
    println!("cargo:rerun-if-changed=../build.rs");
    // The key of the program for OpenSubtitles.com. It is not in the public code: who builds it anew asks for a key of their own
    // (https://www.opensubtitles.com/en/consumers) and puts it into this file.
    println!("cargo:rerun-if-changed=../../opensubtitles.key");
    if std::env::var("CARGO_PKG_NAME").as_deref() == Ok("subtitles") {
        if let Ok(key) = std::fs::read_to_string("../../opensubtitles.key") {
            println!("cargo:rustc-env=EXO_OPENSUBTITLES_KEY={}", key.trim());
        }
    }
    println!("cargo:rerun-if-changed=../../build_windows.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        describe_for_windows(&std::env::var("CARGO_PKG_NAME").unwrap_or_default(), "");
    }
}
