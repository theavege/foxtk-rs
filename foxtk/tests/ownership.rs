//! Why a child widget does not borrow its parent.
//!
//! Callbacks rebuild wrappers with `ObjectExt::from_raw`, and `Component`
//! stores the view inside a `'static` dispatch closure. A `Button<'parent>`
//! cannot be named there. `from_raw` stays unsafe, and null must not come back
//! as a handle that later panics with `"Empty Button!"`.

use foxtk::prelude::ObjectExt;
use foxtk::{Button, TreeItem};
use std::panic::AssertUnwindSafe;

fn panic_message(err: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = err.downcast_ref::<String>() {
        message.clone()
    } else if let Some(message) = err.downcast_ref::<&str>() {
        (*message).to_string()
    } else {
        String::new()
    }
}

fn assert_null_is_not_a_handle(err: Box<dyn std::any::Any + Send>) {
    let message = panic_message(err.as_ref());
    assert!(
        !message.contains("Empty "),
        "null must fail in from_raw, not later as an empty handle: {message}"
    );
    assert!(
        message.contains("null pointer is not a handle"),
        "expected a null-pointer refusal, got {message}"
    );
}

#[test]
fn from_raw_null_is_not_an_empty_button() {
    let err = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
        let button = Button::from_raw(std::ptr::null_mut());
        let _ = button.as_raw();
    }))
    .expect_err("from_raw(null) must not construct a Button");
    assert_null_is_not_a_handle(err);
}

#[test]
fn from_raw_null_is_not_an_empty_tree_item() {
    let err = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe {
        let item: TreeItem<'_> = TreeItem::from_raw(std::ptr::null_mut());
        let _ = item.as_raw();
    }))
    .expect_err("from_raw(null) must not construct a TreeItem");
    assert_null_is_not_a_handle(err);
}
