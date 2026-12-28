# FoxTK-rs

![platform](https://img.shields.io/badge/platform-Linux-blue.svg) ![platform](https://img.shields.io/badge/platform-Windows-blue.svg)

![FOX-toolkit](http://www.fox-toolkit.org/art/foxlogo_small.jpg)

Rust bindings for the [fox-toolkit](http://www.fox-toolkit.org).

## What is [FOX](http://www.fox-toolkit.org)?

FOX is a C++ based Toolkit for developing Graphical User Interfaces easily and effectively. It offers a wide, and growing, collection of Controls, and provides state of the art facilities such as drag and drop, selection, as well as OpenGL widgets for 3D graphical manipulation. FOX also implements icons, images, and user-convenience features such as status line help, and tooltips. Tooltips may even be used for 3D objects!

Considerable importance has been placed on making FOX one of the fastest toolkits around, and to minimize memory use:- FOX uses a number of techniques to speed up drawing and spatial layout of the GUI. Memory is conserved by allowing programmers to create and destroy GUI elements on the fly.

## Why FOX?

If you're choosing a GUI toolkit for a Rust project, here's what sets FOX apart:

**Speed and low memory usage**
FOX was designed from the ground up to be fast. It uses efficient drawing techniques
and spatial layout algorithms, and lets you create and destroy GUI elements on the
fly to keep memory usage minimal. This makes it a strong choice for tools and
utilities where responsiveness matters.

**Minimal dependencies**
Unlike GTK (which requires a full GObject/GLib runtime) or Qt (which requires
a large SDK), FOX is largely self-contained. FOX 1.6, the version this crate
builds, uses X11 on Linux and the Win32 API on Windows. No separate GUI
runtime is distributed with the application.

**Truly cross-platform**
FOX itself runs on Linux, FreeBSD, and Windows from one C++ codebase. This
crate's supported builds are Linux and Windows. macOS is experimental.

**Built-in OpenGL support**
FOX includes OpenGL widget support out of the box, making it a natural fit for
scientific visualisation, 3D tools, and games — without needing a separate
integration layer.

**Mature and stable**
FOX has been in active development since the late 1990s. It is used in serious
production software like [SUMO](https://github.com/eclipse-sumo/sumo) (a
large-scale traffic simulator used by researchers worldwide) and
[XFE](https://github.com/roland65/xfe) (a popular lightweight file manager).
You can rely on it.

**LGPL license**
FOX is licensed under the LGPL, which means you can use it in both open-source
and commercial applications without being required to open-source your own code.

## Building

The workspace supports Linux and Windows. macOS is being validated in CI and
is not yet a supported platform. GUI examples need a display server to run.
Both crates are version `0.0.9`. [crates.io](https://crates.io/crates/foxtk)
still has `0.0.3`, so `cargo add foxtk` does not install this branch. Depend
on it from git until `0.0.9` is published:

```toml
[dependencies]
foxtk = { git = "https://github.com/theavege/foxtk-rs", branch = "alpha/9" }
```

`foxtk` features are `nobuild` and `game`. Neither is default.

- **Linux:** the default build downloads FOX 1.6.59, checks its SHA-256, and
  compiles it. `pkg-config` locates FOX's X11, font, and image dependencies;
  the build also needs CMake, Ninja, a C++ compiler, and libclang for bindgen.
  On Debian or Ubuntu:
  `sudo apt install build-essential clang libclang-dev cmake ninja-build pkg-config libx11-dev libxext-dev libxft-dev libxrender-dev libfontconfig1-dev libfreetype-dev libjpeg-dev libpng-dev libtiff-dev xvfb`.
  `--features nobuild` links the installed shared FOX library instead of
  building one, so CI installs the FOX development package for that Clippy
  configuration. `nobuild` is Linux-only. The CI setup script also installs
  `shellcheck` and `shfmt`: `.github/workflows/make.sh setup`.
- **Windows:** install Visual Studio Build Tools with the C++ workload. The
  CMake component supplies Ninja, and the LLVM/Clang component supplies
  libclang. The build script fetches FOX 1.6.59 over HTTPS, verifies its
  SHA-256 digest, and builds it locally. See `.github/workflows/make.ps1`.
- **macOS (experimental):** install FOX, CMake, Ninja, `pkgconf`, and LLVM
  with Homebrew (`brew install fox cmake ninja pkgconf llvm`). GUI examples
  also need XQuartz. macOS support will be considered once the CI build passes.

Cross-compilation is not supported. The native compiler target must match the
Rust host target.

Build the library and examples with `cargo build -p foxtk --examples`. The
cargo examples on this branch include `stateless`, `advanced`,
`todo-persistence`, `file-browser`, `fox-calculator`, `fox-adie`, and
`fox-scribble`.
`stateless` is the minimal `App` and `MainWindow`. `advanced` is the component
showcase (the 7GUIs-style panels).
`todo-persistence` demonstrates CRUD operations and storing application state
in the FOX registry. `file-browser` demonstrates filesystem listing, selection,
and directory dialogs using `Component`.
`fox-calculator` and `fox-adie` are compact Rust programs inspired by FOX
Calculator and Adie: arithmetic, file open/save, and `Component`, not full
feature parity with those FOX applications.

```text
cargo run -p foxtk --example stateless
cargo run -p foxtk --example advanced
cargo run -p foxtk --example todo-persistence
cargo run -p foxtk --example file-browser
cargo run -p foxtk --example fox-calculator
cargo run -p foxtk --example fox-adie
cargo run -p foxtk --example fox-scribble
```

`--features game` exports `Game` and `Graphics`, the LÖVE-style canvas loop
used by the game examples. It is not part of the default build and it is not
a FOX widget API.

```text
cargo run -p foxtk --features game --example game-snake
cargo run -p foxtk --features game --example game-arkanoid
cargo run -p foxtk --features game --example game-minesweeper
```

`foxtk-sys/examples/simple.c` is a C program built by `.github/workflows/make.sh`.
It is not a cargo example.

## Object lifetime

FOX owns parented widgets. Rust does not free them, and a child such as
`Button` does not borrow its parent. Callbacks rebuild wrappers with
`ObjectExt::from_raw`, and a `Component` stores its view inside a `'static`
dispatch closure, so a `Button<'parent>` cannot be named there. Borrow only
where the type can name what it uses.

`Timeout<'app>` borrows the `App` and unregisters the timer on drop.
`TreeItem<'tree>` borrows its `TreeList`. `DCWindow<'drawable>` borrows the
drawable it paints, and `DCPrint<'app>` borrows the `App`. Those two are
bridge allocations, not child widgets, so drop normally calls `FXDCWindow_free`
or `FXDCPrint_free`. If their owner has already been destroyed, release skips
the native destructor instead of touching deleted state.

`App::new` is once per process. FOX keeps the `argv` pointer, so the `App`
holds that vector in a process `OnceLock` instead of leaking it with
`mem::forget`. A second `App::new` panics. Dropping an `App` handle does not
destroy the `FXApp` and does not free `argv`.

`ObjectExt::from_raw` is unsafe. The pointer must identify a live object of the
wrapper's native type when called. Handles carry a native generation and check
it before every FFI call. Aliases retain that generation, and stale handles
panic instead of reaching deleted memory. Windows are checked against FOX's
live window tree; table and tree items are invalidated when their owner clears
or resizes them and when their owning subtree is destroyed. Objects outside
the bridge's ownership tracking still require the caller to preserve them.
Null panics in `from_raw` and does not construct a handle.

Those handles are not `Send` or `Sync`. `NonNull` would be both; a
`PhantomData<Rc<()>>` marker, the same one as `ComponentMount`, makes a
`Button`, `App`, `Timeout`, `DCWindow`, and `DCPrint` UI-thread only. That is
not a lifetime. `TreeItem` is not `Send` because it borrows a `TreeList`.
`ComponentSender` stays `Send`, so a worker can deliver an event without
touching FOX.

Timeouts are milliseconds. `App::add_timeout` passes `ms` through to FOX 1.6
`FXApp::addTimeout`. FOX 1.7 uses nanoseconds; this crate builds 1.6.59.

## Layout defaults

`Layout` is the FOX layout bitfield. Combine flags with `|`. `set_layout`
replaces the layout bits. `set_width`, `set_height`, and `set_size` do not:
each writes the size, then calls `set_layout` with the previous hints and
only that axis changed.

A non-zero size fixes that axis (`FixWidth` or `FixHeight`) and clears the
fill bit on it. Zero clears the fix bit and sets the fill bit (`FillX` or
`FillY`). The other axis, the side, and the alignment stay. `set_size` does
not finish on `Normal`.

`with_height(n)` for `n != 0` fixes the height and ORs `FillX`, so the fixed
height is kept. `with_height(0)` clears the fixed height and ORs `Fill`.
`with_width` is `set_width` only.

These constructors add layout that FOX itself does not. `HEIGHT` is 30.

- `HorizontalFrame::new` calls `with_height(30)` and then
  `with_frame(FrameStyle::Thick)`. The frame is a 30px-tall row with
  `Layout::FixHeight | Layout::FillX`. `HorizontalFrame::new(parent).with_height(0)`
  clears the fixed height and fills both axes, keeping any other hints.
  `fox-calculator` does this where the row must grow.
- `Label::new` and `ProgressBar::new` also call `with_height(30)`, so they
  end on `Layout::FixHeight | Layout::FillX` at 30px.
- `Button::new` and `Label::new` prefix the caption with `&`. FOX treats the
  next character as a mnemonic. The other text constructors do not.
- `GroupBox::new` and `VerticalFrame::new` use a thick frame and
  `Layout::FillX`. `Text::new` uses `Layout::Fill` and `Selector::CHANGED`.
  `TextField::new` uses `Layout::FillX` and `Selector::CHANGED`.

## Components

`Component::mount` returns a `ComponentMount`; keep it alive while the component
is mounted. Dropping it unregisters the FOX chore and worker wake source.
GUI-thread events are dispatched through FOX idle chores, while worker-thread
messages wake FOX through an input source; worker threads never call FOX GUI
APIs directly. `ComponentOutcome::Changed` refreshes the view,
`ComponentOutcome::Unchanged` skips that refresh, and
`ComponentOutcome::Stop` deactivates the component and rejects later sends.
Nested components must retain their own mount handles for as long as their
parent component remains mounted.

## Other bindings for [fox-toolkit](http://www.fox-toolkit.org)
- [FXRuby](https://rubydoc.info/gems/fxruby)

## Software using [fox-toolkit](http://www.fox-toolkit.org)

- [Simulation of Urban MObility](https://github.com/eclipse-sumo/sumo) ![sumo](https://raw.githubusercontent.com/eclipse/sumo/main/docs/web/docs/images/multiple-screenshots.png)
- [X File Explorer](https://github.com/roland65/xfe) ![xfe](http://roland65.free.fr/xfe/images/screenshot-s9.png)
- [ReZound](https://sourceforge.net/projects/rezound) ![rezound](https://rezound.sourceforge.net/ss/ss1.gif)

## Alternatives

- [FLTK-rs](https://github.com/fltk-rs)
- [GTK-rs](https://github.com/gtk-rs)
- [RSTK](https://codeberg.org/peterlane/rstk)

## [Human Interface Guidelines](https://www.fltk.org/hig.php)

## Public wrappers

Names below are the Rust types exported by `foxtk` 0.0.9. Notes under
[`docs/`](docs/) still use FOX class names and older sketches; they are not
the signatures. `Switcher::set_curent` is deprecated since 0.0.9; call
`set_current`.

`TextableExt` is implemented for `Button`, `Label`, `Text`, `TextField`, and
`RadioButton`. `EditableExt` is implemented for `Text` and `TextField`.
`SelectorExt` is implemented for `ComboBox`, `List`, `ListBox`, and
`ColorList`. `RangerExt` is the integer range API for `Dial`, `Knob`,
`Slider`, and `Spinner` only. `RealSlider` and `RealSpinner` are separate
wrappers and do not implement it.

- Application: `App`, `Timeout`, `RecentFiles`, `ToolTip`
- Windows: `Window`, `TopWindow`, `MainWindow`, `SplashWindow`, `DialogBox`,
  `Wizard`, `Popup`, `Canvas`, `DragCorner`, `ScrollCorner`, `ScrollPane`,
  `ScrollWindow`
- Layout: `GroupBox`, `Packer`, `HorizontalFrame`, `VerticalFrame`, `Matrix`,
  `Splitter`, `FourSplitter`, `Spring`, `Switcher`, `ScrollBar`,
  `HorizontalSeparator`, `VerticalSeparator`, `Separator`. `Composite` is a
  handle with no `new`.
- Buttons: `Button`, `ArrowButton`, `CheckButton`, `RadioButton`,
  `ToggleButton`, `TriStateButton`
- Text and status: `Label`, `Text`, `TextField`, `ProgressBar`, `StatusBar`,
  `StatusLine`, `SevenSegment`
- Values: `Slider`, `RealSlider`, `Spinner`, `RealSpinner`, `Dial`, `Knob`,
  `Ruler`
- Lists and trees: `List`, `ListBox`, `ComboBox`, `IconList`, `Table`,
  `TableItem`, `TreeList`, `TreeItem`, `TreeListBox`, `FoldingList`, `Header`,
  `DriveBox`, `DirBox`, `DirList`, `DirSelector`, `FileList`, `FileSelector`
- Menus: `MenuBar`, `MenuPane`, `MenuButton`, `MenuTitle`, `MenuCommand`,
  `MenuCheck`, `MenuRadio`, `MenuCaption`, `MenuCascade`, `MenuSeparator`,
  `OptionMenu`, `OptionButton` (`FXOption`)
- Tabs: `TabBar`, `TabBook`, `TabItem`, `Shutter`, `ShutterItem`
- Images and drawing: `Image`, `Icon`, `Bitmap`, `Cursor`, `ImageView`,
  `ImageFrame`, `BitmapView`, `BitmapFrame`, `DCWindow`, `DCPrint`
- Color: `Color`, `ColorSelector`, `ColorDialog`, `ColorWell`, `ColorWheel`,
  `ColorList`, `ColorBar`, `ColorRing`, `GradientBar`
- Dock and toolbar: `ToolBar`, `ToolBarGrip`, `ToolBarTab`, `ToolBarShell`,
  `DockBar`, `DockSite`, `DockTitle`
- OpenGL: `GLVisual`, `GLCanvas`, `GLViewer`
- MDI: `MDIClient`, `MDIChild`, `MDIMenu`, `MDIDeleteButton`,
  `MDIMaximizeButton`, `MDIMinimizeButton`, `MDIRestoreButton`,
  `MDIWindowButton`
- Dialogs: `FileDialog`, `DirDialog`, `FontDialog`, `FontSelector`,
  `ColorDialog`, `PrintDialog`, `ProgressDialog`, `ReplaceDialog`,
  `SearchDialog`. `WindowExt::message`, `open_file_dialog`, and
  `save_file_dialog` are the convenience calls.

There is no calendar, web view, or video widget.

## Widget Transition Table

This table maps common GTK+ 3 concepts to approximate FOX Toolkit concepts and the
corresponding `foxtk` wrapper, where one exists. It is a migration aid, not a claim
that the toolkits have identical behavior or APIs. FOX applications are composed
from parent-owned widgets and layout managers; `foxtk` exposes those through Rust
wrapper types and extension traits.

| GTK+ 3 concept | FOX Toolkit equivalent | FoxTK Rust API | Coverage |
| --- | --- | --- | --- |
| `GtkWidget` | `FXWindow` and specialized widget classes | `Window`, `WindowExt` | Core window behavior |
| `GtkContainer`, `GtkBox` | `FXComposite`, `FXPacker`, `FXHorizontalFrame`, `FXVerticalFrame` | `Packer`, `HorizontalFrame`, `VerticalFrame`, `CompositeExt` | Available. `Composite` has no `new`. `HorizontalFrame::new` forces a 30px height |
| `GtkFrame` | `FXGroupBox` | `GroupBox` | Available |
| `GtkStack` | `FXSwitcher` | `Switcher` | Available. `set_curent` is deprecated since 0.0.9 |
| `GtkGrid` | `FXMatrix` | `Matrix` | Available |
| `GtkPaned` | `FXSplitter`, `FX4Splitter` | `Splitter`, `FourSplitter` | Available |
| `GtkWindow` | `FXMainWindow`, `FXTopWindow` | `MainWindow`, `TopWindow`, `Window` | Available |
| `GtkDialog`, `GtkMessageDialog` | `FXDialogBox`, FOX message dialogs | `DialogBox`, `WindowExt::message` | Available |
| `GtkFileChooserDialog` | FOX file and directory dialogs | `FileDialog`, `DirDialog`, `WindowExt` file-dialog helpers | Available |
| `GtkButton` | `FXButton`, `FXArrowButton` | `Button`, `ArrowButton` | Available |
| `GtkCheckButton`, `GtkToggleButton`, `GtkRadioButton` | FOX check, tri-state, toggle, and radio buttons | `CheckButton`, `TriStateButton`, `ToggleButton`, `RadioButton` | Available |
| `GtkLabel` | `FXLabel` | `Label`, `TextableExt` | Available |
| `GtkEntry` | `FXTextField` | `TextField`, `EditableExt`, `TextableExt` | Available |
| `GtkTextView` | `FXText` | `Text`, `EditableExt`, `TextableExt` | Available |
| `GtkProgressBar` | `FXProgressBar` | `ProgressBar` | Available |
| `GtkScale`, `GtkSpinButton` | `FXSlider`, `FXDial`, `FXKnob`, `FXSpinner`, and real-valued variants | `Slider`, `Dial`, `Knob`, `Spinner` (`RangerExt`); `RealSlider`, `RealSpinner` | Available. `RangerExt` is integer-only |
| `GtkComboBox`, `GtkComboBoxText` | `FXComboBox`, `FXListBox` | `ComboBox`, `ListBox`, `SelectorExt` | Available |
| `GtkListBox`, simple list views | `FXList`, `FXIconList`, `FXTable` | `List`, `IconList`, `Table` | Available; APIs differ |
| `GtkTreeView` | `FXTreeList`, `FXTreeListBox`, `FXFoldingList` | `TreeList`, `TreeListBox`, `FoldingList` | Available; model/view patterns differ |
| `GtkNotebook` | `FXTabBook`, `FXTabItem`, `FXTabBar`, `FXShutter` | `TabBook`, `TabItem`, `TabBar`, `Shutter`, `ShutterItem` | Available |
| `GtkMenuBar`, `GtkMenu`, menu items | FOX menu bar, panes, commands, checks, and radio items | `MenuBar`, `MenuPane`, `MenuCommand`, `MenuCheck`, `MenuRadio` | Available |
| `GtkToolbar` | FOX toolbar and docking widgets | `ToolBar`, `DockBar`, `DockSite`, `ToolBarGrip` | Available |
| `GtkScrolledWindow` | `FXScrollWindow`, `FXScrollPane` | `ScrollWindow`, `ScrollPane` | Available |
| `GtkSeparator` | FOX horizontal and vertical separators | `HorizontalSeparator`, `VerticalSeparator`, `Separator` | Available |
| `GtkImage` | FOX image, icon, bitmap, and image-view classes | `Image`, `Icon`, `Bitmap`, `ImageView`, `BitmapView` | Available |
| `GtkColorButton`, color selection | FOX color selector and color controls | `ColorSelector`, `ColorDialog`, `ColorWell`, `ColorWheel`, `ColorList` | Available |
| `GtkDrawingArea`, OpenGL drawing | `FXCanvas`, `FXGLCanvas`, `FXGLViewer` | `Canvas`, `GLCanvas`, `GLViewer`, `GLVisual` | Available; rendering APIs differ |
| `GtkStatusbar` | `FXStatusBar`, `FXStatusLine` | `StatusBar`, `StatusLine` | Available |
| `GtkTooltip` | FOX tooltip support | `ToolTip` | Available |
| `GtkCalendar`, web view, video playback | No wrapper or direct equivalent is currently exposed by this project | — | Not currently covered |

The notes in [`docs/`](docs/) use FOX class names and are not the Rust
signatures. Widget ownership follows FOX's parent hierarchy; see
[Object lifetime](#object-lifetime).

## Release plan

The workspace manifests are `0.0.9`; both `foxtk` and `foxtk-sys` use that
version. [crates.io](https://crates.io/crates/foxtk) has `0.0.2` and `0.0.3`
only. There is no git tag and no GitHub release for `0.0.9` yet. `0.0.4`
through `0.0.8` were version bumps, not publishes. Until 1.0.0, a new minor
version may break the API. `foxtk` depends on the matching `foxtk-sys` version
with `=`.

### Since crates.io 0.0.3

`0.0.3` (2026-06-17) was one Rust file of wrappers (`App`, buttons, `Canvas`,
`ComboBox`, frames, `Label`, lists, menus, `ProgressBar`, `ScrollBar`, slider
and spinner, tabs, `Table`, text, `TreeList`, `MainWindow`) plus optional
`reqwest`, `chrono`, and `xlsxwriter` features. Those three features are gone.
`chrono` is a dev-dependency of the examples. The features now are `nobuild`
and `game`.

On top of that surface, `0.0.9` has the wrappers listed above, including
dialogs, MDI, docking, OpenGL, color, images, and the file-system widgets.
`App` can read and write registry ints, reals, colors, and strings, and it
exposes `RecentFiles`. `from_raw` is unsafe and refuses null. `Component`
keeps a FOX chore until the callback returns, and a worker thread wakes that
chore through a FOX input instead of calling FOX itself. `parent` returns
`Option<Window>` and `root` returns `Window`.

Release from `main` only, after `alpha/9` has been merged and the Make workflow is green on Linux and Windows. Publish `foxtk-sys` first, then `foxtk`. The GitHub release notes are the changelog.

| Milestone | Publish | Done when |
|---|---|---|
| 0.0.9 | yes, first since 0.0.3 | the soundness list below is on `main` |
| 0.1.0 | yes | a new user can build from the README, and the limits are written down |

### 0.0.9 — soundness

On `alpha/9`, not yet merged: the module split, library tests in Make, the
component chore living until its callback returns, and `App` keeping the
`argv` that FOX stores.

- [x] `parent` returns `Option<Window>` and `root` returns `Window`, not `Self`
- [x] `HorizontalFrame`'s forced 30px height is documented as the `new` default. It is not removed
- [x] `ComponentSender::send` from a worker wakes FOX without waiting for a poll, and does not call `addChore` off the UI thread
- [x] `ComponentOutcome::Stop` removes the chore and worker wake source immediately
- [x] a child wrapper that can name its parent borrows it, or the docs and a test say why it cannot
- [x] `ObjectExt::from_raw` stays unsafe
- [x] dropping a `ComponentMount` cancels that component's chore and worker wake source
- [x] MSRV pinned to the Rust version CI actually runs, and recorded in the crate

### 0.1.0 — pre-release people can depend on

- [x] `set_width`, `set_height`, and `with_height` change the size without replacing the rest of the layout hints. They still call `set_layout`; see [Layout defaults](#layout-defaults)
- [ ] README shows `cargo add foxtk` after `0.0.9` is the crates.io version. Until then the git dependency above is the one that matches this code. Linux and Windows build requirements are in [Building](#building)
- [ ] rustdoc builds on docs.rs
- [ ] these limits are repeated on the types, not only in this file (which `foxtk` includes as its crate docs): most widgets do not borrow their parent, macOS is experimental, and the toolkit is FOX 1.6.59 (timeouts are milliseconds, not the nanoseconds of FOX 1.7)
- [ ] Linux and Windows Make are release blockers; macOS is either in that set or documented as unsupported
- [ ] no open item from the 0.0.9 soundness list
- [ ] a breaking change after this tag is a major version
- [ ] FOX 1.6.59 stays the supported toolkit until that major version
