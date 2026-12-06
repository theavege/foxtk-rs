use foxtk::prelude::{TextableExt, WindowExt};
use foxtk::{App, Label, MainWindow};
use std::panic::AssertUnwindSafe;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct DropProbe(Arc<AtomicUsize>);

impl Drop for DropProbe {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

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

    let close_drops = Arc::new(AtomicUsize::new(0));
    let probe = DropProbe(Arc::clone(&close_drops));
    window.on_close(move |_| {
        let _ = &probe;
    });

    let callback_drops = Arc::new(AtomicUsize::new(0));
    let probe = DropProbe(Arc::clone(&callback_drops));
    let window = window.with_callback(move |_| {
        let _ = &probe;
        true
    });
    assert_eq!(close_drops.load(Ordering::Relaxed), 1);

    let probe = DropProbe(Arc::clone(&callback_drops));
    window.on_close(move |_| {
        let _ = &probe;
    });
    assert_eq!(callback_drops.load(Ordering::Relaxed), 1);

    let again = std::panic::catch_unwind(AssertUnwindSafe(|| App::new("foxtk-tests", "foxtk")));
    let err = match again {
        Ok(_) => panic!("a second App::new must be refused"),
        Err(err) => err,
    };
    let message = panic_message(err.as_ref());
    assert!(
        message.contains("single FXApp"),
        "second App::new panicked with {message}"
    );
}
