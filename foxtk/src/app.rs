use crate::prelude::*;
use crate::{FoxArgv, Handle, cstr_lossy, ctimer_callback, drop_callback_context, to_cstring};
use foxtk_sys::*;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Argv FOX stores for the single process-wide `FXApp`.
///
/// Statics are not dropped, so this outlives `main` without `mem::forget`.
/// Moving `FoxArgv` does not move the string or pointer buffers.
static PROCESS_ARGV: OnceLock<FoxArgv> = OnceLock::new();
static APP_CLAIMED: AtomicBool = AtomicBool::new(false);

struct AppClaim {
    armed: bool,
}

impl AppClaim {
    fn arm() -> Self {
        if APP_CLAIMED.swap(true, Ordering::AcqRel) {
            panic!("App::new called twice; FOX allows a single FXApp");
        }
        Self { armed: true }
    }

    fn commit(mut self) {
        self.armed = false;
    }
}

impl Drop for AppClaim {
    fn drop(&mut self) {
        if self.armed {
            APP_CLAIMED.store(false, Ordering::Release);
        }
    }
}

/// A repeating FOX timer. Dropping the handle cancels the timer and releases
/// its callback; the borrowed app guarantees the timer cannot outlive it.
/// The callback's `bool` is FOX's event result and does not control repetition.
#[must_use = "keep the timeout handle alive to keep the timer running"]
pub struct Timeout<'app> {
    app: &'app App,
    handle: std::option::Option<NonNull<FXTimeout>>,
    _not_send: crate::UiThread,
}

impl Drop for Timeout<'_> {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            unsafe { FXApp_remove_timeout(self.app.as_raw(), handle.as_ptr()) };
        }
    }
}

/// The application object manages the message queue, timers, chores, signal handling, GUI updating, and other system facilities. Each FOX application will have exactly one application instance. Every FOX application will start by constructing one FXApp object prior to building the GUI.  Usually, the FXApp object is the last object to be deleted as well.
///
/// `App::new` is once per process. FOX keeps the `argv` pointer, so every handle
/// holds the process [`std::sync::OnceLock`] that owns that vector. Dropping a
/// handle does not destroy the native application and does not free `argv`.
/// A second `App::new` panics. The handle is not `Send`: FOX runs on the UI
/// thread. A worker sends through [`crate::prelude::ComponentSender`].
pub struct App {
    handle: Handle<FXApp>,
    argv: &'static FoxArgv,
    _not_send: crate::UiThread,
}

impl ObjectExt for App {
    type T = FXApp;
    fn as_raw(&self) -> *mut Self::T {
        debug_assert!(std::ptr::eq(
            self.argv,
            PROCESS_ARGV.get().expect("process argv")
        ));
        self.handle.as_raw()
    }
    unsafe fn from_raw(obj: *mut Self::T) -> Self {
        let handle = unsafe { Handle::new("App::from_raw", obj) };
        let argv = PROCESS_ARGV.get().unwrap_or_else(|| {
            panic!("App::from_raw: process argv is not installed; call App::new first")
        });
        Self {
            handle,
            argv,
            _not_send: crate::UiThread::new(),
        }
    }
}

impl App {
    pub fn new(name: &str, vendor: &str) -> Self {
        let claim = AppClaim::arm();
        let name = to_cstring(name);
        let vendor = to_cstring(vendor);
        // FOX stores this argv and writes the terminating null at argv[argc]
        // during this call. The move into the process slot keeps those
        // allocations put; it is not forgotten.
        let mut args = FoxArgv::from_args(std::env::args());
        let argc = args.argc();
        let argv = args.argv();
        let raw = unsafe { FXApp_new(name.as_ptr(), vendor.as_ptr(), argc, argv) };
        if raw.is_null() {
            panic!("FXApp_new returned a null application");
        }
        let handle = unsafe { Handle::new("App::new", raw) };
        claim.commit();
        PROCESS_ARGV
            .set(args)
            .expect("process argv is installed with the single FXApp");
        let argv = PROCESS_ARGV.get().expect("process argv was just installed");
        Self {
            handle,
            argv,
            _not_send: crate::UiThread::new(),
        }
    }
    /// Repeating timer. `ms` is milliseconds, the unit of FOX 1.6
    /// `FXApp::addTimeout`. FOX 1.7 uses nanoseconds; this crate builds 1.6.
    pub fn add_timeout<F: FnMut(Self) -> bool + 'static>(&self, ms: u32, func: F) -> Timeout<'_> {
        let context: *mut Box<dyn FnMut(Self) -> bool> = Box::into_raw(Box::new(Box::new(func)));
        let handle = unsafe {
            FXApp_add_timeout(
                self.as_raw(),
                Some(ctimer_callback::<Self>),
                ms,
                context as *mut c_void,
                Some(drop_callback_context::<Box<dyn FnMut(Self) -> bool>>),
            )
        };
        let handle = NonNull::new(handle);
        if handle.is_none() {
            unsafe {
                drop_callback_context::<Box<dyn FnMut(Self) -> bool>>(context as *mut c_void)
            };
        }
        Timeout {
            app: self,
            handle,
            _not_send: crate::UiThread::new(),
        }
    }
    pub fn run(&self) -> i32 {
        unsafe { FXApp_run(self.as_raw()) }
    }
    pub fn read_int(&self, section: &str, key: &str, fallback: i32) -> i32 {
        unsafe {
            FXApp_read_int(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                fallback,
            )
        }
    }
    pub fn write_int(&self, section: &str, key: &str, value: i32) {
        unsafe {
            FXApp_write_int(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                value,
            )
        }
    }
    pub fn read_real(&self, section: &str, key: &str, fallback: f64) -> f64 {
        unsafe {
            FXApp_read_real(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                fallback,
            )
        }
    }
    pub fn write_real(&self, section: &str, key: &str, value: f64) {
        unsafe {
            FXApp_write_real(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                value,
            )
        }
    }
    pub fn read_color(&self, section: &str, key: &str, fallback: Color) -> Color {
        unsafe {
            Color::from_bits(FXApp_read_color(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                fallback.bits(),
            ))
        }
    }
    pub fn write_color(&self, section: &str, key: &str, color: Color) {
        unsafe {
            FXApp_write_color(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                color.bits(),
            )
        }
    }
    pub fn read_string(&self, section: &str, key: &str, fallback: &str) -> String {
        unsafe {
            cstr_lossy(FXApp_read_string(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                to_cstring(fallback).as_ptr(),
            ))
        }
    }
    pub fn write_string(&self, section: &str, key: &str, value: &str) {
        unsafe {
            FXApp_write_string(
                self.as_raw(),
                to_cstring(section).as_ptr(),
                to_cstring(key).as_ptr(),
                to_cstring(value).as_ptr(),
            )
        }
    }
}

impl_widget!(@as RecentFiles, FXRecentFiles,);
impl IdExt for RecentFiles {
    fn app(&self) -> App {
        unsafe { App::from_raw(FXRecentFiles_get_app(self.as_raw())) }
    }
    #[cfg(target_os = "windows")]
    fn id(&self) -> *mut c_void {
        self.as_raw();
        std::ptr::null_mut()
    }
    #[cfg(target_os = "linux")]
    fn id(&self) -> u64 {
        self.as_raw();
        0
    }
}
impl RecentFiles {
    pub fn new(app: &App) -> Self {
        unsafe { Self::from_raw(FXRecentFiles_new(app.as_raw())) }
    }
    pub fn max_files(&self) -> i32 {
        unsafe { FXRecentFiles_get_max_files(self.as_raw()) }
    }
    pub fn set_max_files(&self, maximum: i32) {
        unsafe { FXRecentFiles_set_max_files(self.as_raw(), maximum) }
    }
    pub fn file(&self, index: i32) -> String {
        unsafe {
            let ptr = FXRecentFiles_get_file(self.as_raw(), index);
            cstr_lossy(ptr)
        }
    }
    pub fn set_file(&self, index: i32, filename: &str) {
        unsafe { FXRecentFiles_set_file(self.as_raw(), index, to_cstring(filename).as_ptr()) }
    }
    pub fn append_file(&self, filename: &str) {
        unsafe { FXRecentFiles_append_file(self.as_raw(), to_cstring(filename).as_ptr()) }
    }
    pub fn remove_file(&self, filename: &str) {
        unsafe { FXRecentFiles_remove_file(self.as_raw(), to_cstring(filename).as_ptr()) }
    }
    pub fn clear(&self) {
        unsafe { FXRecentFiles_clear(self.as_raw()) }
    }
}

impl_widget!(ToolTip, IdExt);
impl ToolTip {
    pub fn new(app: &App) -> Self {
        unsafe { Self::from_raw(FXToolTip_new(app.as_raw())) }
    }
    pub fn show(&self) {
        unsafe { FXToolTip_show(self.as_raw()) }
    }
    pub fn text(&self) -> String {
        unsafe {
            let ptr = FXToolTip_get_text(self.as_raw());
            cstr_lossy(ptr)
        }
    }
    pub fn set_text(&self, text: &str) {
        unsafe { FXToolTip_set_text(self.as_raw(), to_cstring(text).as_ptr()) }
    }
    pub fn set_text_color(&self, color: Color) {
        unsafe { FXToolTip_set_text_color(self.as_raw(), color.bits()) }
    }
    pub fn set_font(&self, family: &str, size: i32) {
        unsafe { FXToolTip_set_font(self.as_raw(), to_cstring(family).as_ptr(), size) }
    }
}
