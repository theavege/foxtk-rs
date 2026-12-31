use crate::prelude::ObjectExt;
use foxtk_sys::{FXObject, FXObject_acquire, FXObject_is_alive};
use std::ffi::{CString, c_char, c_long, c_void};

pub(crate) const HEIGHT: i32 = 30;

/// Convert `s` to a [`CString`], replacing embedded nulls with `_`.
pub(crate) fn to_cstring(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', "_")).unwrap())
}

/// Own the strings `FXApp_new` reads, so their pointers stay valid for the call.
pub(crate) fn cstring_args<I, S>(args: I) -> Vec<CString>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .map(|arg| to_cstring(arg.as_ref()))
        .collect()
}

/// Argument vector stored by `FXApp::init`.
///
/// FOX keeps the pointer and writes the terminating null at `argv[argc]`,
/// one past the last argument. The extra slot is that null. Both the
/// pointer buffer and the strings have to outlive the `FXApp`.
#[derive(Debug)]
pub(crate) struct FoxArgv {
    _owned: Vec<CString>,
    ptrs: Vec<*mut c_char>,
}

impl FoxArgv {
    pub(crate) fn from_args<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let owned = cstring_args(args);
        let mut ptrs: Vec<*mut c_char> = owned
            .iter()
            .map(|arg| arg.as_ptr() as *mut c_char)
            .collect();
        ptrs.push(std::ptr::null_mut());
        Self {
            _owned: owned,
            ptrs,
        }
    }

    pub(crate) fn argc(&self) -> i32 {
        (self.ptrs.len() - 1) as i32
    }

    /// Pointer FOX may store and write through, including `argv[argc]`.
    pub(crate) fn argv(&mut self) -> *mut *mut c_char {
        self.ptrs.as_mut_ptr()
    }
}

// SAFETY: `ptrs` aliases `_owned` and is not mutated after `App::new` publishes
// the value. FOX writes `argv[argc]` only during `FXApp_new`, before that
// publication. The buffers stay with this value across moves.
unsafe impl Send for FoxArgv {}
unsafe impl Sync for FoxArgv {}

/// Marker for values which may only be accessed on the FOX UI thread.
///
/// FOX handles and component mounts contain this type. Its interior
/// [`std::rc::Rc`] makes the value neither `Send` nor `Sync`, while the named
/// wrapper avoids exposing `PhantomData<Rc<_>>` at every handle definition.
///
/// This is a compile-time affinity marker, not proof that a call is made on
/// the correct thread. Constructors and FFI call sites must still document
/// and uphold their thread requirements. [`crate::prelude::ComponentSender`]
/// deliberately does not contain this marker and remains `Send`.
#[derive(Default)]
pub(crate) struct UiThread {
    _not_send_or_sync: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl UiThread {
    pub(crate) const fn new() -> Self {
        Self {
            _not_send_or_sync: std::marker::PhantomData,
        }
    }
}

/// A null pointer is not a handle. Callers that used to wrap null got an
/// empty value whose `as_raw` panicked later (`"Empty Button!"`).
pub(crate) fn require_handle<T>(what: &'static str, ptr: *mut T) -> std::ptr::NonNull<T> {
    match std::ptr::NonNull::new(ptr) {
        Some(ptr) => ptr,
        None => panic!("{what}: null pointer is not a handle"),
    }
}

pub(crate) struct Handle<T> {
    ptr: std::ptr::NonNull<T>,
    generation: u64,
    what: &'static str,
}

impl<T> Handle<T> {
    /// # Safety
    /// `ptr` must identify a live FOX object when this function is called.
    pub(crate) unsafe fn new(what: &'static str, ptr: *mut T) -> Self {
        let ptr = require_handle(what, ptr);
        let generation = unsafe { FXObject_acquire(ptr.as_ptr().cast::<FXObject>()) };
        if generation == 0 {
            panic!("{what}: FOX object is no longer live");
        }
        Self {
            ptr,
            generation,
            what,
        }
    }

    pub(crate) fn is_alive(&self) -> bool {
        unsafe { FXObject_is_alive(self.ptr.as_ptr().cast::<FXObject>(), self.generation) != 0 }
    }

    pub(crate) fn as_raw(&self) -> *mut T {
        if !self.is_alive() {
            panic!("{}: FOX object is no longer live", self.what);
        }
        self.ptr.as_ptr()
    }
}

/// Copy a FOX `const char*` into an owned [`String`]. A null pointer is empty.
pub(crate) fn cstr_lossy(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned() }
    }
}

pub(crate) unsafe extern "C" fn ctimer_callback<T: ObjectExt>(
    ptr: *mut T::T,
    context: *mut c_void,
) -> c_long {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let func = &mut *(context as *mut Box<dyn FnMut(T) -> bool>);
        func(T::from_raw(ptr)) as c_long
    }));
    result.unwrap_or(0)
}

pub(crate) unsafe extern "C" fn drop_callback_context<T>(context: *mut c_void) {
    if !context.is_null() {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            drop(Box::from_raw(context as *mut T));
        }));
    }
}

pub(crate) unsafe extern "C" fn cmouse_callback<T: ObjectExt>(
    ptr: *mut T::T,
    selector: i32,
    x: i32,
    y: i32,
    last_x: i32,
    last_y: i32,
    width: i32,
    height: i32,
    context: *mut c_void,
) -> c_long {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let func =
            &mut *(context as *mut Box<dyn FnMut(T, i32, i32, i32, i32, i32, i32, i32) -> bool>);
        func(
            T::from_raw(ptr),
            selector,
            x,
            y,
            last_x,
            last_y,
            width,
            height,
        ) as c_long
    }));
    result.unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{FoxArgv, cstr_lossy, cstring_args, to_cstring};
    use std::ffi::CStr;

    #[test]
    fn argument_strings_outlive_their_pointers() {
        let owned = cstring_args(["foxtk", "hello world", "юникод"]);
        let ptrs: Vec<*const std::ffi::c_char> = owned.iter().map(|arg| arg.as_ptr()).collect();
        for (arg, ptr) in owned.iter().zip(ptrs) {
            assert_eq!(unsafe { CStr::from_ptr(ptr) }, arg.as_c_str());
        }
    }

    #[test]
    fn fox_argv_keeps_a_slot_past_argc() {
        let mut argv = FoxArgv::from_args(["foxtk", "-sync", "keep"]);
        assert_eq!(argv.argc(), 3);
        let ptr = argv.argv();
        unsafe {
            assert_eq!(CStr::from_ptr(*ptr).to_str().unwrap(), "foxtk");
            assert_eq!(CStr::from_ptr(*ptr.add(2)).to_str().unwrap(), "keep");
            assert!((*ptr.add(3)).is_null());
        }
    }

    #[test]
    fn argv_buffer_address_is_stable_across_move_into_a_slot() {
        use std::sync::OnceLock;

        let argv = FoxArgv::from_args(["foxtk", "keep"]);
        let address = argv.ptrs.as_ptr() as usize;
        let first = argv.ptrs[0] as usize;
        let slot: OnceLock<FoxArgv> = OnceLock::new();
        slot.set(argv).unwrap();
        let stored = slot.get().unwrap();
        assert_eq!(stored.ptrs.as_ptr() as usize, address);
        assert_eq!(stored.ptrs[0] as usize, first);
        assert!(stored.ptrs[stored.ptrs.len() - 1].is_null());
    }

    #[test]
    fn null_fox_string_is_empty() {
        assert_eq!(cstr_lossy(std::ptr::null()), "");
        let text = to_cstring("fox");
        assert_eq!(cstr_lossy(text.as_ptr()), "fox");
    }
}
