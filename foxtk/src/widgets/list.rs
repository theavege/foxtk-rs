use crate::prelude::*;
use crate::{Handle, cstr_lossy, to_cstring};
use foxtk_sys::*;

impl_widget!(
    ComboBox,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl ComboBox {
    pub fn new(parent: &impl WindowExt, cols: i32) -> Self {
        unsafe { Self::from_raw(FXComboBox_new(parent.as_raw() as *mut FXComposite, cols)) }
            .with_layout(Layout::FillX)
    }
    pub fn append_item(&self, text: &str) {
        unsafe { FXComboBox_append_item(self.as_raw(), to_cstring(text).as_ptr()) }
    }
    pub fn clear_items(&self) {
        unsafe { FXComboBox_clear_items(self.as_raw()) }
    }
    pub fn set_current_item(&self, index: i32) {
        unsafe { FXComboBox_set_current_item(self.as_raw(), index) }
    }
    pub fn current_item(&self) -> i32 {
        unsafe { FXComboBox_get_current_item(self.as_raw()) }
    }
    pub fn item_text(&self, index: i32) -> String {
        unsafe { cstr_lossy(FXComboBox_get_item_text(self.as_raw(), index)) }
    }
    pub fn num_items(&self) -> i32 {
        unsafe { FXComboBox_get_num_items(self.as_raw()) }
    }
    pub fn set_num_visible(&self, count: i32) {
        unsafe { FXComboBox_set_num_visible(self.as_raw(), count) }
    }
}

impl_widget!(
    ListBox,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl ListBox {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXListBox_new(parent.as_raw() as *mut FXComposite)) }
            .with_layout(Layout::FillX)
            .with_num_visible(3)
    }
}

impl_widget!(List, IdExt, DrawableExt, WindowExt, CompositeExt);
impl List {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXList_new(parent.as_raw() as *mut FXComposite)) }
            .with_layout(Layout::Fill)
    }
}

impl_widget!(Table, IdExt, DrawableExt, WindowExt);
impl Table {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXTable_new(parent.as_raw() as *mut FXComposite)) }
    }
    pub fn set_table_size(&self, rows: i32, cols: i32) {
        unsafe {
            FXTable_set_table_size(self.as_raw(), rows, cols);
        }
    }

    pub fn set_item_text(&self, row: i32, col: i32, text: &str) {
        unsafe {
            FXTable_set_item_text(self.as_raw(), row, col, to_cstring(text).as_ptr());
        }
    }

    pub fn item_text(&self, row: i32, col: i32) -> String {
        unsafe {
            let ptr = FXTable_get_item_text(self.as_raw(), row, col);
            cstr_lossy(ptr)
        }
    }
    pub fn current_row(&self) -> i32 {
        unsafe { FXTable_get_current_row(self.as_raw()) }
    }
    pub fn current_column(&self) -> i32 {
        unsafe { FXTable_get_current_column(self.as_raw()) }
    }
    pub fn set_row_text(&self, index: i32, text: &str) {
        unsafe { FXTable_set_row_text(self.as_raw(), index, to_cstring(text).as_ptr()) }
    }
    pub fn set_column_text(&self, index: i32, text: &str) {
        unsafe { FXTable_set_column_text(self.as_raw(), index, to_cstring(text).as_ptr()) }
    }
    pub fn set_column_width(&self, column: i32, width: i32) {
        unsafe { FXTable_set_column_width(self.as_raw(), column, width) }
    }
    pub fn set_row_header_width(&self, width: i32) {
        unsafe { FXTable_set_row_header_width(self.as_raw(), width) }
    }
}

impl_widget!(TreeList, IdExt, DrawableExt, WindowExt, CompositeExt);
impl TreeList {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXTreeList_new(parent.as_raw() as *mut FXComposite)) }
    }
    pub fn add_item_first<'tree>(
        &'tree self,
        prt: &TreeItem<'tree>,
        text: &str,
    ) -> TreeItem<'tree> {
        unsafe {
            TreeItem::from_raw(FXTreeList_append_item(
                self.as_raw(),
                prt.as_raw(),
                to_cstring(text).as_ptr(),
            ))
        }
    }
    pub fn clear_items(&mut self) {
        unsafe {
            FXTreeList_clear_items(self.as_raw());
        }
    }
}

pub struct TreeItem<'tree>(
    Handle<FXTreeItem>,
    std::marker::PhantomData<&'tree TreeList>,
);

impl ObjectExt for TreeItem<'_> {
    type T = FXTreeItem;
    fn as_raw(&self) -> *mut Self::T {
        self.0.as_raw()
    }
    unsafe fn from_raw(ptr: *mut Self::T) -> Self {
        Self(
            unsafe { Handle::new("TreeItem::from_raw", ptr) },
            std::marker::PhantomData,
        )
    }
}

impl_widget!(
    DriveBox,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl DriveBox {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXDriveBox_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(
    DirBox,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl DirBox {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXDirBox_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(
    FileSelector,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl FileSelector {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXFileSelector_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(
    TreeListBox,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl TreeListBox {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXTreeListBox_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(FoldingList, IdExt, DrawableExt, WindowExt, CompositeExt);
impl FoldingList {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXFoldingList_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(Header, IdExt, DrawableExt, WindowExt, FrameExt);
impl Header {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXHeader_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(@as TableItem, FXTableItem,);
impl IdExt for TableItem {
    fn app(&self) -> crate::App {
        unsafe { crate::App::from_raw(FXTableItem_get_app(self.as_raw())) }
    }
    #[cfg(target_os = "windows")]
    fn id(&self) -> *mut std::ffi::c_void {
        self.as_raw();
        std::ptr::null_mut()
    }
    #[cfg(target_os = "linux")]
    fn id(&self) -> u64 {
        self.as_raw();
        0
    }
}
impl TableItem {
    pub fn new(table: &Table, text: &str) -> Self {
        unsafe { Self::from_raw(FXTableItem_new(table.as_raw(), to_cstring(text).as_ptr())) }
    }
}

impl_widget!(DirList, IdExt, DrawableExt, WindowExt, CompositeExt);
impl DirList {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXDirList_new(parent.as_raw() as *mut FXComposite)) }
    }
    pub fn set_directory(&self, path: &str) {
        unsafe { FXDirList_set_directory(self.as_raw(), to_cstring(path).as_ptr()) }
    }
    pub fn directory(&self) -> String {
        unsafe { cstr_lossy(FXDirList_get_directory(self.as_raw())) }
    }
    pub fn current_path(&self) -> String {
        unsafe { cstr_lossy(FXDirList_get_current_path(self.as_raw())) }
    }
    pub fn set_pattern(&self, pattern: &str) {
        unsafe { FXDirList_set_pattern(self.as_raw(), to_cstring(pattern).as_ptr()) }
    }
    pub fn set_pattern_text(&self, pattern_text: &str) {
        unsafe { FXDirList_set_pattern_text(self.as_raw(), to_cstring(pattern_text).as_ptr()) }
    }
    pub fn toggle_hidden(&self) {
        unsafe { FXDirList_toggle_hidden(self.as_raw()) }
    }
}

impl_widget!(
    DirSelector,
    IdExt,
    DrawableExt,
    WindowExt,
    PackerExt,
    CompositeExt
);
impl DirSelector {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXDirSelector_new(parent.as_raw() as *mut FXComposite)) }
    }
}

impl_widget!(FileList, IdExt, DrawableExt, WindowExt, CompositeExt);
impl FileList {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXFileList_new(parent.as_raw() as *mut FXComposite)) }
    }
    pub fn set_directory(&self, path: &str) {
        unsafe { FXFileList_set_directory(self.as_raw(), to_cstring(path).as_ptr()) }
    }
    pub fn directory(&self) -> String {
        unsafe { cstr_lossy(FXFileList_get_directory(self.as_raw())) }
    }
    pub fn current_file(&self) -> String {
        unsafe { cstr_lossy(FXFileList_get_current_file(self.as_raw())) }
    }
    pub fn item_pathname(&self, index: i32) -> String {
        unsafe { cstr_lossy(FXFileList_get_item_pathname(self.as_raw(), index)) }
    }
    pub fn is_item_directory(&self, index: i32) -> bool {
        unsafe { FXFileList_is_item_directory(self.as_raw(), index) != 0 }
    }
    pub fn num_items(&self) -> i32 {
        unsafe { FXFileList_get_num_items(self.as_raw()) }
    }
    pub fn set_pattern(&self, pattern: &str) {
        unsafe { FXFileList_set_pattern(self.as_raw(), to_cstring(pattern).as_ptr()) }
    }
    pub fn set_pattern_text(&self, pattern_text: &str) {
        unsafe { FXFileList_set_pattern_text(self.as_raw(), to_cstring(pattern_text).as_ptr()) }
    }
    pub fn refresh(&self) {
        unsafe { FXFileList_refresh(self.as_raw()) }
    }
    pub fn set_view(&self, view: crate::enums::FileListView) {
        unsafe { FXFileList_set_view(self.as_raw(), view as i32) }
    }
    pub fn set_sort(&self, sort: crate::enums::FileListSort, reverse: bool) {
        unsafe { FXFileList_set_sort(self.as_raw(), sort as i32, reverse as u8) }
    }
    pub fn select_all(&self) {
        unsafe { FXFileList_select_all(self.as_raw()) }
    }
    pub fn deselect_all(&self) {
        unsafe { FXFileList_deselect_all(self.as_raw()) }
    }
    pub fn invert_selection(&self) {
        unsafe { FXFileList_invert_selection(self.as_raw()) }
    }
    pub fn toggle_hidden(&self) {
        unsafe { FXFileList_toggle_hidden(self.as_raw()) }
    }
}

impl_widget!(IconList, IdExt, DrawableExt, WindowExt, CompositeExt);
impl IconList {
    pub fn new(parent: &impl CompositeExt) -> Self {
        unsafe { Self::from_raw(FXIconList_new(parent.as_raw() as *mut FXComposite)) }
    }
    pub fn num_items(&self) -> i32 {
        unsafe { FXIconList_get_num_items(self.as_raw()) }
    }
    pub fn current_item(&self) -> i32 {
        unsafe { FXIconList_get_current_item(self.as_raw()) }
    }
    pub fn set_current_item(&self, index: i32) {
        unsafe { FXIconList_set_current_item(self.as_raw(), index) }
    }
    pub fn item_text(&self, index: i32) -> String {
        unsafe {
            let ptr = FXIconList_get_item_text(self.as_raw(), index);
            cstr_lossy(ptr)
        }
    }
    pub fn set_item_text(&self, index: i32, text: &str) {
        unsafe { FXIconList_set_item_text(self.as_raw(), index, to_cstring(text).as_ptr()) }
    }
    pub fn append_item(&self, text: &str) {
        unsafe { FXIconList_append_item(self.as_raw(), to_cstring(text).as_ptr()) }
    }
    pub fn clear_items(&self) {
        unsafe { FXIconList_clear_items(self.as_raw()) }
    }
}
