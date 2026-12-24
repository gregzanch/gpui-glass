//! Keyboard focus for the controls: which of them Tab stops at, the ring
//! that shows where the keyboard is, and switching a control off.
//!
//! [`Pressable`] adds two things to any pressable element with an id (a
//! `div().id(..).on_click(..)`), and every button of this crate has them:
//!
//! - [`key_stop`](Pressable::key_stop): Tab and Shift-Tab stop at the
//!   element, Enter and Space press it (gpui turns them into the element's
//!   click), and a ring marks it while the keyboard put the focus there.
//!   A press with the mouse does not move the keyboard to it, so an app
//!   whose root view takes bare keys while it has the focus keeps them
//!   after a click on a button. (While Tab has the focus on a button,
//!   such a root does not have it; a click on the scene gives it back.)
//! - [`disabled`](Pressable::disabled): the element is dimmed, takes no
//!   presses from the mouse or the keyboard and leaves the tab order.
//!
//! ```no_run
//! # use gpui_kit::*;
//! use gpui_glass::focus::Pressable;
//! use gpui_glass::widgets::chip_button;
//! # fn buttons(dirty: bool, cx: &App) {
//! // a button of the crate: already a key stop
//! let apply = chip_button("apply", "Apply", |_, _| { /* ... */ }, cx).disabled(!dirty);
//! // an element of the app's own
//! let own = div()
//!     .id("own")
//!     .on_click(|_, _, _| { /* ... */ })
//!     .key_stop(cx);
//! # let _ = (apply, own);
//! # }
//! ```
//!
//! Tab itself is the app's to bind (gpui-component's `Root` does it); the
//! order is the order the elements are drawn in.

use gpui_kit::*;

use super::debug::{Mark, Marked};
use super::theme;

/// Width of the focus ring, in points. A key stop always carries a border
/// this wide (clear until the keyboard focuses it), so the ring never
/// moves what is around it and is never clipped by a scrolling panel.
pub const RING_W: f32 = 2.0;

/// How much of a disabled control's ink is left.
pub const DISABLED_OPACITY: f32 = 0.35;

/// The color of the focus ring: the live accent.
pub fn ring_color(cx: &App) -> Rgba {
    theme::accent(cx)
}

/// Keyboard reach and a disabled state for pressable elements; see the
/// [module](self).
pub trait Pressable: Sized {
    /// Make the element a stop in the tab order with a ring in
    /// [`ring_color`]. Its content area shrinks by [`RING_W`] on every
    /// side for the ring's border.
    fn key_stop(self, cx: &App) -> Self {
        self.key_stop_ring(ring_color(cx))
    }

    /// [`key_stop`](Self::key_stop) with a ring in `ring`, for an element
    /// whose fill the accent would not show against.
    fn key_stop_ring(self, ring: Rgba) -> Self;

    /// While `disabled`, dim the element, ignore presses and skip it in
    /// the tab order. Call it last: it covers what the element holds, so a
    /// tooltip on a disabled element does not show either.
    fn disabled(self, disabled: bool) -> Self;
}

impl<E> Pressable for E
where
    E: StatefulInteractiveElement + ParentElement + Styled + Element,
{
    fn key_stop_ring(self, ring: Rgba) -> Self {
        self.tab_index(0)
            // a press must not take the keyboard from where it is
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .border(px(RING_W))
            .border_color(transparent_black())
            .focus_visible(move |s| s.border_color(ring))
    }

    fn disabled(self, disabled: bool) -> Self {
        if !disabled {
            return self;
        }
        // what the tests, the driver and the dump see of it: an element
        // inside the control named after it, `<id>-disabled`
        let mark = Mark::new(Role::Unknown, "disabled")
            .id(match Element::id(&self) {
                Some(id) => ElementId::NamedChild(std::sync::Arc::new(id), "disabled".into()),
                None => "disabled".into(),
            })
            .disabled(true);
        self.opacity(DISABLED_OPACITY)
            .tab_stop(false)
            // if the keyboard was already here, Enter and Space do nothing
            .capture_key_down(|_, window, _| window.prevent_default())
            // and the pointer meets a cover instead of the element
            .child(div().absolute().inset_0().occlude().cursor_default())
            .mark(mark)
    }
}
