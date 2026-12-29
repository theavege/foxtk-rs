//! Shutterbug-style screen-region selector built with `Component`.
//!
//! Select a rectangle in primary-monitor coordinates, then save it as PNG.
//! A capture delay lets you move this control window away from the target.

use foxtk::prelude::*;

#[derive(Clone)]
enum Event {
    Begin(i32, i32),
    Move(i32, i32),
    End(i32, i32),
    Clear,
    Delay(u32),
    Weight(i32),
    Color,
    Capture(String),
}

struct Model {
    start: Option<(i32, i32)>,
    rect: Option<(i32, i32, i32, i32)>,
    delay: u32,
    weight: i32,
    color: Color,
    status: String,
}

#[derive(Clone, Copy)]
struct RenderState {
    rect: Option<(i32, i32, i32, i32)>,
    color: Color,
    weight: i32,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            start: None,
            rect: None,
            delay: 0,
            weight: 2,
            color: Color::from_rgb(255, 80, 80),
            status: "Drag to select a primary-monitor region".to_owned(),
        }
    }
}

impl Model {
    fn update_rect(&mut self, x: i32, y: i32) {
        if let Some((sx, sy)) = self.start {
            let left = sx.min(x);
            let top = sy.min(y);
            self.rect = Some((left, top, (sx - x).abs().max(8), (sy - y).abs().max(8)));
        }
    }
}

struct Shutterbug {
    canvas: foxtk::Canvas,
    status: foxtk::Label,
    render: std::rc::Rc<std::cell::Cell<RenderState>>,
}

impl Component for Shutterbug {
    type Event = Event;
    type State = Model;
    fn handle(event: Event, m: &mut Model, _: Sender<Event>) -> ComponentOutcome {
        match event {
            Event::Begin(x, y) => {
                m.start = Some((x, y));
                m.rect = Some((x, y, 8, 8));
            }
            Event::Move(x, y) | Event::End(x, y) => m.update_rect(x, y),
            Event::Clear => {
                m.start = None;
                m.rect = None;
            }
            Event::Delay(d) => m.delay = d,
            Event::Weight(w) => m.weight = w,
            Event::Color => m.color = Color::from_rgb(255, 80, 80),
            Event::Capture(path) => {
                if let Some((x, y, w, h)) = m.rect {
                    if m.delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(m.delay as u64));
                    }
                    m.status = match capture_region(x, y, w, h, &path) {
                        Ok(()) => format!("Saved {path}"),
                        Err(error) => format!("Capture failed: {error}"),
                    };
                } else {
                    m.status = "Select a region first".to_owned();
                }
            }
        }
        ComponentOutcome::Changed
    }
    fn update(&self, m: &Model) {
        self.render.set(RenderState {
            rect: m.rect,
            color: m.color,
            weight: m.weight,
        });
        self.canvas.refresh();
        self.status.set_text(&m.rect.map_or_else(
            || m.status.clone(),
            |(x, y, w, h)| format!("Region: {x}, {y}  {w} × {h}   Delay: {} ms", m.delay),
        ));
    }
    fn new(parent: &impl CompositeExt, sender: Sender<Event>) -> Self {
        let root = foxtk::VerticalFrame::new(parent).with_layout(Layout::Fill);
        let bar = foxtk::HorizontalFrame::new(&root).with_layout(Layout::FillX);
        let canvas = foxtk::Canvas::new(&root).with_layout(Layout::Fill);
        let render = std::rc::Rc::new(std::cell::Cell::new(RenderState {
            rect: None,
            color: Color::from_rgb(255, 80, 80),
            weight: 2,
        }));
        let status = foxtk::Label::new(&root, "Drag to select a region");
        status.set_layout(Layout::FillX);
        for (text, ev) in [
            ("Clear", Event::Clear),
            ("Delay 0", Event::Delay(0)),
            ("Delay 3s", Event::Delay(3000)),
            ("Line +", Event::Weight(3)),
            ("Line -", Event::Weight(1)),
            ("Color", Event::Color),
        ] {
            let s = sender.clone();
            foxtk::Button::new(&bar, text).with_callback(move |_| {
                let _ = s.send(ev.clone());
                false
            });
        }
        let root_window = parent.root();
        let save_sender = sender.clone();
        foxtk::Button::new(&bar, "Capture PNG").with_callback(move |_| {
            let path = root_window.save_file_dialog(
                "Save screenshot",
                "capture.png",
                "PNG Image (*.png)",
                0,
            );
            if !path.is_empty() {
                let _ = save_sender.send(Event::Capture(path));
            }
            false
        });
        let active = std::rc::Rc::new(std::cell::Cell::new(false));
        let a = active.clone();
        let s = sender;
        let draw_state = render.clone();
        canvas.set_mouse_callback(move |canvas, code, x, y, _, _, width, height| match code {
            6 => {
                let state = draw_state.get();
                let dc = foxtk::DCWindow::new(&canvas);
                dc.set_foreground(canvas.back_color());
                dc.fill_rectangle(x, y, width, height);
                if let Some((rx, ry, rw, rh)) = state.rect {
                    dc.set_foreground(state.color);
                    for offset in 0..state.weight.max(1) {
                        dc.draw_line(rx - offset, ry - offset, rx + rw + offset, ry - offset);
                        dc.draw_line(
                            rx + rw + offset,
                            ry - offset,
                            rx + rw + offset,
                            ry + rh + offset,
                        );
                        dc.draw_line(
                            rx + rw + offset,
                            ry + rh + offset,
                            rx - offset,
                            ry + rh + offset,
                        );
                        dc.draw_line(rx - offset, ry + rh + offset, rx - offset, ry - offset);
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
            _ => false,
        });
        Self {
            canvas,
            status,
            render,
        }
    }
}

fn capture_region(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let monitor = xcap::Monitor::all()?
        .into_iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false))
        .ok_or("no primary monitor found")?;
    let x = u32::try_from(x.max(0))?;
    let y = u32::try_from(y.max(0))?;
    let image = monitor.capture_region(x, y, width.max(1) as u32, height.max(1) as u32)?;
    image.save(path)?;
    Ok(())
}

fn main() {
    Shutterbug::run(
        "Shutterbug",
        "FoxToolkit",
        "Shutterbug Region Selector",
        720,
        520,
    );
}
