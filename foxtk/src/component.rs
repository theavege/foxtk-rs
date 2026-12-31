//! Component runtime.
//!
//! `handle` takes the event, the model, and a sender. It has no `&self`.
//! `update` writes the view from the model. That split stays.

use {
    super::{
        ctimer_callback, drop_callback_context,
        prelude::{CompositeExt, ObjectExt},
    },
    foxtk_sys::*,
    std::{
        cell::RefCell,
        ffi::c_void,
        ptr::NonNull,
        rc::Rc,
        sync::{
            Arc, Mutex, Weak,
            mpsc::{self, Sender as ChannelSender},
        },
        thread::{self, ThreadId},
    },
};

/// Why an event could not be sent to a mounted component.
pub enum ComponentSendError<E> {
    /// The component has stopped or its receiver has been dropped.
    Disconnected(E),
    /// FOX rejected the cross-thread wakeup. The event was not enqueued.
    WakeupFailed(E),
}

impl<E> std::fmt::Debug for ComponentSendError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disconnected(_) => formatter.write_str("Disconnected(..)"),
            Self::WakeupFailed(_) => formatter.write_str("WakeupFailed(..)"),
        }
    }
}

impl<E> std::fmt::Display for ComponentSendError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disconnected(_) => formatter.write_str("component is no longer mounted"),
            Self::WakeupFailed(_) => formatter.write_str("FOX failed to wake the UI thread"),
        }
    }
}

impl<E: std::fmt::Debug> std::error::Error for ComponentSendError<E> {}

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
    pub fn send(&self, message: E) -> Result<(), ComponentSendError<E>> {
        let Some(scheduler) = self.scheduler.upgrade() else {
            return Err(ComponentSendError::Disconnected(message));
        };
        let mut scheduler = scheduler.lock().unwrap();
        if !scheduler.active {
            return Err(ComponentSendError::Disconnected(message));
        }
        if thread::current().id() == scheduler.ui_thread {
            self.channel
                .send(message)
                .map_err(|error| ComponentSendError::Disconnected(error.0))?;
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
            // The UI callback takes this lock before draining the channel, so
            // it cannot run until after the event has been enqueued below.
            let signaled = unsafe { FXWakeup_signal(scheduler.wakeup.as_ptr()) != 0 };
            if !signaled {
                return Err(ComponentSendError::WakeupFailed(message));
            }
            scheduler.scheduled = true;
        }
        self.channel
            .send(message)
            .map_err(|error| ComponentSendError::Disconnected(error.0))
    }
}

pub type Sender<E> = ComponentSender<E>;

/// An owned scheduler reference to FOX's application.
///
/// The pointer may be transported with the scheduler, but every FFI call that
/// uses it is made on the UI thread. This wrapper deliberately does not make
/// [`crate::App`] itself cross-threadable.
#[derive(Clone, Copy)]
struct SchedulerApp(NonNull<FXApp>);

impl SchedulerApp {
    fn as_ptr(&self) -> *mut FXApp {
        self.0.as_ptr()
    }
}

// The pointer is only transported inside `ComponentScheduler`. FOX application
// calls performed through it are serialized on the component UI thread.
unsafe impl Send for SchedulerApp {}

/// An owned scheduler reference to FOX's component chore.
///
/// The chore is installed and removed on the UI thread. The pointer may be
/// transported by the scheduler because it is protected by the scheduler mutex,
/// but it is never used to call FOX from a worker.
#[derive(Clone, Copy)]
struct SchedulerChore(NonNull<FXChore>);

impl SchedulerChore {
    fn as_ptr(&self) -> *mut FXChore {
        self.0.as_ptr()
    }
}

unsafe impl Send for SchedulerChore {}

/// An owned scheduler reference to FOX's cross-thread wakeup source.
///
/// `FXWakeup_signal` is the supported cross-thread operation; it is implemented
/// with an event or pipe write and may be called from workers. The app-owned
/// registration and removal operations remain UI-thread operations.
#[derive(Clone, Copy)]
struct SchedulerWakeup(NonNull<FXWakeup>);

impl SchedulerWakeup {
    fn as_ptr(&self) -> *mut FXWakeup {
        self.0.as_ptr()
    }
}

unsafe impl Send for SchedulerWakeup {}

/// FOX pointers for one mounted component.
///
/// `NonNull` keeps the provenance of the pointers FOX returned. A `usize`
/// would drop it. All three are set before the scheduler is shared, and
/// they are used only while `active` is set. The wrappers above encode the
/// limited operations and thread affinity that are valid for each pointer.
struct ComponentScheduler {
    app: SchedulerApp,
    chore: SchedulerChore,
    wakeup: SchedulerWakeup,
    ui_thread: ThreadId,
    active: bool,
    scheduled: bool,
}

impl ComponentScheduler {
    /// Called only from registered FOX callbacks.
    ///
    /// Callback entry is serialized by the scheduler mutex. Inactive schedulers
    /// must not dispatch again, and callbacks which represent an installed
    /// chore/wakeup clear the pending scheduling bit.
    fn enter_callback(&mut self, clear_scheduled: bool) -> bool {
        if !self.active {
            return false;
        }
        if clear_scheduled {
            self.scheduled = false;
        }
        true
    }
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
    // Mount/Stop ownership guarantees this call is made on the UI thread.
    // Scheduler deactivation first removes callbacks from scheduler state;
    // the following FOX removals may then be performed safely on the UI thread.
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

// Keep a continuously producing component from monopolizing FOX's UI loop.
// The remaining messages are picked up by a chore on the next loop turn.
const MAX_EVENTS_PER_DISPATCH: usize = 64;

fn schedule_component_chore(scheduler: &Arc<Mutex<ComponentScheduler>>) {
    let mut scheduler = scheduler.lock().unwrap();
    if !scheduler.active || scheduler.scheduled {
        return;
    }
    scheduler.scheduled = true;
    unsafe {
        FXApp_schedule_chore(scheduler.app.as_ptr(), scheduler.chore.as_ptr());
    }
}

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
                app: SchedulerApp(app_ptr),
                chore: SchedulerChore(chore),
                wakeup: SchedulerWakeup(wakeup),
                ui_thread: thread::current().id(),
                active: true,
                scheduled: false,
            })
        });
        let mount = ComponentMount {
            scheduler: scheduler.clone(),
            _not_send: crate::UiThread::new(),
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
            let mut processed = 0;
            while processed < MAX_EVENTS_PER_DISPATCH {
                let Ok(msg) = receiver.try_recv() else {
                    break;
                };
                processed += 1;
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
            if processed == MAX_EVENTS_PER_DISPATCH {
                schedule_component_chore(&scheduler);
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

/// Builds the opaque context owned by one FOX callback registration.
///
/// Entry and dispatch scheduling are intentionally separate: callback entry
/// updates scheduler state under the scheduler mutex, while the UI-thread
/// dispatch slot performs component work. Modal re-entry may reach this
/// function again; dispatch slot borrowing defers that pass to another chore
/// rather than re-entering the component handle.
fn component_callback_context(
    dispatch_slot: ComponentDispatchSlot,
    scheduler: Weak<Mutex<ComponentScheduler>>,
    clear_scheduled: bool,
) -> *mut c_void {
    let callback: Box<dyn FnMut(crate::App) -> bool> = Box::new(move |_| {
        let Some(scheduler) = scheduler.upgrade() else {
            return true;
        };
        {
            let mut scheduler = scheduler.lock().unwrap();
            if !scheduler.enter_callback(clear_scheduled) {
                return true;
            }
        }
        // A modal loop inside handle() re-enters this callback. The outer
        // dispatch is already draining the channel. Defer another pass so the
        // re-entrant callback cannot consume the only wakeup for queued work.
        match dispatch_slot.try_borrow_mut() {
            Ok(mut slot) => {
                if let Some(dispatch) = slot.as_mut() {
                    dispatch();
                }
            }
            Err(_) => schedule_component_chore(&scheduler),
        }
        true
    });
    Box::into_raw(Box::new(callback)) as *mut c_void
}
