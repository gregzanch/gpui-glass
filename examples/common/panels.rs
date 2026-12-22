//! The plumbing between a `PanelLayout` and the `GlassPanel`s that draw
//! it, written once for every example that lets its panels be moved: an
//! app has one copy of this, for its own pane type.
//!
//! Each frame the root view:
//!
//! 1. asks [`arrange`] which groups to draw and where,
//! 2. builds the body of each pane showing,
//! 3. turns each [`Drawn`] into a placed panel with [`Drawn::panel`],
//! 4. adds [`drags`] on top, so a drag follows the pointer anywhere.

use std::rc::Rc;

use gpui_glass::glass::{GlassPanel, GroupId, LowerSection, PanelLayout, Placement, Position};
use gpui_glass::layout::{Pane, SPLIT_FRACTION, SPLIT_HEIGHT};
use gpui_kit::*;

/// A pane with a name for its tab and its panel's header.
pub trait Titled: Pane {
    fn title(self) -> &'static str;
}

/// One group to draw this frame.
pub struct Drawn<P> {
    pub group: GroupId,
    /// The pane showing in the panel (its chosen tab).
    pub shown: P,
    /// The pane showing in the lower section, if the panel is split.
    pub below: Option<P>,
    placement: Placement,
}

/// The groups to draw, back to front, and where each goes in a window of
/// `viewport` points. `visible` is the panes that exist right now (all of
/// them, for an app whose panes never come and go).
pub fn arrange<P: Pane>(
    layout: &Entity<PanelLayout<P>>,
    visible: &[P],
    viewport: [f32; 2],
    cx: &mut App,
) -> Vec<Drawn<P>> {
    let shown: Vec<(GroupId, P)> = {
        let layout = layout.read(cx);
        layout
            .order
            .iter()
            .filter_map(|&g| layout.shown_pane(g, visible).map(|p| (g, p)))
            .collect()
    };
    let scale = gpui_glass::theme::tokens(cx).text_scale;
    layout.update(cx, |l, _| {
        l.set_drawn(shown.iter().map(|&(g, _)| g).collect(), viewport, scale)
    });
    let layout = layout.read(cx);
    let placements = layout.arrange(&shown, viewport);
    shown
        .iter()
        .zip(&placements)
        .map(|(&(group, shown), &(_, placement))| Drawn {
            group,
            shown,
            below: layout.shown_below(group, visible),
            placement,
        })
        .collect()
}

impl<P: Titled> Drawn<P> {
    /// The group's panel, placed in the window. `body` is the content of
    /// [`shown`](Self::shown) and `lower_body` that of
    /// [`below`](Self::below).
    pub fn panel(
        self,
        layout: &Entity<PanelLayout<P>>,
        visible: &[P],
        body: AnyElement,
        lower_body: Option<AnyElement>,
        cx: &App,
    ) -> AnyElement {
        let g = self.group;
        let lower = self
            .below
            .zip(lower_body)
            .map(|(below, body)| lower_section(layout, visible, g, below, body, cx));
        let panel = panel(layout, visible, g, self.shown, body, lower, cx);
        let placed = match self.placement.position {
            Position::Top { x, y } => div().absolute().left(px(x)).top(px(y)),
            Position::Bottom { x, bottom } => div().absolute().left(px(x)).bottom(px(bottom)),
        };
        placed
            .child(panel.max_height(self.placement.max_height))
            .into_any_element()
    }
}

/// The lower section of split group `g`, showing `below`.
fn lower_section<P: Titled>(
    layout: &Entity<PanelLayout<P>>,
    visible: &[P],
    g: GroupId,
    below: P,
    body: AnyElement,
    cx: &App,
) -> LowerSection<P> {
    let model = layout.read(cx);
    let tabs = model
        .visible_below(g, visible)
        .into_iter()
        .map(|p| (p, p.title().into()))
        .collect();
    let fraction = model
        .group(g)
        .and_then(|group| group.split.as_ref())
        .map_or(SPLIT_FRACTION, |split| split.fraction);
    // a handler that changes the layout and redraws
    let change = |f: fn(&mut PanelLayout<P>, GroupId)| {
        let l = layout.clone();
        Rc::new(move |_: &mut Window, cx: &mut App| {
            l.update(cx, |l, cx| {
                f(l, g);
                cx.notify();
            })
        })
    };
    let (focus, press, divider) = (layout.clone(), layout.clone(), layout.clone());
    LowerSection {
        title: below.title().into(),
        tabs,
        active: below,
        body,
        actions: None,
        fraction,
        on_tab: Rc::new(move |pane, _, cx| {
            focus.update(cx, |l, cx| {
                l.focus(pane);
                cx.notify();
            })
        }),
        on_press: Rc::new(move |pane, at, _, cx| press.update(cx, |l, _| l.press_tab(g, pane, at))),
        on_unsplit: change(|l, g| l.unsplit(g)),
        on_close: None,
        on_divider: Rc::new(move |at, span, _, cx| {
            divider.update(cx, |l, _| l.begin_divider(g, at, span))
        }),
        on_divider_reset: change(|l, g| l.reset_divider(g)),
    }
}

/// Group `g`'s panel, showing `shown`: every gesture the header, the tabs
/// and the edges report goes to the layout.
fn panel<P: Titled>(
    layout: &Entity<PanelLayout<P>>,
    visible: &[P],
    g: GroupId,
    shown: P,
    body: AnyElement,
    lower: Option<LowerSection<P>>,
    cx: &App,
) -> GlassPanel<P> {
    let model = layout.read(cx);
    let id = SharedString::from(format!("panel-{}", g.0));
    let Some(group) = model.group(g) else {
        return GlassPanel::new(id, 0.0, "");
    };
    let tabs: Vec<(P, SharedString)> = model
        .visible_in(g, visible)
        .into_iter()
        .map(|p| (p, p.title().into()))
        .collect();
    let l = layout.clone();
    let mut panel = GlassPanel::new(id, model.content_width(g, shown), shown.title())
        .minimized(group.minimized)
        // a split panel never resized still needs room for both sections
        .height(match &lower {
            Some(_) => group.height.or(Some(SPLIT_HEIGHT)),
            None => group.height,
        })
        .lower(lower)
        .drop_hint(
            model
                .merge_target()
                .filter(|&(target, _)| target == g)
                .map(|(_, kind)| kind),
        )
        .body(body)
        .on_minimize({
            let l = l.clone();
            move |_, cx| {
                l.update(cx, |l, cx| {
                    l.toggle_minimized(g);
                    cx.notify();
                })
            }
        })
        .on_drag_start({
            let l = l.clone();
            move |at, _, cx| l.update(cx, |l, _| l.begin_drag(g, at))
        })
        .on_bounds({
            let l = l.clone();
            move |b, natural, cx| {
                l.update(cx, |l, _| {
                    l.set_bounds(g, b);
                    l.set_natural_height(g, natural);
                })
            }
        })
        .on_resize({
            let l = l.clone();
            move |edges, at, _, cx| {
                l.update(cx, |l, cx| {
                    l.begin_resize(g, edges, at);
                    cx.notify();
                })
            }
        })
        .on_reset_size({
            let l = l.clone();
            move |edges, _, cx| {
                l.update(cx, |l, cx| {
                    l.reset_size(g, edges);
                    cx.notify();
                })
            }
        });
    if tabs.len() > 1 {
        let (focus, press) = (l.clone(), l);
        panel = panel
            .tabs(tabs, Some(shown), move |pane, _, cx| {
                focus.update(cx, |l, cx| {
                    l.focus(pane);
                    cx.notify();
                })
            })
            .on_tab_press(move |pane, at, _, cx| press.update(cx, |l, _| l.press_tab(g, pane, at)));
    }
    panel
}

/// A layer over the window that keeps a panel drag, resize or divider
/// drag following the pointer wherever it goes, and ends it on release.
/// Add it after the panels.
pub fn drags<P: Pane>(layout: Entity<PanelLayout<P>>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let l = layout.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && l.read(cx).dragging() {
                    let vp = window.viewport_size();
                    let vp = [f32::from(vp.width), f32::from(vp.height)];
                    let at = [f32::from(e.position.x), f32::from(e.position.y)];
                    l.update(cx, |l, cx| {
                        l.drag_to(at, vp);
                        cx.notify();
                    });
                }
            });
            let l = layout.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    l.update(cx, |l, cx| {
                        l.end_drag();
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
