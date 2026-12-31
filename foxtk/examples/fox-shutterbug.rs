//! A ShutterBug-style screen snipper implemented as a `Component`.
//!
//! Drag on the work area to place or resize the lasso. Right-click for the
//! ShutterBug command menu. Captures are saved as PNG files.

use foxtk::prelude::*;
use std::{cell::Cell, rc::Rc, thread, time::Duration};

#[derive(Clone)]
enum Event {
    Begin(i32, i32),
    Move(i32, i32),
    End(i32, i32),
    Clear,
    Delay(u32),
    Weight(i32),
    Color(Color),
    ToggleInside,
    ToggleLasso,
    Size(i32),
    Capture(String, u32, i32, i32),
    Captured(Result<String, String>),
}

#[derive(Clone, Copy)]
struct Render {
    rect: Option<(i32, i32, i32, i32)>,
    color: Color,
    weight: i32,
    inside: bool,
    lasso: bool,
}

struct Model {
    start: Option<(i32, i32)>,
    rect: Option<(i32, i32, i32, i32)>,
    delay: u32,
    weight: i32,
    color: Color,
    inside: bool,
    lasso: bool,
    fixed_size: i32,
    capturing: bool,
    status: String,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            start: None,
            rect: Some((100, 100, 100, 100)),
            delay: 3000,
            weight: 3,
            color: Color::from_rgb(255, 128, 128),
            inside: false,
            lasso: true,
            fixed_size: 0,
            capturing: false,
            status: "Drag the red lasso to select an area · right-click for commands".into(),
        }
    }
}

impl Model {
    fn update_rect(&mut self, x: i32, y: i32) {
        let Some((sx, sy)) = self.start else { return };
        let (w, h) = if self.fixed_size > 0 {
            (self.fixed_size, self.fixed_size)
        } else {
            ((sx - x).abs().max(8), (sy - y).abs().max(8))
        };
        self.rect = if self.fixed_size > 0 {
            Some((x - sx, y - sy, w, h))
        } else {
            Some((sx.min(x), sy.min(y), w, h))
        };
    }
}

struct Shutterbug {
    canvas: foxtk::Canvas,
    status: foxtk::Label,
    window: foxtk::Window,
    render: Rc<Cell<Render>>,
}

impl Component for Shutterbug {
    type Event = Event;
    type State = Model;

    fn handle(event: Event, m: &mut Model, sender: Sender<Event>) -> ComponentOutcome {
        match event {
            Event::Begin(x, y) => {
                m.start = Some(if m.fixed_size > 0 {
                    m.rect
                        .map_or((0, 0), |(left, top, _, _)| (x - left, y - top))
                } else {
                    (x, y)
                });
                m.update_rect(x, y);
            }
            Event::Move(x, y) | Event::End(x, y) => {
                m.update_rect(x, y);
                if matches!(event, Event::End(_, _)) {
                    m.start = None;
                }
            }
            Event::Clear => m.rect = None,
            Event::Delay(delay) => m.delay = delay,
            Event::Weight(weight) => m.weight = weight.clamp(1, 6),
            Event::Color(color) => m.color = color,
            Event::ToggleInside => m.inside = !m.inside,
            Event::ToggleLasso => m.lasso = !m.lasso,
            Event::Size(size) => {
                m.fixed_size = size;
                if let Some((x, y, _, _)) = m.rect {
                    if size > 0 {
                        m.rect = Some((x, y, size, size));
                    }
                }
            }
            Event::Capture(path, requested_delay, screen_x, screen_y) => {
                let Some(rect) = m.rect else {
                    m.status = "Select a region first".into();
                    return ComponentOutcome::Changed;
                };
                let delay = if requested_delay == u32::MAX {
                    m.delay
                } else {
                    requested_delay
                };
                let sender = sender.clone();
                m.capturing = true;
                thread::spawn(move || {
                    // Let FOX hide the selector and let the desktop repaint.
                    thread::sleep(Duration::from_millis(delay as u64 + 100));
                    let result = capture_region(rect, screen_x, screen_y, &path)
                        .map(|()| path)
                        .map_err(|e| e.to_string());
                    let _ = sender.send(Event::Captured(result));
                });
                m.status = if delay == 0 {
                    "Capturing…".into()
                } else {
                    format!("Capturing in {} seconds…", delay / 1000)
                };
            }
            Event::Captured(result) => {
                m.capturing = false;
                m.status = match result {
                    Ok(path) => format!("Saved {path}"),
                    Err(error) => format!("Capture failed: {error}"),
                };
            }
        }
        ComponentOutcome::Changed
    }

    fn update(&self, m: &Model) {
        self.render.set(Render {
            rect: m.rect,
            color: m.color,
            weight: m.weight,
            inside: m.inside,
            lasso: m.lasso,
        });
        self.window.set_shown(!m.capturing);
        self.canvas.refresh();
        self.status.set_text(&m.rect.map_or_else(
            || m.status.clone(),
            |(x, y, w, h)| {
                format!(
                    "{x}, {y}   {w} × {h}   ·   Delay: {} ms   ·   {}",
                    m.delay, m.status
                )
            },
        ));
    }

    fn new(parent: &impl CompositeExt, sender: Sender<Event>) -> Self {
        let root = foxtk::VerticalFrame::new(parent)
            .with_layout(Layout::Fill)
            .with_pad(5);
        let title = foxtk::Label::new(&root, "ShutterBug").with_layout(Layout::FillX);
        title.set_text("ShutterBug");
        let canvas = foxtk::Canvas::new(&root).with_layout(Layout::Fill);
        canvas.set_back_color(Color::from_rgb(245, 245, 245));
        let status = foxtk::Label::new(&root, "Selection: 100 × 100").with_layout(Layout::FillX);
        let render = Rc::new(Cell::new(Render {
            rect: Some((100, 100, 100, 100)),
            color: Color::from_rgb(255, 128, 128),
            weight: 3,
            inside: false,
            lasso: true,
        }));

        // The popup mirrors the original ShutterBug context menu.
        let owner = parent.root();
        let menu = foxtk::MenuPane::new(&owner);
        let heading = foxtk::MenuCaption::new(&menu, "ShutterBug");
        let _ = heading;
        foxtk::MenuSeparator::new(&menu);
        let save = foxtk::MenuCommand::new(&menu, "Snap…");
        let delayed = foxtk::MenuCommand::new(&menu, "Snap delayed…");
        foxtk::MenuSeparator::new(&menu);
        let size_menu = foxtk::MenuPane::new(&owner);
        let size_cascade = foxtk::MenuCascade::new(&menu, "Size");
        size_cascade.set_menu(&size_menu);
        for size in [0, 8, 16, 24, 32, 48, 64, 128, 256, 512] {
            let label = if size == 0 {
                "Custom".to_owned()
            } else {
                format!("{size}x{size}")
            };
            let item = foxtk::MenuRadio::new(&size_menu, &label);
            item.with_callback({
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::Size(size));
                    false
                }
            });
        }
        let weight_menu = foxtk::MenuPane::new(&owner);
        let weight_cascade = foxtk::MenuCascade::new(&menu, "Weight");
        weight_cascade.set_menu(&weight_menu);
        for weight in 1..=6 {
            let item = foxtk::MenuCommand::new(&weight_menu, &format!("Line {weight}"));
            item.with_callback({
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::Weight(weight));
                    false
                }
            });
        }
        let options_menu = foxtk::MenuPane::new(&owner);
        let options_cascade = foxtk::MenuCascade::new(&menu, "Options");
        options_cascade.set_menu(&options_menu);
        for (label, delay) in [
            ("Delay: 0 seconds", 0),
            ("Delay: 1 second", 1000),
            ("Delay: 3 seconds", 3000),
        ] {
            let item = foxtk::MenuCommand::new(&options_menu, label);
            item.with_callback({
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::Delay(delay));
                    false
                }
            });
        }
        let lasso = foxtk::MenuCommand::new(&menu, "Show lasso");
        let inside = foxtk::MenuCommand::new(&menu, "Lines inside");
        let clear = foxtk::MenuCommand::new(&menu, "Clear lasso");
        foxtk::MenuSeparator::new(&menu);
        let color_top = foxtk::MenuCommand::new(&menu, "Color…");
        color_top.with_callback({
            let owner = parent.root();
            let sender = sender.clone();
            let render = render.clone();
            move |_| {
                let dialog = foxtk::ColorDialog::new(&owner, "Lasso Color");
                dialog.set_rgba(render.get().color);
                if dialog.execute() {
                    let _ = sender.send(Event::Color(dialog.rgba()));
                }
                false
            }
        });
        let quit = foxtk::MenuCommand::new(&menu, "Quit");
        quit.with_callback({
            let window = parent.root();
            move |_| {
                window.close_shell();
                false
            }
        });

        let app_window = parent.root();
        let capture_sender = sender.clone();
        let capture_canvas = canvas.alias();
        save.with_callback(move |_| {
            let path = app_window.save_file_dialog(
                "Save Image",
                "image.png",
                "PNG Image (*.png)\nJPEG Image (*.jpg,*.jpeg)\nBMP Image (*.bmp)",
                0,
            );
            let (x, y) = capture_canvas.translate_to_root(0, 0);
            if !path.is_empty() {
                let _ = capture_sender.send(Event::Capture(path, 0, x, y));
            }
            false
        });
        let app_window = parent.root();
        let delayed_sender = sender.clone();
        let delayed_canvas = canvas.alias();
        delayed.with_callback(move |_| {
            let path = app_window.save_file_dialog(
                "Save Image",
                "image.png",
                "PNG Image (*.png)\nJPEG Image (*.jpg,*.jpeg)\nBMP Image (*.bmp)",
                0,
            );
            let (x, y) = delayed_canvas.translate_to_root(0, 0);
            if !path.is_empty() {
                let _ = delayed_sender.send(Event::Capture(path, u32::MAX, x, y));
            }
            false
        });
        lasso.with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleLasso);
                false
            }
        });
        inside.with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleInside);
                false
            }
        });
        clear.with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Clear);
                false
            }
        });

        let active = Rc::new(Cell::new(false));
        let a = active.clone();
        let s = sender;
        let draw = render.clone();
        let menu_owner = parent.root();
        canvas.set_mouse_callback(move |canvas, code, x, y, _, _, width, height| match code {
            6 => {
                let state = draw.get();
                let dc = foxtk::DCWindow::new(&canvas);
                dc.set_foreground(canvas.back_color());
                dc.fill_rectangle(x, y, width, height);
                if state.lasso {
                    if let Some((rx, ry, rw, rh)) = state.rect {
                        dc.set_foreground(state.color);
                        let d = if state.inside { 0 } else { state.weight };
                        for k in 0..state.weight.max(1) {
                            let off = if state.inside { k } else { -k };
                            dc.draw_line(rx + off, ry + off, rx + rw - off, ry + off);
                            dc.draw_line(rx + rw - off, ry + off, rx + rw - off, ry + rh - off);
                            dc.draw_line(rx + rw - off, ry + rh - off, rx + off, ry + rh - off);
                            dc.draw_line(rx + off, ry + rh - off, rx + off, ry + off);
                        }
                        let _ = d;
                    }
                }
                dc.finish();
                true
            }
            1 => {
                a.set(true);
                let _ = s.send(Event::Begin(x, y));
                true
            }
            3 if a.get() => {
                let _ = s.send(Event::Move(x, y));
                true
            }
            2 => {
                a.set(false);
                let _ = s.send(Event::End(x, y));
                true
            }
            4 => {
                let (rx, ry) = canvas.translate_to_root(x, y);
                menu.popup(&menu_owner, rx, ry);
                true
            }
            _ => false,
        });
        Self {
            canvas,
            status,
            render,
            window: parent.root(),
        }
    }
}

fn capture_region(
    (x, y, width, height): (i32, i32, i32, i32),
    screen_x: i32,
    screen_y: i32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let global_x = x + screen_x;
    let global_y = y + screen_y;
    let monitor = xcap::Monitor::all()?
        .into_iter()
        .find(|monitor| {
            let Ok(mx) = monitor.x() else { return false };
            let Ok(my) = monitor.y() else { return false };
            let Ok(mw) = monitor.width() else {
                return false;
            };
            let Ok(mh) = monitor.height() else {
                return false;
            };
            global_x >= mx
                && global_y >= my
                && global_x < mx + mw as i32
                && global_y < my + mh as i32
        })
        .ok_or("selected area is outside an available monitor")?;
    let origin_x = monitor.x()?;
    let origin_y = monitor.y()?;
    // xcap's region coordinates are relative to the selected monitor.
    let x = u32::try_from((global_x - origin_x).max(0))?;
    let y = u32::try_from((global_y - origin_y).max(0))?;
    monitor
        .capture_region(x, y, width.max(1) as u32, height.max(1) as u32)?
        .save(path)?;
    Ok(())
}

fn main() {
    Shutterbug::run("ShutterBug", "FoxToolkit", "ShutterBug", 720, 520);
}
