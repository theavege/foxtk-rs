//! Pathfinder, the FOX file browser, as a [`Component`](foxtk::prelude::Component).
//!
//! The explorer uses FOX directory and file lists, with navigation, filtering,
//! view modes, bookmarks, and common file operations coordinated by a component.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use foxtk::prelude::*;

const FILTERS: [&str; 4] = [
    "All Files (*)",
    "Text Files (*.txt,*.md,*.rs,*.toml)",
    "Images (*.png,*.gif,*.jpg,*.jpeg,*.bmp)",
    "Source Files (*.c,*.cpp,*.h,*.hpp,*.rs)",
];

#[derive(Clone)]
enum Event {
    Restore(Saved),
    Navigate(String),
    Back,
    Forward,
    Up,
    Home,
    Work,
    Selected(String),
    SetPattern(String),
    SetView(FileListView),
    SetSort(FileListSort),
    ToggleReverse,
    ToggleHiddenFiles,
    ToggleHiddenDirectories,
    ToggleTree,
    Refresh,
    BookmarkCurrent,
    GoBookmark(usize),
    ClearBookmarks,
}

#[derive(Clone)]
struct Saved {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    directory: String,
    pattern: String,
    view: FileListView,
    sort: FileListSort,
    reverse: bool,
    hidden_files: bool,
    hidden_directories: bool,
    show_tree: bool,
    bookmarks: Vec<String>,
}

impl Saved {
    fn read(app: &foxtk::App) -> Self {
        Self {
            x: app.read_int("PathFinder", "x", 40),
            y: app.read_int("PathFinder", "y", 40),
            w: app.read_int("PathFinder", "w", 0),
            h: app.read_int("PathFinder", "h", 0),
            directory: app.read_string("PathFinder", "directory", ""),
            pattern: app.read_string("PathFinder", "pattern", FILTERS[0]),
            view: view_from_int(app.read_int("PathFinder", "view", 0)),
            sort: sort_from_int(app.read_int("PathFinder", "sort", 0)),
            reverse: app.read_int("PathFinder", "reverse", 0) != 0,
            hidden_files: app.read_int("PathFinder", "hidden_files", 0) != 0,
            hidden_directories: app.read_int("PathFinder", "hidden_directories", 0) != 0,
            show_tree: app.read_int("PathFinder", "show_tree", 1) != 0,
            bookmarks: app
                .read_string("PathFinder", "bookmarks", "")
                .lines()
                .filter(|path| !path.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }
}

#[derive(Clone)]
struct Live {
    directory: String,
}

struct Model {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    directory: String,
    history: Vec<String>,
    history_index: usize,
    selected: String,
    pattern: String,
    view: FileListView,
    sort: FileListSort,
    reverse: bool,
    hidden_files: bool,
    hidden_directories: bool,
    show_tree: bool,
    bookmarks: Vec<String>,
    status: String,
    refresh_seq: u32,
}

impl Default for Model {
    fn default() -> Self {
        let directory = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .display()
            .to_string();
        Self {
            x: 40,
            y: 40,
            w: 0,
            h: 0,
            directory: directory.clone(),
            history: vec![directory],
            history_index: 0,
            selected: String::new(),
            pattern: FILTERS[0].into(),
            view: FileListView::BigIcons,
            sort: FileListSort::Name,
            reverse: false,
            hidden_files: false,
            hidden_directories: false,
            show_tree: true,
            bookmarks: Vec::new(),
            status: String::new(),
            refresh_seq: 0,
        }
    }
}

impl Model {
    fn restore(&mut self, saved: Saved) {
        self.x = saved.x;
        self.y = saved.y;
        self.w = saved.w;
        self.h = saved.h;
        self.pattern = saved.pattern;
        self.view = saved.view;
        self.sort = saved.sort;
        self.reverse = saved.reverse;
        self.hidden_files = saved.hidden_files;
        self.hidden_directories = saved.hidden_directories;
        self.show_tree = saved.show_tree;
        self.bookmarks = saved.bookmarks;
        self.navigate(&saved.directory, true);
    }

    fn navigate(&mut self, path: &str, record: bool) {
        let candidate = Path::new(path);
        let candidate = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            Path::new(&self.directory).join(candidate)
        };
        let Ok(path) = std::fs::canonicalize(&candidate) else {
            self.status = format!("Cannot open directory: {}", candidate.display());
            return;
        };
        if !path.is_dir() {
            self.status = format!("Not a directory: {}", path.display());
            return;
        }
        let path = path.display().to_string();
        self.selected.clear();
        self.status.clear();
        if record && self.directory != path {
            self.history.truncate(self.history_index + 1);
            self.history.push(path.clone());
            if self.history.len() > 100 {
                self.history.remove(0);
            }
            self.history_index = self.history.len() - 1;
        }
        self.directory = path;
        self.refresh_seq = self.refresh_seq.wrapping_add(1);
    }

    fn back(&mut self) {
        if self.history_index > 0 {
            self.history_index -= 1;
            let path = self.history[self.history_index].clone();
            self.navigate(&path, false);
        }
    }

    fn forward(&mut self) {
        if self.history_index + 1 < self.history.len() {
            self.history_index += 1;
            let path = self.history[self.history_index].clone();
            self.navigate(&path, false);
        }
    }

    fn up(&mut self) {
        if let Some(parent) = Path::new(&self.directory).parent() {
            self.navigate(&parent.display().to_string(), true);
        }
    }

    fn add_bookmark(&mut self) {
        self.bookmarks.retain(|path| path != &self.directory);
        self.bookmarks.insert(0, self.directory.clone());
        self.bookmarks.truncate(10);
    }

    fn save(&self, app: &foxtk::App, geometry: (i32, i32, i32, i32)) {
        app.write_int("PathFinder", "x", geometry.0);
        app.write_int("PathFinder", "y", geometry.1);
        app.write_int("PathFinder", "w", geometry.2);
        app.write_int("PathFinder", "h", geometry.3);
        app.write_string("PathFinder", "directory", &self.directory);
        app.write_string("PathFinder", "pattern", &self.pattern);
        app.write_int("PathFinder", "view", self.view as i32);
        app.write_int("PathFinder", "sort", self.sort as i32);
        app.write_int("PathFinder", "reverse", i32::from(self.reverse));
        app.write_int("PathFinder", "hidden_files", i32::from(self.hidden_files));
        app.write_int(
            "PathFinder",
            "hidden_directories",
            i32::from(self.hidden_directories),
        );
        app.write_int("PathFinder", "show_tree", i32::from(self.show_tree));
        app.write_string("PathFinder", "bookmarks", &self.bookmarks.join("\n"));
    }
}

struct Pathfinder {
    left: foxtk::VerticalFrame,
    dirlist: foxtk::DirList,
    filelist: foxtk::FileList,
    address: foxtk::TextField,
    pattern: foxtk::ComboBox,
    status: foxtk::StatusBar,
    files_label: foxtk::Label,
    bookmark_menu: foxtk::MenuPane,
    go_menu: foxtk::MenuPane,
    bookmark_commands: RefCell<Vec<foxtk::MenuCommand>>,
    go_bookmark_commands: RefCell<Vec<foxtk::MenuCommand>>,
    sender: Sender<Event>,
    live: Rc<RefCell<Live>>,
    applying: Rc<Cell<bool>>,
    seen_directory: RefCell<String>,
    seen_pattern: RefCell<String>,
    seen_view: Cell<Option<FileListView>>,
    seen_sort: Cell<Option<(FileListSort, bool)>>,
    seen_hidden_files: Cell<bool>,
    seen_hidden_directories: Cell<bool>,
    seen_show_tree: Cell<bool>,
    seen_refresh: Cell<u32>,
    placed: Cell<bool>,
}

impl Component for Pathfinder {
    type Event = Event;
    type State = Model;

    fn handle(
        event: Self::Event,
        model: &mut Self::State,
        _: Sender<Self::Event>,
    ) -> ComponentOutcome {
        match event {
            Event::Restore(saved) => model.restore(saved),
            Event::Navigate(path) => model.navigate(&path, true),
            Event::Back => model.back(),
            Event::Forward => model.forward(),
            Event::Up => model.up(),
            Event::Home => {
                if let Some(home) = home_directory() {
                    model.navigate(&home, true);
                }
            }
            Event::Work => {
                if let Ok(work) = std::env::current_dir() {
                    model.navigate(&work.display().to_string(), true);
                }
            }
            Event::Selected(path) => model.selected = path,
            Event::SetPattern(pattern) => model.pattern = pattern,
            Event::SetView(view) => model.view = view,
            Event::SetSort(sort) => model.sort = sort,
            Event::ToggleReverse => model.reverse = !model.reverse,
            Event::ToggleHiddenFiles => model.hidden_files = !model.hidden_files,
            Event::ToggleHiddenDirectories => model.hidden_directories = !model.hidden_directories,
            Event::ToggleTree => model.show_tree = !model.show_tree,
            Event::Refresh => {
                model.selected.clear();
                model.refresh_seq = model.refresh_seq.wrapping_add(1);
            }
            Event::BookmarkCurrent => model.add_bookmark(),
            Event::GoBookmark(index) => {
                if let Some(path) = model.bookmarks.get(index).cloned() {
                    model.navigate(&path, true);
                }
            }
            Event::ClearBookmarks => model.bookmarks.clear(),
        }
        ComponentOutcome::Changed
    }

    fn update(&self, model: &Self::State) {
        if self.seen_directory.borrow().as_str() != model.directory {
            self.applying.set(true);
            self.address.set_text(&model.directory);
            self.dirlist.set_directory(&model.directory);
            self.filelist.set_directory(&model.directory);
            self.files_label
                .set_text(&format!("Files in: {}", model.directory));
            self.seen_directory.replace(model.directory.clone());
            self.applying.set(false);
        }
        if self.seen_pattern.borrow().as_str() != model.pattern {
            self.dirlist.set_pattern_text(&model.pattern);
            self.filelist.set_pattern_text(&model.pattern);
            if let Some(index) = FILTERS.iter().position(|pattern| *pattern == model.pattern) {
                self.applying.set(true);
                self.pattern.set_current_item(index as i32);
                self.applying.set(false);
            }
            self.seen_pattern.replace(model.pattern.clone());
        }
        if self.seen_view.get() != Some(model.view) {
            self.filelist.set_view(model.view);
            self.seen_view.set(Some(model.view));
        }
        if self.seen_sort.get() != Some((model.sort, model.reverse)) {
            self.filelist.set_sort(model.sort, model.reverse);
            self.seen_sort.set(Some((model.sort, model.reverse)));
        }
        if self.seen_hidden_files.get() != model.hidden_files {
            self.filelist.toggle_hidden();
            self.seen_hidden_files.set(model.hidden_files);
        }
        if self.seen_hidden_directories.get() != model.hidden_directories {
            self.dirlist.toggle_hidden();
            self.seen_hidden_directories.set(model.hidden_directories);
        }
        if self.seen_show_tree.get() != model.show_tree {
            self.left.set_shown(model.show_tree);
            self.seen_show_tree.set(model.show_tree);
        }
        if self.seen_refresh.get() != model.refresh_seq {
            self.filelist.refresh();
            self.seen_refresh.set(model.refresh_seq);
        }
        let status_text = if model.status.is_empty() {
            if model.selected.is_empty() {
                format!("{}   {} items", model.directory, self.filelist.num_items())
            } else {
                model.selected.clone()
            }
        } else {
            model.status.clone()
        };
        self.status.set_text(&status_text);
        sync_bookmark_commands(
            &self.bookmark_menu,
            &self.bookmark_commands,
            &model.bookmarks,
            &self.sender,
        );
        sync_bookmark_commands(
            &self.go_menu,
            &self.go_bookmark_commands,
            &model.bookmarks,
            &self.sender,
        );
        *self.live.borrow_mut() = Live {
            directory: model.directory.clone(),
        };
        self.place(model);
        self.persist(model);
    }

    fn new(parent: &impl CompositeExt, sender: Sender<Self::Event>) -> Self {
        let app = parent.app();
        let big = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/foxbig.gif"));
        let mini = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/foxmini.gif"));
        let up_icon = foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/dirup.bmp"));
        let home_icon = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/home.gif"));
        let back_icon = foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/goback.bmp"));
        let forward_icon =
            foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/goforw.bmp"));
        let work_icon = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/work.gif"));
        let set_book_icon =
            foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/setbook.gif"));
        let clear_book_icon =
            foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/clrbook.gif"));
        let copy_icon = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/copyit.gif"));
        let move_icon = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/moveit.gif"));
        let link_icon = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/linkit.gif"));
        let rename_icon =
            foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/renameit.gif"));
        let delete_icon =
            foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/deleteit.bmp"));
        let props_icon =
            foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/properties.bmp"));
        let close_panel_icon =
            foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/closepanel.gif"));
        let details_icon =
            foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/details.bmp"));
        let small_icon =
            foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/smallicons.bmp"));
        let big_icon = foxtk::Icon::from_bmp(&app, include_bytes!("icons/pathfinder/bigicons.bmp"));
        let location_icon =
            foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/iconpath.gif"));
        let enter_icon = foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/enter.gif"));
        let quit_icon =
            foxtk::Icon::from_gif(&app, include_bytes!("icons/pathfinder/quit_gif.gif"));
        parent.set_window_icon(&big);
        parent.set_window_mini_icon(&mini);

        let live = Rc::new(RefCell::new(Live {
            directory: std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .display()
                .to_string(),
        }));
        let applying = Rc::new(Cell::new(false));
        let root = foxtk::VerticalFrame::new(parent)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::None)
            .with_pad(0)
            .with_spacing(0);

        let menubar = foxtk::MenuBar::new(&root)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::Raised);
        let file_menu = foxtk::MenuPane::new(&root);
        let edit_menu = foxtk::MenuPane::new(&root);
        let go_menu = foxtk::MenuPane::new(&root);
        let arrange_menu = foxtk::MenuPane::new(&root);
        let sort_menu = foxtk::MenuPane::new(&root);
        let options_menu = foxtk::MenuPane::new(&root);
        let view_menu = foxtk::MenuPane::new(&root);
        let help_menu = foxtk::MenuPane::new(&root);
        foxtk::MenuTitle::new(&menubar, "&File", &file_menu);
        foxtk::MenuTitle::new(&menubar, "&Edit", &edit_menu);
        foxtk::MenuTitle::new(&menubar, "&Go", &go_menu);
        foxtk::MenuTitle::new(&menubar, "&Arrange", &arrange_menu);
        foxtk::MenuTitle::new(&menubar, "&Sort", &sort_menu);
        foxtk::MenuTitle::new(&menubar, "&Options", &options_menu);
        foxtk::MenuTitle::new(&menubar, "&View", &view_menu);
        foxtk::MenuTitle::new(&menubar, "&Help", &help_menu).with_layout(Layout::Right);

        let toolbar = foxtk::ToolBar::new(&root)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::Raised)
            .with_pad(2)
            .with_spacing(2);
        let locationbar = foxtk::ToolBar::new(&root)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::Raised)
            .with_pad(2)
            .with_spacing(2);

        let splitter = foxtk::Splitter::new(&root)
            .with_layout(Layout::Fill)
            .with_style(SplitterStyle::Vertical);
        let left = foxtk::VerticalFrame::new(&splitter)
            .with_width(180)
            .with_layout(Layout::FixWidth | Layout::FillY)
            .with_frame(FrameStyle::Sunken)
            .with_pad(0)
            .with_spacing(0);
        let right = foxtk::VerticalFrame::new(&splitter)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::Sunken)
            .with_pad(0)
            .with_spacing(0);

        let folders_header = foxtk::HorizontalFrame::new(&left)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::Raised)
            .with_pad(2)
            .with_spacing(0);
        foxtk::Label::new(&folders_header, "Folders").with_layout(Layout::FillX | Layout::Left);
        let close_tree = foxtk::Button::new(&folders_header, "")
            .with_icon(&close_panel_icon)
            .with_layout(Layout::Right | Layout::CenterY);
        close_tree.set_text("");
        close_tree.set_tip_text("Hide folder tree");
        let dirlist = foxtk::DirList::new(&left).with_layout(Layout::Fill);

        let files_header = foxtk::HorizontalFrame::new(&right)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::Raised)
            .with_pad(2)
            .with_spacing(0);
        let files_label =
            foxtk::Label::new(&files_header, "Files in:").with_layout(Layout::FillX | Layout::Left);
        let filelist = foxtk::FileList::new(&right).with_layout(Layout::Fill);

        foxtk::Label::new(&locationbar, "&Location:").with_layout(Layout::CenterY);
        let clear_address = foxtk::Button::new(&locationbar, "")
            .with_icon(&location_icon)
            .with_layout(Layout::CenterY);
        clear_address.set_text("");
        clear_address.set_tip_text("Clear location bar");
        let address = foxtk::TextField::new(&locationbar)
            .with_num_columns(10)
            .with_layout(Layout::FillX | Layout::CenterY);
        let go_button = foxtk::Button::new(&locationbar, "")
            .with_icon(&enter_icon)
            .with_layout(Layout::CenterY);
        go_button.set_text("");
        go_button.set_tip_text("Go to location");

        let status = foxtk::StatusBar::new(&root)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::Raised);
        foxtk::Label::new(&status, "Pattern:").with_layout(Layout::Right | Layout::CenterY);
        let pattern = foxtk::ComboBox::new(&status, 25)
            .with_width(200)
            .with_layout(Layout::Right | Layout::CenterY | Layout::FixWidth);
        pattern.set_num_visible(4);
        for filter in FILTERS {
            pattern.append_item(filter);
        }
        pattern.set_current_item(0);
        let about_button = foxtk::Button::new(&status, "")
            .with_icon(&mini)
            .with_layout(Layout::Right);
        about_button.set_text("");
        about_button.set_tip_text("About PathFinder");
        about_button.with_callback(|window| {
            window.message(
                MessageBox::Ok,
                "PathFinder File Browser\n\nFOX file browser example built with foxtk Component.",
                Message::Information,
            );
            false
        });

        let bookmark_menu = foxtk::MenuPane::new(&root);
        foxtk::MenuSeparator::new(&bookmark_menu);
        menu_action(
            &bookmark_menu,
            "Bookmark current directory",
            Some(&set_book_icon),
            {
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::BookmarkCurrent);
                    false
                }
            },
        );
        menu_action(&bookmark_menu, "Clear bookmarks", Some(&clear_book_icon), {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ClearBookmarks);
                false
            }
        });
        tool(&toolbar, &up_icon, "Up", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Up);
                false
            }
        });
        tool(&toolbar, &home_icon, "Home", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Home);
                false
            }
        });
        tool(&toolbar, &work_icon, "Work", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Work);
                false
            }
        });
        foxtk::MenuButton::new(&toolbar, "Bookmarks", &bookmark_menu)
            .with_icon(&set_book_icon)
            .with_layout(Layout::Normal);
        tool(&toolbar, &back_icon, "Back", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Back);
                false
            }
        });
        tool(&toolbar, &forward_icon, "Forward", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Forward);
                false
            }
        });
        foxtk::VerticalSeparator::new(&toolbar);
        tool(&toolbar, &copy_icon, "Copy", {
            let filelist = share_filelist(&filelist);
            let sender = sender.clone();
            move |window| {
                copy_selected(&window, &filelist, &sender);
                false
            }
        });
        tool(&toolbar, &move_icon, "Move", {
            let filelist = share_filelist(&filelist);
            let sender = sender.clone();
            move |window| {
                move_selected(&window, &filelist, &sender);
                false
            }
        });
        tool(&toolbar, &link_icon, "Link", {
            let filelist = share_filelist(&filelist);
            let sender = sender.clone();
            move |window| {
                link_selected(&window, &filelist, &sender);
                false
            }
        });
        tool(&toolbar, &rename_icon, "Rename", {
            let filelist = share_filelist(&filelist);
            let sender = sender.clone();
            move |window| {
                rename_selected(&window, &filelist, &sender);
                false
            }
        });
        foxtk::VerticalSeparator::new(&toolbar);
        tool(&toolbar, &props_icon, "Properties", {
            let filelist = share_filelist(&filelist);
            move |button| {
                show_properties(&button, &filelist);
                false
            }
        });
        foxtk::VerticalSeparator::new(&toolbar);
        tool(&toolbar, &big_icon, "Big icons", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::SetView(FileListView::BigIcons));
                false
            }
        });
        tool(&toolbar, &small_icon, "Small icons", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::SetView(FileListView::SmallIcons));
                false
            }
        });
        tool(&toolbar, &details_icon, "Details", {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::SetView(FileListView::Details));
                false
            }
        });
        foxtk::VerticalSeparator::new(&toolbar);
        tool(&toolbar, &delete_icon, "Delete", {
            let sender = sender.clone();
            let filelist = share_filelist(&filelist);
            move |window| {
                delete_selected(&window, &filelist, &sender);
                false
            }
        });

        foxtk::Label::new(&locationbar, "")
            .with_layout(Layout::FixWidth)
            .with_width(4);
        let _ = quit_icon;

        let filelist_for_open = share_filelist(&filelist);
        menu_action(&file_menu, "&Open", None, {
            let sender = sender.clone();
            let filelist = share_filelist(&filelist_for_open);
            move |window| {
                open_selected(&window, &filelist, &sender);
                false
            }
        });
        menu_action(&file_menu, "Re&load", None, {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::Refresh);
                false
            }
        });
        foxtk::MenuSeparator::new(&file_menu);
        menu_action(&file_menu, "&New Directory...", None, {
            let sender = sender.clone();
            let filelist = share_filelist(&filelist);
            move |window| {
                new_directory(&window, &filelist, &sender);
                false
            }
        });
        menu_action(&file_menu, "&Rename...", Some(&rename_icon), {
            let sender = sender.clone();
            let filelist = share_filelist(&filelist);
            move |window| {
                rename_selected(&window, &filelist, &sender);
                false
            }
        });
        menu_action(&file_menu, "&Delete", Some(&delete_icon), {
            let sender = sender.clone();
            let filelist = share_filelist(&filelist);
            move |window| {
                delete_selected(&window, &filelist, &sender);
                false
            }
        });
        foxtk::MenuSeparator::new(&file_menu);
        menu_action(&file_menu, "&Quit", Some(&quit_icon), |window| {
            save_geometry(&window);
            window.close_shell();
            false
        });

        filelist_action(
            &edit_menu,
            "Select &All",
            &filelist,
            foxtk::FileList::select_all,
        );
        filelist_action(
            &edit_menu,
            "&Deselect All",
            &filelist,
            foxtk::FileList::deselect_all,
        );
        filelist_action(
            &edit_menu,
            "&Invert Selection",
            &filelist,
            foxtk::FileList::invert_selection,
        );

        for (title, event, icon) in [
            ("&Up", Event::Up, Some(&up_icon)),
            ("&Back", Event::Back, Some(&back_icon)),
            ("&Forward", Event::Forward, Some(&forward_icon)),
            ("&Home", Event::Home, Some(&home_icon)),
            ("&Work", Event::Work, Some(&work_icon)),
        ] {
            menu_action(&go_menu, title, icon, {
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(event.clone());
                    false
                }
            });
        }
        menu_action(&go_menu, "&Goto Directory...", None, {
            let sender = sender.clone();
            let live = live.clone();
            move |window| {
                let dialog = foxtk::DirDialog::new(&window, "Goto Directory");
                dialog.set_directory(&live.borrow().directory);
                dialog.show_files(false);
                if dialog.execute() != 0 {
                    let _ = sender.send(Event::Navigate(dialog.directory()));
                }
                false
            }
        });
        foxtk::MenuSeparator::new(&go_menu);
        menu_action(
            &go_menu,
            "Bookmark current directory",
            Some(&set_book_icon),
            {
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::BookmarkCurrent);
                    false
                }
            },
        );
        menu_action(&go_menu, "Clear bookmarks", Some(&clear_book_icon), {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ClearBookmarks);
                false
            }
        });
        menu_action(&arrange_menu, "&Details", Some(&details_icon), {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::SetView(FileListView::Details));
                false
            }
        });
        menu_action(&arrange_menu, "&Small Icons", Some(&small_icon), {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::SetView(FileListView::SmallIcons));
                false
            }
        });
        menu_action(&arrange_menu, "&Big Icons", Some(&big_icon), {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::SetView(FileListView::BigIcons));
                false
            }
        });
        for (title, sort) in [
            ("&Name", FileListSort::Name),
            ("&Type", FileListSort::Type),
            ("&Size", FileListSort::Size),
            ("T&ime", FileListSort::Time),
            ("&User", FileListSort::User),
            ("&Group", FileListSort::Group),
        ] {
            menu_action(&sort_menu, title, None, {
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::SetSort(sort));
                    false
                }
            });
        }
        file_command(&sort_menu, "&Reverse", None, {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleReverse);
                false
            }
        });
        menu_action(&view_menu, "Hidden &Directories", None, {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleHiddenDirectories);
                false
            }
        });
        menu_action(&view_menu, "Hidden &Files", None, {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleHiddenFiles);
                false
            }
        });
        menu_action(&view_menu, "&Tree list", None, {
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleTree);
                false
            }
        });
        menu_action(&options_menu, "&Save Settings", None, |window| {
            save_geometry(&window);
            false
        });
        menu_action(&help_menu, "&About Pathfinder...", None, |window| {
            window.message(
                MessageBox::Ok,
                "PathFinder File Browser\n\nFOX file browser example built with foxtk Component.",
                Message::Information,
            );
            false
        });

        let address = address.with_selector(Selector::COMMAND).with_callback({
            let sender = sender.clone();
            let applying = applying.clone();
            move |field| {
                if !applying.get() {
                    let _ = sender.send(Event::Navigate(field.text()));
                }
                false
            }
        });
        close_tree.with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(Event::ToggleTree);
                false
            }
        });
        go_button.with_callback({
            let sender = sender.clone();
            let address = share_textfield(&address);
            move |_| {
                let _ = sender.send(Event::Navigate(address.text()));
                false
            }
        });
        clear_address.with_callback({
            let address = share_textfield(&address);
            move |_| {
                address.set_text("");
                false
            }
        });
        let pattern = pattern.with_selector(Selector::COMMAND).with_callback({
            let sender = sender.clone();
            let applying = applying.clone();
            move |combo| {
                let index = combo.current_item();
                if !applying.get() && index >= 0 {
                    let _ = sender.send(Event::SetPattern(combo.item_text(index)));
                }
                false
            }
        });
        let dirlist = dirlist.with_selector(Selector::COMMAND).with_callback({
            let sender = sender.clone();
            let applying = applying.clone();
            move |dirs| {
                if !applying.get() {
                    let path = dirs.current_path();
                    if !path.is_empty() {
                        let _ = sender.send(Event::Navigate(path));
                    }
                }
                false
            }
        });
        let filelist = filelist.with_selector(Selector::CHANGED).with_callback({
            let sender = sender.clone();
            let applying = applying.clone();
            move |files| {
                if !applying.get() {
                    let _ = sender.send(Event::Selected(files.current_file()));
                }
                false
            }
        });

        parent.on_close_if(|window| {
            save_geometry(&window);
            false
        });
        let _ = sender.send(Event::Restore(Saved::read(&parent.app())));
        Self {
            left,
            dirlist,
            filelist,
            address,
            pattern,
            status,
            files_label,
            bookmark_menu,
            go_menu,
            bookmark_commands: RefCell::new(Vec::new()),
            go_bookmark_commands: RefCell::new(Vec::new()),
            sender,
            live,
            applying,
            seen_directory: RefCell::new(String::new()),
            seen_pattern: RefCell::new(String::new()),
            seen_view: Cell::new(None),
            seen_sort: Cell::new(None),
            seen_hidden_files: Cell::new(false),
            seen_hidden_directories: Cell::new(false),
            seen_show_tree: Cell::new(true),
            seen_refresh: Cell::new(0),
            placed: Cell::new(false),
        }
    }
}

impl Pathfinder {
    fn place(&self, model: &Model) {
        if self.placed.replace(true) {
            return;
        }
        self.filelist
            .place_shell(model.x, model.y, model.w, model.h);
    }

    fn persist(&self, model: &Model) {
        let app = self.filelist.app();
        model.save(&app, self.filelist.shell_geometry());
    }
}

fn view_from_int(value: i32) -> FileListView {
    match value {
        1 => FileListView::SmallIcons,
        2 => FileListView::Details,
        _ => FileListView::BigIcons,
    }
}

fn sort_from_int(value: i32) -> FileListSort {
    match value {
        1 => FileListSort::Type,
        2 => FileListSort::Size,
        3 => FileListSort::Time,
        4 => FileListSort::User,
        5 => FileListSort::Group,
        _ => FileListSort::Name,
    }
}

fn home_directory() -> Option<String> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|path| PathBuf::from(path).display().to_string())
}

fn menu_action(
    pane: &impl CompositeExt,
    title: &str,
    icon: Option<&foxtk::Icon>,
    callback: impl FnMut(foxtk::MenuCommand) -> bool + 'static,
) {
    let command = foxtk::MenuCommand::new(pane, title);
    if let Some(icon) = icon {
        command.set_icon(icon);
    }
    command.with_callback(callback);
}

fn sync_bookmark_commands(
    pane: &foxtk::MenuPane,
    commands: &RefCell<Vec<foxtk::MenuCommand>>,
    bookmarks: &[String],
    sender: &Sender<Event>,
) {
    let mut commands = commands.borrow_mut();
    while commands.len() < bookmarks.len() {
        let index = commands.len();
        let sender = sender.clone();
        let command = foxtk::MenuCommand::new(pane, &bookmarks[index]).with_callback(move |_| {
            let _ = sender.send(Event::GoBookmark(index));
            false
        });
        commands.push(command);
    }
    for (index, command) in commands.iter().enumerate() {
        command.set_text(bookmarks.get(index).map(String::as_str).unwrap_or(" "));
    }
}

fn file_command(
    pane: &impl CompositeExt,
    title: &str,
    icon: Option<&foxtk::Icon>,
    callback: impl FnMut(foxtk::MenuCommand) -> bool + 'static,
) {
    menu_action(pane, title, icon, callback);
}

fn filelist_action(
    pane: &impl CompositeExt,
    title: &str,
    filelist: &foxtk::FileList,
    action: fn(&foxtk::FileList),
) {
    let filelist = share_filelist(filelist);
    menu_action(pane, title, None, move |_| {
        action(&filelist);
        false
    });
}

fn tool(
    parent: &impl CompositeExt,
    icon: &foxtk::Icon,
    tip: &str,
    callback: impl FnMut(foxtk::Button) -> bool + 'static,
) {
    let button = foxtk::Button::new(parent, "")
        .with_icon(icon)
        .with_layout(Layout::Normal);
    button.set_text("");
    button.set_tip_text(tip);
    button.with_callback(callback);
}

fn share_filelist(filelist: &foxtk::FileList) -> foxtk::FileList {
    unsafe { foxtk::FileList::from_raw(filelist.as_raw()) }
}

fn share_textfield(field: &foxtk::TextField) -> foxtk::TextField {
    unsafe { foxtk::TextField::from_raw(field.as_raw()) }
}

fn share_dialog(dialog: &foxtk::DialogBox) -> foxtk::DialogBox {
    unsafe { foxtk::DialogBox::from_raw(dialog.as_raw()) }
}

fn save_geometry(window: &impl WindowExt) {
    let app = window.app();
    let (x, y, width, height) = window.shell_geometry();
    if width > 0 && height > 0 {
        app.write_int("PathFinder", "x", x);
        app.write_int("PathFinder", "y", y);
        app.write_int("PathFinder", "w", width);
        app.write_int("PathFinder", "h", height);
    }
}

fn ask_text(owner: &impl WindowExt, title: &str, prompt: &str, initial: &str) -> Option<String> {
    let dialog = foxtk::DialogBox::new(owner, title);
    let body = foxtk::VerticalFrame::new(&dialog)
        .with_layout(Layout::Fill)
        .with_pad(12)
        .with_spacing(8);
    foxtk::Label::new(&body, prompt).with_layout(Layout::FillX);
    let field = foxtk::TextField::new(&body).with_num_columns(38);
    field.set_text(initial);
    let field = field.with_selector(Selector::COMMAND).with_callback({
        let dialog = share_dialog(&dialog);
        move |_| {
            dialog.accept();
            false
        }
    });
    let buttons = foxtk::HorizontalFrame::new(&body)
        .with_layout(Layout::FillX)
        .with_uniform_width();
    let ok = foxtk::Button::new(&buttons, "&OK");
    ok.with_callback({
        let dialog = share_dialog(&dialog);
        move |_| {
            dialog.accept();
            false
        }
    });
    let cancel = foxtk::Button::new(&buttons, "&Cancel");
    cancel.with_callback({
        let dialog = share_dialog(&dialog);
        move |_| {
            dialog.hide();
            false
        }
    });
    let (x, y, _, _) = owner.shell_geometry();
    dialog.position(x + 40, y + 40, 440, 130);
    if dialog.execute() {
        Some(field.text())
    } else {
        None
    }
}

fn selected_path(filelist: &foxtk::FileList) -> Option<PathBuf> {
    let current = filelist.current_file();
    (!current.is_empty()).then(|| PathBuf::from(current))
}

fn open_selected(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let Some(path) = selected_path(filelist) else {
        return;
    };
    if path.is_dir() {
        let _ = sender.send(Event::Navigate(path.display().to_string()));
    } else if let Err(error) = open_default(&path) {
        window.message(
            MessageBox::Ok,
            &format!("Could not open {}: {error}", path.display()),
            Message::Error,
        );
    }
}

#[cfg(target_os = "windows")]
fn open_default(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(target_os = "macos")]
fn open_default(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_default(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
}

fn new_directory(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let initial = Path::new(&filelist.directory()).join("DirectoryName");
    let Some(name) = ask_text(
        window,
        "Create New Directory",
        &format!("Create new directory in {}:", filelist.directory()),
        &initial.display().to_string(),
    ) else {
        return;
    };
    let target = PathBuf::from(name);
    let target = if target.is_absolute() {
        target
    } else {
        Path::new(&filelist.directory()).join(target)
    };
    match std::fs::create_dir(&target) {
        Ok(()) => {
            let _ = sender.send(Event::Refresh);
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not create {}: {error}", target.display()),
                Message::Error,
            );
        }
    }
}

fn rename_selected(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let Some(source) = selected_path(filelist) else {
        return;
    };
    let name = source.file_name().unwrap_or_default().to_string_lossy();
    let Some(new_name) = ask_text(window, "Rename File", "New name:", &name) else {
        return;
    };
    let Some(parent) = source.parent() else {
        return;
    };
    let target = parent.join(new_name);
    if target.exists() {
        window.message(
            MessageBox::Ok,
            "That name already exists.",
            Message::Warning,
        );
        return;
    }
    match std::fs::rename(&source, &target) {
        Ok(()) => {
            let _ = sender.send(Event::Refresh);
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not rename {}: {error}", source.display()),
                Message::Error,
            );
        }
    }
}

fn copy_selected(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let Some(source) = selected_path(filelist) else {
        return;
    };
    let Some(parent) = source.parent() else {
        return;
    };
    let default = parent.join(format!(
        "CopyOf{}",
        source.file_name().unwrap_or_default().to_string_lossy()
    ));
    let Some(target) = ask_text(
        window,
        "Copy File",
        "Copy to:",
        &default.display().to_string(),
    ) else {
        return;
    };
    let target = PathBuf::from(target);
    let target = if target.is_absolute() {
        target
    } else {
        parent.join(target)
    };
    match copy_path(&source, &target) {
        Ok(()) => {
            let _ = sender.send(Event::Refresh);
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not copy {}: {error}", source.display()),
                Message::Error,
            );
        }
    }
}

fn copy_path(source: &Path, target: &Path) -> std::io::Result<()> {
    if source.is_dir() {
        std::fs::create_dir(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_path(&entry.path(), &target.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(source, target).map(|_| ())
    }
}

fn move_selected(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let Some(source) = selected_path(filelist) else {
        return;
    };
    let default = source.display().to_string();
    let Some(target) = ask_text(window, "Move File", "Move to:", &default) else {
        return;
    };
    let target = PathBuf::from(target);
    let target = if target.is_absolute() {
        target
    } else {
        Path::new(&filelist.directory()).join(target)
    };
    match std::fs::rename(&source, &target) {
        Ok(()) => {
            let _ = sender.send(Event::Refresh);
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not move {}: {error}", source.display()),
                Message::Error,
            );
        }
    }
}

fn link_selected(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let Some(source) = selected_path(filelist) else {
        return;
    };
    let Some(parent) = source.parent() else {
        return;
    };
    let default = parent.join(format!(
        "LinkTo{}",
        source.file_name().unwrap_or_default().to_string_lossy()
    ));
    let Some(target) = ask_text(
        window,
        "Link File",
        "Create link at:",
        &default.display().to_string(),
    ) else {
        return;
    };
    let target = PathBuf::from(target);
    let target = if target.is_absolute() {
        target
    } else {
        parent.join(target)
    };
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(&source, &target);
    #[cfg(windows)]
    let result = if source.is_dir() {
        std::os::windows::fs::symlink_dir(&source, &target)
    } else {
        std::os::windows::fs::symlink_file(&source, &target)
    };
    match result {
        Ok(()) => {
            let _ = sender.send(Event::Refresh);
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not create link {}: {error}", target.display()),
                Message::Error,
            );
        }
    }
}

fn delete_selected(window: &impl WindowExt, filelist: &foxtk::FileList, sender: &Sender<Event>) {
    let Some(path) = selected_path(filelist) else {
        return;
    };
    let answer = window.message(
        MessageBox::YesNo,
        &format!("Delete {}?", path.display()),
        Message::Question,
    );
    if answer != 1 {
        return;
    }
    let result = if path.is_dir() {
        std::fs::remove_dir_all(&path)
    } else {
        std::fs::remove_file(&path)
    };
    match result {
        Ok(()) => {
            let _ = sender.send(Event::Refresh);
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not delete {}: {error}", path.display()),
                Message::Error,
            );
        }
    }
}

fn show_properties(window: &impl WindowExt, filelist: &foxtk::FileList) {
    let Some(path) = selected_path(filelist) else {
        return;
    };
    match std::fs::metadata(&path) {
        Ok(metadata) => {
            window.message(
                MessageBox::Ok,
                &format!(
                    "{}\n\nSize: {} bytes\nDirectory: {}\nRead only: {}",
                    path.display(),
                    metadata.len(),
                    metadata.is_dir(),
                    metadata.permissions().readonly(),
                ),
                Message::Information,
            );
        }
        Err(error) => {
            window.message(
                MessageBox::Ok,
                &format!("Could not read properties: {error}"),
                Message::Error,
            );
        }
    }
}

fn main() {
    Pathfinder::run("PathFinder", "FOX", "PathFinder", 800, 600);
}
