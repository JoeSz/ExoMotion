//! Turns the .slint files into Rust, puts the translations in, and on Linux compiles the few lines of C++ for Qt.

include!("build_windows.rs");

fn main() {
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let style = match system.as_str() {
        "linux" => "qt",
        "macos" => "cupertino",
        _ => "fluent",
    };
    // Linux: ui/linux-menu/menu.slint takes the place of Slint's own menus, which have much more air than those of the desktop.
    let mut own_parts = Vec::new();
    if style == "qt" {
        // For NativePalette in there: the usual Palette cannot be used by a part of the widgets themselves.
        // SAFETY: nothing else runs in this build script.
        unsafe { std::env::set_var("SLINT_ENABLE_EXPERIMENTAL_FEATURES", "internal-types") };
        own_parts.push(std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("ui/linux-menu"));
    }
    let config = slint_build::CompilerConfiguration::new()
        .with_style(style.into())
        .with_include_paths(own_parts)
        .with_library_paths(exocommon_build::library())
        .with_bundled_translations("lang")
        // The .po files have no msgctxt: one English text has one translation everywhere.
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/main.slint", config).expect("the window does not compile");
    match system.as_str() {
        "linux" => {
            // In the AppImage its libraries lie there (tools/make-appimage.sh). RPATH, not RUNPATH: it counts for what libmpv needs, too.
            // (The program is a library in that folder itself.)
            println!("cargo:rustc-link-arg-cdylib=-Wl,--disable-new-dtags,-rpath,$ORIGIN");
            // (The small one that is started, too: what libmpv needs is only looked for there.)
            println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags,-rpath,$ORIGIN/../lib/exomotion");
            build_qt_part();
        }
        "windows" => embed_icon(),
        _ => {}
    }
}

/// The icons into the exe (tools/ico.py makes each .ico out of its .svg), and what it is.
fn embed_icon() {
    println!("cargo:rerun-if-changed=ui/icons/app");
    println!("cargo:rerun-if-changed=build_windows.rs");
    let place = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR").replace('\\', "/") + "/ui/icons/app";
    let icons = std::fs::read_to_string("ui/icons/app/exomotion.rc").expect("exomotion.rc");
    describe_for_windows("exomotion", &icons.replace("ICON \"", &format!("ICON \"{place}/")));
}

/// The C++ in src/picture/qt.rs, with the Qt that Slint uses (its place comes from the crate qttypes).
fn build_qt_part() {
    println!("cargo:rerun-if-changed=src/picture/qt.rs");
    println!("cargo:rerun-if-changed=src/picture/qt/colours.rs");
    println!("cargo:rerun-if-changed=src/picture/qt/menus.rs");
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
