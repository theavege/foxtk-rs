use crate::prelude::*;
use crate::to_cstring;
use foxtk_sys::*;

impl_widget!(
    MenuBar,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl MenuBar {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXMenuBar_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(MenuPane, IdExt, DrawableExt, WindowExt, CompositeExt);
impl MenuPane {
    pub fn new(parent: &impl WindowExt) -> Self {
        unsafe { Self::from_raw(foxtk_sys::FXMenuPane_new(parent.as_raw() as *mut FXWindow)) }
    }
    /// `x` and `y` are root coordinates. [`WindowExt::translate_to_root`]
    /// converts a point in a child window.
    pub fn popup(&self, owner: &impl WindowExt, x: i32, y: i32) {
        unsafe { foxtk_sys::FXMenuPane_popup(self.as_raw(), owner.as_raw() as *mut FXWindow, x, y) }
    }
}

impl_widget!(MenuButton, IdExt, DrawableExt, WindowExt, FrameExt);
impl MenuButton {
    pub fn new(prt: &impl CompositeExt, text_: &str, pane: &MenuPane) -> Self {
        unsafe {
            Self::from_raw(foxtk_sys::FXMenuButton_new(
                prt.as_raw() as *mut FXComposite,
                to_cstring(text_).as_ptr(),
                pane.as_raw() as *mut FXPopup,
            ))
        }
        .with_layout(Layout::FillX)
    }
    pub fn set_icon(&self, icon: &super::Icon) {
        unsafe { FXMenuButton_set_icon(self.as_raw(), icon.as_raw()) }
    }
    pub fn with_icon(self, icon: &super::Icon) -> Self {
        self.set_icon(icon);
        self
    }
}

impl_widget!(MenuTitle, IdExt, DrawableExt, WindowExt);
impl MenuTitle {
    pub fn new(prt: &impl CompositeExt, text_: &str, pane: &MenuPane) -> Self {
        unsafe {
            Self::from_raw(foxtk_sys::FXMenuTitle_new(
                prt.as_raw() as *mut FXComposite,
                to_cstring(text_).as_ptr(),
                pane.as_raw() as *mut FXPopup,
            ))
        }
        .with_layout(Layout::FillX)
    }
}

impl_widget!(MenuRadio, IdExt, DrawableExt, WindowExt);
impl MenuRadio {
    pub fn new(parent: &impl CompositeExt, text: &str) -> Self {
        unsafe {
            Self::from_raw(FXMenuRadio_new(
                parent.as_raw() as *mut FXComposite,
                to_cstring(text).as_ptr(),
            ))
        }
    }
}

impl_widget!(MenuCheck, IdExt, DrawableExt, WindowExt);
impl MenuCheck {
    pub fn new(parent: &impl CompositeExt, text: &str) -> Self {
        unsafe {
            Self::from_raw(FXMenuCheck_new(
                parent.as_raw() as *mut FXComposite,
                to_cstring(text).as_ptr(),
            ))
        }
    }
}

impl_widget!(MenuCommand, IdExt, DrawableExt, WindowExt);
impl MenuCommand {
    pub fn new(parent: &impl CompositeExt, text: &str) -> Self {
        unsafe {
            Self::from_raw(FXMenuCommand_new(
                parent.as_raw() as *mut FXComposite,
                to_cstring(text).as_ptr(),
            ))
        }
    }
    pub fn set_icon(&self, icon: &super::Icon) {
        unsafe { FXMenuCommand_set_icon(self.as_raw(), icon.as_raw()) }
    }
    pub fn set_text(&self, text: &str) {
        unsafe { FXMenuCommand_set_text(self.as_raw(), to_cstring(text).as_ptr()) }
    }
    pub fn with_icon(self, icon: &super::Icon) -> Self {
        self.set_icon(icon);
        self
    }
}

impl_widget!(MenuCaption, IdExt, DrawableExt, WindowExt);
impl MenuCaption {
    pub fn new(parent: &impl CompositeExt, text: &str) -> Self {
        unsafe {
            Self::from_raw(FXMenuCaption_new(
                parent.as_raw() as *mut FXComposite,
                to_cstring(text).as_ptr(),
            ))
        }
    }
}

impl_widget!(MenuCascade, IdExt, DrawableExt, WindowExt);
impl MenuCascade {
    pub fn new(parent: &impl CompositeExt, text: &str) -> Self {
        unsafe {
            Self::from_raw(FXMenuCascade_new(
                parent.as_raw() as *mut FXComposite,
                to_cstring(text).as_ptr(),
            ))
        }
    }
    pub fn set_menu(&self, menu: &MenuPane) {
        unsafe { FXMenuCascade_set_menu(self.as_raw(), menu.as_raw() as *mut FXPopup) }
    }
}

impl_widget!(MenuSeparator, IdExt, DrawableExt, WindowExt);
impl MenuSeparator {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXMenuSeparator_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(OptionMenu, IdExt, DrawableExt, WindowExt, FrameExt);
impl OptionMenu {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXOptionMenu_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(@as OptionButton, FXOption, IdExt, DrawableExt, WindowExt, FrameExt);
impl OptionButton {
    pub fn new(parent: &impl CompositeExt, text: &str) -> Self {
        unsafe {
            Self::from_raw(FXOption_new(
                parent.as_raw() as *mut FXComposite,
                to_cstring(text).as_ptr(),
            ))
        }
    }
}
