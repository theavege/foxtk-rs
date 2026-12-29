#[repr(C)]
#[derive(Default)]
pub enum ButtonState {
    #[default]
    Up = 0,
    Down,
    Engaged,
}

#[repr(C)]
#[derive(Default)]
pub enum ListStyle {
    #[default]
    Extended = 0,
    Single = 0x00100000,
    Browse = 0x00200000,
    Multiple = 0x00300000,
    Auto = 0x00400000,
}

#[repr(C)]
#[derive(Default)]
pub enum ButtonStyle {
    #[default]
    Default = 0x04000000,
    Autogray = 0x00800000,
    Autohide = 0x01000000,
    Toolbar = 0x02000000,
    Initial = 0x08000000,
}

#[repr(C)]
#[derive(Default)]
pub enum GroupBoxStyle {
    #[default]
    Left = 0,
    Center = 0x00020000,
    Right = 0x00040000,
}

#[repr(C)]
#[derive(Default)]
pub enum Message {
    Error = 0,
    Warning,
    Question,
    #[default]
    Information,
}

#[repr(C)]
#[derive(Default)]
pub enum MessageBox {
    #[default]
    Ok = 0x10000000,
    OkCancel = 0x20000000,
    YesNo = 0x30000000,
    YesNoCancel = 0x40000000,
    QuitCancel = 0x50000000,
    QuitSaveCancel = 0x60000000,
}

#[repr(C)]
#[derive(Default)]
pub enum Justify {
    #[default]
    Normal = 0,
    Left = 0x00008000,
    Right = 0x00010000,
    Top = 0x00020000,
    Bottom = 0x00040000,
    HzApart = 0x00008000 | 0x00010000,
    VtApart = 0x00020000 | 0x00040000,
}

pub(crate) fn justify_from_raw(value: u32) -> Justify {
    match value {
        x if x == Justify::Left as u32 => Justify::Left,
        x if x == Justify::Right as u32 => Justify::Right,
        x if x == Justify::Top as u32 => Justify::Top,
        x if x == Justify::Bottom as u32 => Justify::Bottom,
        x if x == Justify::HzApart as u32 => Justify::HzApart,
        x if x == Justify::VtApart as u32 => Justify::VtApart,
        _ => Justify::Normal,
    }
}

pub(crate) fn splitter_style_from_raw(value: u32) -> SplitterStyle {
    match value {
        x if x == SplitterStyle::Vertical as u32 => SplitterStyle::Vertical,
        x if x == SplitterStyle::Reversed as u32 => SplitterStyle::Reversed,
        x if x == SplitterStyle::Tracking as u32 => SplitterStyle::Tracking,
        x if x == SplitterStyle::Normal as u32 => SplitterStyle::Normal,
        _ => SplitterStyle::Horizontal,
    }
}

#[repr(C)]
#[derive(Default)]
pub enum Decor {
    #[default]
    NONE = 0,
    Title = 0x00020000,
    Minimize = 0x00040000,
    Maximize = 0x00080000,
    Close = 0x00100000,
    Border = 0x00200000,
    Shrinkable = 0x00400000,
    Stretchable = 0x00800000,
    Resize = 0x00400000 | 0x00800000,
    Menu = 0x01000000,
    All = 0x00020000
        | 0x00040000
        | 0x00080000
        | 0x00100000
        | 0x00200000
        | 0x00400000
        | 0x00800000
        | 0x01000000,
}

/// FOX layout hints. These are a bitfield: combine them with `|`.
///
/// [`WindowExt::set_layout`](crate::prelude::WindowExt::set_layout) replaces the hints.
/// `set_width`, `set_height`, `set_size`, and `with_height` change one part
/// and keep the rest.
///
/// `Normal`, `SideTop`, `Left`, `Top`, `DockSame`, `MinWidth`, and `MinHeight`
/// are all zero in FOX. `FillColumn` shares its bit with `SideBottom`, and
/// `FillRow` shares its bit with `SideLeft`.
#[derive(Clone, Copy, Default, Eq, PartialEq, Hash)]
pub struct Layout(u32);

#[allow(non_upper_case_globals)]
impl Layout {
    pub const Normal: Self = Self(0);
    pub const SideTop: Self = Self(0);
    pub const SideBottom: Self = Self(0x00000001);
    pub const SideLeft: Self = Self(0x00000002);
    pub const SideRight: Self = Self(0x00000003);
    pub const FillColumn: Self = Self(0x00000001);
    pub const FillRow: Self = Self(0x00000002);
    pub const Left: Self = Self(0);
    pub const Right: Self = Self(0x00000004);
    pub const CenterX: Self = Self(0x00000008);
    pub const FixX: Self = Self(0x0000000c);
    pub const Top: Self = Self(0);
    pub const Bottom: Self = Self(0x00000010);
    pub const CenterY: Self = Self(0x00000020);
    pub const FixY: Self = Self(0x00000030);
    pub const DockSame: Self = Self(0);
    pub const DockNext: Self = Self(0x00000040);
    pub const FixWidth: Self = Self(0x00000100);
    pub const FixHeight: Self = Self(0x00000200);
    pub const MinWidth: Self = Self(0);
    pub const MinHeight: Self = Self(0);
    pub const FillX: Self = Self(0x00000400);
    pub const FillY: Self = Self(0x00000800);
    pub const Fill: Self = Self(0x00000c00);
    pub const Explicit: Self = Self(0x0000033c);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn contains(self, other: Self) -> bool {
        other.0 & !self.0 == 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Non-zero fixes the height. Zero clears that fix and fills vertically.
    pub(crate) const fn merge_height(self, height: i32) -> Self {
        self.merge_axis(height, Self::FixHeight, Self::FillY)
    }

    /// Non-zero fixes the width. Zero clears that fix and fills horizontally.
    pub(crate) const fn merge_width(self, width: i32) -> Self {
        self.merge_axis(width, Self::FixWidth, Self::FillX)
    }

    /// [`merge_height`](Self::merge_height), then `FillX` for a non-zero height
    /// or `Fill` for zero.
    pub(crate) const fn merge_with_height(self, height: i32) -> Self {
        let hints = self.merge_height(height);
        if height == 0 {
            hints.union(Self::Fill)
        } else {
            hints.union(Self::FillX)
        }
    }

    const fn merge_axis(self, size: i32, fix: Self, fill: Self) -> Self {
        if size == 0 {
            self.without(fix).union(fill)
        } else {
            self.without(fill).union(fix)
        }
    }
}

impl std::ops::BitOr for Layout {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl std::ops::BitOrAssign for Layout {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

impl std::ops::BitAnd for Layout {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl std::fmt::Debug for Layout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Layout({:#x})", self.0)
    }
}

#[cfg(test)]
mod layout_tests {
    use super::Layout;

    #[test]
    fn flags_or_together() {
        let hints = Layout::SideLeft | Layout::FillX | Layout::FixHeight;
        assert_eq!(hints.bits(), 0x00000002 | 0x00000400 | 0x00000200);
        assert!(hints.contains(Layout::FillX));
        assert!(hints.contains(Layout::SideLeft));
        assert!(!hints.contains(Layout::Fill));
        assert_eq!(Layout::Fill, Layout::FillX | Layout::FillY);
        assert_eq!(Layout::SideRight, Layout::SideLeft | Layout::SideBottom);
        assert_eq!(
            Layout::Explicit,
            Layout::FixX | Layout::FixY | Layout::FixWidth | Layout::FixHeight
        );
        assert_eq!(Layout::Normal.bits(), 0);
        assert_eq!(Layout::Left, Layout::Normal);
    }

    #[test]
    fn size_merges_one_axis() {
        let hints = Layout::Fill | Layout::SideBottom;
        assert_eq!(
            hints.merge_height(30),
            Layout::FillX | Layout::FixHeight | Layout::SideBottom
        );
        assert_eq!(
            hints.merge_width(12),
            Layout::FillY | Layout::FixWidth | Layout::SideBottom
        );
        assert_eq!(
            hints.merge_height(30).merge_width(12),
            Layout::FixHeight | Layout::FixWidth | Layout::SideBottom
        );
        assert_eq!(hints.merge_height(0), Layout::Fill | Layout::SideBottom);
        assert_eq!(
            (Layout::FixWidth | Layout::SideLeft).merge_width(0),
            Layout::FillX | Layout::SideLeft
        );
    }

    #[test]
    fn with_height_keeps_the_fixed_height() {
        assert_eq!(
            Layout::Normal.merge_with_height(30),
            Layout::FixHeight | Layout::FillX
        );
        assert_eq!(
            (Layout::FixHeight | Layout::FillX).merge_with_height(0),
            Layout::Fill
        );
        assert_eq!(
            Layout::SideRight.merge_with_height(0),
            Layout::Fill | Layout::SideRight
        );
    }
}

#[repr(C)]
#[derive(Default)]
pub enum FrameStyle {
    #[default]
    None = 0,
    Sunken = 0x00001000,
    Raised = 0x00002000,
    Thick = 0x00004000,
    Ridge = 0x00004000 | 0x00002000 | 0x00001000,
    Line = 0x00002000 | 0x00001000,
    Normal = 0x00000800 | 0x00004000,
}

#[repr(C)]
#[derive(Default)]
pub enum MatrixStyle {
    #[default]
    ByRows = 0,
    ByColumns = 0x00020000,
}

#[repr(C)]
#[derive(Default)]
pub enum ProgressBarStyle {
    #[default]
    Horizontal = 0,
    Vertical = 0x00008000,
    Percentage = 0x00010000,
    Dial = 0x00020000,
    Normal = 0x00040000,
}

#[repr(C)]
#[derive(Default)]
pub enum SplitterStyle {
    #[default]
    Horizontal = 0,
    Vertical = 0x00008000,
    Reversed = 0x00010000,
    Tracking = 0x00020000,
    Normal = 0x00040000,
}

#[repr(i32)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum FileListView {
    #[default]
    BigIcons = 0,
    SmallIcons = 1,
    Details = 2,
}

#[repr(i32)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum FileListSort {
    #[default]
    Name = 0,
    Type = 1,
    Size = 2,
    Time = 3,
    User = 4,
    Group = 5,
}

#[repr(C)]
#[derive(Default)]
pub enum Selector {
    #[default]
    COMMAND = 0,
    CHANGED,
}

#[repr(C)]
#[derive(Default)]
pub enum DialogBoxStyle {
    #[default]
    Normal = 0,
    Modal = 0x00000001,
    Resizable = 0x00000002,
    Minimize = 0x00000004,
    Maximize = 0x00000008,
}

#[repr(C)]
#[derive(Default)]
pub enum TabBookStyle {
    #[default]
    Normal = 0,
    BottomTabs = 0x00008000,
    LeftTabs = 0x00010000,
    RightTabs = 0x00020000,
}

#[repr(C)]
#[derive(Default)]
pub enum RulerOrientation {
    #[default]
    Horizontal = 0,
    Vertical = 1,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Color(u32);
impl Color {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self(unsafe { foxtk_sys::fx_rgb(r as u32, g as u32, b as u32) })
    }
    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(unsafe { foxtk_sys::fx_rgba(r as u32, g as u32, b as u32, a as u32) })
    }
    pub fn from_hex(hex: u32) -> Self {
        Self::from_rgb(
            (hex >> 16 & 0xff) as u8,
            (hex >> 8 & 0xff) as u8,
            (hex & 0xff) as u8,
        )
    }
    /// A color already in FOX byte order, such as a value read from the registry.
    pub fn from_bits(bits: u32) -> Self {
        Self(bits)
    }
    pub fn bits(&self) -> u32 {
        self.0
    }
    pub fn red(self) -> u8 {
        unsafe { foxtk_sys::fx_red_val(self.0) as u8 }
    }
    pub fn green(self) -> u8 {
        unsafe { foxtk_sys::fx_green_val(self.0) as u8 }
    }
    pub fn blue(self) -> u8 {
        unsafe { foxtk_sys::fx_blue_val(self.0) as u8 }
    }
    pub fn hilite(self) -> Self {
        Self(unsafe { foxtk_sys::fx_make_hilite_color(self.0) })
    }
    pub fn shadow(self) -> Self {
        Self(unsafe { foxtk_sys::fx_make_shadow_color(self.0) })
    }
}
