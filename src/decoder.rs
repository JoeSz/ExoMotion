//! Who unpacks the video: the graphics card in one of its ways, or the processor. (The owner, 2026-12-27: as in VLC, only what is there,
//! because on some computers the graphics card makes trouble.)

/// For the settings: the name for mpv and the one for people.
pub const WAYS: [(&str, &str); 6] = [
    ("d3d11va", "D3D11"),
    ("dxva2", "DXVA2"),
    ("nvdec", "NVIDIA (NVDEC)"),
    ("vaapi", "VA-API"),
    ("vulkan", "Vulkan"),
    ("videotoolbox", "VideoToolbox"),
];
pub const AUTOMATIC: &str = "auto";
pub const PROCESSOR: &str = "no";

#[cfg(not(target_os = "macos"))]
fn loads(library: &str) -> bool {
    // SAFETY: libraries of the system or the driver; mpv would load them, too.
    unsafe { libloading::Library::new(library) }.is_ok()
}

fn is_there(way: &str) -> bool {
    #[cfg(windows)]
    return match way {
        "d3d11va" => loads("d3d11.dll"),
        "dxva2" => loads("dxva2.dll"),
        "nvdec" => loads("nvcuvid.dll"),
        "vulkan" => loads("vulkan-1.dll"),
        _ => false,
    };
    #[cfg(target_os = "macos")]
    return way == "videotoolbox";
    #[cfg(not(any(windows, target_os = "macos")))]
    match way {
        "nvdec" => loads("libnvcuvid.so.1"),
        "vaapi" => {
            let cards = std::fs::read_dir("/dev/dri").into_iter().flatten().flatten();
            cards.into_iter().any(|card| card.file_name().to_string_lossy().starts_with("renderD"))
                && loads("libva.so.2")
        }
        "vulkan" => loads("libvulkan.so.1"),
        _ => false,
    }
}

/// Those of this computer. (Looked for once: it takes a moment.)
pub fn ways() -> &'static [&'static str] {
    static FOUND: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| WAYS.iter().map(|(id, _)| *id).filter(|id| is_there(id)).collect())
}

/// The option `hwdec` of mpv. `in_memory`: the pictures are needed in the memory of the computer.
pub fn option(chosen: &str, in_memory: bool) -> String {
    match chosen {
        PROCESSOR => PROCESSOR.into(),
        way if WAYS.iter().any(|(id, _)| *id == way) => {
            if in_memory {
                format!("{way}-copy")
            } else {
                format!("{way},{way}-copy")
            }
        }
        // (Also what a newer version has written.)
        _ if in_memory => "auto-copy".into(),
        _ => AUTOMATIC.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options() {
        assert_eq!((option("auto", false).as_str(), option("", true).as_str()), ("auto", "auto-copy"));
        assert_eq!((option("no", false).as_str(), option("no", true).as_str()), ("no", "no"));
        assert_eq!(
            (option("nvdec", false).as_str(), option("nvdec", true).as_str()),
            ("nvdec,nvdec-copy", "nvdec-copy")
        );
        assert!(ways().iter().all(|way| WAYS.iter().any(|(id, _)| id == way)));
    }
}
