//! Component runtime.
//!
//! `handle` takes the event, the model, and a sender. It has no `&self`.
//! `update` writes the view from the model. That split stays.

use {
    super::{
        ctimer_callback, drop_callback_context,
        prelude::{CompositeExt, IdExt, ObjectExt},
    },
    foxtk_sys::*,
    std::{
        cell::RefCell,
        ffi::c_void,
        marker::PhantomData,
        ptr::NonNull,
        rc::Rc,
        sync::{
            Arc, Mutex, Weak,
            mpsc::{self, Sender as ChannelSender},
        },
        thread::{self, ThreadId},
    },
};

/// Sends component events from any thread.
///
/// `Send`: a worker may own it. A worker send does not call FOX. The UI thread
/// drains the channel. Widget handles are not `Send`; this sender is.
pub struct ComponentSender<E> {
    channel: ChannelSender<E>,
    scheduler: Weak<Mutex<ComponentScheduler>>,
}

impl<E> Clone for ComponentSender<E> {
    fn clone(&self) -> Self {
        Self {
            channel: self.channel.clone(),
            scheduler: self.scheduler.clone(),
        }
    }
}

impl<E> ComponentSender<E> {
    pub fn send(&self, message: E) -> Result<(), mpsc::SendError<E>> {
        let Some(scheduler) = self.scheduler.upgrade() else {
            return Err(mpsc::SendError(message));
        };
        let mut scheduler = scheduler.lock().unwrap();
        if !scheduler.active {
            return Err(mpsc::SendError(message));
        }
        if thread::current().id() == scheduler.ui_thread {
            self.channel.send(message)?;
            if scheduler.scheduled {
                return Ok(());
            }
            scheduler.scheduled = true;
            unsafe {
                FXApp_schedule_chore(scheduler.app.as_ptr(), scheduler.chore.as_ptr());
            }
            return Ok(());
        }
        if !scheduler.scheduled {
            let signaled = unsafe { FXWakeup_signal(scheduler.wakeup.as_ptr()) != 0 };
            if !signaled {
                return Err(mpsc::SendError(message));
            }
            scheduler.scheduled = true;
        }
        self.channel.send(message)
    }
}

pub type Sender<E> = ComponentSender<E>;

/// FOX pointers for one mounted component.
///
/// `NonNull` keeps the provenance of the pointers FOX returned. A `usize`
/// would drop it. All three are set before the scheduler is shared, and
/// they are used only while `active` is set.
struct ComponentScheduler {
    app: NonNull<FXApp>,
    chore: NonNull<FXChore>,
    wakeup: NonNull<FXWakeup>,
    ui_thread: ThreadId,
    active: bool,
    scheduled: bool,
}

#[must_use = "keep the mount handle alive while the component is mounted"]
pub struct ComponentMount {
    scheduler: Arc<Mutex<ComponentScheduler>>,
    _not_send: crate::UiThread,
}

impl Drop for ComponentMount {
    fn drop(&mut self) {
        deactivate_component_scheduler(&self.scheduler);
    }
}

fn deactivate_component_scheduler(scheduler: &Arc<Mutex<ComponentScheduler>>) {
    let (app, chore, wakeup) = {
        let mut scheduler = scheduler.lock().unwrap();
        if !scheduler.active {
            return;
        }
        scheduler.active = false;
        (scheduler.app, scheduler.chore, scheduler.wakeup)
    };
    unsafe {
        FXApp_remove_chore(app.as_ptr(), chore.as_ptr());
        FXApp_remove_wakeup(app.as_ptr(), wakeup.as_ptr());
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentOutcome {
    Unchanged,
    Changed,
    Stop,
}

type ComponentDispatchSlot = Rc<RefCell<Option<Box<dyn FnMut()>>>>;

pub trait Component: Sized + 'static {
    type Event: 'static;
    type State: Default + 'static;
    fn handle(
        msg: Self::Event,
        model: &mut Self::State,
        sender: Sender<Self::Event>,
    ) -> ComponentOutcome;
    fn update(&self, model: &Self::State);
    fn new(parent: &impl CompositeExt, sender: Sender<Self::Event>) -> Self;
    fn mount(parent: &impl CompositeExt) -> ComponentMount {
        let (channel, receiver) = mpsc::channel::<Self::Event>();
        let dispatch_slot: ComponentDispatchSlot = Rc::new(RefCell::new(None));
        let app = parent.app();
        let app_ptr = NonNull::new(app.as_raw()).expect("FOX application pointer was null");
        // The chore and wakeup callbacks need this scheduler, and the
        // scheduler needs the pointers those registrations return. Build it
        // with `new_cyclic` so both pointers are `NonNull` before any
        // `Arc` is shared. A re-entrant callback during registration cannot
        // upgrade the weak yet, and the dispatch slot is still empty.
        let scheduler = Arc::new_cyclic(|weak| {
            let chore_context =
                component_callback_context(dispatch_slot.clone(), Weak::clone(weak), true);
            let chore = NonNull::new(unsafe {
                FXApp_add_chore(
                    app_ptr.as_ptr(),
                    Some(ctimer_callback::<crate::App>),
                    chore_context,
                    Some(drop_callback_context::<Box<dyn FnMut(crate::App) -> bool>>),
                )
            })
            .unwrap_or_else(|| {
                unsafe {
                    drop_callback_context::<Box<dyn FnMut(crate::App) -> bool>>(chore_context);
                }
                panic!("FOX failed to allocate a component chore");
            });
            let wakeup_context =
                component_callback_context(dispatch_slot.clone(), Weak::clone(weak), true);
            let wakeup = NonNull::new(unsafe {
                FXApp_add_wakeup(
                    app_ptr.as_ptr(),
                    Some(ctimer_callback::<crate::App>),
                    wakeup_context,
                    Some(drop_callback_context::<Box<dyn FnMut(crate::App) -> bool>>),
                )
            });
            let Some(wakeup) = wakeup else {
                unsafe {
                    FXApp_remove_chore(app_ptr.as_ptr(), chore.as_ptr());
                }
                panic!("FOX failed to allocate a component wakeup source");
            };
            Mutex::new(ComponentScheduler {
                app: app_ptr,
                chore,
                wakeup,
                ui_thread: thread::current().id(),
                active: true,
                scheduled: false,
            })
        });
        let mount = ComponentMount {
            scheduler: scheduler.clone(),
            _not_send: PhantomData,
        };
        let sender = ComponentSender {
            channel,
            scheduler: Arc::downgrade(&scheduler),
        };
        let view = Self::new(parent, sender.clone());
        let mut model = Self::State::default();
        view.update(&model);
        *dispatch_slot.borrow_mut() = Some(Box::new(move || {
            let mut changed = false;
            while let Ok(msg) = receiver.try_recv() {
                match Self::handle(msg, &mut model, sender.clone()) {
                    ComponentOutcome::Unchanged => {}
                    ComponentOutcome::Changed => changed = true,
                    ComponentOutcome::Stop => {
                        deactivate_component_scheduler(&scheduler);
                        break;
                    }
                }
            }
            if changed {
                view.update(&model);
            }
        }));
        mount
    }
    fn run(name: &str, vendor: &str, title: &str, width: i32, height: i32) -> i32 {
        let app = crate::App::new(name, vendor);
        let win = crate::MainWindow::new(&app, title, width, height);
        let _mount = Self::mount(&win);
        win.show();
        app.run()
    }
}

fn component_callback_context(
    dispatch_slot: ComponentDispatchSlot,
    scheduler: Weak<Mutex<ComponentScheduler>>,
    clear_scheduled: bool,
) -> *mut c_void {
    let callback: Box<dyn FnMut(crate::App) -> bool> = Box::new(move |_| {
        if let Some(scheduler) = scheduler.upgrade() {
            let mut scheduler = scheduler.lock().unwrap();
            if !scheduler.active {
                return true;
            }
            if clear_scheduled {
                scheduler.scheduled = false;
            }
        }
        // A modal loop inside handle() re-enters this callback. The outer
        // dispatch is already draining the channel, so skip instead of panicking.
        if let Ok(mut slot) = dispatch_slot.try_borrow_mut()
            && let Some(dispatch) = slot.as_mut()
        {
            dispatch();
        }
        true
    });
    Box::into_raw(Box::new(callback)) as *mut c_void
}
