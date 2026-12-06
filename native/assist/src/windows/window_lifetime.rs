//! Observe the lifetime of the selected window in its original process/thread.
use crate::cleanup::RetainedWorker;
use std::{
    cell::RefCell,
    ptr::null_mut,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::HWND as RawWindow,
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::{
            DispatchMessageW, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, GetWindowThreadProcessId,
            IsWindow, MSG, PM_REMOVE, PeekMessageW, WINEVENT_OUTOFCONTEXT,
        },
    },
};

#[derive(Default)]
struct Lifetime {
    closed: AtomicBool,
}
impl Lifetime {
    fn terminate(&self) {
        self.closed.store(true, Ordering::Release);
    }
    fn live(&self) -> bool {
        !self.closed.load(Ordering::Acquire)
    }
}
struct CloseOnExit(Arc<Lifetime>);
impl Drop for CloseOnExit {
    fn drop(&mut self) {
        self.0.terminate();
    }
}

thread_local! {
    static WINDOW_WITNESS: RefCell<Option<(usize, Arc<Lifetime>)>> = const { RefCell::new(None) };
}

struct WindowEvents(HWINEVENTHOOK);
impl WindowEvents {
    fn new(raw: usize, lifetime: Arc<Lifetime>) -> Result<Self, &'static str> {
        let mut owner = 0;
        let thread = unsafe { GetWindowThreadProcessId(raw as RawWindow, &mut owner) };
        if thread == 0 || owner == 0 {
            return Err("source-unavailable");
        }
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_DESTROY,
                null_mut(),
                Some(Self::changed),
                owner,
                thread,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_null() {
            return Err("source-unavailable");
        }
        WINDOW_WITNESS.with_borrow_mut(|entry| *entry = Some((raw, lifetime)));
        Ok(Self(hook))
    }

    unsafe extern "system" fn changed(
        _: HWINEVENTHOOK,
        _: u32,
        window: RawWindow,
        object: i32,
        child: i32,
        _: u32,
        _: u32,
    ) {
        if object == 0 && child == 0 {
            WINDOW_WITNESS.with_borrow(|entry| {
                if let Some((raw, lifetime)) = entry
                    && *raw == window as usize
                {
                    lifetime.terminate();
                }
            });
        }
    }

    fn dispatch(&self) {
        let mut message = MSG::default();
        for _ in 0..32 {
            if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                break;
            }
            unsafe { DispatchMessageW(&message) };
        }
    }
}
impl Drop for WindowEvents {
    fn drop(&mut self) {
        unsafe { UnhookWinEvent(self.0) };
        WINDOW_WITNESS.with_borrow_mut(|entry| *entry = None);
    }
}

pub(super) struct WindowLifetime {
    lifetime: Arc<Lifetime>,
    shutdown: Option<mpsc::Sender<()>>,
    worker: RetainedWorker,
}
impl WindowLifetime {
    pub(super) fn open(window: usize) -> Result<Self, &'static str> {
        let (start, started) = mpsc::sync_channel(1);
        let (shutdown, stop) = mpsc::channel();
        let lifetime = Arc::new(Lifetime::default());
        let witness = lifetime.clone();
        let worker = thread::Builder::new()
            .name("palisade-source-lifetime".into())
            .spawn(move || {
                let _closed = CloseOnExit(witness.clone());
                let events = WindowEvents::new(window, witness.clone())?;
                events.dispatch();
                if start.send(()).is_ok() {
                    while let Err(mpsc::RecvTimeoutError::Timeout) =
                        stop.recv_timeout(Duration::from_millis(25))
                    {
                        events.dispatch();
                        if !witness.live() || unsafe { IsWindow(window as RawWindow) } == 0 {
                            witness.terminate();
                            break;
                        }
                    }
                }
                Ok(())
            })
            .map_err(|_| "source-unavailable")?;
        let owned = Self {
            lifetime,
            shutdown: Some(shutdown),
            worker: RetainedWorker::new(worker),
        };
        if started.recv_timeout(Duration::from_millis(1500)).is_err() || !owned.live() {
            return Err("source-unavailable");
        }
        Ok(owned)
    }
    pub(super) fn live(&self) -> bool {
        self.lifetime.live()
    }
}
impl Drop for WindowLifetime {
    fn drop(&mut self) {
        self.lifetime.terminate();
        drop(self.shutdown.take());
        // The native root/source Stop event is independent of this worker.
        // A dead source cannot delay admission fencing while the OS releases
        // the event subscription.
        if self.worker.is_finished() {
            let _ = self.worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_terminal_window_witness_cannot_be_revived_or_clear_a_successor() {
        let old = Arc::new(Lifetime::default());
        let closed = CloseOnExit(old.clone());
        let next = Lifetime::default();
        old.terminate();
        drop(closed);
        assert!(!old.live());
        assert!(next.live());
    }

    #[test]
    fn destroying_an_owned_fixture_window_closes_only_its_witness() {
        use std::time::Instant;
        use windows_sys::{Win32::UI::WindowsAndMessaging::*, core::w};

        struct Fixture(usize);
        impl Fixture {
            fn new() -> Self {
                let raw = unsafe {
                    CreateWindowExW(
                        0,
                        w!("STATIC"),
                        w!("Palisade synthetic source witness"),
                        WS_POPUP,
                        0,
                        0,
                        64,
                        64,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    )
                };
                assert!(!raw.is_null());
                unsafe { ShowWindow(raw, SW_SHOWNOACTIVATE) };
                Self(raw as usize)
            }
        }
        impl Drop for Fixture {
            fn drop(&mut self) {
                assert_ne!(unsafe { DestroyWindow(self.0 as _) }, 0);
            }
        }

        let source = Fixture::new();
        let witness = WindowLifetime::open(source.0).unwrap();
        assert!(witness.live());
        drop(source);
        let replacement = Fixture::new();
        let next = WindowLifetime::open(replacement.0).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while witness.live() && Instant::now() < until {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!witness.live());
        assert!(next.live());
    }
}
