//! A FOX PathFinder inspired file browser built with `Component`.
//!
//! Browse directories, navigate back/forward/up/home, filter names, and open
//! files with the operating system's default application.

use foxtk::prelude::*;
use std::{fs, path::PathBuf, process::Command};

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    directory: bool,
}

#[derive(Default)]
struct Model {
    path: PathBuf,
    entries: Vec<Entry>,
    shown: Vec<usize>,
    selected: Option<usize>,
    filter: String,
    status: String,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
}

impl Model {
    fn navigate(&mut self, path: PathBuf, history: bool) {
        match fs::read_dir(&path) {
            Ok(read) => {
                let mut entries: Vec<_> = read
                    .filter_map(Result::ok)
                    .filter_map(|e| {
                        let ty = e.file_type().ok()?;
                        Some(Entry {
                            name: e.file_name().to_string_lossy().into_owned(),
                            path: e.path(),
                            directory: ty.is_dir(),
                        })
                    })
                    .collect();
                entries.sort_by(|a, b| {
                    b.directory
                        .cmp(&a.directory)
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                });
                if history && !self.path.as_os_str().is_empty() && path != self.path {
                    self.back.push(self.path.clone());
                    self.forward.clear();
                }
                self.path = path;
                self.entries = entries;
                self.selected = None;
                self.apply_filter();
            }
            Err(e) => self.status = format!("Cannot open {}: {e}", path.display()),
        }
    }
    fn apply_filter(&mut self) {
        let needle = self.filter.to_lowercase();
        self.shown = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.name.to_lowercase().contains(&needle))
            .map(|(i, _)| i)
            .collect();
        self.status = format!("{} items · {}", self.shown.len(), self.path.display());
    }
    fn open_selected(&mut self) {
        let Some(entry) = self
            .selected
            .and_then(|i| self.shown.get(i))
            .and_then(|i| self.entries.get(*i))
            .cloned()
        else {
            return;
        };
        if entry.directory {
            self.navigate(entry.path, true);
        } else {
            #[cfg(target_os = "windows")]
            let result = Command::new("cmd")
                .args(["/C", "start", "", &entry.path.to_string_lossy()])
                .spawn();
            #[cfg(target_os = "macos")]
            let result = Command::new("open").arg(&entry.path).spawn();
            #[cfg(all(unix, not(target_os = "macos")))]
            let result = Command::new("xdg-open").arg(&entry.path).spawn();
            self.status = match result {
                Ok(_) => format!("Opened {}", entry.name),
                Err(e) => format!("Open failed: {e}"),
            };
        }
    }
}

enum Event {
    Load(PathBuf),
    Browse(String),
    Filter(String),
    Select(i32),
    Open,
    Up,
    Home,
    Back,
    Forward,
}

struct PathFinder {
    location: foxtk::TextField,
    list: foxtk::List,
    status: foxtk::Label,
}

impl Component for PathFinder {
    type Event = Event;
    type State = Model;
    fn handle(event: Event, m: &mut Model, _: Sender<Event>) -> ComponentOutcome {
        match event {
            Event::Load(p) => m.navigate(p, false),
            Event::Browse(s) => m.navigate(PathBuf::from(s), true),
            Event::Filter(s) => {
                m.filter = s;
                m.apply_filter();
            }
            Event::Select(i) => m.selected = usize::try_from(i).ok().filter(|i| *i < m.shown.len()),
            Event::Open => m.open_selected(),
            Event::Up => {
                if let Some(p) = m.path.parent().map(PathBuf::from) {
                    m.navigate(p, true);
                }
            }
            Event::Home => {
                if let Some(p) =
                    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
                {
                    m.navigate(PathBuf::from(p), true);
                }
            }
            Event::Back => {
                if let Some(p) = m.back.pop() {
                    m.forward.push(m.path.clone());
                    m.navigate(p, false);
                }
            }
            Event::Forward => {
                if let Some(p) = m.forward.pop() {
                    m.back.push(m.path.clone());
                    m.navigate(p, false);
                }
            }
        }
        ComponentOutcome::Changed
    }
    fn update(&self, m: &Model) {
        self.location.set_text(&m.path.display().to_string());
        self.status.set_text(&m.status);
        self.list.clear_items();
        for i in &m.shown {
            let e = &m.entries[*i];
            self.list.append_item(&format!(
                "{}  {}",
                if e.directory { "[DIR]" } else { "     " },
                e.name
            ));
        }
        if let Some(i) = m.selected {
            self.list.set_current_item(i as i32);
        }
    }
    fn new(parent: &impl CompositeExt, sender: Sender<Event>) -> Self {
        let root = foxtk::VerticalFrame::new(parent).with_layout(Layout::Fill);
        let bar = foxtk::HorizontalFrame::new(&root).with_layout(Layout::FillX);
        let loc = foxtk::TextField::new(&bar).with_layout(Layout::FillX);
        let location = loc.alias();
        let filter = foxtk::TextField::new(&bar);
        let list = foxtk::List::new(&root).with_layout(Layout::Fill);
        let status = foxtk::Label::new(&root, "Ready");
        for (label, event) in [
            ("Back", 0),
            ("Forward", 1),
            ("Up", 2),
            ("Home", 3),
            ("Go", 4),
        ] {
            let s = sender.clone();
            let l = location.alias();
            foxtk::Button::new(&bar, label).with_callback(move |_| {
                let e = match event {
                    0 => Event::Back,
                    1 => Event::Forward,
                    2 => Event::Up,
                    3 => Event::Home,
                    _ => Event::Browse(l.text()),
                };
                let _ = s.send(e);
                false
            });
        }
        let s = sender.clone();
        filter.with_callback(move |f| {
            let _ = s.send(Event::Filter(f.text()));
            false
        });
        let s = sender.clone();
        let list = list.with_callback(move |l| {
            let _ = s.send(Event::Select(l.current_item()));
            false
        });
        let s = sender.clone();
        foxtk::Button::new(&bar, "Open").with_callback(move |_| {
            let _ = s.send(Event::Open);
            false
        });
        let start = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let _ = sender.send(Event::Load(start));
        Self {
            location,
            list,
            status,
        }
    }
}

fn main() {
    PathFinder::run("PathFinder", "FoxTK", "PathFinder", 800, 560);
}
