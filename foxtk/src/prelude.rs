pub use super::component::{
    Component, ComponentMount, ComponentOutcome, ComponentSendError, ComponentSender, Sender,
};
pub use super::enums::*;
use {
    super::{cstr_lossy, to_cstring},
    foxtk_sys::*,
    std::ffi::{c_long, c_void},
};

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
    /// `ptr` must identify a live object of the native type represented by
    /// `Self` when this function is called. The returned handle is
    /// generation-checked: if FOX destroys a tracked object later, subsequent
    /// uses panic instead of calling into deleted native memory. Objects
    /// outside the bridge's ownership tracking still require the caller to
    /// preserve them. Null does not construct a handle.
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
    fn set_shown(&self, shown: bool) {
        unsafe { FXWindow_set_shown(self.as_raw() as *mut FXWindow, shown as u8) }
    }
    /// Closes the shell without asking [`WindowExt::on_close_if`] again. A request made
    /// from a FOX callback is deferred to an idle chore so native callback
    /// dispatch can finish; other requests close immediately. Handles into the
    /// destroyed subtree become stale when the native destruction occurs.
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
    /// Make the packer's children use a shared width.
    fn set_uniform_width(&self, uniform: bool) {
        unsafe {
            FXPacker_set_uniform_width(self.as_raw() as *mut FXPacker, uniform as u8);
        }
    }
    /// Give every child the same width when the packer lays them out.
    fn with_uniform_width(self) -> Self {
        self.set_uniform_width(true);
        self
    }
    /// Make the packer's children use a shared height.
    fn set_uniform_height(&self, uniform: bool) {
        unsafe {
            FXPacker_set_uniform_height(self.as_raw() as *mut FXPacker, uniform as u8);
        }
    }
    /// Give every child the same height when the packer lays them out.
    fn with_uniform_height(self) -> Self {
        self.set_uniform_height(true);
        self
    }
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
