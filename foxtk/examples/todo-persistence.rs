//! A persistent todo list implemented with the `Component` event loop.
//!
//! Add tasks, select one to toggle or delete it, then close and reopen the
//! program to see that the list was restored.

use foxtk::prelude::*;
use std::{cell::Cell, rc::Rc};

const SETTINGS_SECTION: &str = "todo-persistence";
const SETTINGS_KEY: &str = "items";

#[derive(Clone, Debug, Eq, PartialEq)]
struct Todo {
    text: String,
    done: bool,
}

#[derive(Default)]
struct Model {
    todos: Vec<Todo>,
    selected: Option<usize>,
}

impl Model {
    fn add(&mut self, text: String) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        self.todos.push(Todo {
            text: text.to_owned(),
            done: false,
        });
        self.selected = Some(self.todos.len() - 1);
        true
    }

    fn toggle_selected(&mut self) -> bool {
        let Some(todo) = self.selected.and_then(|index| self.todos.get_mut(index)) else {
            return false;
        };
        todo.done = !todo.done;
        true
    }

    fn delete_selected(&mut self) -> bool {
        let Some(index) = self.selected.filter(|index| *index < self.todos.len()) else {
            return false;
        };
        self.todos.remove(index);
        self.selected = if self.todos.is_empty() {
            None
        } else {
            Some(index.min(self.todos.len() - 1))
        };
        true
    }
}

enum Event {
    Loaded(Vec<Todo>),
    Add(String),
    Select(i32),
    Toggle,
    Delete,
}

fn encode(todos: &[Todo]) -> String {
    todos
        .iter()
        .map(|todo| {
            let status = if todo.done { '1' } else { '0' };
            let text = todo
                .text
                .as_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            format!("{status}:{text}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode(saved: &str) -> Vec<Todo> {
    saved
        .lines()
        .filter_map(|line| {
            let (status, encoded) = line.split_once(':')?;
            let done = match status {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            if encoded.len() % 2 != 0 {
                return None;
            }
            let bytes = encoded
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| {
                    let hex = std::str::from_utf8(pair).ok()?;
                    u8::from_str_radix(hex, 16).ok()
                })
                .collect::<Option<Vec<_>>>()?;
            let text = String::from_utf8(bytes).ok()?;
            Some(Todo { text, done })
        })
        .collect()
}

struct TodoList {
    list: foxtk::List,
    refreshing: Rc<Cell<bool>>,
    initialized: Cell<bool>,
}

impl Component for TodoList {
    type Event = Event;
    type State = Model;

    fn handle(
        event: Self::Event,
        model: &mut Self::State,
        _sender: Sender<Self::Event>,
    ) -> ComponentOutcome {
        let changed = match event {
            Event::Loaded(todos) => {
                model.todos = todos;
                model.selected = None;
                true
            }
            Event::Add(text) => model.add(text),
            Event::Select(index) => {
                let selected = usize::try_from(index)
                    .ok()
                    .filter(|index| *index < model.todos.len());
                model.selected = selected;
                false
            }
            Event::Toggle => model.toggle_selected(),
            Event::Delete => model.delete_selected(),
        };
        if changed {
            ComponentOutcome::Changed
        } else {
            ComponentOutcome::Unchanged
        }
    }

    fn update(&self, model: &Self::State) {
        self.refreshing.set(true);
        self.list.clear_items();
        for todo in &model.todos {
            let marker = if todo.done { "[x]" } else { "[ ]" };
            self.list.append_item(&format!("{marker}  {}", todo.text));
        }
        if let Some(index) = model.selected {
            self.list.set_current_item(index as i32);
        }
        self.refreshing.set(false);

        if self.initialized.replace(true) {
            self.list
                .app()
                .write_string(SETTINGS_SECTION, SETTINGS_KEY, &encode(&model.todos));
        }
    }

    fn new(parent: &impl CompositeExt, sender: Sender<Self::Event>) -> Self {
        let app = parent.app();
        let saved = app.read_string(SETTINGS_SECTION, SETTINGS_KEY, "");
        let _ = sender.send(Event::Loaded(decode(&saved)));

        let root = foxtk::VerticalFrame::new(parent).with_layout(Layout::Fill);
        let input_row = foxtk::HorizontalFrame::new(&root).with_layout(Layout::FillX);
        let input = foxtk::TextField::new(&input_row);
        let input_for_add = input.alias();
        let list = foxtk::List::new(&root);
        let refreshing = Rc::new(Cell::new(false));

        foxtk::Button::new(&input_row, "Add").with_callback({
            let sender = sender.clone();
            move |_| {
                let text = input_for_add.text();
                if !text.trim().is_empty() {
                    let _ = sender.send(Event::Add(text));
                    input_for_add.set_text("");
                }
                false
            }
        });

        let list = list.with_callback({
            let sender = sender.clone();
            let refreshing = Rc::clone(&refreshing);
            move |list| {
                if !refreshing.get() {
                    let _ = sender.send(Event::Select(list.current_item()));
                }
                false
            }
        });

        let actions = foxtk::HorizontalFrame::new(&root).with_layout(Layout::FillX);
        foxtk::Button::new(&actions, "Toggle done").with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Toggle);
                false
            }
        });
        foxtk::Button::new(&actions, "Delete").with_callback(move |_| {
            let _ = sender.send(Event::Delete);
            false
        });

        Self {
            list,
            refreshing,
            initialized: Cell::new(false),
        }
    }
}

fn main() {
    TodoList::run("TodoPersistence", "FoxTK", "Todo list", 520, 360);
}
