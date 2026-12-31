//! Where each group is drawn: its anchor's spot inside the insets, clear
//! of the bottom dock and of the other docked groups.

use super::{Anchor, Flow, GroupId, Pane, PanelLayout, Placement, Position, KEEP_VISIBLE};
use crate::theme;

/// The least height a capped panel is squeezed to.
const MIN_ROOM: f32 = 160.0;
/// Height assumed for a bottom panel before it has been drawn once.
const BOTTOM_GUESS: f32 = 280.0;

impl<P: Pane> PanelLayout<P> {
    /// Where group `g` goes in a window of `viewport` points.
    pub fn position(&self, g: GroupId, shown: P, viewport: [f32; 2]) -> Position {
        let insets = self.insets;
        let Some(group) = self.group(g) else {
            return Position::Top {
                x: insets.left,
                y: insets.top,
            };
        };
        let w = self.outer_width(g, shown);
        if let Some([x, y]) = group.moved {
            // a window made smaller since keeps the header within reach
            return Position::Top {
                x: x.clamp(KEEP_VISIBLE - w, (viewport[0] - KEEP_VISIBLE).max(0.0)),
                y: y.clamp(0.0, (viewport[1] - KEEP_VISIBLE).max(0.0)),
            };
        }
        let Some((corner, flow, slot)) = group.anchor.dock() else {
            let x = ((viewport[0] - w) * 0.5).max(0.0);
            return match group.anchor {
                Anchor::Bottom => Position::Bottom {
                    x,
                    bottom: self.bottom_gap(viewport),
                },
                _ => Position::Top { x, y: insets.top },
            };
        };
        // the earlier slots of this corner that run the same way
        let earlier = || {
            self.groups.iter().filter(move |o| {
                matches!(o.anchor.dock(), Some((c, f, s)) if c == corner && f == flow && s < slot)
            })
        };
        // how far they push this slot from the corner: sideways in a row,
        // up or down in a column
        let (sideways, lengthways) = match flow {
            // each earlier slot takes its group's width
            Flow::Row => (
                earlier()
                    .filter_map(|o| o.panes.first().map(|&p| self.outer_width(o.id, p)))
                    .map(|w| w + theme::GAP)
                    .sum::<f32>(),
                0.0,
            ),
            // against each earlier slot drawn this frame, docked
            Flow::Column => (
                0.0,
                earlier()
                    .filter(|o| o.moved.is_none() && self.drawn.contains(&o.id))
                    .filter_map(|o| self.bounds.get(&o.id))
                    .map(|b| b[3] + theme::GAP)
                    .sum::<f32>(),
            ),
        };
        let x = if corner.is_left() {
            insets.left + sideways
        } else {
            (viewport[0] - insets.right - w - sideways).max(0.0)
        };
        if corner.is_top() {
            Position::Top {
                x,
                y: insets.top + lengthways,
            }
        } else {
            Position::Bottom {
                x,
                bottom: self.corner_gap(x, w, viewport) + lengthways,
            }
        }
    }

    /// Height group `g` would take uncapped, as last drawn; unknown groups
    /// are assumed to run to the bottom of the window.
    fn natural_height(&self, g: GroupId, top: f32, viewport: [f32; 2]) -> f32 {
        self.natural
            .get(&g)
            .or_else(|| self.bounds.get(&g).map(|b| &b[3]))
            .copied()
            .unwrap_or(viewport[1] - top)
    }

    /// Place every shown group, `(group, pane on show)`, for this frame.
    ///
    /// A bottom-centered group slides sideways to clear the top-docked
    /// columns it would cover (judged by their uncapped heights, so the
    /// result does not depend on the cap below), or failing a clear gap
    /// takes the spot that covers the least. A top-docked group that
    /// shares columns with a bottom-docked one, or with the dock, stops
    /// above it and scrolls.
    pub fn arrange(&self, shown: &[(GroupId, P)], viewport: [f32; 2]) -> Vec<(GroupId, Placement)> {
        let docked = |g: GroupId| self.group(g).is_some_and(|group| group.moved.is_none());
        let insets = self.insets;
        let sides: Vec<[f32; 4]> = shown
            .iter()
            .filter(|&&(g, _)| {
                docked(g)
                    && self
                        .group(g)
                        .is_some_and(|group| group.anchor.dock().is_some())
            })
            .filter_map(|&(g, pane)| match self.position(g, pane, viewport) {
                Position::Top { x, y } => Some([
                    x,
                    y,
                    self.outer_width(g, pane),
                    self.natural_height(g, y, viewport),
                ]),
                Position::Bottom { .. } => None,
            })
            .collect();
        let placed: Vec<(GroupId, Position)> = shown
            .iter()
            .map(|&(g, pane)| {
                let position = match self.position(g, pane, viewport) {
                    Position::Bottom { x, bottom }
                        if docked(g)
                            && self
                                .group(g)
                                .is_some_and(|group| group.anchor == Anchor::Bottom) =>
                    {
                        let w = self.outer_width(g, pane);
                        let h = self.bounds.get(&g).map_or(BOTTOM_GUESS, |b| b[3]);
                        let top = viewport[1] - bottom - h;
                        Position::Bottom {
                            x: slide_clear(
                                x,
                                [top, top + h],
                                w,
                                &sides,
                                [insets.left, viewport[0] - insets.right],
                            ),
                            bottom,
                        }
                    }
                    other => other,
                };
                (g, position)
            })
            .collect();
        // where the unmoved bottom groups and the dock sit this frame:
        // [x, top, w]
        let floors: Vec<[f32; 3]> = placed
            .iter()
            .zip(shown)
            .filter_map(|(&(g, position), &(_, pane))| match position {
                Position::Bottom { x, bottom } => {
                    let h = self.bounds.get(&g).map_or(BOTTOM_GUESS, |b| b[3]);
                    Some([x, viewport[1] - bottom - h, self.outer_width(g, pane)])
                }
                Position::Top { .. } => None,
            })
            .chain(self.dock.map(|[x, y, w, _]| [x, y, w]))
            .collect();
        placed
            .into_iter()
            .zip(shown)
            .map(|((g, position), &(_, pane))| {
                let max_height = match position {
                    Position::Top { x, y } => {
                        let w = self.outer_width(g, pane);
                        let floor = floors
                            .iter()
                            .filter(|f| f[0] < x + w && x < f[0] + f[2] && f[1] > y)
                            .map(|f| f[1] - theme::GAP)
                            .fold(viewport[1] - insets.bottom, f32::min);
                        (floor - y).max(MIN_ROOM)
                    }
                    Position::Bottom { bottom, .. } => viewport[1] - bottom - insets.top,
                };
                (
                    g,
                    Placement {
                        position,
                        max_height,
                    },
                )
            })
            .collect()
    }

    /// Record where the bottom dock was drawn in the window, `[x, y, w, h]`: a bar of
    /// the app's along the bottom edge that the panels keep clear of.
    pub fn set_dock(&mut self, [x, y, w, h]: [f32; 4]) {
        let [x, y] = self.inside([x, y]);
        self.dock = Some([x, y, w, h]);
    }

    /// Forget the bottom dock, for an app that has taken its bar away.
    pub fn clear_dock(&mut self) {
        self.dock = None;
    }

    /// Gap a bottom-centered group keeps to the window's bottom edge:
    /// above the dock once it has been measured.
    fn bottom_gap(&self, viewport: [f32; 2]) -> f32 {
        self.dock.map_or(self.bottom_edge, |[_, y, _, _]| {
            viewport[1] - y + theme::GAP
        })
    }

    /// Gap a group in a bottom corner, `w` wide at `x`, keeps to the
    /// window's bottom edge: the bottom inset, or above the dock when the
    /// dock shares its columns.
    fn corner_gap(&self, x: f32, w: f32, viewport: [f32; 2]) -> f32 {
        match self.dock {
            Some([dx, dy, dw, _]) if dx < x + w && x < dx + dw => {
                (viewport[1] - dy + theme::GAP).max(self.insets.bottom)
            }
            _ => self.insets.bottom,
        }
    }
}

/// The x of a `w` wide bottom panel whose rows are `rows`, moved from `x`
/// to clear the `sides` (`[x, y, w, h]`) it overlaps when there is a gap
/// wide enough, else to whichever of center, left gap edge or right gap
/// edge covers the least side area. `within` is the left and right it
/// may reach: the window inside its insets.
fn slide_clear(x: f32, rows: [f32; 2], w: f32, sides: &[[f32; 4]], within: [f32; 2]) -> f32 {
    let mid = (within[0] + within[1]) * 0.5;
    let overlapping = || {
        sides
            .iter()
            .filter(move |r| r[1] <= rows[1] && r[1] + r[3] >= rows[0])
    };
    let lo = overlapping()
        .filter(|r| r[0] + r[2] * 0.5 < mid)
        .map(|r| r[0] + r[2] + theme::GAP)
        .fold(within[0], f32::max);
    let hi = overlapping()
        .filter(|r| r[0] + r[2] * 0.5 >= mid)
        .map(|r| r[0] - theme::GAP)
        .fold(within[1], f32::min);
    if hi - lo >= w {
        return x.clamp(lo, hi - w);
    }
    let cover = |at: f32| -> f32 {
        overlapping()
            .map(|r| {
                let ix = (at + w).min(r[0] + r[2]) - at.max(r[0]);
                let iy = rows[1].min(r[1] + r[3]) - rows[0].max(r[1]);
                ix.max(0.0) * iy.max(0.0)
            })
            .sum()
    };
    [x, lo, hi - w]
        .into_iter()
        .min_by(|a, b| cover(*a).total_cmp(&cover(*b)))
        .unwrap_or(x)
}
