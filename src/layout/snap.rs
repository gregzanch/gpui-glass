//! Snapping: the arithmetic that pulls a moved or resized panel onto the
//! insets and onto its neighbors' edges. Plain functions over rectangles
//! (`[x, y, w, h]` in window points), so an app can use them for floating
//! things of its own.

use super::ResizeEdges;

/// How near, in points, an edge comes to another before it snaps to it.
pub const SNAP_DISTANCE: f32 = 8.0;

/// The lines a panel snapped to: the window `x` of a vertical line one of
/// its sides now sits on, and the `y` of a horizontal one. For a view that
/// draws guides while the gesture lasts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SnapLines {
    pub x: Option<f32>,
    pub y: Option<f32>,
}

impl SnapLines {
    /// Nothing snapped.
    pub fn is_empty(self) -> bool {
        self.x.is_none() && self.y.is_none()
    }
}

/// One axis of a rectangle: where it starts and ends.
type Span = [f32; 2];

fn span_x(r: [f32; 4]) -> Span {
    [r[0], r[0] + r[2]]
}

fn span_y(r: [f32; 4]) -> Span {
    [r[1], r[1] + r[3]]
}

/// The spans share some length.
fn overlap(a: Span, b: Span) -> bool {
    a[0] < b[1] && b[0] < a[1]
}

/// The spans share some length once each is let out by `slack`.
fn near(a: Span, b: Span, slack: f32) -> bool {
    a[0] < b[1] + slack && b[0] < a[1] + slack
}

/// Which side of a span an edge is.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Start,
    End,
}

/// The places along one axis an edge on `side` of a rectangle would snap
/// to: the frame's edge on that side, a `gap` clear of a neighbor it sits
/// beside, and level with a neighbor it sits above or below.
///
/// `along` is the rectangle's span on this axis and `across` its span on
/// the other; `others` are the neighbors as `(along, across)`.
fn targets(
    side: Side,
    across: Span,
    frame: Span,
    others: &[(Span, Span)],
    gap: f32,
    slack: f32,
) -> Vec<f32> {
    let mut out = vec![match side {
        Side::Start => frame[0],
        Side::End => frame[1],
    }];
    for &(o_along, o_across) in others {
        if overlap(across, o_across) {
            // side by side: keep the gap between the facing edges
            out.push(match side {
                Side::Start => o_along[1] + gap,
                Side::End => o_along[0] - gap,
            });
        } else if near(across, o_across, slack) {
            // one above the other: line the same edges up
            out.push(match side {
                Side::Start => o_along[0],
                Side::End => o_along[1],
            });
        }
    }
    out
}

/// How far to move `edge` to reach the nearest of `targets` within
/// `distance`, and that target.
fn nearest(edge: f32, targets: &[f32], distance: f32) -> Option<(f32, f32)> {
    targets
        .iter()
        .map(|&t| (t - edge, t))
        .filter(|(d, _)| d.abs() <= distance)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// The neighbors' spans along x (with y across) or along y (with x
/// across).
fn spans(others: &[[f32; 4]], horizontal: bool) -> Vec<(Span, Span)> {
    others
        .iter()
        .map(|&o| {
            if horizontal {
                (span_x(o), span_y(o))
            } else {
                (span_y(o), span_x(o))
            }
        })
        .collect()
}

/// How far apart two panels may be, across the axis, and still line their
/// edges up: a panel a gap away is a neighbor, one across the window is
/// not.
fn slack(gap: f32, distance: f32) -> f32 {
    gap + 2.0 * distance
}

/// The top-left of a panel being moved to `rect`, pulled onto whatever its
/// sides come within `distance` of, and the lines it snapped to.
///
/// A side snaps to the same side of `frame` (the window inside the
/// layout's insets), to a `gap` clear of a neighbor in `others` it sits
/// beside, or level with the same side of a neighbor it sits just above or
/// below. Each axis snaps by itself to its nearest target; a `distance` of
/// 0 (or a rectangle that is not finite) snaps nothing.
///
/// ```
/// use gpui_glass::layout::snap_move;
///
/// let frame = [14.0, 58.0, 1412.0, 828.0];
/// let neighbor = [14.0, 58.0, 300.0, 400.0];
/// // 5 points short of a 10 point gap beside the neighbor, 3 below the top
/// let (at, lines) = snap_move([329.0, 61.0, 280.0, 200.0], &[neighbor], frame, 10.0, 8.0);
/// assert_eq!(at, [324.0, 58.0]);
/// assert_eq!((lines.x, lines.y), (Some(324.0), Some(58.0)));
/// ```
pub fn snap_move(
    rect: [f32; 4],
    others: &[[f32; 4]],
    frame: [f32; 4],
    gap: f32,
    distance: f32,
) -> ([f32; 2], SnapLines) {
    let mut at = [rect[0], rect[1]];
    let mut lines = SnapLines::default();
    if distance.is_nan() || distance <= 0.0 || rect.iter().any(|v| !v.is_finite()) {
        return (at, lines);
    }
    let slack = slack(gap, distance);
    for horizontal in [true, false] {
        let (along, across, frame) = if horizontal {
            (span_x(rect), span_y(rect), span_x(frame))
        } else {
            (span_y(rect), span_x(rect), span_y(frame))
        };
        let others = spans(others, horizontal);
        let start = nearest(
            along[0],
            &targets(Side::Start, across, frame, &others, gap, slack),
            distance,
        );
        let end = nearest(
            along[1],
            &targets(Side::End, across, frame, &others, gap, slack),
            distance,
        );
        // the nearer of the two sides wins; the panel keeps its size
        let best = match (start, end) {
            (Some(s), Some(e)) => Some(if e.0.abs() < s.0.abs() { e } else { s }),
            (s, e) => s.or(e),
        };
        if let Some((delta, line)) = best {
            if horizontal {
                at[0] += delta;
                lines.x = Some(line);
            } else {
                at[1] += delta;
                lines.y = Some(line);
            }
        }
    }
    (at, lines)
}

/// A panel being resized to `rect` by `edges`, with each dragged edge
/// pulled onto whatever it comes within `distance` of, and the lines it
/// snapped to. The edges that are not dragged stay where they are.
///
/// The targets are those of [`snap_move`]: the same side of `frame`, a
/// `gap` clear of a neighbor beside the panel, and level with a neighbor
/// just above or below (or, for the bottom edge, beside) it.
pub fn snap_resize(
    rect: [f32; 4],
    edges: ResizeEdges,
    others: &[[f32; 4]],
    frame: [f32; 4],
    gap: f32,
    distance: f32,
) -> ([f32; 4], SnapLines) {
    let [mut x, y, mut w, mut h] = rect;
    let mut lines = SnapLines::default();
    if distance.is_nan() || distance <= 0.0 || rect.iter().any(|v| !v.is_finite()) {
        return (rect, lines);
    }
    let slack = slack(gap, distance);
    let across_x = span_y(rect);
    let others_x = spans(others, true);
    let frame_x = span_x(frame);
    // a left and a right edge are never dragged together
    if edges.left {
        let targets = targets(Side::Start, across_x, frame_x, &others_x, gap, slack);
        if let Some((delta, line)) = nearest(x, &targets, distance) {
            x += delta;
            w -= delta;
            lines.x = Some(line);
        }
    } else if edges.right {
        let targets = targets(Side::End, across_x, frame_x, &others_x, gap, slack);
        if let Some((delta, line)) = nearest(x + w, &targets, distance) {
            w += delta;
            lines.x = Some(line);
        }
    }
    if edges.bottom {
        let targets = targets(
            Side::End,
            span_x(rect),
            span_y(frame),
            &spans(others, false),
            gap,
            slack,
        );
        if let Some((delta, line)) = nearest(y + h, &targets, distance) {
            h += delta;
            lines.y = Some(line);
        }
    }
    ([x, y, w, h], lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: [f32; 4] = [14.0, 58.0, 1412.0, 828.0];
    const GAP: f32 = 10.0;

    fn moved(rect: [f32; 4], others: &[[f32; 4]]) -> ([f32; 2], SnapLines) {
        snap_move(rect, others, FRAME, GAP, SNAP_DISTANCE)
    }

    #[test]
    fn a_moved_panel_snaps_to_the_insets() {
        // near the top left of the frame
        let (at, lines) = moved([20.0, 52.0, 300.0, 200.0], &[]);
        assert_eq!(at, [14.0, 58.0]);
        assert_eq!(
            lines,
            SnapLines {
                x: Some(14.0),
                y: Some(58.0)
            }
        );
        // near the bottom right: its far sides reach the frame's
        let (at, lines) = moved([1120.0, 690.0, 300.0, 200.0], &[]);
        assert_eq!(at, [1126.0, 686.0]);
        assert_eq!(
            lines,
            SnapLines {
                x: Some(1426.0),
                y: Some(886.0)
            }
        );
        // out in the open it is left alone
        let (at, lines) = moved([500.0, 300.0, 300.0, 200.0], &[]);
        assert_eq!(at, [500.0, 300.0]);
        assert!(lines.is_empty());
    }

    #[test]
    fn a_moved_panel_keeps_the_gap_beside_a_neighbor() {
        let neighbor = [400.0, 200.0, 300.0, 300.0];
        // to its right, 4 points too close
        let (at, lines) = moved([706.0, 260.0, 200.0, 100.0], &[neighbor]);
        assert_eq!(at, [710.0, 260.0]);
        assert_eq!(lines.x, Some(710.0));
        // to its left, 6 points too far
        let (at, _) = moved([184.0, 260.0, 200.0, 100.0], &[neighbor]);
        assert_eq!(at, [190.0, 260.0]);
        // under it
        let (at, lines) = moved([450.0, 505.0, 200.0, 100.0], &[neighbor]);
        assert_eq!(at, [450.0, 510.0]);
        assert_eq!(lines.y, Some(510.0));
        // beyond the distance nothing happens
        let (at, _) = moved([720.0, 260.0, 200.0, 100.0], &[neighbor]);
        assert_eq!(at, [720.0, 260.0]);
    }

    #[test]
    fn a_moved_panel_lines_up_with_the_one_above_it() {
        let above = [400.0, 100.0, 300.0, 200.0];
        // just under it and 5 points to the right: both axes snap
        let (at, lines) = moved([405.0, 313.0, 300.0, 150.0], &[above]);
        assert_eq!(at, [400.0, 310.0]);
        assert_eq!(
            lines,
            SnapLines {
                x: Some(400.0),
                y: Some(310.0)
            }
        );
        // a narrower panel lines its right side up with the one above
        let (at, lines) = moved([497.0, 310.0, 200.0, 150.0], &[above]);
        assert_eq!(at, [500.0, 310.0]);
        assert_eq!(lines.x, Some(700.0));
        // a panel far below is no neighbor: its sides are not lined up
        let (at, _) = moved([405.0, 600.0, 300.0, 150.0], &[above]);
        assert_eq!(at, [405.0, 600.0]);
    }

    #[test]
    fn the_nearest_target_wins_and_the_size_is_kept() {
        // the left side is 6 from the frame, the right 2 from a neighbor
        let neighbor = [338.0, 100.0, 200.0, 300.0];
        let (at, lines) = moved([20.0, 150.0, 306.0, 100.0], &[neighbor]);
        assert_eq!(at, [22.0, 150.0]);
        assert_eq!(lines.x, Some(328.0));
    }

    #[test]
    fn snapping_can_be_turned_off_and_ignores_nonsense() {
        let rect = [20.0, 52.0, 300.0, 200.0];
        assert_eq!(snap_move(rect, &[], FRAME, GAP, 0.0).0, [20.0, 52.0]);
        assert_eq!(snap_move(rect, &[], FRAME, GAP, f32::NAN).0, [20.0, 52.0]);
        let (at, lines) = moved([f32::NAN, 52.0, 300.0, 200.0], &[]);
        assert!(at[0].is_nan() && at[1] == 52.0 && lines.is_empty());
    }

    #[test]
    fn a_resized_edge_snaps_and_the_others_stay() {
        let neighbor = [700.0, 100.0, 300.0, 300.0];
        // the right edge stops a gap short of the neighbor
        let (r, lines) = snap_resize(
            [300.0, 150.0, 385.0, 200.0],
            ResizeEdges::RIGHT,
            &[neighbor],
            FRAME,
            GAP,
            SNAP_DISTANCE,
        );
        assert_eq!(r, [300.0, 150.0, 390.0, 200.0]);
        assert_eq!(
            lines,
            SnapLines {
                x: Some(690.0),
                y: None
            }
        );
        // the left edge reaches the frame and the right edge stays
        let (r, _) = snap_resize(
            [19.0, 150.0, 300.0, 200.0],
            ResizeEdges::LEFT,
            &[],
            FRAME,
            GAP,
            SNAP_DISTANCE,
        );
        assert_eq!(r, [14.0, 150.0, 305.0, 200.0]);
        // the bottom edge lines up with the bottom of the panel beside it
        let (r, lines) = snap_resize(
            [380.0, 100.0, 310.0, 295.0],
            ResizeEdges::BOTTOM,
            &[neighbor],
            FRAME,
            GAP,
            SNAP_DISTANCE,
        );
        assert_eq!(r, [380.0, 100.0, 310.0, 300.0]);
        assert_eq!(lines.y, Some(400.0));
        // an edge that is not dragged does not snap
        let (r, lines) = snap_resize(
            [19.0, 150.0, 300.0, 200.0],
            ResizeEdges::BOTTOM,
            &[],
            FRAME,
            GAP,
            SNAP_DISTANCE,
        );
        assert_eq!(r, [19.0, 150.0, 300.0, 200.0]);
        assert!(lines.is_empty());
    }
}
