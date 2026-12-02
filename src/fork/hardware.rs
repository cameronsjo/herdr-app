//! FORK(astrolabe): tells a left mouse-down made on the trackpad or mouse from
//! one a process posted (`CGEventPost`, `CGEventPostToPid`). The approval modal
//! accepts Approve only from a hardware press.
//!
//! A local NSEvent monitor sees every left mouse-down before GPUI dispatches
//! it and notes its source pid (`kCGEventSourceUnixProcessID`, CGEvent field
//! 41). Measured on macOS 27.3 (2026-12-02), from a process macOS trusts for
//! Accessibility: an event posted to the HID tap, the session tap or a pid
//! carries the poster's pid, and the system rewrites the field when the event
//! is posted, so a poster that sets it to 0 still shows its own pid. The source state id
//! (field 45) is not used: a poster can set it to the HID state and it stays.
//! A hardware event's pid was not captured here; it is taken to be 0, or the
//! WindowServer's own pid. Anything else, or no record, is refused.
//!
//! The monitor needs `block2`, which only the browser features build: without
//! them (and off macOS) no press is known to be hardware, so Approve refuses
//! every click. That fails closed.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// The WindowServer's executable: a hardware event may carry its pid.
pub const WINDOW_SERVER: &str = "/System/Library/PrivateFrameworks/SkyLight.framework/Resources/WindowServer";

/// A press record older than this is stale: the monitor and GPUI's dispatch
/// run in the same turn of the run loop, so the press being dispatched is newer.
const FRESH: Duration = Duration::from_millis(250);

/// Where a left mouse-down came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Hardware,
    /// Posted by this process id.
    Posted(i64),
    /// No record: no monitor, or no CGEvent behind the press.
    Unknown,
}

/// The source of a press whose CGEvent named `pid` (None: no record).
pub fn classify(pid: Option<i64>, window_server: impl Fn(i64) -> bool) -> Source {
    match pid {
        Some(0) => Source::Hardware,
        Some(p) if p > 0 && window_server(p) => Source::Hardware,
        Some(p) => Source::Posted(p),
        None => Source::Unknown,
    }
}

/// Whether a press from `source` may approve.
pub fn allowed(source: Source) -> Result<(), String> {
    match source {
        Source::Hardware => Ok(()),
        Source::Posted(pid) => Err(format!("refused: process {pid} posted that click; Approve takes a press on the trackpad or mouse")),
        Source::Unknown => Err("refused: Herdr could not tell that click came from the trackpad or mouse".into()),
    }
}

thread_local! {
    /// The last left mouse-down the monitor saw: (source pid or -1 when it had no CGEvent, when).
    static LAST_DOWN: Cell<Option<(i64, Instant)>> = const { Cell::new(None) };
}

/// The source of the left mouse-down GPUI is dispatching now. Reads the
/// monitor's record once: a second read is Unknown.
pub fn take_press() -> Source {
    let pid = LAST_DOWN.take().filter(|(_, at)| at.elapsed() < FRESH).map(|(pid, _)| pid).filter(|pid| *pid >= 0);
    classify(pid, is_window_server)
}

#[cfg(target_os = "macos")]
fn is_window_server(pid: i64) -> bool {
    let Ok(pid) = libc::c_int::try_from(pid) else {
        return false;
    };
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: buf is valid for writes of its full length, which is what the call is told.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    n > 0 && &buf[..n as usize] == WINDOW_SERVER.as_bytes()
}

#[cfg(not(target_os = "macos"))]
fn is_window_server(_pid: i64) -> bool {
    false
}

#[cfg(all(target_os = "macos", feature = "browser-pane"))]
mod monitor {
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::time::Instant;

    use block2::RcBlock;
    use objc2::encode::{Encoding, RefEncode};
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSEvent, NSEventMask};

    /// CoreGraphics' `CGEvent`, behind `-[NSEvent CGEvent]`.
    #[repr(C)]
    struct CGEvent {
        _opaque: [u8; 0],
    }

    // SAFETY: CGEventRef is a pointer to the opaque struct __CGEvent, which is how the runtime encodes it.
    unsafe impl RefEncode for CGEvent {
        const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
    }

    /// kCGEventSourceUnixProcessID.
    const SOURCE_PID: u32 = 41;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventGetIntegerValueField(event: *const CGEvent, field: u32) -> i64;
    }

    thread_local! {
        static MONITOR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    pub fn install() {
        if MONITOR.with_borrow(Option::is_some) {
            return;
        }
        let handler = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit hands the monitor a live event, on the main thread.
            let ev = unsafe { event.as_ref() };
            // SAFETY: CGEvent is an NSEvent getter; it returns null or a CGEvent the event owns.
            let cg: *const CGEvent = unsafe { objc2::msg_send![ev, CGEvent] };
            // SAFETY: cg is non-null and lives as long as ev, for this call.
            let pid = if cg.is_null() { -1 } else { unsafe { CGEventGetIntegerValueField(cg, SOURCE_PID) } };
            super::LAST_DOWN.set(Some((pid, Instant::now())));
            event.as_ptr()
        });
        // SAFETY: the handler returns the event it was given.
        let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &handler) };
        MONITOR.with_borrow_mut(|m| *m = monitor);
    }
}

/// Starts noting the source of every left mouse-down (once; main thread).
pub fn install() {
    #[cfg(all(target_os = "macos", feature = "browser-pane"))]
    monitor::install();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_hardware_press_may_approve() {
        let ws = |pid: i64| pid == 88;
        assert_eq!(classify(Some(0), ws), Source::Hardware);
        assert_eq!(classify(Some(88), ws), Source::Hardware, "the WindowServer's pid");
        assert_eq!(classify(Some(4242), ws), Source::Posted(4242));
        assert_eq!(classify(Some(-3), ws), Source::Posted(-3));
        assert_eq!(classify(None, ws), Source::Unknown);
        assert!(allowed(Source::Hardware).is_ok());
        assert!(allowed(Source::Posted(4242)).unwrap_err().contains("4242"));
        assert!(allowed(Source::Unknown).is_err());
    }

    #[test]
    fn a_press_record_is_read_once_and_a_missing_one_is_unknown() {
        assert_eq!(take_press(), Source::Unknown);
        LAST_DOWN.set(Some((0, Instant::now())));
        assert_eq!(take_press(), Source::Hardware);
        assert_eq!(take_press(), Source::Unknown, "read once");
        LAST_DOWN.set(Some((-1, Instant::now())));
        assert_eq!(take_press(), Source::Unknown, "no CGEvent behind the press");
        LAST_DOWN.set(Some((std::process::id().into(), Instant::now())));
        assert_eq!(take_press(), Source::Posted(std::process::id().into()), "this process is not the WindowServer");
    }
}
