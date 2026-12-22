//! Hiding the pointer while a number is scrubbed (Blender style): the
//! cursor disappears when the drag starts, is put back where the press
//! began whenever it wanders far (so a screen edge never stops a long
//! scrub), and on release shows again in that same place.
//!
//! gpui has no API to hide or move the cursor, so on macOS this calls
//! CoreGraphics directly. The cursor is not frozen with
//! `CGAssociateMouseAndMouseCursorPosition(false)`: gpui replays the last
//! drag event every 16 ms while the mouse rests, which makes relative
//! deltas (`CGGetLastMouseDelta`) count twice, whereas event positions
//! replay harmlessly. Elsewhere, and in unit tests so a test run never
//! grabs the real cursor, this does nothing: the cursor stays visible and
//! ends the drag wherever it was let go.

/// The pointer, held for one drag. Dropping it lets go.
#[derive(Debug, Default)]
pub struct PointerLock {
    /// Where the cursor was when the press began, in global screen points.
    origin: Option<(f64, f64)>,
    hidden: bool,
}

impl PointerLock {
    /// Note where the cursor is now, to put it back there later.
    pub fn capture() -> Self {
        PointerLock {
            origin: platform::cursor_position(),
            hidden: false,
        }
    }

    /// Hide the cursor until [`PointerLock::release`]. Does nothing if it
    /// is already hidden or the platform cannot.
    pub fn hide(&mut self) {
        if !self.hidden {
            self.hidden = platform::hide();
        }
    }

    /// Whether the cursor is hidden.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Move the hidden cursor back to where the press began.
    ///
    /// # Returns
    ///
    /// Whether it moved: later events then report positions measured from
    /// the press point again.
    pub fn recenter(&self) -> bool {
        match self.origin {
            Some(origin) if self.hidden => platform::warp(origin),
            _ => false,
        }
    }

    /// Show the cursor again where the press began.
    pub fn release(&mut self) {
        if self.hidden {
            if let Some(origin) = self.origin {
                platform::warp(origin);
            }
            platform::show();
            self.hidden = false;
        }
    }
}

impl Drop for PointerLock {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(all(target_os = "macos", not(test)))]
mod platform {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *const c_void) -> CGPoint;
        fn CGMainDisplayID() -> u32;
        fn CGDisplayHideCursor(display: u32) -> i32;
        fn CGDisplayShowCursor(display: u32) -> i32;
        fn CGAssociateMouseAndMouseCursorPosition(connected: u32) -> i32;
        fn CGWarpMouseCursorPosition(position: CGPoint) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(object: *const c_void);
    }

    /// The cursor in global display points (origin top left).
    pub fn cursor_position() -> Option<(f64, f64)> {
        // SAFETY: CGEventCreate(NULL) returns a new event we own (or NULL,
        // checked); it is read once and released exactly once.
        unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let p = CGEventGetLocation(event);
            CFRelease(event);
            Some((p.x, p.y))
        }
    }

    pub fn hide() -> bool {
        // SAFETY: a plain call taking a value. Hiding is counted, so the
        // lock pairs each successful hide with one `show`.
        unsafe { CGDisplayHideCursor(CGMainDisplayID()) == 0 }
    }

    pub fn show() {
        // SAFETY: as in `hide`.
        unsafe {
            CGDisplayShowCursor(CGMainDisplayID());
        }
    }

    pub fn warp((x, y): (f64, f64)) -> bool {
        // SAFETY: plain calls taking values. Re-associating right after a
        // warp ends the quarter second in which macOS drops mouse motion.
        unsafe {
            let moved = CGWarpMouseCursorPosition(CGPoint { x, y }) == 0;
            CGAssociateMouseAndMouseCursorPosition(1);
            moved
        }
    }
}

#[cfg(not(all(target_os = "macos", not(test))))]
mod platform {
    pub fn cursor_position() -> Option<(f64, f64)> {
        None
    }

    pub fn hide() -> bool {
        false
    }

    pub fn show() {}

    pub fn warp(_to: (f64, f64)) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_build_never_grabs_the_cursor() {
        let mut lock = PointerLock::capture();
        lock.hide();
        assert!(!lock.is_hidden());
        assert!(!lock.recenter());
        lock.release();
    }
}
