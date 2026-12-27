// An example of a plugin that is loaded into ExoMotion: rustc --edition 2021 -O --crate-type cdylib example-library.rs
// The two functions and the structures are those of docs/exomotion_plugin.h; any language with a C interface can have them.
use std::ffi::{c_char, c_void, CStr, CString};

#[repr(C)]
pub struct ExoMedia {
    size: u32,
    position: f64,
    file: *const c_char,
}

#[repr(C)]
pub struct ExoHost {
    size: u32,
    context: *mut c_void,
    set_text: unsafe extern "C" fn(*mut c_void, *const c_char),
    open_file: unsafe extern "C" fn(*mut c_void, *const c_char),
    progress: unsafe extern "C" fn(*mut c_void, f32) -> i32,
    fail: unsafe extern "C" fn(*mut c_void, *const c_char),
}

#[no_mangle]
pub extern "C" fn exomotion_plugin_api() -> u32 {
    1
}

/// # Safety
/// Called by ExoMotion with the structures above.
#[no_mangle]
pub unsafe extern "C" fn exomotion_plugin_run(action: *const c_char, media: *const ExoMedia, host: *const ExoHost) -> i32 {
    let (action, media, host) = (CStr::from_ptr(action).to_string_lossy(), &*media, &*host);
    match action.as_ref() {
        "describe" => {
            let file = CStr::from_ptr(media.file).to_string_lossy();
            let text = CString::new(format!("{file}\n\nat {:.3} seconds", media.position)).unwrap_or_default();
            (host.set_text)(host.context, text.as_ptr());
            0
        }
        "slow" => {
            for step in 0..100 {
                if (host.progress)(host.context, step as f32 / 100.0) != 0 {
                    return 1;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            0
        }
        _ => {
            (host.fail)(host.context, c"unknown action".as_ptr());
            1
        }
    }
}
