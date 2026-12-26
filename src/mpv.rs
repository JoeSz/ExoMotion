//! The connection to libmpv, which is loaded while the program runs (mpv/client.h, render.h and render_gl.h).
//!
//! Everything that is asked of mpv goes through its `_async` functions: they return at once. The thread that draws the
//! window also draws the picture of mpv, so it must never wait for mpv.
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

pub type Handle = *mut c_void;

/// `mpv_render_param`
#[repr(C)]
pub struct Param {
    kind: c_int,
    data: *mut c_void,
}

impl Param {
    pub const API_TYPE: c_int = 1;
    pub const OPENGL_INIT: c_int = 2;
    pub const OPENGL_FBO: c_int = 3;
    pub const FLIP_Y: c_int = 4;
    pub const BLOCK_FOR_TARGET_TIME: c_int = 12;
    const END: Param = Param { kind: 0, data: std::ptr::null_mut() };

    fn new<T>(kind: c_int, data: &mut T) -> Param {
        Param { kind, data: std::ptr::from_mut(data).cast() }
    }
}

pub type GetProcAddress = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;

/// `mpv_opengl_init_params`
#[repr(C)]
struct OpenGlInit {
    get_proc_address: GetProcAddress,
    context: *mut c_void,
}

/// `mpv_opengl_fbo`
#[repr(C)]
struct Fbo {
    fbo: c_int,
    width: c_int,
    height: c_int,
    internal_format: c_int,
}

#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;
const END_FILE_ERROR: c_int = 4;

/// What mpv tells.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// The value of an observed property; `None`: it has none now.
    Text(String, Option<String>),
    Number(String, Option<f64>),
    Flag(String, Option<bool>),
    /// It begins with a file.
    Started,
    /// A file could not be played; the reason in English.
    Failed(String),
    /// The first picture after opening or jumping is there.
    Shown,
    /// mpv has ended.
    Over,
    Other,
}

pub struct Mpv {
    handle: Handle,
    command: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    set: unsafe extern "C" fn(Handle, u64, *const c_char, c_int, *mut c_void) -> c_int,
    observe: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    wait: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    error: unsafe extern "C" fn(c_int) -> *const c_char,
    render_create: unsafe extern "C" fn(*mut Handle, Handle, *mut Param) -> c_int,
    render_on_update: unsafe extern "C" fn(Handle, unsafe extern "C" fn(*mut c_void), *mut c_void),
    render_update: unsafe extern "C" fn(Handle) -> u64,
    render: unsafe extern "C" fn(Handle, *mut Param) -> c_int,
    report_swap: unsafe extern "C" fn(Handle),
    render_free: unsafe extern "C" fn(Handle),
}

// SAFETY: every function of the client API may be called from any thread (client.h, "Threading"). `wait` is only called
// by the one thread that reads the events.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

/// (A 0 inside is only possible in something that is not a file name anyway.)
fn c_string(text: &str) -> CString {
    CString::new(text).unwrap_or_default()
}

/// Where libmpv may be: EXOMOTION_MPV, beside the program, or wherever the system finds it.
fn library() -> PathBuf {
    if let Some(given) = std::env::var_os("EXOMOTION_MPV").filter(|given| !given.is_empty()) {
        return given.into();
    }
    let name = match std::env::consts::OS {
        "windows" => "libmpv-2.dll",
        "macos" => "libmpv.2.dylib",
        _ => "libmpv.so.2",
    };
    let program = std::env::current_exe().unwrap_or_default();
    let folder = program.parent().unwrap_or(Path::new(""));
    #[cfg(windows)]
    let loaded = crate::load_mpv::folder().map(|folder| folder.join(name));
    #[cfg(not(windows))]
    let loaded = None;
    [Some(folder.join(name)), Some(folder.join("mpv").join(name)), loaded]
        .into_iter()
        .flatten()
        .find(|file| file.is_file())
        .unwrap_or_else(|| name.into())
}

/// Whether libmpv is there; it is not started.
pub fn is_there() -> bool {
    // SAFETY: loading it runs only what every program does that is linked with it.
    unsafe { libloading::Library::new(library()) }.is_ok()
}

impl Mpv {
    /// Loads the library and starts mpv with these options. An option that this mpv does not know is left out.
    pub fn start(options: &[(&str, &str)]) -> Result<Mpv, String> {
        let name = library();
        // SAFETY: the library stays loaded until the end; the functions have the types of the header files.
        unsafe {
            let library =
                libloading::Library::new(&name).map_err(|err| format!("{}: {err}", name.display()))?;
            let library: &'static libloading::Library = Box::leak(Box::new(library));
            macro_rules! find {
                ($name:literal) => {
                    *library.get(concat!($name, "\0").as_bytes()).map_err(|err| err.to_string())?
                };
            }
            let create: unsafe extern "C" fn() -> Handle = find!("mpv_create");
            let initialize: unsafe extern "C" fn(Handle) -> c_int = find!("mpv_initialize");
            let set_option: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int =
                find!("mpv_set_option_string");
            let mpv = Mpv {
                handle: create(),
                command: find!("mpv_command_async"),
                set: find!("mpv_set_property_async"),
                observe: find!("mpv_observe_property"),
                wait: find!("mpv_wait_event"),
                error: find!("mpv_error_string"),
                render_create: find!("mpv_render_context_create"),
                render_on_update: find!("mpv_render_context_set_update_callback"),
                render_update: find!("mpv_render_context_update"),
                render: find!("mpv_render_context_render"),
                report_swap: find!("mpv_render_context_report_swap"),
                render_free: find!("mpv_render_context_free"),
            };
            if mpv.handle.is_null() {
                return Err("mpv_create".into());
            }
            for (name, value) in options {
                let code = set_option(mpv.handle, c_string(name).as_ptr(), c_string(value).as_ptr());
                if code < 0 {
                    eprintln!("exomotion: mpv option {name}={value}: {}", mpv.reason(code));
                }
            }
            match initialize(mpv.handle) {
                code if code < 0 => Err(mpv.reason(code)),
                _ => Ok(mpv),
            }
        }
    }

    fn reason(&self, code: c_int) -> String {
        // SAFETY: a text that is part of the library.
        unsafe { CStr::from_ptr((self.error)(code)).to_string_lossy().into_owned() }
    }

    pub fn command(&self, words: &[&str]) {
        let words: Vec<CString> = words.iter().map(|word| c_string(word)).collect();
        let list: Vec<*const c_char> =
            words.iter().map(|word| word.as_ptr()).chain([std::ptr::null()]).collect();
        // SAFETY: a list that ends with null; mpv copies the texts before it returns.
        unsafe { (self.command)(self.handle, 0, list.as_ptr()) };
    }

    pub fn set(&self, name: &str, value: &str) {
        let value = c_string(value);
        let mut text = value.as_ptr();
        // SAFETY: mpv copies the text before it returns.
        unsafe {
            let data = std::ptr::from_mut(&mut text).cast();
            (self.set)(self.handle, 0, c_string(name).as_ptr(), FORMAT_STRING, data);
        }
    }

    /// From now on `wait` tells whenever one of these changes.
    pub fn observe(&self, texts: &[&str], numbers: &[&str], flags: &[&str]) {
        for (names, format) in [(texts, FORMAT_STRING), (numbers, FORMAT_DOUBLE), (flags, FORMAT_FLAG)] {
            for name in names {
                // SAFETY: mpv copies the name.
                unsafe { (self.observe)(self.handle, 0, c_string(name).as_ptr(), format) };
            }
        }
    }

    /// Waits for the next event. Only for one thread, which does nothing else.
    pub fn wait(&self) -> Event {
        // SAFETY: an event is valid until the next call; the types of its data are those of client.h.
        unsafe {
            let event = &*(self.wait)(self.handle, -1.0);
            match event.id {
                1 => Event::Over,
                6 => Event::Started,
                7 => {
                    let end = &*event.data.cast::<RawEndFile>();
                    if end.reason == END_FILE_ERROR {
                        Event::Failed(self.reason(end.error))
                    } else {
                        Event::Other
                    }
                }
                21 => Event::Shown,
                22 => {
                    let property = &*event.data.cast::<RawProperty>();
                    let name = CStr::from_ptr(property.name).to_string_lossy().into_owned();
                    match property.format {
                        FORMAT_STRING => {
                            let text = CStr::from_ptr(*property.data.cast::<*const c_char>());
                            Event::Text(name, Some(text.to_string_lossy().into_owned()))
                        }
                        FORMAT_DOUBLE => Event::Number(name, Some(*property.data.cast::<f64>())),
                        FORMAT_FLAG => Event::Flag(name, Some(*property.data.cast::<c_int>() != 0)),
                        // No value: which kind it would have, the reader knows by its name.
                        _ => Event::Text(name, None),
                    }
                }
                _ => Event::Other,
            }
        }
    }
}

/// The drawing of mpv with OpenGL. All its functions need the OpenGL context to be current.
pub struct Drawing {
    context: Handle,
}

// SAFETY: it is only a pointer; whoever draws has the OpenGL context, and that is one thread.
unsafe impl Send for Drawing {}

impl Drawing {
    /// `display`: the kind (8 = X11, 9 = Wayland; render.h) and the pointer of the display, so that unpacked pictures can stay on
    /// the graphics card. `on_update` is called by a thread of mpv when there is something new to draw.
    ///
    /// # Safety
    /// The OpenGL context is current, `get_proc_address` may be called with `context` until this returns, `display` is a
    /// pointer of its kind, and `on_update` may be called with `for_update` from any thread until the end.
    pub unsafe fn new(
        mpv: &Mpv,
        (get_proc_address, context): (GetProcAddress, *mut c_void),
        display: Option<(c_int, *mut c_void)>,
        (on_update, for_update): (unsafe extern "C" fn(*mut c_void), *mut c_void),
    ) -> Result<Drawing, String> {
        let mut init = OpenGlInit { get_proc_address, context };
        let mut params = vec![
            Param { kind: Param::API_TYPE, data: c"opengl".as_ptr() as *mut c_void },
            Param::new(Param::OPENGL_INIT, &mut init),
        ];
        params.extend(display.map(|(kind, data)| Param { kind, data }));
        params.push(Param::END);
        let mut context: Handle = std::ptr::null_mut();
        // SAFETY: promised by the caller; the list ends with 0 and lives during the call.
        unsafe {
            let code = (mpv.render_create)(&mut context, mpv.handle, params.as_mut_ptr());
            if code < 0 {
                return Err(mpv.reason(code));
            }
            (mpv.render_on_update)(context, on_update, for_update);
        }
        Ok(Drawing { context })
    }

    /// Draws the picture of now over the whole framebuffer.
    ///
    /// # Safety
    /// The OpenGL context is current and has this framebuffer.
    pub unsafe fn draw(&self, mpv: &Mpv, fbo: i32, width: i32, height: i32) {
        let mut target = Fbo { fbo, width, height, internal_format: 0 };
        // OpenGL counts from below. The picture is shown at once: this thread has other things to do than wait.
        let (mut flip, mut wait): (c_int, c_int) = (1, 0);
        let mut params = [
            Param::new(Param::OPENGL_FBO, &mut target),
            Param::new(Param::FLIP_Y, &mut flip),
            Param::new(Param::BLOCK_FOR_TARGET_TIME, &mut wait),
            Param::END,
        ];
        // SAFETY: promised by the caller; the parameters live during the call.
        unsafe {
            (mpv.render_update)(self.context);
            (mpv.render)(self.context, params.as_mut_ptr());
        }
    }

    /// The picture is on the screen now.
    pub fn shown(&self, mpv: &Mpv) {
        // SAFETY: the context lives as long as `self`.
        unsafe { (mpv.report_swap)(self.context) };
    }

    /// Before the window goes: mpv gives back what it has on the graphics card. It waits until mpv has stopped drawing.
    ///
    /// # Safety
    /// The OpenGL context is current, the same as in `new`.
    pub unsafe fn end(self, mpv: &Mpv) {
        // SAFETY: promised by the caller; `self` is gone after this.
        unsafe { (mpv.render_free)(self.context) };
    }
}
