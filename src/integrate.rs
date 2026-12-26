//! Into the menu of the desktop and "Open with", for this user only; the program stays where it is. (From ExoImageViewer,
//! src/integrate.rs.) Linux: a .desktop file and the icon in ~/.local/share; Wayland takes the icon of the window from there, too.
//! Windows: a shortcut in the Start menu and entries in HKEY_CURRENT_USER. Removing takes away exactly these.

// The Linux part is also compiled (and tested) elsewhere, but only used there.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const DESKTOP_FILE: &str = "applications/exomotion.desktop";
const ICON_FILE: &str = "icons/hicolor/scalable/apps/exomotion.svg";
/// What "Open with" offers.
pub const MIME_TYPES: &str =
    "video/x-matroska;video/webm;video/mp4;video/x-m4v;video/quicktime;video/x-msvideo;video/mpeg;\
video/mp2t;video/x-ms-wmv;video/x-ms-asf;video/x-flv;video/3gpp;video/ogg;video/x-ogm+ogg;\
application/mxf;video/vnd.rn-realvideo;audio/mpeg;audio/flac;audio/ogg;audio/x-vorbis+ogg;\
audio/x-opus+ogg;audio/mp4;audio/aac;audio/x-wav;audio/vnd.wave;audio/x-ms-wma;audio/ac3;\
audio/vnd.dts;audio/x-ape;audio/x-wavpack;audio/x-aiff;audio/x-mpegurl;\
application/vnd.apple.mpegurl;";

const ICONS: [&[u8]; 8] = [
    include_bytes!("../ui/icons/app/viewfinder-record.svg"),
    include_bytes!("../ui/icons/app/viewfinder-record-green.svg"),
    include_bytes!("../ui/icons/app/viewfinder-record-dark.svg"),
    include_bytes!("../ui/icons/app/viewfinder-play.svg"),
    include_bytes!("../ui/icons/app/motion-trail.svg"),
    include_bytes!("../ui/icons/app/speed-lines.svg"),
    include_bytes!("../ui/icons/app/film-play.svg"),
    include_bytes!("../ui/icons/app/ring-record.svg"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrationState {
    NotInstalled,
    /// Installed for this program file.
    Installed,
    /// Installed, but for a program file at another place (moved or another copy): install again to update.
    OtherLocation(PathBuf),
}

/// `~/.local/share` (XDG_DATA_HOME); None without a home folder.
pub fn data_home() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_path_buf())
}

/// The file that starts this program: normally itself. An AppImage unpacks the program into a folder that is gone when it
/// ends, there it is the AppImage file (its start part tells it in APPIMAGE and APPDIR).
pub fn program_file() -> PathBuf {
    let exe = running_file();
    let inside = |var: &str| std::env::var_os(var).map(PathBuf::from).filter(|path| path.is_absolute());
    match (inside("APPIMAGE"), inside("APPDIR")) {
        // Both variables are also there in programs started by another AppImage.
        (Some(image), Some(folder)) if exe.starts_with(&folder) => image,
        _ => exe,
    }
}

/// The file of this process, also inside an AppImage.
pub fn running_file() -> PathBuf {
    replaced(std::env::current_exe().unwrap_or_default())
}

/// Linux: after an update of the running program the system calls its file "… (deleted)"; the new one has the name.
fn replaced(exe: PathBuf) -> PathBuf {
    let new = exe.to_str().and_then(|exe| exe.strip_suffix(" (deleted)")).map(PathBuf::from);
    match new {
        Some(new) if !exe.exists() && new.is_file() => new,
        _ => exe,
    }
}

/// Integration is offered on Linux and Windows.
pub fn available() -> bool {
    cfg!(any(target_os = "linux", windows))
}

/// The state for this program file.
pub fn state(exe: &Path) -> IntegrationState {
    #[cfg(windows)]
    return windows_impl::state(exe);
    #[cfg(not(windows))]
    match data_home() {
        Some(home) => state_in(&home, exe),
        None => IntegrationState::NotInstalled,
    }
}

/// Integrates `exe` (an older integration is replaced).
/// `icon`: which one of `settings::ICONS`.
pub fn install(exe: &Path, icon: usize) -> io::Result<()> {
    #[cfg(windows)]
    return windows_impl::install(exe, icon);
    #[cfg(not(windows))]
    install_in(&data_home().ok_or_else(|| io::Error::other("no home folder"))?, exe, icon)
}

/// Removes the integration (nothing there is fine).
pub fn remove() -> io::Result<()> {
    #[cfg(windows)]
    return windows_impl::remove();
    #[cfg(not(windows))]
    remove_in(&data_home().ok_or_else(|| io::Error::other("no home folder"))?)
}

pub fn state_in(data_home: &Path, exe: &Path) -> IntegrationState {
    let Ok(text) = fs::read_to_string(data_home.join(DESKTOP_FILE)) else {
        return IntegrationState::NotInstalled;
    };
    let installed =
        text.lines().find_map(|line| line.strip_prefix("TryExec=")).map(|v| v.trim().replace("\\\\", "\\"));
    match installed {
        Some(path) if Path::new(&path) == exe => IntegrationState::Installed,
        Some(path) => IntegrationState::OtherLocation(PathBuf::from(path)),
        None => IntegrationState::OtherLocation(PathBuf::new()),
    }
}

/// Writes the .desktop file (for `exe`) and the icon; an older integration is replaced.
pub fn install_in(data_home: &Path, exe: &Path, number: usize) -> io::Result<()> {
    let desktop = data_home.join(DESKTOP_FILE);
    let icon = data_home.join(ICON_FILE);
    for file in [&desktop, &icon] {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
    }
    fs::write(&icon, ICONS[number.min(ICONS.len() - 1)])?;
    fs::write(&desktop, desktop_entry(exe))?;
    refresh_menus(data_home);
    Ok(())
}

/// Deletes the two files of `install_in` (missing files are fine).
pub fn remove_in(data_home: &Path) -> io::Result<()> {
    for file in [DESKTOP_FILE, ICON_FILE] {
        match fs::remove_file(data_home.join(file)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    refresh_menus(data_home);
    Ok(())
}

fn desktop_entry(exe: &Path) -> String {
    let exe = exe.display().to_string();
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=ExoMotion\n\
         GenericName=Video Player\n\
         GenericName[de]=Videoplayer\n\
         GenericName[hu]=Videólejátszó\n\
         Comment=Plays videos and music\n\
         TryExec={}\n\
         Exec={} %F\n\
         Icon=exomotion\n\
         Terminal=false\n\
         Categories=AudioVideo;Video;Player;\n\
         MimeType={MIME_TYPES}\n",
        exe.replace('\\', "\\\\"),
        quote(&exe),
    )
}

/// Desktop entry quoting for Exec (TryExec is a plain string): paths with spaces or special characters go into double quotes.
fn quote(text: &str) -> String {
    if text.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c)) {
        return text.to_string();
    }
    let escaped: String = text
        .chars()
        .flat_map(|c| match c {
            '"' | '`' | '$' | '\\' => vec!['\\', '\\', c],
            _ => vec![c],
        })
        .collect();
    format!("\"{escaped}\"")
}

/// Shows a picture: in ExoImageViewer when it is in the menu of this user, otherwise in the usual program for pictures.
pub fn show_picture(file: &Path) {
    #[cfg(windows)]
    let (viewer, usual) = (windows_impl::viewer(), "explorer.exe");
    #[cfg(not(windows))]
    let (viewer, usual) = (
        viewer_in(&data_home().unwrap_or_default()),
        if cfg!(target_os = "macos") { "open" } else { "xdg-open" },
    );
    let program = viewer.filter(|viewer| viewer.is_file()).unwrap_or_else(|| usual.into());
    if let Err(err) = std::process::Command::new(&program).arg(file).spawn() {
        eprintln!("exomotion: {}: {err}", program.display());
    }
}

/// ExoImageViewer as its own menu entry names it.
fn viewer_in(data_home: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(data_home.join("applications/exoimageviewer.desktop")).ok()?;
    let program = text.lines().find_map(|line| line.strip_prefix("TryExec="))?;
    Some(program.trim().replace("\\\\", "\\").into())
}

/// Tells the menus about the change (best effort: the tools may be missing, the files still work).
fn refresh_menus(data_home: &Path) {
    let _ = std::process::Command::new("update-desktop-database")
        .arg(data_home.join("applications"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Windows: the program that already runs may put its window to the front.
#[cfg(windows)]
pub fn let_others_come_forward() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    // SAFETY: a call without pointers.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

#[cfg(windows)]
mod windows_impl {
    use super::IntegrationState;
    use crate::files::{SOUND, VIDEOS};
    use std::io;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    };

    const PROG_ID: &str = "ExoMotion.Media";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn exe_name(exe: &Path) -> String {
        exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "exomotion.exe".into())
    }

    fn command(exe: &Path) -> String {
        format!("\"{}\" \"%1\"", exe.display())
    }

    /// Sets a string value (`name` None = the default value) in HKCU\Software\Classes\`key`.
    fn set(key: &str, name: Option<&str>, value: &str) -> io::Result<()> {
        set_user_value(&format!("Software\\Classes\\{key}"), name, value)
    }

    /// Sets a string value (`name` None = the default value) in HKCU\`key_path` (created if missing).
    pub fn set_user_value(key_path: &str, name: Option<&str>, value: &str) -> io::Result<()> {
        let path = wide(key_path);
        let name = name.map(wide);
        let data = wide(value);
        // SAFETY: valid zero-terminated UTF-16 strings, out-parameter on the stack, key closed after use.
        unsafe {
            let mut hkey: HKEY = std::ptr::null_mut();
            let err = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            );
            if err != 0 {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
            let err = RegSetValueExW(
                hkey,
                name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            );
            RegCloseKey(hkey);
            if err != 0 {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
        }
        Ok(())
    }

    /// The default value of HKCU\Software\Classes\`key`.
    fn get(key: &str) -> Option<String> {
        let path = wide(&format!("Software\\Classes\\{key}"));
        let mut buffer = vec![0u16; 2048];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: the buffer is as large as `size` says.
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                std::ptr::null(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if err != 0 {
            return None;
        }
        let len = (size as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buffer[..len.min(buffer.len())]))
    }

    fn delete_tree(key: &str) {
        let path = wide(&format!("Software\\Classes\\{key}"));
        // SAFETY: valid zero-terminated string; a missing key is just an error code.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
    }

    fn delete_value(key: &str, name: &str) {
        let (path, name) = (wide(&format!("Software\\Classes\\{key}")), wide(name));
        // SAFETY: valid zero-terminated strings; a missing value is just an error code.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), name.as_ptr()) };
    }

    fn start_menu_link() -> Option<PathBuf> {
        directories::BaseDirs::new()
            .map(|d| d.config_dir().join("Microsoft\\Windows\\Start Menu\\Programs\\ExoMotion.lnk"))
    }

    /// Explorer reads the associations again.
    fn notify_explorer() {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        // SAFETY: documented call with null items for SHCNE_ASSOCCHANGED.
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null())
        };
    }

    /// ExoImageViewer, if it is registered for this user.
    pub fn viewer() -> Option<PathBuf> {
        let command = get("ExoImageViewer.Image\\shell\\open\\command")?;
        command.trim_start_matches('"').split('"').next().map(PathBuf::from)
    }

    pub fn state(exe: &Path) -> IntegrationState {
        let Some(registered) = get(&format!("{PROG_ID}\\shell\\open\\command")) else {
            return IntegrationState::NotInstalled;
        };
        // "C:\path\exomotion.exe" "%1"
        let path = registered.trim_start_matches('"').split('"').next().unwrap_or_default();
        if Path::new(path) == exe {
            IntegrationState::Installed
        } else {
            IntegrationState::OtherLocation(PathBuf::from(path))
        }
    }

    pub fn install(exe: &Path, number: usize) -> io::Result<()> {
        // (The exe holds all of them, in this order: ui/icons/app/exomotion.rc.)
        let icon = format!("\"{}\",{number}", exe.display());
        let app = format!("Applications\\{}", exe_name(exe));
        set(PROG_ID, None, "Video or music (ExoMotion)")?;
        set(&format!("{PROG_ID}\\DefaultIcon"), None, &icon)?;
        set(&format!("{PROG_ID}\\shell\\open\\command"), None, &command(exe))?;
        set(&app, Some("FriendlyAppName"), "ExoMotion")?;
        set(&format!("{app}\\DefaultIcon"), None, &icon)?;
        set(&format!("{app}\\shell\\open\\command"), None, &command(exe))?;
        for ext in VIDEOS.iter().chain(&SOUND) {
            set(&format!("{app}\\SupportedTypes"), Some(&format!(".{ext}")), "")?;
            set(&format!(".{ext}\\OpenWithProgids"), Some(PROG_ID), "")?;
        }
        if let Some(link) = start_menu_link() {
            create_shortcut(exe, &link, number)?;
        }
        notify_explorer();
        Ok(())
    }

    pub fn remove() -> io::Result<()> {
        // The application key carries the exe name of whichever copy was integrated.
        let registered = get(&format!("{PROG_ID}\\shell\\open\\command"));
        delete_tree(PROG_ID);
        if let Some(cmd) = registered {
            let path = cmd.trim_start_matches('"').split('"').next().unwrap_or_default().to_string();
            delete_tree(&format!("Applications\\{}", exe_name(Path::new(&path))));
        }
        for ext in VIDEOS.iter().chain(&SOUND) {
            delete_value(&format!(".{ext}\\OpenWithProgids"), PROG_ID);
        }
        if let Some(link) = start_menu_link() {
            match std::fs::remove_file(link) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
                _ => {}
            }
        }
        notify_explorer();
        Ok(())
    }

    /// A .lnk file through the shell's own COM object (the format is not meant to be written by hand).
    fn create_shortcut(exe: &Path, link: &Path, icon: usize) -> io::Result<()> {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        let err = |e: windows::core::Error| io::Error::other(e.to_string());
        // SAFETY: COM calls on interfaces created right here; the UI thread may already have COM initialised,
        // then CoInitializeEx only reports that.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let shell_link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
            shell_link.SetPath(&HSTRING::from(exe)).map_err(err)?;
            shell_link.SetIconLocation(&HSTRING::from(exe), icon as i32).map_err(err)?;
            shell_link.SetDescription(&HSTRING::from("ExoMotion")).map_err(err)?;
            if let Some(dir) = exe.parent() {
                shell_link.SetWorkingDirectory(&HSTRING::from(dir)).map_err(err)?;
            }
            let file: IPersistFile = shell_link.cast().map_err(err)?;
            if let Some(dir) = link.parent() {
                std::fs::create_dir_all(dir)?;
            }
            file.Save(&HSTRING::from(link), true).map_err(err)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_and_goes_without_a_trace() {
        let home = std::env::temp_dir().join(format!("exomotion-home-{}", std::process::id()));
        let program = Path::new("/opt/my programs/exomotion");
        assert_eq!(state_in(&home, program), IntegrationState::NotInstalled);
        install_in(&home, program, 6).unwrap();
        assert_eq!(state_in(&home, program), IntegrationState::Installed);
        let other = Path::new("/other/exomotion");
        assert_eq!(state_in(&home, other), IntegrationState::OtherLocation(program.into()));
        let entry = fs::read_to_string(home.join(DESKTOP_FILE)).unwrap();
        assert!(
            entry.contains("Exec=\"/opt/my programs/exomotion\" %F\n") && entry.contains("video/x-matroska;")
        );
        assert_eq!(fs::read(home.join(ICON_FILE)).unwrap(), ICONS[6]);
        remove_in(&home).unwrap();
        assert!(!home.join(DESKTOP_FILE).exists() && !home.join(ICON_FILE).exists());
        fs::remove_dir_all(&home).unwrap();
    }
}
