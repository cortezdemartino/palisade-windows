//! No keystroke contents are retained. In terminal mode any non-endpoint input
//! terminates control. In shared-control observe mode it only records the time
//! of the host's last input, for host priority; it never stops anything.
use std::{
    cell::RefCell,
    ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*, System::LibraryLoader::GetModuleHandleW,
    System::SystemInformation::GetTickCount64, UI::WindowsAndMessaging::*,
};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Terminal,
    Observe,
}
thread_local! { static CONTEXT: RefCell<Option<(Arc<AtomicBool>,usize,Mode)>> = const {RefCell::new(None)}; }
/// Tick (ms) of the host's last non-endpoint input seen in observe mode; 0 = none.
static LAST_HOST_INPUT: AtomicU64 = AtomicU64::new(0);
/// Tick (ms) of the host's last observed input, or 0 if none was observed.
pub(crate) fn last_host_input() -> u64 {
    LAST_HOST_INPUT.load(Ordering::SeqCst)
}
pub(crate) fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}
pub struct ActivityMonitor {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    _slot: ActivitySlot,
}
static ACTIVE: AtomicBool = AtomicBool::new(false);
pub(crate) struct ActivitySlot;
impl ActivitySlot {
    pub(crate) fn acquire() -> Result<Self, &'static str> {
        ACTIVE
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "activity-monitor-busy")?;
        Ok(Self)
    }
}
impl Drop for ActivitySlot {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::SeqCst);
    }
}
impl ActivityMonitor {
    /// Terminal mode: the first non-endpoint input sets `stop`.
    pub fn start(stop: Arc<AtomicBool>, tag: usize) -> Result<Self, &'static str> {
        Self::start_mode(stop, tag, Mode::Terminal)
    }
    /// Shared-control observe mode: records host input time and never stops.
    /// Dropping the monitor ends observation. Hook loss only weakens priority.
    pub fn observe(tag: usize) -> Result<Self, &'static str> {
        LAST_HOST_INPUT.store(0, Ordering::SeqCst);
        Self::start_mode(Arc::new(AtomicBool::new(false)), tag, Mode::Observe)
    }
    fn start_mode(stop: Arc<AtomicBool>, tag: usize, mode: Mode) -> Result<Self, &'static str> {
        let slot = ActivitySlot::acquire()?;
        let (ready, receive) = mpsc::sync_channel(1);
        let flag = stop.clone();
        let worker = thread::spawn(move || unsafe {
            CONTEXT.with(|ctx| *ctx.borrow_mut() = Some((flag.clone(), tag, mode)));
            let module = GetModuleHandleW(ptr::null());
            let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0);
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), module, 0);
            let timer = SetTimer(ptr::null_mut(), 0, 25, None);
            let ok = !keyboard.is_null() && !mouse.is_null() && timer != 0;
            let _ = ready.send(ok);
            let mut message = std::mem::zeroed();
            while ok
                && !flag.load(Ordering::SeqCst)
                && GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0
            {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            flag.store(true, Ordering::SeqCst);
            if !keyboard.is_null() {
                UnhookWindowsHookEx(keyboard);
            }
            if !mouse.is_null() {
                UnhookWindowsHookEx(mouse);
            }
            if timer != 0 {
                KillTimer(ptr::null_mut(), timer);
            }
            CONTEXT.with(|ctx| *ctx.borrow_mut() = None);
        });
        if !receive
            .recv_timeout(Duration::from_secs(3))
            .unwrap_or(false)
        {
            stop.store(true, Ordering::SeqCst);
            let _ = worker.join();
            return Err("activity-monitor-unavailable");
        }
        Ok(Self {
            stop,
            worker: Some(worker),
            _slot: slot,
        })
    }
}
impl Drop for ActivityMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn observe(own: bool, tag: usize) {
    CONTEXT.with(|ctx| {
        if let Some((stop, expected, mode)) = &*ctx.borrow() {
            if !own || tag != *expected {
                match mode {
                    Mode::Terminal => stop.store(true, Ordering::SeqCst),
                    // Never zero, so "observed" stays distinguishable from "none".
                    Mode::Observe => LAST_HOST_INPUT.store(now_ms().max(1), Ordering::SeqCst),
                }
            }
        }
    });
}
unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let event = &*(lparam as *const KBDLLHOOKSTRUCT);
            observe(event.flags & LLKHF_INJECTED != 0, event.dwExtraInfo);
        }
        CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
    }
}
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let event = &*(lparam as *const MSLLHOOKSTRUCT);
            observe(event.flags & LLMHF_INJECTED != 0, event.dwExtraInfo);
        }
        CallNextHookEx(ptr::null_mut(), code, wparam, lparam)
    }
}
