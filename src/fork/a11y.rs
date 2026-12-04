//! FORK(astrolabe): the operator's accessibility settings the review modal
//! follows. Kept out of `hardware.rs`, which is part of the Approve gate: this
//! only changes how the Approve button draws, never when it sends.

/// macOS's Reduce motion setting (Accessibility > Display). `false` when it
/// can't be read, and off macOS.
#[cfg(target_os = "macos")]
pub fn reduce_motion() -> bool {
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    let Some(class) = AnyClass::get(c"NSWorkspace") else {
        return false;
    };
    // SAFETY: `+[NSWorkspace sharedWorkspace]` takes no arguments and returns
    // the shared instance (autoreleased, never owned here) or nil; it is only
    // read on this thread, before the pointer is dropped.
    let workspace: *mut AnyObject = unsafe { objc2::msg_send![class, sharedWorkspace] };
    if workspace.is_null() {
        return false;
    }
    // SAFETY: `accessibilityDisplayShouldReduceMotion` is a read-only BOOL
    // property of NSWorkspace (macOS 10.12+) and takes no arguments.
    let reduce: Bool = unsafe { objc2::msg_send![workspace, accessibilityDisplayShouldReduceMotion] };
    reduce.as_bool()
}

#[cfg(not(target_os = "macos"))]
pub fn reduce_motion() -> bool {
    false
}

#[cfg(test)]
mod tests {
    /// Reading the setting never panics and gives a plain answer on any machine.
    #[test]
    fn reduce_motion_reads_without_panicking() {
        let _: bool = super::reduce_motion();
    }
}
