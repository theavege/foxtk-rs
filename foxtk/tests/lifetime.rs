use foxtk::prelude::{IdExt, ObjectExt, WindowExt};
use foxtk::{App, Canvas, MainWindow, RecentFiles, Table, TableItem, TreeItem, TreeList};
use foxtk_sys::{FXObject_delete, FXTreeList_append_item};
use std::{ffi::CString, panic::AssertUnwindSafe};

fn panic_message(err: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = err.downcast_ref::<String>() {
        message.clone()
    } else if let Some(message) = err.downcast_ref::<&str>() {
        (*message).to_string()
    } else {
        String::new()
    }
}

fn assert_stale(f: impl FnOnce()) {
    let err = std::panic::catch_unwind(AssertUnwindSafe(f))
        .expect_err("a stale FOX handle must fail before FFI");
    let message = panic_message(err.as_ref());
    assert!(
        message.contains("FOX object is no longer live"),
        "unexpected stale-handle panic: {message}"
    );
}

#[test]
fn destroyed_objects_invalidate_aliases_and_callback_handles() {
    let app = App::new("foxtk-lifetime-tests", "foxtk");
    let window = MainWindow::new(&app, "Lifetime test", 320, 200);
    let canvas = Canvas::new(&window);

    let child = Canvas::new(&window);
    let child_raw = child.as_raw();
    let child_alias = child.alias();
    unsafe { FXObject_delete(child_raw.cast()) };
    let _replacement = Canvas::new(&window);
    assert_stale(|| {
        child_alias.refresh();
    });
    let table = Table::new(&window);
    let table_item = TableItem::new(&table, "cell");
    assert!(!table_item.app().as_raw().is_null());
    let recent = RecentFiles::new(&app);
    assert!(!recent.app().as_raw().is_null());
    table.set_table_size(1, 1);
    assert_stale(|| {
        table_item.as_raw();
    });

    let tree = TreeList::new(&window);
    let root_item: TreeItem<'_> = unsafe {
        let text = CString::new("root").unwrap();
        let ptr = FXTreeList_append_item(tree.as_raw(), std::ptr::null_mut(), text.as_ptr());
        TreeItem::from_raw(ptr)
    };
    let mut tree_for_clear = tree.alias();
    tree_for_clear.clear_items();
    assert_stale(|| {
        root_item.as_raw();
    });

    let secondary = MainWindow::new(&app, "Immediate close", 320, 200);
    let secondary_canvas = Canvas::new(&secondary);
    let secondary_alias = secondary_canvas.alias();
    let secondary_raw = secondary_canvas.as_raw();
    secondary.close_shell();
    assert_stale(|| {
        secondary_alias.refresh();
    });
    assert_stale(|| {
        unsafe { Canvas::from_raw(secondary_raw) };
    });

    let callback_handle = canvas.alias();
    let retained_alias = canvas.alias();
    let _timer = app.add_timeout(1, move |_| {
        callback_handle.close_shell();
        callback_handle.close_shell();
        callback_handle.refresh();
        false
    });
    window.show();
    app.run();

    assert_stale(|| {
        retained_alias.refresh();
    });
}
