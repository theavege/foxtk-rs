#![doc = include_str!("../README.md")]

pub mod enums;
#[cfg(feature = "game")]
mod game;
pub mod prelude;
#[cfg(feature = "game")]
pub use game::*;

#[macro_use]
mod macros;

mod support;
pub(crate) use support::{
    FoxArgv, HEIGHT, UiThread, cmouse_callback, cstr_lossy, ctimer_callback, drop_callback_context,
    require_handle, to_cstring,
};

mod component;

mod app;
pub use app::*;

mod widgets;
pub use widgets::*;

use {foxtk_sys::*, prelude::*};

impl_textable!(Button, Label, Text, TextField, RadioButton);

impl_selector!(ComboBox, List, ListBox);

impl_ranger!(Dial, Knob, Slider, Spinner);

impl_editable!(Text, TextField);

impl_help!(
    Button,
    ColorBar,
    ColorRing,
    ColorWell,
    ColorWheel,
    ShutterItem
);

impl_selector!(ColorList);

// `NonNull` is `Send + Sync`. These handles must not be. `ComponentSender` must be.
const _: fn() = || {
    fn stays_send<T: Send + Sync>() {}
    stays_send::<prelude::ComponentSender<()>>();

    macro_rules! ui_thread {
        ($($ty:ty),+ $(,)?) => {$(
            {
                trait AmbiguousIfImpl<A> {
                    fn check() {}
                }
                impl<T: ?Sized> AmbiguousIfImpl<()> for T {}
                impl<T: ?Sized + Send> AmbiguousIfImpl<u8> for T {}
                let _ = <$ty as AmbiguousIfImpl<_>>::check;
            }
            {
                trait AmbiguousIfImpl<A> {
                    fn check() {}
                }
                impl<T: ?Sized> AmbiguousIfImpl<()> for T {}
                impl<T: ?Sized + Sync> AmbiguousIfImpl<u8> for T {}
                let _ = <$ty as AmbiguousIfImpl<_>>::check;
            }
        )+};
    }

    ui_thread!(
        Button,
        App,
        Timeout<'static>,
        TreeItem<'static>,
        crate::DCWindow<'static>,
        crate::DCPrint<'static>,
        prelude::ComponentMount,
    );
};
