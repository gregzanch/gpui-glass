//! Movable panels in one call: [`Panels`] draws the panels of a
//! [`PanelLayout`] and sends every gesture on them back to it (move, tab,
//! split, tear out, resize, minimize), so an app only says what is inside
//! each pane.
//!
//! ```no_run
//! use gpui_glass::app::{self, GlassApp};
//! use gpui_glass::layout::{Anchor, Pane, PanelLayout};
//! use gpui_glass::panels::{Panels, Titled};
//! use gpui_glass::widgets;
//! use gpui_kit::*;
//!
//! #[derive(Clone, Copy, Debug, PartialEq)]
//! enum MyPane {
//!     Controls,
//!     Readout,
//! }
//!
//! impl Pane for MyPane {
//!     const FIXED: &'static [Self] = &[MyPane::Controls, MyPane::Readout];
//!
//!     fn width(self) -> f32 {
//!         280.0
//!     }
//!
//!     fn key(self) -> Option<&'static str> {
//!         Some(match self {
//!             MyPane::Controls => "controls",
//!             MyPane::Readout => "readout",
//!         })
//!     }
//!
//!     fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
//!         vec![
//!             (vec![MyPane::Controls], Anchor::Left(0)),
//!             (vec![MyPane::Readout], Anchor::Right(0)),
//!         ]
//!     }
//! }
//!
//! impl Titled for MyPane {
//!     fn title(self) -> &'static str {
//!         match self {
//!             MyPane::Controls => "Controls",
//!             MyPane::Readout => "Readout",
//!         }
//!     }
//! }
//!
//! struct Main {
//!     layout: Entity<PanelLayout<MyPane>>,
//! }
//!
//! impl Render for Main {
//!     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         app::root(cx).child(
//!             Panels::new(&self.layout).show(window, cx, |pane, cx| match pane {
//!                 MyPane::Controls => widgets::note("Sliders go here.", cx),
//!                 MyPane::Readout => widgets::note("And the numbers here.", cx),
//!             }),
//!         )
//!     }
//! }
//!
//! fn main() {
//!     GlassApp::new("My app").run(|_, cx| Main {
//!         layout: cx.new(|_| PanelLayout::default()),
//!     });
//! }
//! ```
//!
//! [`Panels::show`] asks for the body of each pane that is showing this
//! frame and for no other. A body is any element, or a [`PaneContent`]
//! when the pane also wants a caption, header buttons or a close button.
//! [`Panels::visible`] names the panes that exist right now, for an app
//! whose panes come and go, and [`Panels::titled`] takes the titles from a
//! function, for panes named after something that changes.
//!
//! An app that needs more than that (its own element between two panels,
//! a pin button, another header) does the same steps itself, as
//! [`Panels::show`] does: [`arrange`] says which groups to draw and where,
//! [`Drawn::panel`] gives each one's [`GlassPanel`] already connected to
//! the layout, [`Drawn::place`] puts it in the window, and [`drags`] goes
//! on top.

use std::borrow::{Borrow, BorrowMut};
use std::rc::Rc;

use gpui_kit::*;

use super::glass::{GlassPanel, LowerSection};
use super::layout::{
    GroupId, Pane, PanelLayout, Placement, Position, SPLIT_FRACTION, SPLIT_HEIGHT,
};
use super::transition::{self, Morphs, ViewTransition};
use super::window_frame;

/// A pane with a fixed name for its tab and its panel's header.
pub trait Titled: Pane {
    fn title(self) -> &'static str;
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What one pane shows: its body, and what its header carries beside the
/// title. Any element converts into one with only a body.
pub struct PaneContent {
    body: AnyElement,
    eyebrow: Option<SharedString>,
    summary: Option<SharedString>,
    compact: bool,
    actions: Option<AnyElement>,
    on_close: Option<Handler>,
}

impl PaneContent {
    pub fn new(body: impl IntoElement) -> Self {
        PaneContent {
            body: body.into_any_element(),
            eyebrow: None,
            summary: None,
            compact: false,
            actions: None,
            on_close: None,
        }
    }

    /// Small uppercase caption above the title. Not drawn while the pane
    /// is the lower section of a split panel.
    pub fn eyebrow(mut self, text: impl Into<SharedString>) -> Self {
        self.eyebrow = Some(text.into());
        self
    }

    /// One line shown while the panel is minimized (a readout's current
    /// value, say).
    pub fn summary(mut self, text: impl Into<SharedString>) -> Self {
        self.summary = Some(text.into());
        self
    }

    /// The small one-line title, as plots use.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// The pane's own header buttons, left of minimize and close. A press
    /// there does not drag the panel.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    /// Give the header a close button that calls `f`. What closing means
    /// is the app's: usually taking the pane out of the visible ones.
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl<E: IntoElement> From<E> for PaneContent {
    fn from(body: E) -> Self {
        PaneContent::new(body)
    }
}

/// The panels of a layout, about to be drawn. Built each frame by the
/// root view, whose element must fill the window (as
/// [`app::root`](crate::app::root) does): the layout places panels in
/// window points.
pub struct Panels<'a, P: Pane> {
    layout: Entity<PanelLayout<P>>,
    visible: &'a [P],
    titles: Box<dyn Fn(P) -> SharedString + 'a>,
    morphs: Option<Morphs>,
}

impl<'a, P: Titled> Panels<'a, P> {
    /// The panels of `layout`, each pane named by its [`Titled::title`].
    pub fn new(layout: &Entity<PanelLayout<P>>) -> Self {
        Self::titled(layout, |pane| pane.title().into())
    }
}

impl<'a, P: Pane> Panels<'a, P> {
    /// The panels of `layout`, each pane named by `titles`: for panes
    /// whose names change while the app runs.
    pub fn titled(
        layout: &Entity<PanelLayout<P>>,
        titles: impl Fn(P) -> SharedString + 'a,
    ) -> Self {
        Panels {
            layout: layout.clone(),
            visible: P::FIXED,
            titles: Box::new(titles),
            morphs: None,
        }
    }

    /// When a panel's tab changes, turn the parts of the one pane into the
    /// parts of the other in place of fading the new body in: a
    /// [view transition](crate::transition) for every panel. The parts are
    /// the elements the panes' bodies name with
    /// [`morph_part`](crate::transition::MorphPart::morph_part).
    ///
    /// While one runs, [`show`](Self::show) asks for the body of the pane
    /// that leaves too.
    pub fn morphs(mut self, morphs: Morphs) -> Self {
        self.morphs = Some(morphs);
        self
    }

    /// The panes that exist right now. Without this it is every fixed
    /// pane. A pane left out keeps its place in the layout.
    pub fn visible(mut self, visible: &'a [P]) -> Self {
        self.visible = visible;
        self
    }

    /// Draw the panels. `body` is called once for each pane showing this
    /// frame (the chosen tab of each group, and the lower pane of a split
    /// one) with the same `cx` the view's `render` was given, and returns
    /// what the pane holds: an element or a [`PaneContent`].
    ///
    /// The result is one layer over the window. Add it after the scene
    /// and before anything that should sit above the panels.
    pub fn show<C, E>(
        self,
        window: &Window,
        cx: &mut C,
        mut body: impl FnMut(P, &mut C) -> E,
    ) -> Div
    where
        C: BorrowMut<App>,
        E: Into<PaneContent>,
    {
        let room = window_frame::content(window, <C as Borrow<App>>::borrow(cx));
        let viewport = [f32::from(room.size.width), f32::from(room.size.height)];
        self.layout
            .update(<C as BorrowMut<App>>::borrow_mut(cx), |l, _| {
                l.set_origin([f32::from(room.origin.x), f32::from(room.origin.y)])
            });
        let drawn = arrange(
            &self.layout,
            self.visible,
            viewport,
            <C as BorrowMut<App>>::borrow_mut(cx),
        );
        let mut layer = div().absolute().inset_0();
        for group in drawn {
            let mut section = |pane: P, lower: bool, cx: &mut C| -> PaneContent {
                let Some(morphs) = &self.morphs else {
                    return body(pane, cx).into();
                };
                let (from, busy) = self
                    .layout
                    .update(<C as BorrowMut<App>>::borrow_mut(cx), |l, _| {
                        l.turn(group.group, lower, pane)
                    });
                // a pane that is gone from the app has no body to leave with
                let from = from.filter(|pane| self.visible.contains(pane));
                let (mut content, leaving): (PaneContent, _) = match from {
                    None => (body(pane, cx).into(), None),
                    Some(from) => transition::drawing(|| {
                        let leaving: PaneContent = body(from, cx).into();
                        (body(pane, cx).into(), Some((from, leaving.body)))
                    }),
                };
                content.body = ViewTransition::new("view", pane)
                    .morphs(morphs.clone())
                    .drawn(content.body, leaving, busy)
                    .into_any_element();
                content
            };
            let content = section(group.shown, false, cx);
            let lower = group.below.map(|pane| section(pane, true, cx));
            let panel = group
                .panel(
                    &self.layout,
                    self.visible,
                    &*self.titles,
                    content,
                    lower,
                    <C as Borrow<App>>::borrow(cx),
                )
                .fade_body(self.morphs.is_none());
            layer = layer.child(group.place(panel));
        }
        // panel drags follow the pointer anywhere in the window
        layer.child(drags(self.layout))
    }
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
    let scale = super::theme::tokens(cx).text_scale;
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

impl<P: Pane> Drawn<P> {
    /// The group's panel, with every gesture its header, tabs, edges and
    /// divider report sent to the layout. `content` is what
    /// [`shown`](Self::shown) holds and `lower` what [`below`](Self::below)
    /// does; `titles` names a pane on its tab and in the header.
    pub fn panel(
        &self,
        layout: &Entity<PanelLayout<P>>,
        visible: &[P],
        titles: &dyn Fn(P) -> SharedString,
        content: PaneContent,
        lower: Option<PaneContent>,
        cx: &App,
    ) -> GlassPanel<P> {
        let g = self.group;
        let lower = self
            .below
            .zip(lower)
            .map(|(below, content)| lower_section(layout, visible, titles, g, below, content, cx));
        panel(layout, visible, titles, g, self.shown, content, lower, cx)
            .max_height(self.placement.max_height)
    }

    /// `panel` where the layout puts this group in the window.
    pub fn place(&self, panel: impl IntoElement) -> Div {
        let placed = match self.placement.position {
            Position::Top { x, y } => div().absolute().left(px(x)).top(px(y)),
            Position::Bottom { x, bottom } => div().absolute().left(px(x)).bottom(px(bottom)),
        };
        placed.child(panel)
    }
}

/// The lower section of split group `g`, showing `below`.
fn lower_section<P: Pane>(
    layout: &Entity<PanelLayout<P>>,
    visible: &[P],
    titles: &dyn Fn(P) -> SharedString,
    g: GroupId,
    below: P,
    content: PaneContent,
    cx: &App,
) -> LowerSection<P> {
    let model = layout.read(cx);
    let tabs = model
        .visible_below(g, visible)
        .into_iter()
        .map(|p| (p, titles(p)))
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
        title: titles(below),
        tabs,
        active: below,
        body: content.body,
        actions: content.actions,
        fraction,
        on_tab: Rc::new(move |pane, _, cx| {
            focus.update(cx, |l, cx| {
                l.focus(pane);
                cx.notify();
            })
        }),
        on_press: Rc::new(move |pane, at, _, cx| press.update(cx, |l, _| l.press_tab(g, pane, at))),
        on_unsplit: change(|l, g| l.unsplit(g)),
        on_close: content.on_close,
        on_divider: Rc::new(move |at, span, _, cx| {
            divider.update(cx, |l, _| l.begin_divider(g, at, span))
        }),
        on_divider_reset: change(|l, g| l.reset_divider(g)),
    }
}

/// Group `g`'s panel, showing `shown`: every gesture the header, the tabs
/// and the edges report goes to the layout.
#[allow(clippy::too_many_arguments)]
fn panel<P: Pane>(
    layout: &Entity<PanelLayout<P>>,
    visible: &[P],
    titles: &dyn Fn(P) -> SharedString,
    g: GroupId,
    shown: P,
    content: PaneContent,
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
        .map(|p| (p, titles(p)))
        .collect();
    let l = layout.clone();
    let mut panel = GlassPanel::new(id, model.content_width(g, shown), titles(shown))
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
        .compact(content.compact)
        .summary(content.summary)
        .actions(content.actions)
        .body(content.body)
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
    if let Some(eyebrow) = content.eyebrow {
        panel = panel.eyebrow(eyebrow);
    }
    if let Some(close) = content.on_close {
        panel = panel.on_close(move |window, cx| close(window, cx));
    }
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
/// Add it after the panels. [`Panels::show`] includes it.
pub fn drags<P: Pane>(layout: Entity<PanelLayout<P>>) -> impl IntoElement {
    let origin = layout.clone();
    canvas(
        // for an app that places the panels without `Panels::show`
        move |_, window, cx| {
            let at = window_frame::content(window, cx).origin;
            origin.update(cx, |l, _| l.set_origin([f32::from(at.x), f32::from(at.y)]));
        },
        move |_, _, window, _| {
            let l = layout.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && l.read(cx).dragging() {
                    let vp = window_frame::content(window, cx).size;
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

// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests {
    //! `Panels` in a headless window, driven with simulated presses: the
    //! panels are drawn where the layout says, and gestures on them reach
    //! the layout.

    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::*;
    // the gpui glob brings its own `test` macro; the gpui tests name theirs in full
    use core::prelude::v1::test;

    use super::{PaneContent, Panels, Titled};
    use crate::icons::Glyph;
    use crate::layout::{Anchor, Pane, PanelLayout};
    use crate::theme;
    use crate::transition::Morphs;
    use crate::widgets::{icon_button, ButtonLook};
    use gpui_kit::test::TestQueryExt;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Bench {
        Left,
        Right,
    }

    impl Pane for Bench {
        const FIXED: &'static [Self] = &[Bench::Left, Bench::Right];

        fn width(self) -> f32 {
            240.0
        }

        fn key(self) -> Option<&'static str> {
            Some(match self {
                Bench::Left => "left",
                Bench::Right => "right",
            })
        }

        fn default_groups() -> Vec<(Vec<Self>, Anchor)> {
            vec![
                (vec![Bench::Left], Anchor::Left(0)),
                (vec![Bench::Right], Anchor::Right(0)),
            ]
        }
    }

    impl Titled for Bench {
        fn title(self) -> &'static str {
            match self {
                Bench::Left => "Left",
                Bench::Right => "Right",
            }
        }
    }

    /// The name a pane's body is found by.
    fn body_name(pane: Bench) -> &'static str {
        match pane {
            Bench::Left => "body-left",
            Bench::Right => "body-right",
        }
    }

    struct Desk {
        layout: Entity<PanelLayout<Bench>>,
        visible: Vec<Bench>,
        /// The panes whose bodies the last frame asked for.
        asked: Rc<RefCell<Vec<Bench>>>,
        /// Presses of a close button, by pane.
        closed: Rc<RefCell<Vec<Bench>>>,
        /// Presses of the app's own header button, by pane.
        acted: Rc<RefCell<Vec<Bench>>>,
        morphs: Option<Morphs>,
    }

    /// The name a pane's own header button is found by.
    fn act_name(pane: Bench) -> &'static str {
        match pane {
            Bench::Left => "act-left",
            Bench::Right => "act-right",
        }
    }

    impl Desk {
        fn new(cx: &mut Context<Self>) -> Self {
            Desk {
                layout: cx.new(|_| PanelLayout::default()),
                visible: Bench::FIXED.to_vec(),
                asked: Rc::default(),
                closed: Rc::default(),
                acted: Rc::default(),
                morphs: None,
            }
        }
    }

    impl Render for Desk {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.asked.borrow_mut().clear();
            let (asked, closed) = (self.asked.clone(), self.closed.clone());
            let acted = self.acted.clone();
            let mut panels = Panels::new(&self.layout).visible(&self.visible);
            if let Some(morphs) = &self.morphs {
                panels = panels.morphs(morphs.clone());
            }
            crate::app::root(cx).child(panels.show(window, cx, |pane, cx| {
                asked.borrow_mut().push(pane);
                let (closed, acted) = (closed.clone(), acted.clone());
                PaneContent::new(
                    div()
                        .h(px(80.0))
                        .debug_selector(move || body_name(pane).into())
                        .child(pane.title()),
                )
                .actions(icon_button(
                    act_name(pane),
                    Glyph::Plus,
                    26.0,
                    ButtonLook::Chip,
                    move |_, _| acted.borrow_mut().push(pane),
                    cx,
                ))
                .on_close(move |_, _| closed.borrow_mut().push(pane))
            }))
        }
    }

    fn desk(cx: &mut TestAppContext) -> (Entity<Desk>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
        });
        let (view, cx) = cx.add_window_view(|_, cx| Desk::new(cx));
        cx.run_until_parked();
        (view, cx)
    }

    /// The same in a window opened as an app opens it, which has the frame
    /// around the view that `window_frame::content` counts with.
    fn framed_desk(cx: &mut TestAppContext) -> (Entity<Desk>, &mut VisualTestContext) {
        let opened = Rc::new(RefCell::new(None));
        let found = opened.clone();
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
            let opening =
                crate::window_frame::open(WindowOptions::default(), cx, |_, cx| cx.new(Desk::new));
            cx.spawn(async move |_| *found.borrow_mut() = opening.await.ok())
                .detach();
        });
        cx.run_until_parked();
        let (window, view) = opened.take().expect("the window opened");
        let cx = VisualTestContext::from_window(window, cx).into_mut();
        (view, cx)
    }

    /// Where the panel holding `pane` was drawn, `[x, y, w, h]`, as the
    /// layout heard it.
    fn panel_bounds(view: &Entity<Desk>, pane: Bench, cx: &mut VisualTestContext) -> [f32; 4] {
        cx.update(|_, cx| {
            let layout = view.read(cx).layout.read(cx);
            let g = layout.group_of(pane).expect("the pane is in a group");
            layout.bounds(g).expect("the panel reported its bounds")
        })
    }

    fn asked(view: &Entity<Desk>, cx: &mut VisualTestContext) -> Vec<Bench> {
        cx.update(|_, cx| view.read(cx).asked.borrow().clone())
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }

    fn drag_between(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
        cx.simulate_mouse_move(from, None, Modifiers::none());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    /// A point on the header of the panel at `bounds`, on its title.
    fn header(bounds: [f32; 4]) -> Point<Pixels> {
        at(bounds[0] + 40.0, bounds[1] + theme::PANEL_PAD + 10.0)
    }

    /// The center of the header button `from_right` places from the right
    /// end: 0 is close, 1 is minimize.
    fn header_button(bounds: [f32; 4], from_right: f32) -> Point<Pixels> {
        let [x, y, w, _] = bounds;
        at(
            x + w - 1.0 - theme::PANEL_PAD - 13.0 - 30.0 * from_right,
            y + 1.0 + theme::PANEL_PAD + 13.0,
        )
    }

    /// Where the app draws the window's frame, its content does not start
    /// in the corner of the window, which the pointer is measured from.
    #[gpui_kit::test]
    fn a_panel_follows_the_pointer_in_a_window_the_app_frames(cx: &mut TestAppContext) {
        let (view, cx) = framed_desk(cx);
        let window = cx.update(|window, _| window.window_handle());
        cx.simulate_window_decorations_change(
            window,
            Decorations::Client {
                tiling: Tiling::default(),
            },
        );
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let origin = cx.update(|window, cx| crate::window_frame::content(window, cx).origin);
        assert!(origin.x > px(0.0) && origin.y > px(0.0));

        let before = panel_bounds(&view, Bench::Left, cx);
        let from = header(before) + origin;
        // far enough from every edge to snap to none
        drag_between(cx, from, from + at(140.0, 170.0));
        let after = panel_bounds(&view, Bench::Left, cx);
        assert_eq!(
            [after[0] - before[0], after[1] - before[1]],
            [140.0, 170.0],
            "it moved as far as the pointer"
        );
    }

    #[gpui_kit::test]
    fn each_showing_pane_gets_a_panel_where_the_layout_puts_it(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let viewport = cx.update(|window, _| f32::from(window.viewport_size().width));

        let mut bodies = asked(&view, cx);
        bodies.sort_by_key(|&p| p == Bench::Right);
        assert_eq!(bodies, [Bench::Left, Bench::Right], "one body each");

        let left = panel_bounds(&view, Bench::Left, cx);
        let right = panel_bounds(&view, Bench::Right, cx);
        assert_eq!(left[0], theme::EDGE, "docked at the left edge");
        assert_eq!(right[0] + right[2], viewport - theme::EDGE, "and the right");
        for (pane, panel) in [(Bench::Left, left), (Bench::Right, right)] {
            let body = cx.debug_bounds(body_name(pane)).expect("the body is drawn");
            let x = f32::from(body.origin.x);
            assert!(
                x > panel[0] && x + f32::from(body.size.width) < panel[0] + panel[2],
                "{pane:?}'s body is inside its panel"
            );
        }
    }

    #[gpui_kit::test]
    fn a_pane_that_is_not_visible_is_not_asked_for(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        view.update(cx, |desk, cx| {
            desk.visible = vec![Bench::Right];
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(asked(&view, cx), [Bench::Right]);
        assert!(cx.debug_bounds(body_name(Bench::Left)).is_none());
        assert!(cx.debug_bounds(body_name(Bench::Right)).is_some());
    }

    /// Both panes in one panel, the left one on show, with view
    /// transitions of a second between them.
    fn tabbed(cx: &mut TestAppContext) -> (Entity<Desk>, &mut VisualTestContext) {
        let (view, cx) = desk(cx);
        cx.update(|_, cx| {
            cx.set_reduce_motion(false);
            view.update(cx, |desk, cx| {
                desk.morphs = Some(Morphs::new().seconds(1.0));
                desk.layout.update(cx, |l, _| {
                    let [left, right] = Bench::FIXED else {
                        panic!("two panes")
                    };
                    let (a, b) = (l.group_of(*left).unwrap(), l.group_of(*right).unwrap());
                    l.merge(b, a);
                    l.focus(*left);
                });
                cx.notify();
            })
        });
        cx.run_until_parked();
        wait(1.2, cx);
        assert_eq!(asked(&view, cx), [Bench::Left]);
        (view, cx)
    }

    fn wait(seconds: f32, cx: &mut VisualTestContext) {
        let time = std::time::Duration::from_secs_f32(seconds);
        cx.executor().advance_clock(time);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    fn focus(view: &Entity<Desk>, pane: Bench, cx: &mut VisualTestContext) {
        view.update(cx, |desk, cx| {
            desk.layout.update(cx, |l, _| l.focus(pane));
            cx.notify();
        });
        cx.run_until_parked();
        wait(0.001, cx);
    }

    #[gpui_kit::test]
    fn with_morphs_the_pane_that_leaves_is_drawn_until_it_has(cx: &mut TestAppContext) {
        let (view, cx) = tabbed(cx);
        focus(&view, Bench::Right, cx);
        assert_eq!(asked(&view, cx), [Bench::Left, Bench::Right]);
        wait(0.5, cx);
        assert_eq!(asked(&view, cx), [Bench::Left, Bench::Right]);
        assert!(cx.debug_bounds(body_name(Bench::Left)).is_some());
        // the change ends, and with the next frame the old pane is let go
        wait(0.6, cx);
        wait(0.0, cx);
        assert_eq!(asked(&view, cx), [Bench::Right]);
        assert!(cx.debug_bounds(body_name(Bench::Left)).is_none());
    }

    #[gpui_kit::test]
    fn a_pane_taken_away_mid_change_ends_the_change(cx: &mut TestAppContext) {
        let (view, cx) = tabbed(cx);
        focus(&view, Bench::Right, cx);
        view.update(cx, |desk, cx| {
            desk.visible = vec![Bench::Right];
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(asked(&view, cx), [Bench::Right]);
        wait(0.1, cx);
        assert_eq!(asked(&view, cx), [Bench::Right]);
        assert!(cx.debug_bounds(body_name(Bench::Right)).is_some());
    }

    #[gpui_kit::test]
    fn dragging_a_header_moves_its_panel(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let before = panel_bounds(&view, Bench::Left, cx);
        let from = header(before);
        drag_between(cx, from, from + at(300.0, 150.0));

        let after = panel_bounds(&view, Bench::Left, cx);
        assert_eq!(
            [after[0], after[1]],
            [before[0] + 300.0, before[1] + 150.0],
            "the panel followed the pointer"
        );
        let dragging = cx.update(|_, cx| view.read(cx).layout.read(cx).dragging());
        assert!(!dragging, "the release ended the drag");
    }

    #[gpui_kit::test]
    fn a_panel_dropped_on_another_becomes_its_tab(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let left = panel_bounds(&view, Bench::Left, cx);
        let right = panel_bounds(&view, Bench::Right, cx);
        // onto the upper part of the other panel: a merge, not a split
        drag_between(cx, header(left), at(right[0] + 60.0, right[1] + 24.0));

        let (groups, group) = cx.update(|_, cx| {
            let layout = view.read(cx).layout.read(cx);
            (layout.groups.len(), layout.group_of(Bench::Right))
        });
        assert_eq!(groups, 1, "the two panels are one group");
        assert_eq!(asked(&view, cx), [Bench::Left], "showing the dropped pane");

        // the other pane's tab brings it back
        let tab: &'static str = Box::leak(
            format!("panel-{}-tab-{:?}", group.expect("a group").0, Bench::Right).into_boxed_str(),
        );
        let tab = cx.debug_bounds(tab).expect("the group shows tabs");
        click(cx, tab.center());
        assert_eq!(asked(&view, cx), [Bench::Right]);
    }

    #[gpui_kit::test]
    fn a_panel_dropped_on_anothers_lower_part_splits_it(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let left = panel_bounds(&view, Bench::Left, cx);
        let right = panel_bounds(&view, Bench::Right, cx);
        drag_between(
            cx,
            header(left),
            at(right[0] + 60.0, right[1] + right[3] - 6.0),
        );

        let groups = cx.update(|_, cx| view.read(cx).layout.read(cx).groups.len());
        assert_eq!(groups, 1, "the two panels are one group");
        assert_eq!(
            asked(&view, cx),
            [Bench::Right, Bench::Left],
            "one panel asks for both bodies, the upper first"
        );
        let upper = cx.debug_bounds(body_name(Bench::Right)).expect("drawn");
        let lower = cx.debug_bounds(body_name(Bench::Left)).expect("drawn");
        assert!(lower.origin.y > upper.origin.y, "the dropped pane is below");
    }

    /// Presses the app's own header button of `pane`, then drags from it.
    fn press_then_drag_from_action(
        view: &Entity<Desk>,
        pane: Bench,
        cx: &mut VisualTestContext,
    ) -> [[f32; 4]; 2] {
        let place = |cx: &mut VisualTestContext| {
            cx.update(|window, _| window.find_by_label(act_name(pane)).bounds().center())
        };
        let from = place(cx);
        click(cx, from);
        let acted = cx.update(|_, cx| view.read(cx).acted.take());
        assert_eq!(acted, [pane], "the button still works");
        let before = panel_bounds(view, pane, cx);
        drag_between(cx, from, at(500.0, 600.0));
        [before, panel_bounds(view, pane, cx)]
    }

    #[gpui_kit::test]
    fn a_drag_from_the_apps_own_header_button_leaves_the_panel(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let [before, after] = press_then_drag_from_action(&view, Bench::Right, cx);
        assert_eq!(after, before);
    }

    #[gpui_kit::test]
    fn nor_does_a_button_in_the_lower_half_tear_it_out(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let left = panel_bounds(&view, Bench::Left, cx);
        let right = panel_bounds(&view, Bench::Right, cx);
        let lower_part = at(right[0] + 60.0, right[1] + right[3] - 6.0);
        drag_between(cx, header(left), lower_part);

        let [before, after] = press_then_drag_from_action(&view, Bench::Left, cx);
        assert_eq!(after, before);
        let groups = cx.update(|_, cx| view.read(cx).layout.read(cx).groups.len());
        assert_eq!(groups, 1, "still one split panel");

        // the lower title still does, well left of the button
        let button = cx.update(|window, _| {
            window
                .find_by_label(act_name(Bench::Left))
                .bounds()
                .center()
        });
        drag_between(cx, button - at(120.0, 0.0), at(500.0, 600.0));
        let groups = cx.update(|_, cx| view.read(cx).layout.read(cx).groups.len());
        assert_eq!(groups, 2);
    }

    #[gpui_kit::test]
    fn the_header_buttons_minimize_and_close(cx: &mut TestAppContext) {
        let (view, cx) = desk(cx);
        let left = panel_bounds(&view, Bench::Left, cx);
        click(cx, header_button(left, 0.0));
        let closed = cx.update(|_, cx| view.read(cx).closed.borrow().clone());
        assert_eq!(closed, [Bench::Left], "the pane's own close handler ran");

        click(cx, header_button(left, 1.0));
        let minimized = cx.update(|_, cx| {
            let layout = view.read(cx).layout.read(cx);
            let g = layout.group_of(Bench::Left).expect("a group");
            layout.group(g).expect("the group").minimized
        });
        assert!(minimized);
    }
}
