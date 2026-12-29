//! A small directory browser implemented with the `Component` event loop.
//!
//! Use Browse to choose a directory, Up to move to its parent, and Open to
//! enter a selected directory. Selecting a file shows its path in the status
//! line; the example does not read or modify file contents.

use foxtk::prelude::*;
use std::{fs, path::PathBuf};

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    path: PathBuf,
    is_directory: bool,
}

#[derive(Default)]
struct Model {
    directory: PathBuf,
    entries: Vec<Entry>,
    selected: Option<usize>,
    message: String,
}

impl Model {
    fn open_directory(&mut self, directory: PathBuf) {
        match fs::read_dir(&directory) {
            Ok(entries) => {
                let mut entries = entries
                    .filter_map(Result::ok)
                    .filter_map(|entry| {
                        let file_type = entry.file_type().ok()?;
                        let name = entry.file_name().to_string_lossy().into_owned();
                        Some(Entry {
                            path: entry.path(),
                            name,
                            is_directory: file_type.is_dir(),
                        })
                    })
                    .collect::<Vec<_>>();
                entries.sort_by(|left, right| {
                    right
                        .is_directory
                        .cmp(&left.is_directory)
                        .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
                });
                self.directory = directory;
                self.entries = entries;
                self.selected = None;
                self.message = format!("{} item(s)", self.entries.len());
            }
            Err(error) => {
                self.message = format!("Could not open directory: {error}");
            }
        }
    }

    fn select(&mut self, index: i32) -> bool {
        let selected = usize::try_from(index)
            .ok()
            .filter(|index| *index < self.entries.len());
        if self.selected == selected {
            return false;
        }
        self.selected = selected;
        self.message = selected.map_or_else(
            || format!("{} item(s)", self.entries.len()),
            |index| {
                let entry = &self.entries[index];
                if entry.is_directory {
                    format!("Directory: {}", entry.name)
                } else {
                    format!("File: {}", entry.name)
                }
            },
        );
        true
    }

    fn open_selected(&mut self) -> bool {
        let Some(entry) = self
            .selected
            .and_then(|index| self.entries.get(index))
            .cloned()
        else {
            self.message = "Select a directory or file first".to_owned();
            return true;
        };
        if entry.is_directory {
            self.open_directory(entry.path.clone());
        } else {
            self.message = format!("Selected file: {}", entry.path.display());
        }
        true
    }

    fn open_parent(&mut self) -> bool {
        if self.directory.components().count() <= 2 {
            self.message = "This directory has no parent".to_owned();
            return true;
        }
        let Some(parent) = self.directory.parent().map(PathBuf::from) else {
            self.message = "This directory has no parent".to_owned();
            return true;
        };
        if parent == self.directory {
            self.message = "This directory has no parent".to_owned();
        } else {
            self.open_directory(parent);
        }
        true
    }
}

enum Event {
    Load(PathBuf),
    ChooseDirectory(String),
    Select(i32),
    OpenSelected,
    OpenParent,
}

struct FileBrowser {
    directory: foxtk::Label,
    list: foxtk::List,
    status: foxtk::Label,
}

impl Component for FileBrowser {
    type Event = Event;
    type State = Model;

    fn handle(
        event: Self::Event,
        model: &mut Self::State,
        _sender: Sender<Self::Event>,
    ) -> ComponentOutcome {
        let changed = match event {
            Event::Load(directory) => {
                model.open_directory(directory);
                true
            }
            Event::ChooseDirectory(directory) => {
                model.open_directory(PathBuf::from(directory));
                true
            }
            Event::Select(index) => model.select(index),
            Event::OpenSelected => model.open_selected(),
            Event::OpenParent => model.open_parent(),
        };
        if changed {
            ComponentOutcome::Changed
        } else {
            ComponentOutcome::Unchanged
        }
    }

    fn update(&self, model: &Self::State) {
        self.directory
            .set_text(&model.directory.display().to_string());
        self.status.set_text(&model.message);
        self.list.clear_items();
        for entry in &model.entries {
            let marker = if entry.is_directory { "[DIR]" } else { "     " };
            self.list.append_item(&format!("{marker}  {}", entry.name));
        }
        if let Some(index) = model.selected {
            if let Ok(index) = i32::try_from(index) {
                self.list.set_current_item(index);
            }
        }
    }

    fn new(parent: &impl CompositeExt, sender: Sender<Self::Event>) -> Self {
        let start = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .display()
            .to_string();
        let _ = sender.send(Event::Load(PathBuf::from(&start)));

        let root = foxtk::VerticalFrame::new(parent).with_layout(Layout::Fill);
        let toolbar = foxtk::HorizontalFrame::new(&root).with_layout(Layout::FillX);
        let directory = foxtk::Label::new(&root, "");
        directory.set_text(&start);
        directory.set_layout(Layout::FillX);
        let list = foxtk::List::new(&root);
        let status = foxtk::Label::new(&root, "");
        status.set_text("Choose a directory or select an item");
        status.set_layout(Layout::FillX);

        let root_window = parent.root();
        foxtk::Button::new(&toolbar, "Browse…").with_callback({
            let sender = sender.clone();
            let directory = directory.alias();
            move |_| {
                let selected = foxtk::DirDialog::open_directory(
                    &root_window,
                    "Open directory",
                    &directory.text(),
                );
                if !selected.is_empty() {
                    let _ = sender.send(Event::ChooseDirectory(selected));
                }
                false
            }
        });
        foxtk::Button::new(&toolbar, "Up").with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::OpenParent);
                false
            }
        });
        foxtk::Button::new(&toolbar, "Open").with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::OpenSelected);
                false
            }
        });
        let list = list.with_callback({
            let sender = sender.clone();
            move |list| {
                let _ = sender.send(Event::Select(list.current_item()));
                false
            }
        });

        Self {
            directory,
            list,
            status,
        }
    }
}

fn main() {
    FileBrowser::run("FileBrowser", "FoxTK", "File browser", 680, 480);
}
