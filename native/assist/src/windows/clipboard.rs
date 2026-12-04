//! Native text and registered PNG clipboard boundary. The resource owner calls
//! these functions after protected local consent; no clipboard primitive is
//! exposed to a renderer or accepted as remote authorization.
use super::{input::ordinary_desktop, input_owner::InputOwner};
use std::{mem::size_of, ptr};
use windows_sys::{
    Win32::{
        Foundation::{GetLastError, GlobalFree, HGLOBAL, HWND, SetLastError, WAIT_FAILED},
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS,
            DeleteDC, GetDIBits, GetObjectW,
        },
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
                RemoveClipboardFormatListener, SetClipboardData,
            },
            Memory::{
                GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
            },
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, HWND_MESSAGE, MSG,
            MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
            WM_CLIPBOARDUPDATE, WM_QUIT,
        },
    },
    core::w,
};
use zeroize::Zeroizing;

const TEXT_BYTES: usize = 65_536;
const MAX_UNITS: usize = TEXT_BYTES + 1;
const MAX_MEMORY: usize = MAX_UNITS * size_of::<u16>();
// Win32 CF_UNICODETEXT. The generated constant resides in the otherwise unused
// OLE module; this adapter supports no OLE or rich clipboard formats.
const UNICODE_TEXT: u32 = 13;

fn validate_text(text: &str) -> Result<(), &'static str> {
    if text.is_empty() || text.len() > TEXT_BYTES || text.contains('\0') {
        return Err("invalid-clipboard-text");
    }
    Ok(())
}

fn encode_text(text: &str) -> Result<Zeroizing<Vec<u16>>, &'static str> {
    validate_text(text)?;
    Ok(Zeroizing::new(text.encode_utf16().chain(Some(0)).collect()))
}

fn decode_text(units: &[u16]) -> Result<Zeroizing<String>, &'static str> {
    if units.is_empty() || units.len() > MAX_UNITS {
        return Err("invalid-clipboard-text");
    }
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .ok_or("invalid-clipboard-text")?;
    let text =
        Zeroizing::new(String::from_utf16(&units[..end]).map_err(|_| "invalid-clipboard-text")?);
    validate_text(&text)?;
    Ok(text)
}

fn authorize_operation(
    authorize: &impl Fn() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    authorize()?;
    if !cfg!(feature = "native-resources") {
        return Err("native-resources-disabled");
    }
    // Unit builds may validate the pure codec and refusal paths, never access
    // the developer's clipboard, even when all native features are compiled.
    if cfg!(test) {
        return Err("clipboard-test-os-disabled");
    }
    ordinary_desktop()?;
    Ok(())
}

// Cleanup results are evaluated in order before entering this function. Never
// use `?` between independent cleanup attempts: a failed unlock/close must not
// suppress closing the clipboard or destroying its owned message-only window.
fn finalize_action<T, const N: usize>(
    action: Result<T, &'static str>,
    cleanup: [Result<(), &'static str>; N],
) -> Result<T, &'static str> {
    match cleanup.into_iter().find_map(Result::err) {
        Some(error) => Err(error),
        None => action,
    }
}

struct ClipboardWindow(HWND);
impl ClipboardWindow {
    fn close(mut self) -> Result<(), &'static str> {
        if unsafe { DestroyWindow(self.0) } == 0 {
            return Err("clipboard-owner-cleanup-failed");
        }
        self.0 = ptr::null_mut();
        Ok(())
    }
    fn create() -> Result<Self, &'static str> {
        // SAFETY: STATIC is a system class; this hidden message-only window is
        // owned and destroyed on this thread. It exposes no UI or remote API.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!("Palisade Assist clipboard owner"),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if window.is_null() {
            return Err("clipboard-owner-unavailable");
        }
        Ok(Self(window))
    }
}
impl Drop for ClipboardWindow {
    fn drop(&mut self) {
        // SAFETY: this is our own same-thread message-only window, and the
        // clipboard-open guard has already closed before this owner is dropped.
        if !self.0.is_null() {
            unsafe { DestroyWindow(self.0) };
        }
    }
}

struct OpenedClipboard {
    opened: bool,
}
impl OpenedClipboard {
    fn open(
        owner: &ClipboardWindow,
        authorize: &impl Fn() -> Result<(), &'static str>,
    ) -> Result<Self, &'static str> {
        for attempt in 0..3 {
            authorize_operation(authorize)?;
            // SAFETY: the owner stays alive until this guard closes the clipboard.
            if unsafe { OpenClipboard(owner.0) } != 0 {
                return Ok(Self { opened: true });
            }
            if attempt < 2 {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        Err("clipboard-busy")
    }
    fn close(mut self) -> Result<(), &'static str> {
        // SAFETY: paired with this guard's successful same-thread open. A
        // failed close is returned as a failure even if Drop's retry succeeds.
        if unsafe { CloseClipboard() } == 0 {
            return Err("clipboard-close-failed");
        }
        self.opened = false;
        Ok(())
    }
}
impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: paired with one successful OpenClipboard on this thread.
        if self.opened {
            unsafe { CloseClipboard() };
        }
    }
}

struct LockedGlobal {
    handle: HGLOBAL,
    pointer: *mut u16,
    locked: bool,
}
impl LockedGlobal {
    fn lock(handle: HGLOBAL) -> Result<Self, &'static str> {
        // SAFETY: a clipboard-owned or locally allocated HGLOBAL. Its bounded
        // size is checked before the returned pointer is used as a UTF-16 slice.
        let pointer = unsafe { GlobalLock(handle) }.cast::<u16>();
        if pointer.is_null() {
            return Err("clipboard-memory-unavailable");
        }
        let guard = Self {
            handle,
            pointer,
            locked: true,
        };
        if pointer.align_offset(std::mem::align_of::<u16>()) != 0 {
            return finalize_action(Err("invalid-clipboard-text"), [guard.unlock()]);
        }
        Ok(guard)
    }
    fn unlock(mut self) -> Result<(), &'static str> {
        // GlobalUnlock returns zero both for the final successful unlock and
        // for failure; a reset last-error distinguishes those cases.
        unsafe { SetLastError(0) };
        if unsafe { GlobalUnlock(self.handle) } == 0 && unsafe { GetLastError() } != 0 {
            return Err("clipboard-unlock-failed");
        }
        self.locked = false;
        Ok(())
    }
}
impl Drop for LockedGlobal {
    fn drop(&mut self) {
        if self.locked {
            // SAFETY: an error/unwind path still owns this one successful lock.
            unsafe { GlobalUnlock(self.handle) };
        }
    }
}

struct OwnedGlobal {
    handle: HGLOBAL,
    bytes: usize,
}
impl OwnedGlobal {
    fn allocate(bytes: usize, limit: usize) -> Result<Self, &'static str> {
        if !(1..=limit).contains(&bytes) {
            return Err("clipboard-size-invalid");
        }
        // SAFETY: bounded allocation with the flags required by SetClipboardData.
        let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes) };
        if handle.is_null() {
            return Err("clipboard-memory-unavailable");
        }
        Ok(Self { handle, bytes })
    }
    fn close(mut self) -> Result<(), &'static str> {
        if self.handle.is_null() {
            return Ok(());
        }
        // Attempt both wiping/unlocking and freeing. An earlier failed cleanup
        // stays failed even when later release or Drop's retry succeeds.
        let wiped = match LockedGlobal::lock(self.handle) {
            Ok(memory) => {
                // SAFETY: this owned, bounded allocation remains locked and has
                // never transferred to the system on this cleanup path.
                unsafe { ptr::write_bytes(memory.pointer.cast::<u8>(), 0, self.bytes) };
                memory.unlock()
            }
            Err("clipboard-unlock-failed") => Err("clipboard-unlock-failed"),
            Err(_) => Err("clipboard-memory-cleanup-failed"),
        };
        // SAFETY: only locally owned memory is freed. On failure the retained
        // handle remains available for Drop's best-effort unwind/retry path.
        let freed = if unsafe { GlobalFree(self.handle) }.is_null() {
            self.handle = ptr::null_mut();
            Ok(())
        } else {
            Err("clipboard-memory-cleanup-failed")
        };
        finalize_action(Ok(()), [wiped, freed])
    }
    fn transferred(&mut self) {
        self.handle = ptr::null_mut();
    }
}
impl Drop for OwnedGlobal {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: failed writes retain this allocation. Best-effort wiping
            // precedes freeing; a successful SetClipboardData transfers ownership
            // and clears our handle so the OS-owned object is never freed here.
            unsafe {
                let memory = GlobalLock(self.handle);
                if !memory.is_null() {
                    ptr::write_bytes(memory.cast::<u8>(), 0, self.bytes);
                    GlobalUnlock(self.handle);
                }
                GlobalFree(self.handle);
            }
        }
    }
}

/// Reads only one bounded plain Unicode text value after native local consent.
/// The caller must retain its exact grant, peer and cancellation binding in
/// `authorize`; it must not substitute a renderer-provided approval Boolean.
pub(crate) fn read_text(
    authorize: impl Fn() -> Result<(), &'static str>,
) -> Result<Zeroizing<String>, &'static str> {
    let bytes = read_format(UNICODE_TEXT, MAX_MEMORY, &authorize)?;
    if bytes.len() % size_of::<u16>() != 0 {
        return Err("invalid-clipboard-text");
    }
    let units = Zeroizing::new(
        bytes
            .chunks_exact(2)
            .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>(),
    );
    let text = decode_text(&units)?;
    authorize_operation(&authorize)?;
    Ok(text)
}

fn read_format(
    format: u32,
    limit: usize,
    authorize: &impl Fn() -> Result<(), &'static str>,
) -> Result<Zeroizing<Vec<u8>>, &'static str> {
    authorize_operation(authorize)?;
    let _input_exclusion = InputOwner::acquire()?;
    authorize_operation(authorize)?;
    let owner = ClipboardWindow::create()?;
    let clipboard = match OpenedClipboard::open(&owner, authorize) {
        Ok(clipboard) => clipboard,
        Err(error) => return finalize_action(Err(error), [owner.close()]),
    };
    let copied = (|| {
        authorize_operation(authorize)?;
        if unsafe { IsClipboardFormatAvailable(format) } == 0 {
            return Err("clipboard-format-unavailable");
        }
        // GetClipboardData may wait for another application's delayed rendering.
        // Retain the resource worker through this OS call; cancellation is checked
        // before inspecting bytes and before returning any copied text.
        let handle = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            return Err("clipboard-format-unavailable");
        }
        authorize_operation(authorize)?;
        let size = unsafe { GlobalSize(handle) };
        if !(1..=limit).contains(&size) {
            return Err("clipboard-size-invalid");
        }
        let memory = LockedGlobal::lock(handle)?;
        let copied = (|| {
            if unsafe { GlobalSize(handle) } != size {
                return Err("clipboard-size-invalid");
            }
            // SAFETY: clipboard is open; HGLOBAL is locked, aligned and bounded.
            // Copy before unlocking; never free the system's clipboard object.
            let mut bytes = Zeroizing::new(Vec::new());
            bytes
                .try_reserve_exact(size)
                .map_err(|_| "clipboard-memory-unavailable")?;
            let source = unsafe { std::slice::from_raw_parts(memory.pointer.cast::<u8>(), size) };
            bytes.extend_from_slice(source);
            Ok(bytes)
        })();
        finalize_action(copied, [memory.unlock()])
    })();
    finalize_action(copied, [clipboard.close(), owner.close()])
}

/// Replaces clipboard text only after the exact native Copy action. Other
/// formats are not exposed. Allocation/encoding precede EmptyClipboard, but
/// Windows does not promise an atomic restore if SetClipboardData then fails.
pub(crate) fn write_text(
    text: &str,
    authorize: impl Fn() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    authorize_operation(&authorize)?;
    let units = encode_text(text)?;
    let bytes = Zeroizing::new(
        units
            .iter()
            .flat_map(|unit| unit.to_ne_bytes())
            .collect::<Vec<_>>(),
    );
    write_format(UNICODE_TEXT, &bytes, MAX_MEMORY, &authorize)
}

fn write_format(
    format: u32,
    bytes: &[u8],
    limit: usize,
    authorize: &impl Fn() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    authorize_operation(authorize)?;
    let _input_exclusion = InputOwner::acquire()?;
    authorize_operation(authorize)?;
    let mut allocation = OwnedGlobal::allocate(bytes.len(), limit)?;
    let written = (|| {
        let memory = LockedGlobal::lock(allocation.handle)?;
        // SAFETY: the source length sized this uniquely owned, locked allocation;
        // both pointers are valid, bounded and nonoverlapping.
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), memory.pointer.cast::<u8>(), bytes.len())
        };
        memory.unlock()?;
        let owner = ClipboardWindow::create()?;
        let clipboard = match OpenedClipboard::open(&owner, authorize) {
            Ok(clipboard) => clipboard,
            Err(error) => return finalize_action(Err(error), [owner.close()]),
        };
        let written = (|| {
            authorize_operation(authorize)?;
            if unsafe { EmptyClipboard() } == 0 {
                return Err("clipboard-write-failed");
            }
            authorize_operation(authorize)?;
            // A synchronous OS call already entered cannot be retracted.
            // Cancellation prevents subsequent admission, not a fictional rollback.
            if unsafe { SetClipboardData(format, allocation.handle) }.is_null() {
                return Err("clipboard-write-failed");
            }
            allocation.transferred();
            Ok(())
        })();
        finalize_action(written, [clipboard.close(), owner.close()])
    })();
    finalize_action(written, [allocation.close()])?;
    authorize_operation(authorize)?;
    Ok(())
}

fn png_format() -> Result<u32, &'static str> {
    let format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    if format == 0 {
        Err("clipboard-format-unavailable")
    } else {
        Ok(format)
    }
}

/// Local, post-consent adapter for the Windows registered PNG format. Decode
/// only after releasing the clipboard lock and never accept a raw DIB as PNG.
pub fn read_png(
    authorize: impl Fn() -> Result<(), &'static str>,
) -> Result<crate::resource::image::CanonicalPng, &'static str> {
    authorize_operation(&authorize)?;
    let bytes = match read_format(
        png_format()?,
        crate::resource::image::MAX_ENCODED,
        &authorize,
    ) {
        Ok(bytes) => bytes,
        Err("clipboard-format-unavailable") => {
            let (width, height, mut pixels) = read_bitmap(&authorize)?;
            authorize_operation(&authorize)?;
            let image = crate::resource::image::encode_opaque_bitmap(width, height, &mut pixels)?;
            authorize_operation(&authorize)?;
            return Ok(image);
        }
        Err(error) => return Err(error),
    };
    authorize_operation(&authorize)?;
    let image = crate::resource::image::canonicalize_clipboard_storage(&bytes)?;
    authorize_operation(&authorize)?;
    Ok(image)
}

type BitmapPixels = (u32, u32, Zeroizing<Vec<u8>>);

fn read_bitmap(
    authorize: &impl Fn() -> Result<(), &'static str>,
) -> Result<BitmapPixels, &'static str> {
    const CF_BITMAP: u32 = 2;
    authorize_operation(authorize)?;
    let _input_exclusion = InputOwner::acquire()?;
    let owner = ClipboardWindow::create()?;
    let clipboard = match OpenedClipboard::open(&owner, authorize) {
        Ok(clipboard) => clipboard,
        Err(error) => return finalize_action(Err(error), [owner.close()]),
    };
    let copied = (|| {
        authorize_operation(authorize)?;
        // Windows can synthesize this borrowed HBITMAP from CF_DIB or CF_DIBV5.
        let bitmap = unsafe { GetClipboardData(CF_BITMAP) };
        if bitmap.is_null() {
            return Err("clipboard-format-unavailable");
        }
        authorize_operation(authorize)?;
        let mut meta = BITMAP::default();
        if unsafe {
            GetObjectW(
                bitmap,
                size_of::<BITMAP>() as i32,
                (&mut meta as *mut BITMAP).cast(),
            )
        } != size_of::<BITMAP>() as i32
        {
            return Err("invalid-image-dimensions");
        }
        let width = u32::try_from(meta.bmWidth).map_err(|_| "invalid-image-dimensions")?;
        let height = u32::try_from(meta.bmHeight).map_err(|_| "invalid-image-dimensions")?;
        if !crate::resource::image::dimensions(width, height) {
            return Err("invalid-image-dimensions");
        }
        let size = (width * height * 4) as usize;
        let mut pixels = Zeroizing::new(Vec::new());
        pixels
            .try_reserve_exact(size)
            .map_err(|_| "clipboard-memory-unavailable")?;
        pixels.resize(size, 0);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: meta.bmWidth,
                biHeight: -meta.bmHeight,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: size as u32,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        authorize_operation(authorize)?;
        let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        if dc.is_null() {
            return Err("clipboard-bitmap-unavailable");
        }
        let lines = unsafe {
            GetDIBits(
                dc,
                bitmap,
                0,
                height,
                pixels.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            )
        };
        let freed = if unsafe { DeleteDC(dc) } == 0 {
            Err("clipboard-owner-cleanup-failed")
        } else {
            Ok(())
        };
        if lines != meta.bmHeight
            || info.bmiHeader.biBitCount != 32
            || info.bmiHeader.biCompression != BI_RGB
            || info.bmiHeader.biWidth != meta.bmWidth
            || info.bmiHeader.biHeight != -meta.bmHeight
        {
            return finalize_action(Err("clipboard-bitmap-unavailable"), [freed]);
        }
        finalize_action(Ok((width, height, pixels)), [freed])
    })();
    finalize_action(copied, [clipboard.close(), owner.close()])
}

/// The value must have passed the bounded native codec. Authorization is
/// checked again immediately before copying on an ordinary desktop.
pub fn write_png(
    image: &crate::resource::image::CanonicalPng,
    authorize: impl Fn() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    authorize_operation(&authorize)?;
    write_format(
        png_format()?,
        image.bytes(),
        crate::resource::image::MAX_ENCODED,
        &authorize,
    )
}

/// Runs on a dedicated native resource thread. The adapter emits one coalesced
/// notification per queue batch with no clipboard content. The session owner
/// supplies live directional sync authorization and must retain/join the worker.
pub fn observe_changes(
    authorize: impl Fn() -> Result<(), &'static str>,
    changed: impl FnMut() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    observe_changes_ready(authorize, || Ok(()), changed)
}

pub(super) fn observe_changes_ready(
    authorize: impl Fn() -> Result<(), &'static str>,
    ready: impl FnOnce() -> Result<(), &'static str>,
    mut changed: impl FnMut() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    authorize_operation(&authorize)?;
    let owner = ClipboardWindow::create()?;
    if unsafe { AddClipboardFormatListener(owner.0) } == 0 {
        return finalize_action(Err("clipboard-listener-unavailable"), [owner.close()]);
    }
    let listener = ClipboardListener(owner.0);
    let observed = (|| {
        ready()?;
        loop {
            authorize_operation(&authorize)?;
            // Wake on messages. The short timeout only checks cancellation and
            // the desktop state. It does not poll or open the clipboard.
            if unsafe {
                MsgWaitForMultipleObjectsEx(0, ptr::null(), 100, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            } == WAIT_FAILED
            {
                return Err("clipboard-listener-failed");
            }
            let mut updated = false;
            for _ in 0..64 {
                let mut message = MSG::default();
                if unsafe { PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_REMOVE) } == 0 {
                    break;
                }
                if message.message == WM_QUIT {
                    return Ok(());
                }
                if message.hwnd == owner.0 && message.message == WM_CLIPBOARDUPDATE {
                    updated = true;
                } else {
                    unsafe { DispatchMessageW(&message) };
                }
            }
            if updated {
                authorize_operation(&authorize)?;
                changed()?;
            }
        }
    })();
    finalize_action(observed, [listener.close(), owner.close()])
}

struct ClipboardListener(HWND);
impl ClipboardListener {
    fn close(mut self) -> Result<(), &'static str> {
        if unsafe { RemoveClipboardFormatListener(self.0) } == 0 {
            return Err("clipboard-listener-cleanup-failed");
        }
        self.0 = ptr::null_mut();
        Ok(())
    }
}
impl Drop for ClipboardListener {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { RemoveClipboardFormatListener(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_and_sync_adapters_refuse_os_access_in_tests() {
        assert_eq!(
            read_png(|| Err("no-direction-grant")).err(),
            Some("no-direction-grant")
        );
        let expected = if cfg!(feature = "native-resources") {
            "clipboard-test-os-disabled"
        } else {
            "native-resources-disabled"
        };
        assert_eq!(read_png(|| Ok(())).err(), Some(expected));
        assert_eq!(
            observe_changes(|| Ok(()), || panic!("must not register an OS listener")),
            Err(expected)
        );
    }

    #[test]
    fn independent_cleanup_attempts_all_run_and_cleanup_failure_has_priority() {
        let attempted = std::cell::RefCell::new(Vec::new());
        let attempt = |name, outcome| {
            attempted.borrow_mut().push(name);
            outcome
        };
        assert_eq!(
            finalize_action::<(), 3>(
                Err("revoked"),
                [
                    attempt("unlock", Err("clipboard-unlock-failed")),
                    attempt("close", Err("clipboard-close-failed")),
                    attempt("window", Ok(())),
                ]
            ),
            Err("clipboard-unlock-failed")
        );
        assert_eq!(*attempted.borrow(), ["unlock", "close", "window"]);
    }

    #[test]
    fn successful_cleanup_preserves_action_result_and_late_cleanup_failure_is_not_hidden() {
        assert_eq!(finalize_action::<_, 2>(Ok(7), [Ok(()), Ok(())]), Ok(7));
        assert_eq!(
            finalize_action::<(), 2>(Err("clipboard-busy"), [Ok(()), Ok(())]),
            Err("clipboard-busy")
        );
        assert_eq!(
            finalize_action::<(), 2>(
                Err("invalid-clipboard-text"),
                [Ok(()), Err("clipboard-owner-cleanup-failed")]
            ),
            Err("clipboard-owner-cleanup-failed")
        );
        assert_eq!(
            finalize_action::<(), 1>(Ok(()), [Err("clipboard-memory-cleanup-failed")]),
            Err("clipboard-memory-cleanup-failed")
        );
    }

    #[test]
    fn bounded_unicode_text_round_trips_without_loss() {
        for text in ["ordinary text", "café 日本", "🙂 \r\n text", "\tvalue"] {
            let units = encode_text(text).unwrap();
            assert_eq!(units.last(), Some(&0));
            assert_eq!(decode_text(&units).unwrap().as_str(), text);
        }
        let maximum = "a".repeat(TEXT_BYTES);
        assert_eq!(encode_text(&maximum).unwrap().len(), MAX_UNITS);
        assert_eq!(
            decode_text(&encode_text(&maximum).unwrap()).unwrap().len(),
            TEXT_BYTES
        );
    }

    #[test]
    fn text_bounds_count_utf8_bytes_and_refuse_empty_nul_and_oversize() {
        for text in [
            String::new(),
            "before\0after".into(),
            "a".repeat(TEXT_BYTES + 1),
            "€".repeat(TEXT_BYTES / 3 + 1),
        ] {
            assert!(encode_text(&text).is_err());
        }
        let units = vec![0x20ac; TEXT_BYTES / 3 + 1];
        let mut terminated = units;
        terminated.push(0);
        assert!(decode_text(&terminated).is_err());
    }

    #[test]
    fn untrusted_clipboard_requires_bounded_terminated_well_formed_utf16() {
        for units in [
            vec![],
            vec![0],
            vec![65],
            vec![0xd800, 0],
            vec![0xdc00, 0],
            vec![0xd800, 65, 0],
            vec![65; MAX_UNITS + 1],
        ] {
            assert!(decode_text(&units).is_err());
        }
        // Only the first terminated text is copied; allocation padding is not
        // interpreted as another string or sent as hidden trailing content.
        assert_eq!(decode_text(&[65, 0, 0xd800]).unwrap().as_str(), "A");
        assert_eq!(decode_text(&[0xd83d, 0xde42, 0]).unwrap().as_str(), "🙂");
    }

    #[test]
    fn revoked_authority_refuses_before_any_clipboard_or_window_operation() {
        assert!(matches!(read_text(|| Err("revoked")), Err("revoked")));
        assert_eq!(write_text("not copied", || Err("revoked")), Err("revoked"));
    }

    #[test]
    fn unit_builds_never_read_or_write_the_real_clipboard_even_with_all_features() {
        let expected = if cfg!(feature = "native-resources") {
            "clipboard-test-os-disabled"
        } else {
            "native-resources-disabled"
        };
        assert!(matches!(read_text(|| Ok(())), Err(error) if error == expected));
        assert_eq!(write_text("not copied", || Ok(())), Err(expected));
    }
}
