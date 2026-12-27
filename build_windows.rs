// Used by build.rs and plugins/build.rs: what Windows shows in the properties of an exe (name, version, licence), its icon, and that it
// needs no special rights.

fn describe_for_windows(name: &str, icons: &str) {
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    let from_cargo = |name: &str| std::env::var(name).unwrap_or_default();
    let (version, about) = (from_cargo("CARGO_PKG_VERSION"), from_cargo("CARGO_PKG_DESCRIPTION"));
    let numbers: Vec<&str> = version.split(['.', '-']).take(3).collect();
    let numbers = format!("{},0", numbers.join(","));
    let out = std::path::PathBuf::from(from_cargo("OUT_DIR"));
    let manifest = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
</assembly>
"#;
    let text = format!(
        r#"{icons}
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "ExoMotion"
      VALUE "FileDescription", "{about}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{name}"
      VALUE "LegalCopyright", "Free software, GPL-3.0-or-later"
      VALUE "OriginalFilename", "{name}.exe"
      VALUE "ProductName", "ExoMotion"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let (script, object) = (out.join("about.rc"), out.join("about.o"));
    std::fs::write(out.join("app.manifest"), manifest).expect("OUT_DIR");
    std::fs::write(&script, text).expect("OUT_DIR");
    let windres = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let mut command = std::process::Command::new(windres);
    command.args(["-O", "coff", "-I"]).arg(&out).arg(&script).arg("-o").arg(&object);
    match command.status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", object.display()),
        // That is no reason to fail the build.
        _ => println!("cargo:warning=no {windres}: the exe gets no description"),
    }
}
