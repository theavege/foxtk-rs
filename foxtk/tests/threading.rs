use foxtk::prelude::{ComponentMount, ComponentSender};

fn assert_send<T: Send>() {}
fn assert_sync<T: Sync>() {}

trait AmbiguousIfImpl<A> {
    fn check() {}
}

impl<T: ?Sized> AmbiguousIfImpl<()> for T {}
impl<T: ?Sized + Send> AmbiguousIfImpl<u8> for T {}

fn assert_not_send<T: ?Sized>() {
    let _ = <T as AmbiguousIfImpl<_>>::check;
}

impl<T: ?Sized> AmbiguousIfImplSync<()> for T {}
impl<T: ?Sized + Sync> AmbiguousIfImplSync<u8> for T {}

trait AmbiguousIfImplSync<A> {
    fn check() {}
}

fn assert_not_sync<T: ?Sized>() {
    let _ = <T as AmbiguousIfImplSync<_>>::check;
}

#[test]
fn component_sender_is_send_and_sync() {
    assert_send::<ComponentSender<()>>();
    assert_sync::<ComponentSender<()>>();
}

#[test]
fn component_mount_is_not_send_or_sync() {
    assert_not_send::<ComponentMount>();
    assert_not_sync::<ComponentMount>();
}
