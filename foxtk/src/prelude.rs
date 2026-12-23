pub use super::enums::*;
use {
    super::{cstr_lossy, to_cstring},
    foxtk_sys::*,
    std::{
        cell::RefCell,
        ffi::{c_long, c_void},
        marker::PhantomData,
        ptr::NonNull,
        rc::Rc,
        sync::{
            Arc, Mutex, Weak,
            mpsc::{self, Sender as ChannelSender},
        },
        thread::{self, ThreadId},
    },
};

/// Sends component events from any thread.
///
/// `Send`: a worker may own it. A worker send does not call FOX. The UI thread
/// drains the channel. Widget handles are not `Send`; this sender is.
pub struct ComponentSender<E> {
    channel: ChannelSender<E>,
    scheduler: Weak<Mutex<ComponentScheduler>>,
}

impl<E> Clone for ComponentSender<E> {
    fn clone(&self) -> Self {
        Self {
            channel: self.channel.clone(),
            scheduler: self.scheduler.clone(),
        }
    }
}

impl<E> ComponentSender<E> {
    pub fn send(&self, message: E) -> Result<(), mpsc::SendError<E>> {
        let Some(scheduler) = self.scheduler.upgrade() else {
            return Err(mpsc::SendError(message));
        };
        let mut scheduler = scheduler.lock().unwrap();
        if !scheduler.active {
            return Err(mpsc::SendError(message));
        }
        if thread::current().id() == scheduler.ui_thread {
            self.channel.send(message)?;
            if scheduler.scheduled {
                return Ok(());
            }
            scheduler.scheduled = true;
            unsafe {
                FXApp_schedule_chore(scheduler.app as *mut FXApp, scheduler.chore as *mut FXChore);
            }
            return Ok(());
        }
        if !scheduler.scheduled {
            let signaled = unsafe { FXWakeup_signal(scheduler.wakeup as *mut FXWakeup) != 0 };
            if !signaled {
                return Err(mpsc::SendError(message));
            }
            scheduler.scheduled = true;
        }
        self.channel.send(message)
    }
}

pub type Sender<E> = ComponentSender<E>;

struct ComponentScheduler {
    app: usize,
    chore: usize,
    wakeup: usize,
    ui_thread: ThreadId,
    active: bool,
    scheduled: bool,
}

#[must_use = "keep the mount handle alive while the component is mounted"]
pub struct ComponentMount {
    scheduler: Arc<Mutex<ComponentScheduler>>,
    _not_send: crate::UiThread,
}

impl Drop for ComponentMount {
    fn drop(&mut self) {
        deactivate_component_scheduler(&self.scheduler);
    }
}

fn deactivate_component_scheduler(scheduler: &Arc<Mutex<ComponentScheduler>>) {
    let (app, chore, wakeup) = {
        let mut scheduler = scheduler.lock().unwrap();
        if !scheduler.active {
            return;
        }
        scheduler.active = false;
        (scheduler.app, scheduler.chore, scheduler.wakeup)
    };
    unsafe {
        FXApp_remove_chore(app as *mut FXApp, chore as *mut FXChore);
        FXApp_remove_wakeup(app as *mut FXApp, wakeup as *mut FXWakeup);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentOutcome {
    Unchanged,
    Changed,
    Stop,
}

unsafe extern "C" fn ccallback<T: WindowExt>(ptr: *mut FXWindow, context: *mut c_void) -> c_long {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let func = &mut *(context as *mut Box<dyn FnMut(T) -> bool>);
        func(T::from_raw(ptr as *mut T::T)) as c_long
    }));
    result.unwrap_or(0)
}

unsafe extern "C" fn cclose<T: WindowExt>(ptr: *mut FXWindow, context: *mut c_void) -> c_long {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let func = &mut *(context as *mut Box<dyn FnMut(T)>);
        func(T::from_raw(ptr as *mut T::T));
    }));
    0
}

unsafe extern "C" fn cclose_if<T: WindowExt>(ptr: *mut FXWindow, context: *mut c_void) -> c_long {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let func = &mut *(context as *mut Box<dyn FnMut(T) -> bool>);
        func(T::from_raw(ptr as *mut T::T))
    }));
    c_long::from(result.unwrap_or(false))
}

pub trait ObjectExt: Sized {
    type T: 'static;
    fn as_raw(&self) -> *mut Self::T;
    /// Construct a wrapper around a native pointer.
    ///
    /// # Safety
    /// `ptr` must be a non-null live pointer to the native type represented by
    /// `Self` and must remain valid for every use of the returned wrapper.
    /// Null does not construct a handle; this function panics instead of
    /// returning a value whose later use fails with `"Empty Button!"`.
    ///
    /// Parent-owned widgets do not borrow the parent. Callbacks rebuild them
    /// here, and a [`Component`] stores its view inside a `'static` dispatch
    /// closure, so a lifetime on every child cannot be named. Borrow only where
    /// the type can name what it uses: [`crate::Timeout`], [`crate::TreeItem`],
    /// [`crate::DCWindow`], and [`crate::DCPrint`].
    ///
    /// Handles are not `Send`. FOX runs on the UI thread. A worker keeps a
    /// [`ComponentSender`] and does not move the handle.
    unsafe fn from_raw(ptr: *mut Self::T) -> Self;
    /// Another wrapper for the same native object.
    fn alias(&self) -> Self {
        unsafe { Self::from_raw(self.as_raw()) }
    }
}

pub trait IdExt: ObjectExt {
    fn app(&self) -> super::App {
        unsafe { super::App::from_raw(FXId_get_app(self.as_raw() as *const FXId)) }
    }
    #[cfg(target_os = "windows")]
    fn id(&self) -> *mut c_void {
        unsafe { FXId_get_id(self.as_raw() as *const FXId) }
    }
    #[cfg(target_os = "linux")]
    fn id(&self) -> u64 {
        unsafe { FXId_get_id(self.as_raw() as *const FXId) }
    }
}

pub trait DrawableExt: IdExt {
    fn height(&self) -> i32 {
        unsafe { FXDrawable_get_height(self.as_raw() as *const FXDrawable) }
    }
    fn width(&self) -> i32 {
        unsafe { FXDrawable_get_width(self.as_raw() as *const FXDrawable) }
    }
}

pub trait WindowExt: DrawableExt {
    /// Replace the layout hints. To change one flag and keep the others, OR
    /// them into [`layout`](Self::layout) and pass the result here.
    fn set_layout(&self, layout: Layout) {
        unsafe {
            FXWindow_set_layout_hints(self.as_raw() as *mut FXWindow, layout.bits());
        }
    }
    /// Layout hints currently set on this window.
    fn layout(&self) -> Layout {
        unsafe { Layout::from_bits(FXWindow_get_layout_hints(self.as_raw() as *const FXWindow)) }
    }
    fn set_enable(&self, enable: bool) {
        match enable {
            true => self.enable(),
            false => self.disable(),
        }
    }
    fn disable(&self) {
        unsafe {
            FXWindow_disable(self.as_raw() as *mut FXWindow);
        }
    }
    fn enable(&self) {
        unsafe {
            FXWindow_enable(self.as_raw() as *mut FXWindow);
        }
    }
    fn grab(&self) {
        unsafe { FXWindow_grab(self.as_raw() as *mut FXWindow) }
    }
    fn ungrab(&self) {
        unsafe { FXWindow_ungrab(self.as_raw() as *mut FXWindow) }
    }
    /// Title-bar icon of the shell that contains this window.
    fn set_window_icon(&self, icon: &super::Icon) {
        unsafe {
            let shell = FXWindow_get_shell(self.as_raw() as *const FXWindow);
            if !shell.is_null() {
                FXTopWindow_set_icon(shell as *mut FXTopWindow, icon.as_raw());
            }
        }
    }
    /// Small title-bar icon of the shell that contains this window.
    fn set_window_mini_icon(&self, icon: &super::Icon) {
        unsafe {
            let shell = FXWindow_get_shell(self.as_raw() as *const FXWindow);
            if !shell.is_null() {
                FXTopWindow_set_mini_icon(shell as *mut FXTopWindow, icon.as_raw());
            }
        }
    }
    fn set_back_color(&self, color: Color) {
        unsafe { FXWindow_set_back_color(self.as_raw() as *mut FXWindow, color.bits()) }
    }
    fn back_color(&self) -> Color {
        unsafe { Color::from_bits(FXWindow_get_back_color(self.as_raw() as *const FXWindow)) }
    }
    fn x(&self) -> i32 {
        unsafe { FXWindow_get_x(self.as_raw() as *const FXWindow) }
    }
    fn y(&self) -> i32 {
        unsafe { FXWindow_get_y(self.as_raw() as *const FXWindow) }
    }
    /// Move and resize this window. Does not change layout hints.
    fn position(&self, x: i32, y: i32, width: i32, height: i32) {
        unsafe { FXWindow_position(self.as_raw() as *mut FXWindow, x, y, width, height) }
    }
    /// Move the shell that contains this window. Non-positive width or height
    /// keeps the shell's current size.
    fn place_shell(&self, x: i32, y: i32, width: i32, height: i32) {
        unsafe { FXWindow_place_shell(self.as_raw() as *mut FXWindow, x, y, width, height) }
    }
    fn shell_geometry(&self) -> (i32, i32, i32, i32) {
        let mut x = 0;
        let mut y = 0;
        let mut width = 0;
        let mut height = 0;
        unsafe {
            FXWindow_shell_geometry(
                self.as_raw() as *const FXWindow,
                &mut x,
                &mut y,
                &mut width,
                &mut height,
            );
        }
        (x, y, width, height)
    }
    /// Called when this shell is about to close. The window still closes.
    fn on_close<F: FnMut(Self) + 'static>(&self, func: F) {
        let raw_ptr: *mut Box<dyn FnMut(Self)> = Box::into_raw(Box::new(Box::new(func)));
        unsafe {
            FXWindow_on_close(
                self.as_raw() as *mut FXWindow,
                Some(cclose::<Self>),
                raw_ptr as *mut c_void,
                Some(super::drop_callback_context::<Box<dyn FnMut(Self)>>),
            );
        }
    }
    /// Called when this shell is about to close. Return true to keep it open.
    fn on_close_if<F: FnMut(Self) -> bool + 'static>(&self, func: F) {
        let raw_ptr: *mut Box<dyn FnMut(Self) -> bool> = Box::into_raw(Box::new(Box::new(func)));
        unsafe {
            FXWindow_on_close(
                self.as_raw() as *mut FXWindow,
                Some(cclose_if::<Self>),
                raw_ptr as *mut c_void,
                Some(super::drop_callback_context::<Box<dyn FnMut(Self) -> bool>>),
            );
        }
    }
    fn set_shell_title(&self, title: &str) {
        unsafe {
            FXWindow_set_shell_title(self.as_raw() as *mut FXWindow, to_cstring(title).as_ptr());
        }
    }
    /// Closes the shell without asking [`on_close_if`] again.
    fn close_shell(&self) {
        unsafe { FXWindow_close_shell(self.as_raw() as *mut FXWindow) }
    }
    fn refresh(&self) {
        unsafe { FXWindow_refresh(self.as_raw() as *mut FXWindow) }
    }
    /// Move keyboard focus here. A canvas can take focus; call this after
    /// the window is shown so key events arrive.
    fn set_focus(&self) {
        unsafe { FXWindow_set_focus(self.as_raw() as *mut FXWindow) }
    }
    fn translate_to_root(&self, x: i32, y: i32) -> (i32, i32) {
        let mut ox = x;
        let mut oy = y;
        unsafe {
            FXWindow_translate_to_root(self.as_raw() as *const FXWindow, x, y, &mut ox, &mut oy);
        }
        (ox, oy)
    }
    /// Ends the modal dialog that contains this window with accept.
    fn accept_dialog(&self) {
        unsafe {
            let shell = FXWindow_get_shell(self.as_raw() as *const FXWindow);
            if !shell.is_null() {
                FXDialogBox_accept(shell as *mut FXDialogBox);
            }
        }
    }
    fn with_layout(self, layout: Layout) -> Self {
        self.set_layout(layout);
        self
    }
    fn set_selector(&self, selector: Selector) {
        unsafe {
            FXWindow_set_selector(self.as_raw() as *mut FXWindow, selector as i32);
        }
    }
    /// Set the height. A non-zero value fixes that axis and clears `FillY`.
    /// Zero clears `FixHeight` and sets `FillY`. Other hints stay.
    fn set_height(&self, height: i32) {
        unsafe {
            FXWindow_set_height(self.as_raw() as *mut FXWindow, height);
        }
        self.set_layout(self.layout().merge_height(height));
    }
    fn has_focus(&self) -> bool {
        unsafe { FXWindow_has_focus(self.as_raw() as *const FXWindow) != 0 }
    }
    fn open_file_dialog(&self, caption: &str, path: &str, patterns: &str, initial: i32) -> String {
        unsafe {
            let ptr = FXFileDialog_get_open_filename(
                self.root().as_raw(),
                to_cstring(caption).as_ptr(),
                to_cstring(path).as_ptr(),
                to_cstring(patterns).as_ptr(),
                initial,
            );
            cstr_lossy(ptr)
        }
    }
    fn save_file_dialog(&self, caption: &str, path: &str, patterns: &str, initial: i32) -> String {
        unsafe {
            let ptr = FXFileDialog_get_save_filename(
                self.root().as_raw(),
                to_cstring(caption).as_ptr(),
                to_cstring(path).as_ptr(),
                to_cstring(patterns).as_ptr(),
                initial,
            );
            cstr_lossy(ptr)
        }
    }
    /// Set the width. A non-zero value fixes that axis and clears `FillX`.
    /// Zero clears `FixWidth` and sets `FillX`. Other hints stay.
    fn set_width(&self, width: i32) {
        unsafe {
            FXWindow_set_width(self.as_raw() as *mut FXWindow, width);
        }
        self.set_layout(self.layout().merge_width(width));
    }
    /// Set both sizes. Each axis is fixed when its size is non-zero and
    /// filled when it is zero. Other hints stay.
    fn set_size(&self, width: i32, height: i32) {
        unsafe {
            FXWindow_set_height(self.as_raw() as *mut FXWindow, height);
            FXWindow_set_width(self.as_raw() as *mut FXWindow, width);
        }
        self.set_layout(self.layout().merge_height(height).merge_width(width));
    }
    fn with_size(self, width: i32, height: i32) -> Self {
        self.set_size(width, height);
        self
    }
    /// Set the height, keep the other hints, and OR a fill flag.
    /// Non-zero keeps `FixHeight` and sets `FillX`. Zero clears the fixed
    /// height and sets `Fill`.
    fn with_height(self, height: i32) -> Self {
        unsafe {
            FXWindow_set_height(self.as_raw() as *mut FXWindow, height);
        }
        self.set_layout(self.layout().merge_with_height(height));
        self
    }
    fn with_width(self, width: i32) -> Self {
        self.set_width(width);
        self
    }
    fn with_selector(self, selector: Selector) -> Self {
        self.set_selector(selector);
        self
    }
    fn with_callback<F: FnMut(Self) -> bool + 'static>(self, func: F) -> Self {
        let raw_ptr: *mut Box<dyn FnMut(Self) -> bool> = Box::into_raw(Box::new(Box::new(func)));
        unsafe {
            FXWindow_set_target(
                self.as_raw() as *mut FXWindow,
                Some(ccallback::<Self>),
                raw_ptr as *mut c_void,
                Some(super::drop_callback_context::<Box<dyn FnMut(Self) -> bool>>),
            );
        }
        self
    }
    /// The parent window, or `None` when this window is the top of the tree.
    /// The result is an `FXWindow`, not `Self`: a button's parent is not a button.
    fn parent(&self) -> Option<super::Window> {
        let ptr = unsafe { FXWindow_get_parent(self.as_raw() as *const FXWindow) };
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { super::Window::from_raw(ptr) })
        }
    }
    /// The top window. FOX walks parents until one has none, so this is never null
    /// for a live window, and it is an `FXWindow` rather than `Self`.
    fn root(&self) -> super::Window {
        unsafe { super::Window::from_raw(FXWindow_get_root(self.as_raw() as *const FXWindow)) }
    }
    fn message(&self, opts: MessageBox, message: &str, kind: Message) -> u32 {
        unsafe {
            match kind {
                Message::Error => FXMessageBox_error(
                    self.root().as_raw(),
                    opts as u32,
                    to_cstring("Error").as_ptr(),
                    to_cstring(message).as_ptr(),
                ),
                Message::Information => FXMessageBox_information(
                    self.root().as_raw(),
                    opts as u32,
                    to_cstring("Information").as_ptr(),
                    to_cstring(message).as_ptr(),
                ),
                Message::Question => FXMessageBox_question(
                    self.root().as_raw(),
                    opts as u32,
                    to_cstring("Question").as_ptr(),
                    to_cstring(message).as_ptr(),
                ),
                Message::Warning => FXMessageBox_warning(
                    self.root().as_raw(),
                    opts as u32,
                    to_cstring("Warning").as_ptr(),
                    to_cstring(message).as_ptr(),
                ),
            }
        }
    }
}

//~ pub trait DCWindowExt: ObjectExt {
//~ fn new_dc(&self) -> Self {
//~ unsafe { Self::from_raw(FXDCWindow_new(self.as_raw() as *mut FXDrawable)) }
//~ }
//~ fn dc_set_foreground(&self, color: Color) {
//~ unsafe { FXDC_set_foreground(self.as_raw() as *mut FXDC, color.bits()) }
//~ }
//~ fn dc_set_line_width(&self, width: i32) {
//~ unsafe { FXDC_set_line_width(self.as_raw() as *mut FXDC, width) }
//~ }
//~ fn dc_draw_line(&self, x1: i32, y1: i32, x2: i32, y2: i32) {
//~ unsafe { FXDC_draw_line(self.as_raw() as *mut FXDC, x1, y1, x2, y2) }
//~ }
//~ fn dc_draw_point(&self, x: i32, y: i32) {
//~ unsafe { FXDC_draw_point(self.as_raw() as *mut FXDC, x, y) }
//~ }
//~ fn dc_draw_rect(&self, x: i32, y: i32, w: i32, h: i32) {
//~ unsafe { FXDC_draw_rect(self.as_raw() as *mut FXDC, x, y, w, h) }
//~ }
//~ fn dc_fill_rect(&self, x: i32, y: i32, w: i32, h: i32) {
//~ unsafe { FXDC_fill_rect(self.as_raw() as *mut FXDC, x, y, w, h) }
//~ }
//~ }

/// Interior padding, frame border, and highlight colors of an `FXFrame`.
///
/// FOX 1.6 stores `padtop` and `hiliteColor` separately on `FXFrame`,
/// `FXPacker`, and `FXTopWindow`. This trait is only for real `FXFrame`
/// subclasses. Packer padding is [`PackerExt`]; shell padding is
/// [`TopWindowExt`].
pub trait FrameExt: WindowExt {
    fn set_hilite_color(&self, color: Color) {
        unsafe { FXFrame_set_hilite_color(self.as_raw() as *mut FXFrame, color.bits()) }
    }
    fn set_shadow_color(&self, color: Color) {
        unsafe { FXFrame_set_shadow_color(self.as_raw() as *mut FXFrame, color.bits()) }
    }
    fn with_pad(self, pad: i32) -> Self {
        unsafe {
            FXFrame_set_pad_bottom(self.as_raw() as *mut FXFrame, pad);
            FXFrame_set_pad_right(self.as_raw() as *mut FXFrame, pad);
            FXFrame_set_pad_left(self.as_raw() as *mut FXFrame, pad);
            FXFrame_set_pad_top(self.as_raw() as *mut FXFrame, pad);
        }
        self
    }
    fn with_frame(self, frame: FrameStyle) -> Self {
        unsafe {
            FXFrame_set_style(self.as_raw() as *mut FXFrame, frame as u32);
        }
        self
    }
}

pub trait TextableExt: WindowExt {
    fn text(&self) -> String;
    fn set_font(&self, family: &str, size: i32);
    fn set_text(&self, text: &str);
    fn set_text_color(&self, color: Color);
    fn with_font(self, family: &str, size: i32) -> Self {
        self.set_font(family, size);
        self
    }
}

pub trait EditableExt: ObjectExt {
    fn set_editable(&self, editable: bool);
    fn with_editable(self, editable: bool) -> Self {
        self.set_editable(editable);
        self
    }
}

pub trait CompositeExt: WindowExt {
    fn inside(&self, func: impl Fn(&Self)) {
        func(self);
    }
    fn child_width(&self) -> i32 {
        unsafe { FXComposite_child_width(self.as_raw() as *const FXComposite) }
    }
    fn child_height(&self) -> i32 {
        unsafe { FXComposite_child_height(self.as_raw() as *const FXComposite) }
    }
}

pub trait PackerExt: CompositeExt {
    fn set_hspacing(&self, val: i32) {
        unsafe {
            FXPacker_set_hspacing(self.as_raw() as *mut FXPacker, val);
        }
    }
    fn set_vspacing(&self, val: i32) {
        unsafe {
            FXPacker_set_vspacing(self.as_raw() as *mut FXPacker, val);
        }
    }
    fn with_spacing(self, spacing: i32) -> Self {
        self.set_vspacing(spacing);
        self.set_hspacing(spacing);
        self
    }
    fn with_pad(self, pad: i32) -> Self {
        unsafe {
            FXPacker_set_pad_bottom(self.as_raw() as *mut FXPacker, pad);
            FXPacker_set_pad_right(self.as_raw() as *mut FXPacker, pad);
            FXPacker_set_pad_left(self.as_raw() as *mut FXPacker, pad);
            FXPacker_set_pad_top(self.as_raw() as *mut FXPacker, pad);
        }
        self
    }
    fn with_frame(self, frame: FrameStyle) -> Self {
        unsafe {
            FXPacker_set_frame_style(self.as_raw() as *mut FXPacker, frame as u32);
        }
        self
    }
}

pub trait SelectorExt: CompositeExt {
    fn append_item(&self, text: &str);
    fn clear_items(&self);
    fn set_current_item(&self, index: i32);
    fn set_num_visible(&self, num_visible: i32);
    fn current_item(&self) -> i32;
    fn num_items(&self) -> i32;
    fn item_text(&self, index: i32) -> String;
    fn append_items(&self, items: &[&str]) {
        for text in items {
            self.append_item(text);
        }
    }
    fn with_num_visible(self, num_visible: i32) -> Self {
        self.set_num_visible(num_visible);
        self
    }
    fn with_item(self, text: &str) -> Self {
        self.append_item(text);
        self
    }
    fn with_items(self, items: &[&str]) -> Self {
        self.append_items(items);
        self
    }
}

pub trait TopWindowExt: WindowExt {
    fn set_hspacing(&self, spacing: i32) {
        unsafe {
            FXTopWindow_set_hspacing(self.as_raw() as *mut FXTopWindow, spacing);
        }
    }
    fn set_vspacing(&self, spacing: i32) {
        unsafe {
            FXTopWindow_set_vspacing(self.as_raw() as *mut FXTopWindow, spacing);
        }
    }
    fn with_hspacing(self, spacing: i32) -> Self {
        self.set_hspacing(spacing);
        self
    }
    fn with_vspacing(self, spacing: i32) -> Self {
        self.set_vspacing(spacing);
        self
    }
    fn with_pad(self, pad: i32) -> Self {
        unsafe {
            FXTopWindow_set_pad_bottom(self.as_raw() as *mut FXTopWindow, pad);
            FXTopWindow_set_pad_right(self.as_raw() as *mut FXTopWindow, pad);
            FXTopWindow_set_pad_left(self.as_raw() as *mut FXTopWindow, pad);
            FXTopWindow_set_pad_top(self.as_raw() as *mut FXTopWindow, pad);
        }
        self
    }
}

pub trait Update<T>
where
    Self: 'static,
{
    fn update(&self, value: T);
}

impl Update<i32> for super::Slider {
    fn update(&self, value: i32) {
        if !self.has_focus() && self.value() != value {
            self.set_value(value);
        };
    }
}

impl Update<i32> for super::Spinner {
    fn update(&self, value: i32) {
        if !self.has_focus() && self.value() != value {
            self.set_value(value);
        };
    }
}

impl Update<&String> for super::TextField {
    fn update(&self, value: &String) {
        if !self.has_focus() && self.text() != *value {
            self.set_text(value);
        };
    }
}

impl Update<&String> for super::Text {
    fn update(&self, value: &String) {
        if !self.has_focus() && self.text() != *value {
            self.set_text(value);
        };
    }
}

impl<T: SelectorExt + 'static> Update<i32> for T {
    fn update(&self, value: i32) {
        if !self.has_focus() && self.current_item() != value {
            self.set_current_item(value);
        };
    }
}

impl<T: SelectorExt + 'static> Update<(Vec<String>, i32)> for T {
    fn update(&self, value: (Vec<String>, i32)) {
        if !self.has_focus() {
            if self.num_items() != value.0.len() as i32 {
                self.clear_items();
                if !value.0.is_empty() {
                    for item in &value.0 {
                        self.append_item(item);
                    }
                }
            };
            if self.num_items() > value.1 && self.current_item() != value.1 {
                self.set_current_item(value.1);
            };
        }
    }
}

pub trait RangerExt: WindowExt {
    fn value(&self) -> i32;
    fn range(&self) -> (i32, i32);
    fn set_value(&self, value: i32);
    fn set_range(&self, low: i32, high: i32);
    fn with_range(self, low: i32, high: i32) -> Self {
        self.set_range(low, high);
        self
    }
    fn with_value(self, value: i32) -> Self {
        self.set_value(value);
        self
    }
}

type ComponentDispatchSlot = Rc<RefCell<Option<Box<dyn FnMut()>>>>;

pub trait Component: Sized + 'static {
    type Event: 'static;
    type State: Default + 'static;
    fn handle(
        msg: Self::Event,
        model: &mut Self::State,
        sender: Sender<Self::Event>,
    ) -> ComponentOutcome;
    fn update(&self, model: &Self::State);
    fn new(parent: &impl CompositeExt, sender: Sender<Self::Event>) -> Self;
    fn mount(parent: &impl CompositeExt) -> ComponentMount {
        let (channel, receiver) = mpsc::channel::<Self::Event>();
        let dispatch_slot: ComponentDispatchSlot = Rc::new(RefCell::new(None));
        let app = parent.app();
        let app_ptr = NonNull::new(app.as_raw()).expect("FOX application pointer was null");
        let scheduler = Arc::new(Mutex::new(ComponentScheduler {
            app: app_ptr.as_ptr() as usize,
            chore: 0,
            wakeup: 0,
            ui_thread: thread::current().id(),
            active: true,
            scheduled: false,
        }));
        let chore_context =
            component_callback_context(dispatch_slot.clone(), Some(scheduler.clone()), true);
        let chore = NonNull::new(unsafe {
            FXApp_add_chore(
                app_ptr.as_ptr(),
                Some(super::ctimer_callback::<super::App>),
                chore_context,
                Some(super::drop_callback_context::<Box<dyn FnMut(super::App) -> bool>>),
            )
        })
        .unwrap_or_else(|| {
            unsafe {
                super::drop_callback_context::<Box<dyn FnMut(super::App) -> bool>>(chore_context)
            };
            panic!("FOX failed to allocate a component chore");
        });
        scheduler.lock().unwrap().chore = chore.as_ptr() as usize;
        let wakeup_context =
            component_callback_context(dispatch_slot.clone(), Some(scheduler.clone()), true);
        let wakeup = NonNull::new(unsafe {
            FXApp_add_wakeup(
                app_ptr.as_ptr(),
                Some(super::ctimer_callback::<super::App>),
                wakeup_context,
                Some(super::drop_callback_context::<Box<dyn FnMut(super::App) -> bool>>),
            )
        });
        let Some(wakeup) = wakeup else {
            unsafe {
                FXApp_remove_chore(app_ptr.as_ptr(), chore.as_ptr());
            }
            panic!("FOX failed to allocate a component wakeup source");
        };
        scheduler.lock().unwrap().wakeup = wakeup.as_ptr() as usize;
        let mount = ComponentMount {
            scheduler: scheduler.clone(),
            _not_send: PhantomData,
        };
        let sender = ComponentSender {
            channel,
            scheduler: Arc::downgrade(&scheduler),
        };
        let view = Self::new(parent, sender.clone());
        let mut model = Self::State::default();
        view.update(&model);
        *dispatch_slot.borrow_mut() = Some(Box::new(move || {
            let mut changed = false;
            while let Ok(msg) = receiver.try_recv() {
                match Self::handle(msg, &mut model, sender.clone()) {
                    ComponentOutcome::Unchanged => {}
                    ComponentOutcome::Changed => changed = true,
                    ComponentOutcome::Stop => {
                        deactivate_component_scheduler(&scheduler);
                        break;
                    }
                }
            }
            if changed {
                view.update(&model);
            }
        }));
        mount
    }
    fn run(name: &str, vendor: &str, title: &str, width: i32, height: i32) -> i32 {
        let app = super::App::new(name, vendor);
        let win = super::MainWindow::new(&app, title, width, height);
        let _mount = Self::mount(&win);
        win.show();
        app.run()
    }
}

fn component_callback_context(
    dispatch_slot: ComponentDispatchSlot,
    scheduler: Option<Arc<Mutex<ComponentScheduler>>>,
    clear_scheduled: bool,
) -> *mut c_void {
    let callback: Box<dyn FnMut(super::App) -> bool> = Box::new(move |_| {
        if let Some(scheduler) = &scheduler {
            let mut scheduler = scheduler.lock().unwrap();
            if !scheduler.active {
                return true;
            }
            if clear_scheduled {
                scheduler.scheduled = false;
            }
        }
        // A modal loop inside handle() re-enters this callback. The outer
        // dispatch is already draining the channel, so skip instead of panicking.
        if let Ok(mut slot) = dispatch_slot.try_borrow_mut()
            && let Some(dispatch) = slot.as_mut()
        {
            dispatch();
        }
        true
    });
    Box::into_raw(Box::new(callback)) as *mut c_void
}
