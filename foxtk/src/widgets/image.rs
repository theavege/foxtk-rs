use crate::Handle;
use crate::app::App;
use crate::prelude::*;
use foxtk_sys::*;
use std::marker::PhantomData;
use std::ptr::NonNull;

impl_widget!(BitmapFrame, IdExt, DrawableExt, WindowExt, FrameExt);
impl BitmapFrame {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXBitmapFrame_new(parent.as_raw() as *mut FXComposite)) }
    }
    pub fn set_justify(&self, justify: Justify) {
        unsafe {
            FXBitmapFrame_set_justify(self.as_raw(), justify as u32);
        }
    }
    pub fn justify(&self) -> Justify {
        crate::enums::justify_from_raw(unsafe { FXBitmapFrame_get_justify(self.as_raw()) as u32 })
    }
    pub fn with_justify(self, justify: Justify) -> Self {
        self.set_justify(justify);
        self
    }
}

impl_widget!(BitmapView, IdExt, DrawableExt, WindowExt);
impl BitmapView {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXBitmapView_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(ImageFrame, IdExt, DrawableExt, WindowExt, FrameExt);
impl ImageFrame {
    pub fn new(parent: &impl CompositeExt, img: &Image) -> Self {
        unsafe {
            Self::from_raw(FXImageFrame_new(
                parent.as_raw() as *mut FXComposite,
                img.as_raw(),
            ))
        }
    }
    pub fn set_justify(&self, justify: Justify) {
        unsafe {
            FXImageFrame_set_justify(self.as_raw(), justify as u32);
        }
    }
    pub fn justify(&self) -> Justify {
        crate::enums::justify_from_raw(unsafe { FXImageFrame_get_justify(self.as_raw()) as u32 })
    }
    pub fn with_justify(self, justify: Justify) -> Self {
        self.set_justify(justify);
        self
    }
}

impl_widget!(Image, IdExt);
impl Image {
    pub fn new(app: &App) -> Self {
        unsafe { Self::from_raw(FXImage_new(app.as_raw())) }
    }
}

impl_widget!(ImageView, IdExt, DrawableExt, WindowExt);
impl ImageView {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXImageView_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(Icon, IdExt);
impl Icon {
    pub fn new(app: &App) -> Self {
        unsafe { Self::from_raw(FXIcon_new(app.as_raw())) }
    }
    /// GIF file bytes. FOX copies the pixels during this call.
    pub fn from_gif(app: &App, bytes: &[u8]) -> Self {
        unsafe {
            Self::from_raw(FXGIFIcon_new(
                app.as_raw(),
                bytes.as_ptr(),
                bytes.len() as u32,
            ))
        }
    }
    /// BMP file bytes. FOX copies the pixels during this call.
    pub fn from_bmp(app: &App, bytes: &[u8]) -> Self {
        unsafe {
            Self::from_raw(FXBMPIcon_new(
                app.as_raw(),
                bytes.as_ptr(),
                bytes.len() as u32,
            ))
        }
    }
}

/// Device context for one drawable.
///
/// The bridge allocates this. It is not a child widget, so FOX will not free
/// it with the drawable. Drop calls `FXDCWindow_free`, the same ownership as
/// [`crate::Timeout`]: the borrow names the drawable being painted, and Rust
/// releases what the bridge allocated. [`Self::finish`] ends the context early.
/// The lifetime is `PhantomData<&()>`, which is `Send`; the marker is what
/// keeps this handle on the UI thread.
#[must_use = "dropping the device context ends the FOX drawing session"]
pub struct DCWindow<'drawable> {
    handle: Option<NonNull<FXDCWindow>>,
    drawable: Handle<FXDrawable>,
    _drawable: PhantomData<&'drawable ()>,
    _not_send: crate::UiThread,
}

impl<'drawable> DCWindow<'drawable> {
    pub fn new(drawable: &'drawable impl DrawableExt) -> Self {
        let drawable_handle = unsafe {
            Handle::new(
                "DCWindow::new drawable",
                drawable.as_raw() as *mut FXDrawable,
            )
        };
        let ptr = unsafe { FXDCWindow_new(drawable_handle.as_raw()) };
        let Some(handle) = NonNull::new(ptr) else {
            panic!("FXDCWindow_new returned null");
        };
        DCWindow {
            handle: Some(handle),
            drawable: drawable_handle,
            _drawable: PhantomData,
            _not_send: crate::UiThread::new(),
        }
    }
    fn as_raw(&self) -> *mut FXDCWindow {
        self.drawable.as_raw();
        self.handle.expect("DCWindow was already finished").as_ptr()
    }
    pub fn set_foreground(&self, color: Color) {
        unsafe { FXDCWindow_set_foreground(self.as_raw(), color.bits()) }
    }
    pub fn draw_line(&self, x1: i32, y1: i32, x2: i32, y2: i32) {
        unsafe { FXDCWindow_draw_line(self.as_raw(), x1, y1, x2, y2) }
    }
    pub fn fill_rectangle(&self, x: i32, y: i32, width: i32, height: i32) {
        unsafe { FXDCWindow_fill_rect(self.as_raw(), x, y, width, height) }
    }
    /// Angles are in 64ths of a degree, the same units FOX uses.
    pub fn draw_arc(&self, x: i32, y: i32, width: i32, height: i32, start: i32, span: i32) {
        unsafe { FXDCWindow_draw_arc(self.as_raw(), x, y, width, height, start, span) }
    }
    pub fn fill_arc(&self, x: i32, y: i32, width: i32, height: i32, start: i32, span: i32) {
        unsafe { FXDCWindow_fill_arc(self.as_raw(), x, y, width, height, start, span) }
    }
    /// Ends the drawing context now. Drop does the same if this is not called.
    pub fn finish(mut self) {
        self.release();
    }
    fn release(&mut self) {
        if let Some(handle) = self.handle.take() {
            if self.drawable.is_alive() {
                unsafe { FXDCWindow_free(handle.as_ptr()) }
            }
        }
    }
}

impl Drop for DCWindow<'_> {
    fn drop(&mut self) {
        self.release();
    }
}

impl_widget!(Bitmap, IdExt);
impl Bitmap {
    pub fn new(app: &App) -> Self {
        unsafe { Self::from_raw(FXBitmap_new(app.as_raw())) }
    }
}

impl_widget!(Cursor, IdExt);
impl Cursor {
    pub fn new(app: &App, stock_cursor_id: i32) -> Self {
        unsafe { Self::from_raw(FXCursor_new(app.as_raw(), stock_cursor_id)) }
    }
}

/// Printer device context allocated by the bridge.
///
/// Not a child of `app`. Drop calls `FXDCPrint_free`. The borrow keeps the
/// context from outliving the application that created it. If the application
/// is already gone, release skips the native destructor.
#[must_use = "dropping the print context frees the FOX device context"]
pub struct DCPrint<'app> {
    handle: Option<NonNull<FXDCPrint>>,
    app: Handle<FXApp>,
    _app: PhantomData<&'app App>,
    _not_send: crate::UiThread,
}

impl<'app> DCPrint<'app> {
    pub fn new(app: &'app App) -> Self {
        let app_handle = unsafe { Handle::new("DCPrint::new app", app.as_raw()) };
        let ptr = unsafe { FXDCPrint_new(app_handle.as_raw()) };
        let Some(handle) = NonNull::new(ptr) else {
            panic!("FXDCPrint_new returned null");
        };
        DCPrint {
            handle: Some(handle),
            app: app_handle,
            _app: PhantomData,
            _not_send: crate::UiThread::new(),
        }
    }
    fn release(&mut self) {
        if let Some(handle) = self.handle.take() {
            if self.app.is_alive() {
                unsafe { FXDCPrint_free(handle.as_ptr()) }
            }
        }
    }
}

impl Drop for DCPrint<'_> {
    fn drop(&mut self) {
        self.release();
    }
}
