use super::*;
use std::cell::RefCell;
use windows_sys::Win32::{
    System::LibraryLoader::GetModuleHandleW,
    UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
};

struct DropWindow<'a> {
    cancellation: &'a Cancellation,
    deadline: std::time::Instant,
    paths: RefCell<Option<Vec<PathBuf>>>,
}

struct DropHandle(HDROP);
impl Drop for DropHandle {
    fn drop(&mut self) {
        unsafe {
            DragFinish(self.0);
        }
    }
}

fn paths(drop: &DropHandle) -> Result<Vec<PathBuf>, &'static str> {
    let count = unsafe { DragQueryFileW(drop.0, u32::MAX, ptr::null_mut(), 0) };
    if !(1..=32).contains(&count) {
        return Err("invalid-file");
    }
    let mut paths = Vec::with_capacity(count as usize);
    for index in 0..count {
        let len = unsafe { DragQueryFileW(drop.0, index, ptr::null_mut(), 0) };
        if len == 0 || len >= 32768 {
            return Err("invalid-path");
        }
        let mut path = vec![0u16; len as usize + 1];
        if unsafe { DragQueryFileW(drop.0, index, path.as_mut_ptr(), len + 1) } != len {
            return Err("invalid-path");
        }
        paths.push(PathBuf::from(std::ffi::OsString::from_wide(
            &path[..len as usize],
        )));
    }
    Ok(paths)
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    word: WPARAM,
    arg: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_NCCREATE {
            let structure = &*(arg as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, structure.lpCreateParams as isize);
        }
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const DropWindow<'_>;
        if !state.is_null() {
            let state = &*state;
            match message {
                WM_DROPFILES => {
                    let drop = DropHandle(word as HDROP);
                    let selected = paths(&drop).unwrap_or_default();
                    if state.cancellation.live().is_ok() {
                        *state.paths.borrow_mut() = Some(selected);
                    }
                    return 0;
                }
                WM_CLOSE => {
                    *state.paths.borrow_mut() = Some(Vec::new());
                    return 0;
                }
                WM_TIMER => return 0,
                WM_NCDESTROY => {
                    SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                }
                _ => {}
            }
        }
        DefWindowProcW(window, message, word, arg)
    }
}

pub(in crate::windows) fn choose(
    stop: crate::cancellation::SessionStop,
    operation: Arc<AtomicBool>,
) -> Result<Vec<PathBuf>, &'static str> {
    if cfg!(test) {
        return Err("file-test-ui-disabled");
    }
    let cancellation = Cancellation {
        session: Arc::new(AtomicBool::new(false)),
        operation,
        authority: stop,
    };
    cancellation.live()?;
    super::super::input::ordinary_desktop()?;
    let _owner = super::super::input_owner::InputOwner::acquire()?;
    let state = DropWindow {
        cancellation: &cancellation,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(60),
        paths: RefCell::new(None),
    };
    unsafe {
        let module = GetModuleHandleW(ptr::null());
        let class = WNDCLASSW {
            hInstance: module,
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("PalisadeAssistDropSurface"),
            ..zeroed()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WS_EX_TOPMOST,
            class.lpszClassName,
            w!("Palisade Assist | Drop up to 32 files"),
            WS_CAPTION | WS_SYSMENU,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            525,
            190,
            ptr::null_mut(),
            ptr::null_mut(),
            module,
            (&state as *const DropWindow<'_>).cast(),
        );
        if window.is_null() {
            return Err("file-dialog-failed");
        }
        let label = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Drag local files here. You will review them before anything is sent."),
            WS_CHILD | WS_VISIBLE,
            18,
            35,
            470,
            55,
            window,
            ptr::null_mut(),
            module,
            ptr::null(),
        );
        if label.is_null()
            || SetTimer(window, 1, 50, None) == 0
            || !super::super::lifecycle::show_required_window(window, true)
        {
            DestroyWindow(window);
            return Err("file-dialog-failed");
        }
        DragAcceptFiles(window, 1);
        SetForegroundWindow(window);
        let mut message: MSG = zeroed();
        while state.paths.borrow().is_none()
            && std::time::Instant::now() < state.deadline
            && cancellation.live().is_ok()
            && super::super::input::ordinary_desktop().is_ok()
            && GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0
        {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        DragAcceptFiles(window, 0);
        KillTimer(window, 1);
        DestroyWindow(window);
    }
    cancellation.live()?;
    state
        .paths
        .into_inner()
        .filter(|paths| !paths.is_empty())
        .ok_or("transfer-cancelled")
}

pub(in crate::windows) fn summarize(
    paths: &[PathBuf],
    authorize: impl Fn() -> Result<(), &'static str>,
) -> Result<String, &'static str> {
    let mut summary = String::new();
    for path in paths {
        authorize()?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("invalid-file")?;
        if ["lnk", "url", "website", "library-ms", "search-ms"]
            .iter()
            .any(|ext| {
                path.extension()
                    .is_some_and(|value| value.eq_ignore_ascii_case(ext))
            })
        {
            return Err("invalid-file");
        }
        let parent = ParentGuard::open(path)?;
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(parent.destination(path.file_name().ok_or("invalid-file")?)?)
            .map_err(|_| "source-unavailable")?;
        parent.verify_file(&file, path.file_name().ok_or("invalid-file")?)?;
        let stat = file.metadata().map_err(|_| "source-unavailable")?;
        if !stat.is_file()
            || stat.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || stat.len() > 256 * 1024 * 1024
        {
            return Err("invalid-file");
        }
        Metadata {
            name: name.into(),
            size: stat.len(),
            sha256: "0".repeat(64),
        }
        .validate()?;
        summary.push_str(&format!("\r\n{name} ({size} bytes)", size = stat.len()));
    }
    Ok(summary)
}
