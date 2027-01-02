//! For all plugins of this project: on Windows a normal description of the exe.
include!("../build_windows.rs");

fn main() {
    println!("cargo:rerun-if-changed=../build.rs");
    println!("cargo:rerun-if-changed=../../build_windows.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let name = std::env::var("CARGO_PKG_NAME").unwrap_or_default();
        // The example has the icon of the program, too.
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default().replace('\\', "/");
        let icon = format!("1 ICON \"{folder}/../../ui/icons/app/viewfinder-record.ico\"");
        describe_for_windows(&name, if name.starts_with("example") { &icon } else { "" });
    }
}
