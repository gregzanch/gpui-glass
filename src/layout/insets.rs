//! The room the panels keep from the window's edges.

use crate::theme;

/// Room, in points, the panels keep from each edge of the window: what an
/// app's own bars take, plus the margin it likes.
///
/// Docked groups sit inside the insets, and a moved or resized panel snaps
/// to them. The default leaves room for a bar across the top
/// ([`theme::PANEL_TOP`], which fits the crate's
/// [`Toolbar`](crate::toolbar::Toolbar)) and a margin of [`theme::EDGE`]
/// on the other three sides; an app with no bar there, or a taller one,
/// says so:
///
/// ```
/// use gpui_glass::layout::{Anchor, Insets, Pane, PanelLayout};
/// use gpui_glass::theme;
///
/// # #[derive(Clone, Copy, Debug, PartialEq)]
/// # struct Only;
/// # impl Pane for Only {
/// #     const FIXED: &'static [Self] = &[Only];
/// #     fn width(self) -> f32 { 280.0 }
/// #     fn key(self) -> Option<&'static str> { Some("only") }
/// #     fn default_groups() -> Vec<(Vec<Self>, Anchor)> { vec![(vec![Only], Anchor::Left(0))] }
/// # }
/// // no bars at all: the same margin all round
/// let layout = PanelLayout::<Only>::default().with_insets(Insets::uniform(theme::EDGE));
/// assert_eq!(layout.insets().top, theme::EDGE);
///
/// // a 96 point header of the app's own, and a 28 point status line
/// let insets = Insets {
///     top: 96.0 + theme::GAP,
///     bottom: 28.0 + theme::GAP,
///     ..Insets::default()
/// };
/// # let _ = insets;
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    /// Insets of `top`, `right`, `bottom` and `left` points.
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Insets {
            top,
            right,
            bottom,
            left,
        }
    }

    /// The same inset on every side.
    pub const fn uniform(points: f32) -> Self {
        Insets::new(points, points, points, points)
    }

    /// The part of a `viewport` (width, height) inside the insets, as
    /// `[x, y, w, h]`.
    pub fn frame(self, viewport: [f32; 2]) -> [f32; 4] {
        [
            self.left,
            self.top,
            (viewport[0] - self.left - self.right).max(0.0),
            (viewport[1] - self.top - self.bottom).max(0.0),
        ]
    }

    /// The insets with anything negative or not a number taken as none.
    pub(super) fn sanitized(self) -> Self {
        let side = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        Insets::new(
            side(self.top),
            side(self.right),
            side(self.bottom),
            side(self.left),
        )
    }
}

impl Default for Insets {
    /// Room for a bar across the top and [`theme::EDGE`] on the other
    /// sides.
    fn default() -> Self {
        Insets::new(theme::PANEL_TOP, theme::EDGE, theme::EDGE, theme::EDGE)
    }
}
