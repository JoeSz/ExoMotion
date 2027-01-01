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
    pub const SW_SIZE: c_int = 17;
    pub const SW_FORMAT: c_int = 18;
    pub const SW_STRIDE: c_int = 19;
    pub const SW_POINTER: c_int = 20;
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

/// `mpv_event_client_message`
#[repr(C)]
struct RawMessage {
    count: c_int,
    words: *const *const c_char,
}

const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;
const END_FILE_ERROR: c_int = 4;

const FORMAT_MAP: c_int = 8;

/// `mpv_node`
#[repr(C)]
struct Node {
    /// A number, or a pointer.
    value: u64,
    format: c_int,
}

/// `mpv_node_list`
#[repr(C)]
struct NodeList {
    count: c_int,
    values: *mut Node,
    keys: *mut *mut c_char,
}

/// What mpv tells.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// The value of an observed property; `None`: it has none now.
    Text(String, Option<String>),
    Number(String, Option<f64>),
    Flag(String, Option<bool>),
    /// It begins with a file.
    Started,
    /// The file is open: its tracks and its length are known.
    Loaded,
    /// A file could not be played; the reason in English.
    Failed(String),
    /// The first picture after opening or jumping is there.
    Shown,
    /// Words that a key in the window of mpv sends (`script-binding`).
    Message(Vec<String>),
    /// mpv has ended.
    Over,
    Other,
}

pub struct Mpv {
    handle: Handle,
    command: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    answer: unsafe extern "C" fn(Handle, *const *const c_char, *mut Node) -> c_int,
    free: unsafe extern "C" fn(*mut Node),
    set: unsafe extern "C" fn(Handle, u64, *const c_char, c_int, *mut c_void) -> c_int,
    observe: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    get: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    wait: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    error: unsafe extern "C" fn(c_int) -> *const c_char,
    destroy: unsafe extern "C" fn(Handle),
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

/// What stands in the place of mpv while it is missing: every order is taken and nothing happens.
mod nobody {
    use super::{c_char, c_int, c_void, Handle, Node, Param, RawEvent};

    pub extern "C" fn command(_: Handle, _: u64, _: *const *const c_char) -> c_int {
        -1
    }
    pub extern "C" fn answer(_: Handle, _: *const *const c_char, _: *mut Node) -> c_int {
        -1
    }
    pub extern "C" fn free(_: *mut Node) {}
    pub extern "C" fn set(_: Handle, _: u64, _: *const c_char, _: c_int, _: *mut c_void) -> c_int {
        -1
    }
    pub extern "C" fn observe(_: Handle, _: u64, _: *const c_char, _: c_int) -> c_int {
        -1
    }
    pub extern "C" fn wait(_: Handle, _: f64) -> *mut RawEvent {
        std::ptr::null_mut()
    }
    pub extern "C" fn error(_: c_int) -> *const c_char {
        c"mpv is missing".as_ptr()
    }
    pub extern "C" fn handle(_: Handle) {}
    pub extern "C" fn render_create(_: *mut Handle, _: Handle, _: *mut Param) -> c_int {
        -1
    }
    pub extern "C" fn render_on_update(_: Handle, _: unsafe extern "C" fn(*mut c_void), _: *mut c_void) {}
    pub extern "C" fn render_update(_: Handle) -> u64 {
        0
    }
    pub extern "C" fn render(_: Handle, _: *mut Param) -> c_int {
        -1
    }
}

/// Whether libmpv is there; it is not started.
pub fn is_there() -> bool {
    // SAFETY: loading it runs only what every program does that is linked with it.
    unsafe { libloading::Library::new(library()) }.is_ok()
}

impl Mpv {
    /// Without the library: the window and everything that needs no mpv work all the same.
    pub fn missing() -> Mpv {
        Mpv {
            handle: std::ptr::null_mut(),
            command: nobody::command,
            answer: nobody::answer,
            free: nobody::free,
            set: nobody::set,
            observe: nobody::observe,
            get: nobody::observe,
            wait: nobody::wait,
            error: nobody::error,
            destroy: nobody::handle,
            render_create: nobody::render_create,
            render_on_update: nobody::render_on_update,
            render_update: nobody::render_update,
            render: nobody::render,
            report_swap: nobody::handle,
            render_free: nobody::handle,
        }
    }

    pub fn is_missing(&self) -> bool {
        self.handle.is_null()
    }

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
                answer: find!("mpv_command_ret"),
                free: find!("mpv_free_node_contents"),
                set: find!("mpv_set_property_async"),
                observe: find!("mpv_observe_property"),
                get: find!("mpv_get_property_async"),
                wait: find!("mpv_wait_event"),
                error: find!("mpv_error_string"),
                destroy: find!("mpv_terminate_destroy"),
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

    /// From where to where these lines of .ass reach, without showing them; `size`: what they are measured in. `None`: nothing is known, or nothing would be seen.
    /// Waits for mpv: never on the thread of the window.
    pub fn width(&self, lines: &str, size: &(String, String)) -> Option<f64> {
        // (A number of its own, so that nothing that is shown goes away: src/app/hdr.rs has 1, src/painter.rs 2.)
        let words =
            ["osd-overlay", "3", "ass-events", lines, &size.0, &size.1, "0", "yes", "yes"].map(c_string);
        let list: Vec<*const c_char> =
            words.iter().map(|word| word.as_ptr()).chain([std::ptr::null()]).collect();
        let mut node = Node { value: 0, format: 0 };
        // SAFETY: a list that ends with null. What mpv gives is read as its format says, and given back.
        unsafe {
            if (self.answer)(self.handle, list.as_ptr(), &mut node) < 0 {
                return None;
            }
            let (mut from, mut to) = (None, None);
            if node.format == FORMAT_MAP && node.value != 0 {
                let map = &*(node.value as usize as *const NodeList);
                for at in 0..map.count.max(0) as usize {
                    let one = &*map.values.add(at);
                    let number = (one.format == FORMAT_DOUBLE).then(|| f64::from_bits(one.value));
                    match CStr::from_ptr(*map.keys.add(at)).to_bytes() {
                        b"x0" => from = number,
                        b"x1" => to = number,
                        _ => {}
                    }
                }
            }
            (self.free)(&mut node);
            Some(to? - from?).filter(|wide| *wide > 0.0)
        }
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

    /// `wait` tells this value once, as a text. For what mpv does not tell by itself.
    pub fn ask(&self, name: &str) {
        // SAFETY: mpv copies the name.
        unsafe { (self.get)(self.handle, 0, c_string(name).as_ptr(), FORMAT_STRING) };
    }

    /// Waits for the next event. Only for one thread, which does nothing else.
    pub fn wait(&self) -> Event {
        self.wait_for(-1.0)
    }

    /// Waits no longer than so many seconds; then it is `Event::Other`.
    pub fn wait_for(&self, seconds: f64) -> Event {
        if self.is_missing() {
            return Event::Over;
        }
        // SAFETY: an event is valid until the next call; the types of its data are those of client.h.
        unsafe {
            let event = &*(self.wait)(self.handle, seconds);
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
                8 => Event::Loaded,
                16 => {
                    let message = &*event.data.cast::<RawMessage>();
                    let word = |at| CStr::from_ptr(*message.words.add(at)).to_string_lossy().into_owned();
                    Event::Message((0..message.count.max(0) as usize).map(word).collect())
                }
                21 => Event::Shown,
                // The answer to `ask`, or an observed one has changed.
                3 | 22 => {
                    let property = &*event.data.cast::<RawProperty>();
                    let name = CStr::from_ptr(property.name).to_string_lossy().into_owned();
                    match property.format {
                        // (An answer to `ask` for something that has no value has the format all the same.)
                        _ if event.error < 0 || property.data.is_null() => Event::Text(name, None),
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

impl Mpv {
    /// Ends this mpv and gives everything back. Its drawing has to be ended before.
    pub fn end(self) {
        // SAFETY: `self` is gone after this, so nobody uses the handle any more.
        unsafe { (self.destroy)(self.handle) };
    }
}

/// The drawing of mpv by the processor, into memory: for small pictures.
pub struct SmallDrawing {
    context: Handle,
}

impl SmallDrawing {
    /// Before a file is opened.
    pub fn new(mpv: &Mpv) -> Result<SmallDrawing, String> {
        let mut params = [Param { kind: Param::API_TYPE, data: c"sw".as_ptr() as *mut c_void }, Param::END];
        let mut context: Handle = std::ptr::null_mut();
        // SAFETY: the list ends with 0 and lives during the call.
        match unsafe { (mpv.render_create)(&mut context, mpv.handle, params.as_mut_ptr()) } {
            code if code < 0 => Err(mpv.reason(code)),
            _ => Ok(SmallDrawing { context }),
        }
    }

    /// Draws a new picture, if there is one. `target`: four bytes for each pixel.
    pub fn draw(&self, mpv: &Mpv, target: &mut [u8], width: u32, height: u32) -> bool {
        assert!(target.len() >= width as usize * height as usize * 4);
        // SAFETY: the context lives as long as `self`.
        if unsafe { (mpv.render_update)(self.context) } & 1 == 0 {
            return false;
        }
        // (mpv may write a little behind the last line, so not into `target` itself.)
        let line = (width as usize * 4).next_multiple_of(64);
        let mut lines = vec![0_u64; line * (height as usize + 1) / 8];
        let (mut size, mut stride, mut wait) = ([width as c_int, height as c_int], line, 0 as c_int);
        let mut params = [
            Param::new(Param::SW_SIZE, &mut size),
            Param { kind: Param::SW_FORMAT, data: c"rgb0".as_ptr() as *mut c_void },
            Param::new(Param::SW_STRIDE, &mut stride),
            Param { kind: Param::SW_POINTER, data: lines.as_mut_ptr().cast() },
            Param::new(Param::BLOCK_FOR_TARGET_TIME, &mut wait),
            Param::END,
        ];
        // SAFETY: the parameters and the memory they point to live during the call, with one line more than asked for.
        if unsafe { (mpv.render)(self.context, params.as_mut_ptr()) } < 0 {
            return false;
        }
        for (y, row) in target.chunks_exact_mut(width as usize * 4).take(height as usize).enumerate() {
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at = y * line + x * 4;
                let bytes = lines[at / 8].to_ne_bytes();
                pixel[..3].copy_from_slice(&bytes[at % 8..at % 8 + 3]);
                pixel[3] = 255;
            }
        }
        true
    }

    pub fn end(self, mpv: &Mpv) {
        // SAFETY: `self` is gone after this.
        unsafe { (mpv.render_free)(self.context) };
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
