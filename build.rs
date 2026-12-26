//! Turns the .slint files into Rust, puts the translations in, and on Linux compiles the few lines of C++ for Qt.

fn main() {
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let style = match system.as_str() {
        "linux" => "qt",
        "macos" => "cupertino",
        _ => "fluent",
    };
    let config = slint_build::CompilerConfiguration::new()
        .with_style(style.into())
        .with_bundled_translations("lang")
        // The .po files have no msgctxt: one English text has one translation everywhere.
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/main.slint", config).expect("the window does not compile");
    match system.as_str() {
        "linux" => build_qt_part(),
        "windows" => embed_icon(),
        _ => {}
    }
}

/// The icon into the exe. (tools/ico.py makes the .ico out of the .svg.)
fn embed_icon() {
    println!("cargo:rerun-if-changed=ui/icons/app/exomotion.ico");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("icon.o");
    let windres = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let mut command = std::process::Command::new(windres);
    command.args(["-O", "coff", "-I", "ui/icons/app", "ui/icons/app/exomotion.rc", "-o"]).arg(&out);
    match command.status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", out.display()),
        // No icon is no reason to fail the build.
        _ => println!("cargo:warning=no {windres}: the exe gets no icon"),
    }
}

/// The C++ in src/picture/qt.rs, with the Qt that Slint uses (its place comes from the crate qttypes).
fn build_qt_part() {
    println!("cargo:rerun-if-changed=src/picture/qt.rs");
    println!("cargo:rerun-if-changed=src/picture/qt/colours.rs");
    let mut config = cpp_build::Config::new();
    for flag in std::env::var("DEP_QT_COMPILE_FLAGS").unwrap_or_default().split_terminator(';') {
        config.flag(flag);
    }
    config.flag_if_supported("-std=c++17");
    if let Ok(path) = std::env::var("DEP_QT_INCLUDE_PATH") {
        config.include(path);
    }
    config.build("src/picture/qt.rs");
    if let Ok(path) = std::env::var("DEP_QT_LIBRARY_PATH") {
        println!("cargo:rustc-link-search={path}");
    }
    for library in ["Qt6OpenGLWidgets", "Qt6OpenGL", "Qt6Widgets", "Qt6Gui", "Qt6Core"] {
        println!("cargo:rustc-link-lib={library}");
    }
}
