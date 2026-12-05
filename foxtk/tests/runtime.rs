use foxtk::prelude::TextableExt;
use foxtk::{App, Label, MainWindow};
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

#[test]
fn label_text_round_trips_through_fox() {
    let app = App::new("foxtk-tests", "foxtk");
    let window = MainWindow::new(&app, "Runtime test", 320, 200);
    let label = Label::new(&window, "before");

    label.set_text("after");

    assert_eq!(label.text(), "after");

    let again = std::panic::catch_unwind(AssertUnwindSafe(|| App::new("foxtk-tests", "foxtk")));
    let message = panic_message(
        again
            .expect_err("a second App::new must be refused")
            .as_ref(),
    );
    assert!(
        message.contains("single FXApp"),
        "second App::new panicked with {message}"
    );
}
