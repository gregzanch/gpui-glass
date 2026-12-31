//! Floating glass panels over the scene.
//!
//! The model, [`PanelLayout`], lives in [`super::layout`] and is
//! re-exported here. [`GlassPanel`] draws one group: fill, edge, shadow, a
//! header with an eyebrow caption, title, tabs, pin, minimize and close,
//! the body, the lower section of a split panel under a divider, resize
//! handles on its left, right and bottom edges, and the outline that marks
//! it as the drop target of a merge or a split.
//!
//! The frosted backdrop comes from [`super::frost`].

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use std::fmt::Debug;

use super::corners::{self, Skin, Skinned};
use super::debug::{Mark, Marked};
use super::motion::{self, child_id};
use super::theme::{self, pal, pt};

pub use super::layout::{
    pane_width, Anchor, DropKind, GroupId, Pane, PanelGroup, PanelLayout, Placement, Position,
    ResizeEdges,
};

/// What names a tab of a panel: any small copyable id, usually the app's
/// [`Pane`] type. A panel without tabs can use `()`.
pub trait TabId: Copy + PartialEq + Debug + 'static {}

impl<T: Copy + PartialEq + Debug + 'static> TabId for T {}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type PointHandler = Rc<dyn Fn([f32; 2], &mut Window, &mut App)>;
type TabHandler<P> = Rc<dyn Fn(P, &mut Window, &mut App)>;
type BoundsHandler = Rc<dyn Fn([f32; 4], f32, &mut App)>;
type TabPressHandler<P> = Rc<dyn Fn(P, [f32; 2], &mut Window, &mut App)>;
type ResizeHandler = Rc<dyn Fn(ResizeEdges, [f32; 2], &mut Window, &mut App)>;
type ResetHandler = Rc<dyn Fn(ResizeEdges, &mut Window, &mut App)>;
type DividerHandler = Rc<dyn Fn([f32; 2], f32, &mut Window, &mut App)>;

/// An object pane's name under its kind caption (A board: 18 pt).
const TITLE_UNDER_EYEBROW: f32 = 18.0;
/// Height of the divider between a split panel's sections.
const DIVIDER: f32 = 12.0;
/// Height of the fades that show a section scrolls further.
const FADE: f32 = 28.0;

/// Thickness of the invisible resize grips along a panel's edges.
const GRIP: f32 = 8.0;
/// Size of the bottom corner grips.
const CORNER_GRIP: f32 = 16.0;
/// Corner radius and padding of a minimized panel.
const MINIMIZED_RADIUS: f32 = 20.0;
const MINIMIZED_PAD: f32 = 12.0;
/// A minimized panel's height before one has been measured: its one-line
/// header, the padding and the border.
const MINIMIZED_HEIGHT: f32 = 54.0;
/// How far above its place a body starts when its tab is chosen. Above,
/// not below: a body that started lower would reach past the panel's
/// bottom for a moment, and the panel would offer to scroll.
const ENTER_DROP: f32 = 6.0;

/// What a panel keeps between frames to fold and unfold smoothly: its
/// outer height as last drawn open and minimized, and whether the last
/// frame was part of the move.
#[derive(Clone, Copy, Default)]
struct Fold {
    open_h: f32,
    minimized_h: f32,
    moving: bool,
}

impl Fold {
    /// The panel's height `t` of the way from minimized (0) to open (1).
    /// `None` until the open height is known: the panel then takes its
    /// own height.
    fn height_at(self, t: f32) -> Option<f32> {
        let minimized = if self.minimized_h > 0.0 {
            self.minimized_h
        } else {
            MINIMIZED_HEIGHT
        };
        (self.open_h > 0.0).then(|| motion::lerp(minimized, self.open_h.max(minimized), t))
    }
}

/// A floating panel's inner padding, in points. The panel layout sizes a
/// panel as its content plus [`theme::PANEL_PAD`] on each side at every
/// interface scale, so the padding is the density's and is not scaled:
/// what a compact panel saves goes to its content.
fn panel_pad(cx: &App) -> f32 {
    theme::tokens(cx).metrics.panel_pad.min(theme::PANEL_PAD)
}

/// The glass container: fill, 1 px edge, soft shadow, rounded corners (or
/// squircles, when the live corners are).
pub fn glass(radius: f32, cx: &App) -> Div {
    filled_glass(radius, theme::glass_fill(cx), cx)
}

/// [`glass`] with a fill of its own.
pub(crate) fn filled_glass(radius: f32, fill: Rgba, cx: &App) -> Div {
    let p = pal(cx);
    div()
        .skin(
            Skin::new(px(radius))
                .fill(fill)
                .edge(px(1.0), p.glass_stroke),
            cx,
        )
        .shadow(vec![BoxShadow {
            color: p.shadow.into(),
            offset: point(px(0.0), px(24.0)),
            blur_radius: px(60.0),
            spread_radius: px(0.0),
            inset: false,
        }])
}

/// A glass container with the frosted backdrop, for chrome that floats
/// outside the panel layout (the dock, the status pill). Children draw over
/// the backdrop.
pub fn frosted_glass(radius: f32, cx: &mut App) -> Div {
    glass(radius, cx).relative().child(frosted(radius))
}

/// The frosted fill alone, square and with no edge or shadow, for a bar
/// that runs the window's whole width. A child placed under the bar's
/// content.
pub(crate) fn frosted_strip(window: &Window, cx: &mut App) -> AnyElement {
    match super::frost::backdrop_in(window, cx) {
        Some(_) => frosted(0.0).into_any_element(),
        None => div()
            .absolute()
            .inset_0()
            .bg(theme::glass_fill(cx))
            .into_any_element(),
    }
}

/// The frosted fill: the blurred picture under the panel (or plain ground
/// where the picture does not reach) with the glass tint over it. Sits
/// inside the panel's border, under its content. With no picture behind
/// the window's panels it draws nothing. Looked up as it is painted, when
/// the window is known and has said where its picture is this frame.
fn frosted(radius: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let Some((image, at)) = super::frost::backdrop_in(window, cx) else {
                return;
            };
            corners::paint_frosted(
                bounds,
                px(radius),
                theme::tokens(cx).corners,
                (&image, at),
                [pal(cx).ground, theme::glass_fill(cx)],
                window,
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// One floating panel, its tabs named by `P`. Built each frame by the root
/// view.
#[derive(IntoElement)]
pub struct GlassPanel<P: TabId> {
    id: ElementId,
    width: f32,
    eyebrow: Option<SharedString>,
    title: SharedString,
    compact: bool,
    summary: Option<SharedString>,
    tabs: Vec<(P, SharedString)>,
    active: Option<P>,
    minimized: bool,
    body: Option<AnyElement>,
    fade_body: bool,
    max_height: Option<f32>,
    height: Option<f32>,
    actions: Option<AnyElement>,
    pin: Option<(bool, SharedString, Handler)>,
    drop_hint: Option<DropKind>,
    lower: Option<LowerSection<P>>,
    on_reset: Option<ResetHandler>,
    on_close: Option<Handler>,
    on_minimize: Option<Handler>,
    on_drag_start: Option<PointHandler>,
    on_tab: Option<TabHandler<P>>,
    on_bounds: Option<BoundsHandler>,
    on_tab_press: Option<TabPressHandler<P>>,
    on_resize: Option<ResizeHandler>,
}

impl<P: TabId> GlassPanel<P> {
    pub fn new(id: impl Into<ElementId>, width: f32, title: impl Into<SharedString>) -> Self {
        GlassPanel {
            id: id.into(),
            width,
            eyebrow: None,
            title: title.into(),
            compact: false,
            summary: None,
            tabs: Vec::new(),
            active: None,
            minimized: false,
            body: None,
            fade_body: true,
            max_height: None,
            height: None,
            actions: None,
            pin: None,
            drop_hint: None,
            lower: None,
            on_reset: None,
            on_close: None,
            on_minimize: None,
            on_drag_start: None,
            on_tab: None,
            on_bounds: None,
            on_tab_press: None,
            on_resize: None,
        }
    }

    /// A fixed outer height (the user resized the panel); the body fills
    /// it and scrolls past it. Capped by [`max_height`](Self::max_height).
    pub fn height(mut self, height: Option<f32>) -> Self {
        self.height = height;
        self
    }

    /// The header's pin button: `pinned` shows it pressed, `tip` says what
    /// a click does.
    pub fn pin(
        mut self,
        pinned: bool,
        tip: impl Into<SharedString>,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.pin = Some((pinned, tip.into(), Rc::new(f)));
        self
    }

    /// Outline the panel (or its lower part, for a split) as where a
    /// dragged panel would go.
    pub fn drop_hint(mut self, hint: Option<DropKind>) -> Self {
        self.drop_hint = hint;
        self
    }

    /// The lower section of a split panel.
    pub fn lower(mut self, lower: Option<LowerSection<P>>) -> Self {
        self.lower = lower;
        self
    }

    /// Called with the edges of a resize grip that was double-clicked, to
    /// give the panel back its own size there.
    pub fn on_reset_size(
        mut self,
        f: impl Fn(ResizeEdges, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reset = Some(Rc::new(f));
        self
    }

    /// Called with the pane and window point when a tab is pressed, so a
    /// drag can tear it out.
    pub fn on_tab_press(
        mut self,
        f: impl Fn(P, [f32; 2], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_tab_press = Some(Rc::new(f));
        self
    }

    /// Called with the edges and window point when a resize grip is pressed.
    /// Without it the panel has no grips.
    pub fn on_resize(
        mut self,
        f: impl Fn(ResizeEdges, [f32; 2], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }

    /// Small uppercase caption above the title.
    pub fn eyebrow(mut self, text: impl Into<SharedString>) -> Self {
        self.eyebrow = Some(text.into());
        self
    }

    /// A one-line 13 px title instead of the 20 px one, as the plots use.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// One-line summary shown while minimized (a readout's current value, say).
    pub fn summary(mut self, text: Option<SharedString>) -> Self {
        self.summary = text;
        self
    }

    /// Tabs for a group with several visible panes.
    pub fn tabs(
        mut self,
        tabs: Vec<(P, SharedString)>,
        active: Option<P>,
        on_tab: impl Fn(P, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.tabs = tabs;
        self.active = active;
        self.on_tab = Some(Rc::new(on_tab));
        self
    }

    /// Show the header alone, with the [`summary`](Self::summary) in it.
    pub fn minimized(mut self, minimized: bool) -> Self {
        self.minimized = minimized;
        self
    }

    /// The tallest the whole panel may be; past it the body scrolls.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height.max(120.0));
        self
    }

    /// What the panel holds. It scrolls when it is taller than the panel.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// Whether the body fades in when another tab is chosen. It does unless
    /// told; turn it off for a body that makes the change itself, as a
    /// [`ViewTransition`](crate::transition::ViewTransition) does.
    pub fn fade_body(mut self, fade: bool) -> Self {
        self.fade_body = fade;
        self
    }

    /// The pane's own header buttons, left of minimize and close. A press
    /// there does not drag the panel.
    pub fn actions(mut self, actions: Option<AnyElement>) -> Self {
        self.actions = actions;
        self
    }

    /// Called when the close button is pressed. Without it there is none.
    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Called when the button that minimizes and restores is pressed.
    /// Without it there is none.
    pub fn on_minimize(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_minimize = Some(Rc::new(f));
        self
    }

    /// Called with the window point when the header is pressed.
    pub fn on_drag_start(mut self, f: impl Fn([f32; 2], &mut Window, &mut App) + 'static) -> Self {
        self.on_drag_start = Some(Rc::new(f));
        self
    }

    /// Called during layout with the panel's bounds `[x, y, w, h]` and the
    /// height it would take with its whole body showing.
    pub fn on_bounds(mut self, f: impl Fn([f32; 4], f32, &mut App) + 'static) -> Self {
        self.on_bounds = Some(Rc::new(f));
        self
    }

    /// The header: eyebrow, title and buttons; with `tabs` (two or more
    /// panes showing), the tab strip takes the title's place, since the
    /// chosen tab already names the pane.
    fn header(&mut self, tabs: Option<Div>, cx: &App) -> Div {
        let p = pal(cx);
        let s = theme::sizes(cx);
        let eyebrow = self.eyebrow.take().filter(|_| !self.minimized);
        let title = if self.compact {
            div()
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(p.ink_2)
        } else {
            // an object's name under its kind caption reads larger
            let size = if eyebrow.is_some() && tabs.is_none() {
                TITLE_UNDER_EYEBROW
            } else {
                theme::TEXT_TITLE
            };
            div()
                .text_size(pt(size, cx))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
        };
        let mut title_row = div()
            .flex()
            .items_center()
            .gap(s.space_m)
            .min_h(s.button_h)
            .child(title.truncate().child(self.title.clone()));
        if self.minimized {
            if let Some(summary) = self.summary.take() {
                title_row = title_row.child(
                    div()
                        .font_family(theme::FONT_MONO)
                        .text_size(pt(theme::TEXT_SMALL, cx))
                        .text_color(p.muted)
                        .child(summary),
                );
            }
        }
        let mut buttons = div().flex().items_center().gap(s.space_xs).flex_none();
        // header buttons are `field_h` wide; a pane with tabs has at most
        // one or two actions of its own, so they are counted as one and a half
        let mut button_count = 0.0;
        if let Some(actions) = self.actions.take().filter(|_| !self.minimized) {
            buttons = buttons.child(kept_from_drag(actions));
            button_count += 1.5;
        }
        button_count += [
            self.pin.is_some(),
            self.on_minimize.is_some(),
            self.on_close.is_some(),
        ]
        .into_iter()
        .filter(|b| *b)
        .count() as f32;
        if let Some((pinned, tip, f)) = self.pin.clone() {
            buttons = buttons.child(pin_button(
                SharedString::from(format!("{}-pin", self.id)),
                pinned,
                tip,
                f,
                cx,
            ));
        }
        if let Some(f) = self.on_minimize.clone() {
            buttons = buttons.child(chrome_button(
                ElementId::from(SharedString::from(format!("{:?}-min", self.id))),
                if self.minimized {
                    IconName::Maximize
                } else {
                    IconName::Minus
                },
                f,
                cx,
            ));
        }
        if let Some(f) = self.on_close.clone() {
            buttons = buttons.child(chrome_button(
                ElementId::from(SharedString::from(format!("{:?}-close", self.id))),
                IconName::Close,
                f,
                cx,
            ));
        }

        let drag = self.on_drag_start.clone();
        // with a caption, the buttons share its row and the title gets the
        // full width below; tabs that fit share the buttons' row, else the
        // pane's title does and the tabs get a row of their own under it
        let header = match (tabs, eyebrow) {
            (Some(tabs), _) if self.tabs_fit(button_count, cx) => div()
                .flex()
                .items_center()
                .gap(s.space_m)
                .child(div().flex_1().min_w_0().child(tabs))
                .child(buttons),
            (Some(tabs), _) => div()
                .flex()
                .flex_col()
                .gap(s.space_m)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(s.space_m)
                        .child(title_row.flex_1().min_w_0())
                        .child(buttons),
                )
                .child(tabs),
            (None, Some(eyebrow)) => div()
                .flex()
                .flex_col()
                .gap(s.space_xxs)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(s.space_m)
                        // the object's kind, in the accent as on the A board
                        .child(
                            super::widgets::eyebrow(eyebrow, cx)
                                .text_color(theme::fade(theme::accent(cx), 0.9))
                                .min_w_0()
                                .truncate(),
                        )
                        .child(buttons),
                )
                .child(title_row.min_w_0()),
            (None, None) => div()
                .flex()
                .items_start()
                .gap(s.space_m)
                .child(title_row.flex_1().min_w_0())
                .child(buttons),
        };
        header.when_some(drag, |d, f| {
            d.cursor(CursorStyle::OpenHand).on_mouse_down(
                MouseButton::Left,
                move |e, window, cx| {
                    f(
                        [f32::from(e.position.x), f32::from(e.position.y)],
                        window,
                        cx,
                    );
                },
            )
        })
    }

    /// Whether the tab strip fits beside `buttons` header buttons, judged
    /// from its labels' lengths.
    fn tabs_fit(&self, buttons: f32, cx: &App) -> bool {
        let labels: Vec<&str> = self.tabs.iter().map(|(_, l)| l.as_ref()).collect();
        let t = theme::tokens(cx);
        let (m, scale) = (t.metrics, t.text_scale);
        // each button and the gap before it, then the gap to the tabs
        let beside = buttons * (m.field_h + m.space_xs) + m.space_m;
        // a padding under the layout's leaves the content that much wider
        let room = self.width + 2.0 * (theme::PANEL_PAD - panel_pad(cx));
        tab_strip_width(&labels, &m, scale) + beside * scale <= room
    }

    fn tab_strip(&self, window: &mut Window, cx: &mut App) -> Option<Div> {
        if self.tabs.len() < 2 {
            return None;
        }
        Some(tab_strip(
            &self.id.to_string(),
            &self.tabs,
            self.active,
            self.on_tab.clone(),
            self.on_tab_press.clone(),
            window,
            cx,
        ))
    }
}

/// Rough width of a tab strip of `labels`, in points: each tab's padding
/// (from the metrics `m`) plus its text at the small size, all at the
/// interface `scale`.
fn tab_strip_width(labels: &[&str], m: &theme::Metrics, scale: f32) -> f32 {
    let char_w = theme::TEXT_SMALL * 0.55;
    let tab = |l: &&str| l.chars().count() as f32 * char_w + 2.0 * m.button_pad + m.space_xxs;
    scale * (2.0 * m.space_xxs + labels.iter().map(tab).sum::<f32>())
}

/// One row of tabs, never wrapped: past the row's width each tab gives up
/// room and truncates its label (the chosen one least), with the whole
/// label as its tooltip. The chosen tab's fill fades across when the
/// choice changes.
fn tab_strip<P: TabId>(
    owner: &str,
    tabs: &[(P, SharedString)],
    active: Option<P>,
    on_tab: Option<TabHandler<P>>,
    on_press: Option<TabPressHandler<P>>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let p = pal(cx);
    let s = theme::sizes(cx);
    let mut strip = div()
        .flex()
        .min_w_0()
        .overflow_hidden()
        .gap(s.space_xxs)
        .p(s.space_xxs)
        .skin(Skin::new(s.r_group).fill(p.track), cx);
    for (pane, label) in tabs {
        let on = Some(*pane) == active;
        let f = on_tab.clone();
        let press = on_press.clone();
        let pane = *pane;
        let name = format!("{owner}-tab-{pane:?}");
        let tip = label.clone();
        // 1 while chosen, 0 otherwise, eased
        let chosen =
            motion::eased_flag(SharedString::from(format!("{name}-chosen")), on, window, cx);
        let mut tab = div()
            .id(SharedString::from(format!("tab-{pane:?}")))
            .debug_selector(move || name)
            .min_w(s.button_h)
            .px(s.button_pad)
            .py(s.tab_pad_y)
            .skin(
                Skin::new(s.r_control)
                    .fill(theme::fade(p.segment_on, chosen))
                    .when(!on, |s| s.hover(p.chip_hover)),
                cx,
            )
            .text_size(pt(theme::TEXT_SMALL, cx))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .text_color(motion::mix(p.ink_2, p.ink, chosen))
            .child(div().truncate().child(label.clone()))
            .mark(Mark::new(Role::Tab, label.clone()).selected(on))
            .tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
            .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                // the tab strip sits in the header, whose press
                // would start moving the whole panel instead
                cx.stop_propagation();
                if let Some(f) = &press {
                    f(
                        pane,
                        [f32::from(e.position.x), f32::from(e.position.y)],
                        window,
                        cx,
                    );
                }
            })
            .on_click(move |_, window, cx| {
                if let Some(f) = &f {
                    f(pane, window, cx);
                }
            });
        // the chosen tab keeps most of its label when room runs out
        tab.style().flex_shrink = Some(if on { 0.2 } else { 1.0 });
        strip = strip.child(tab);
    }
    strip
}

/// The lower section of a split panel: its own header (tabs, or the
/// pane's title) with the pane's actions, unsplit and close, and its body.
pub struct LowerSection<P: TabId> {
    pub title: SharedString,
    pub tabs: Vec<(P, SharedString)>,
    pub active: P,
    pub body: AnyElement,
    pub actions: Option<AnyElement>,
    /// The upper section's share of the body's height.
    pub fraction: f32,
    pub on_tab: TabHandler<P>,
    /// A press on the section's header or a tab, with the pane and window
    /// point, so a drag can tear it out.
    pub on_press: TabPressHandler<P>,
    pub on_unsplit: Handler,
    pub on_close: Option<Handler>,
    /// A press on the divider, with the window point and the height the
    /// two sections share.
    pub on_divider: DividerHandler,
    pub on_divider_reset: Handler,
}

impl<P: TabId> LowerSection<P> {
    fn header(&mut self, owner: &str, window: &mut Window, cx: &mut App) -> Div {
        let p = pal(cx);
        let s = theme::sizes(cx);
        let mut buttons = div().flex().items_center().gap(s.space_xs).flex_none();
        if let Some(actions) = self.actions.take() {
            buttons = buttons.child(kept_from_drag(actions));
        }
        buttons = buttons.child(
            chrome_button(
                ElementId::from(SharedString::from(format!("{owner}-unsplit"))),
                IconName::ChevronUp,
                self.on_unsplit.clone(),
                cx,
            )
            .tooltip(|window, cx| {
                gpui_kit::component::tooltip::Tooltip::new("Join the tabs above").build(window, cx)
            }),
        );
        if let Some(f) = self.on_close.clone() {
            buttons = buttons.child(chrome_button(
                ElementId::from(SharedString::from(format!("{owner}-lower-close"))),
                IconName::Close,
                f,
                cx,
            ));
        }
        let lead = if self.tabs.len() > 1 {
            tab_strip(
                &format!("{owner}-lower"),
                &self.tabs,
                Some(self.active),
                Some(self.on_tab.clone()),
                Some(self.on_press.clone()),
                window,
                cx,
            )
        } else {
            div()
                .truncate()
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(p.ink_2)
                .child(self.title.clone())
        };
        let press = self.on_press.clone();
        let pane = self.active;
        div()
            .flex()
            .items_center()
            .gap(s.space_m)
            .min_h(s.button_h)
            .cursor(CursorStyle::OpenHand)
            .child(div().flex_1().min_w_0().child(lead))
            .child(buttons)
            .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                cx.stop_propagation();
                press(
                    pane,
                    [f32::from(e.position.x), f32::from(e.position.y)],
                    window,
                    cx,
                );
            })
    }
}

/// A scrolling body: its scroll position lives with the panel `key` (and
/// `part`) across frames, a scrollbar shows while it can scroll, and soft
/// fades at its top and bottom edges show there is more past them.
/// `content_h` and `viewport_h` receive the content's and the viewport's
/// heights during layout. With `fill`, the content is at least as tall as
/// the viewport, so plots can grow into it. `enter` is how far the content
/// has come in since its tab was chosen (1 at rest): it fades in and
/// settles into place.
#[allow(clippy::too_many_arguments)]
fn scroll_body(
    key: &ElementId,
    part: &str,
    content: AnyElement,
    fill: bool,
    enter: f32,
    content_h: Rc<Cell<f32>>,
    viewport_h: Rc<Cell<f32>>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let handle = window
        .use_keyed_state(
            SharedString::from(format!("{key:?}-{part}-scroll")),
            cx,
            |_, _| ScrollHandle::new(),
        )
        .read(cx)
        .clone();
    let offset = -f32::from(handle.offset().y);
    let max = f32::from(handle.max_offset().y);
    let measure = |cell: Rc<Cell<f32>>| {
        canvas(
            move |bounds, _, _| cell.set(f32::from(bounds.size.height)),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    };
    let fade = |top: bool| {
        let ground = theme::glass_fill(cx);
        let clear = theme::fade(ground, 0.0);
        let (from, to) = if top {
            (ground, clear)
        } else {
            (clear, ground)
        };
        div()
            .absolute()
            .left_0()
            .right_0()
            .h(px(FADE))
            .when(top, |d| d.top_0())
            .when(!top, |d| d.bottom_0())
            .bg(linear_gradient(
                180.0,
                linear_color_stop(from, 0.0),
                linear_color_stop(to, 1.0),
            ))
    };
    // the scroll area reaches a few points into the panel's padding (the
    // content is inset to match), so a focus ring on a control at the
    // content's edge is not cut off
    const BLEED: f32 = 4.0;
    div()
        .flex_1()
        .min_h_0()
        .relative()
        .flex()
        .flex_col()
        .mx(px(-BLEED))
        .child(
            div()
                .id(SharedString::from(format!("panel-{part}")))
                .flex_1()
                .min_h_0()
                .track_scroll(&handle)
                .overflow_y_scroll()
                .vertical_scrollbar(&handle)
                .child(
                    div()
                        .relative()
                        .px(px(BLEED))
                        .when(enter < 1.0, |d| {
                            d.opacity(enter).top(px(-ENTER_DROP * (1.0 - enter)))
                        })
                        .when(fill, |d| d.min_h_full().flex().flex_col())
                        .child(content)
                        .child(measure(content_h)),
                ),
        )
        .child(measure(viewport_h))
        .when(offset > 1.0, |d| d.child(fade(true)))
        .when(max - offset > 1.0, |d| d.child(fade(false)))
}

/// The header's pin button, pressed while pinned.
fn pin_button(
    id: SharedString,
    pinned: bool,
    tip: SharedString,
    f: Handler,
    cx: &App,
) -> impl IntoElement {
    let p = pal(cx);
    let name = id.to_string();
    let mark = Mark::button(name.clone()).selected(pinned);
    div()
        .id(id)
        // tests find it by name (debug builds only)
        .debug_selector(move || name)
        .mark(mark)
        .size(theme::sizes(cx).field_h)
        .flex()
        .items_center()
        .justify_center()
        .skin(
            Skin::new(theme::sizes(cx).r_control)
                .when(pinned, |s| s.fill(p.segment_on))
                .hover(p.chip_hover),
            cx,
        )
        .cursor_pointer()
        .child(
            Icon::new(super::icons::Glyph::Pin)
                .small()
                .text_color(if pinned { p.ink } else { p.icon }),
        )
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| f(window, cx))
}

/// The invisible grips along a panel's left, right and bottom edges and
/// its bottom corners. A double-click on one calls `reset` with its edges.
fn resize_grips(f: ResizeHandler, reset: Option<ResetHandler>, radius: f32) -> Vec<AnyElement> {
    let grip = |name: &'static str, edges: ResizeEdges, cursor: CursorStyle| {
        let f = f.clone();
        let reset = reset.clone();
        div().id(name).absolute().cursor(cursor).on_mouse_down(
            MouseButton::Left,
            move |e, window, cx| {
                cx.stop_propagation();
                if e.click_count >= 2 {
                    if let Some(reset) = &reset {
                        reset(edges, window, cx);
                        return;
                    }
                }
                f(
                    edges,
                    [f32::from(e.position.x), f32::from(e.position.y)],
                    window,
                    cx,
                );
            },
        )
    };
    let half = GRIP * 0.5;
    vec![
        grip("grip-left", ResizeEdges::LEFT, CursorStyle::ResizeLeftRight)
            .left(px(-half))
            .top(px(radius))
            .bottom(px(radius))
            .w(px(GRIP))
            .into_any_element(),
        grip(
            "grip-right",
            ResizeEdges::RIGHT,
            CursorStyle::ResizeLeftRight,
        )
        .right(px(-half))
        .top(px(radius))
        .bottom(px(radius))
        .w(px(GRIP))
        .into_any_element(),
        grip(
            "grip-bottom",
            ResizeEdges::BOTTOM,
            CursorStyle::ResizeUpDown,
        )
        .left(px(radius))
        .right(px(radius))
        .bottom(px(-half))
        .h(px(GRIP))
        .into_any_element(),
        grip(
            "grip-bottom-left",
            ResizeEdges::BOTTOM_LEFT,
            CursorStyle::ResizeUpRightDownLeft,
        )
        .left(px(-half))
        .bottom(px(-half))
        .size(px(CORNER_GRIP))
        .into_any_element(),
        grip(
            "grip-bottom-right",
            ResizeEdges::BOTTOM_RIGHT,
            CursorStyle::ResizeUpLeftDownRight,
        )
        .right(px(-half))
        .bottom(px(-half))
        .size(px(CORNER_GRIP))
        .into_any_element(),
    ]
}

/// The outline over a panel a dragged panel would join on release: the
/// whole panel for a merge, its lower part for a split.
fn drop_outline(kind: DropKind, radius: f32, cx: &App) -> impl IntoElement {
    let outline = div()
        .absolute()
        .left(px(-4.0))
        .right(px(-4.0))
        .bottom(px(-4.0))
        .skin(
            Skin::new(px(radius + 4.0))
                .fill(theme::fade(theme::accent(cx), 0.08))
                .edge(px(2.0), theme::accent(cx)),
            cx,
        );
    match kind {
        DropKind::Merge => outline.top(px(-4.0)),
        DropKind::Split => outline.h(relative(0.5)),
    }
}

/// The app's own part of a header, which a press does not drag the panel by.
fn kept_from_drag(actions: AnyElement) -> Div {
    div()
        .flex()
        .items_center()
        .cursor_default()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(actions)
}

/// A header button, the metrics' `field_h` square.
fn chrome_button(id: ElementId, icon: IconName, f: Handler, cx: &App) -> Stateful<Div> {
    let p = pal(cx);
    // an icon has no words: the button is named by its id
    let mark = Mark::button(id.to_string());
    div()
        .id(id)
        .mark(mark)
        .size(theme::sizes(cx).field_h)
        .flex()
        .items_center()
        .justify_center()
        .skin(
            Skin::new(theme::sizes(cx).r_control).hover(p.chip_hover),
            cx,
        )
        .cursor_pointer()
        .child(Icon::new(icon).small().text_color(p.icon))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| f(window, cx))
}

impl<P: TabId> RenderOnce for GlassPanel<P> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let minimized = self.minimized;
        let key = self.id.clone();
        // 1 while open, 0 while minimized, and the way between: the panel
        // folds to its header and back instead of jumping
        let open = motion::eased_over(
            child_id(&key, "open"),
            if minimized { 0.0 } else { 1.0 },
            motion::FOLD_S,
            window,
            cx,
        );
        // on the way to where `minimized` says: the frame a change begins
        // still draws the old value, and is already part of the move
        let moving = if minimized { open > 0.0 } else { open < 1.0 };
        // the body stays while the panel folds, and goes when it has
        let folded = minimized && !moving;
        let fold = window
            .use_keyed_state(child_id(&key, "fold"), cx, |_, _| {
                Rc::new(Cell::new(Fold::default()))
            })
            .read(cx)
            .clone();
        let was_moving = fold.get().moving;
        fold.set(Fold {
            moving,
            ..fold.get()
        });
        // one more frame after the move, so what is laid out from this
        // panel's bounds (the panels under it) sees where it came to rest
        if was_moving && !moving {
            window.request_animation_frame();
        }
        let moving_h = moving.then(|| fold.get().height_at(open)).flatten();
        // the chosen tab's body comes in; the first frame is at rest
        let enter = motion::switched(
            child_id(&key, "tab"),
            format!("{:?}", self.active),
            window,
            cx,
        );
        let enter = if self.fade_body { enter } else { 1.0 };
        let tabs = self.tab_strip(window, cx).filter(|_| !minimized);
        let header = self.header(tabs, cx);
        let body = self.body.take();
        let lower = self.lower.take().filter(|_| !folded);
        let on_bounds = self.on_bounds.clone();
        let on_resize = self.on_resize.clone().filter(|_| !minimized);
        let on_reset = self.on_reset.clone();
        let drop_hint = self.drop_hint;
        let fixed = self
            .height
            .filter(|_| !folded)
            .map(|h| self.max_height.map_or(h, |cap| h.min(cap)));
        // body content and body viewport heights, measured during layout,
        // so the panel can report how much its height cap hides
        let content_h = Rc::new(Cell::new(0.0f32));
        let viewport_h = Rc::new(Cell::new(0.0f32));
        let radius = motion::lerp(MINIMIZED_RADIUS, theme::R_PANEL, open);
        let pad = panel_pad(cx);
        let pad = motion::lerp(pad.min(MINIMIZED_PAD), pad, open);
        let body = (!folded).then_some(body).flatten().map(|b| {
            let body = match lower {
                None => scroll_body(
                    &key,
                    "body",
                    b,
                    fixed.is_some(),
                    enter,
                    content_h.clone(),
                    viewport_h.clone(),
                    window,
                    cx,
                ),
                Some(lower) => split_body(
                    &key,
                    b,
                    lower,
                    self.fade_body,
                    enter,
                    content_h.clone(),
                    viewport_h.clone(),
                    window,
                    cx,
                ),
            };
            // the body fades with the fold
            body.when(moving, |d| d.opacity(open))
        });
        glass(radius, cx)
            .id(self.id.clone())
            // the panel as a whole: where it is, and whether it is folded
            .mark(Mark::group(self.title.clone()).expanded(!self.minimized))
            .occlude()
            .w(px(self.width + 2.0 * theme::PANEL_PAD))
            .p(px(pad))
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xl)
            .text_color(pal(cx).ink)
            .font_family(theme::FONT)
            .text_size(pt(theme::TEXT_BODY, cx))
            .relative()
            .child(frosted(radius))
            .child(header)
            .when_some(self.max_height.filter(|_| !folded), |d, h| d.max_h(px(h)))
            .when_some(fixed.filter(|_| moving_h.is_none()), |d, h| d.h(px(h)))
            // on the way the panel is as tall as the move says, and the
            // body gives up the room
            .when_some(moving_h, |d, h| d.h(px(h)).overflow_hidden())
            .children(body)
            .child(
                canvas(
                    move |bounds, _, _| {
                        if moving {
                            return;
                        }
                        // the canvas fills the padding box; the panel's
                        // height includes its 1 px border
                        let h = f32::from(bounds.size.height) + 2.0;
                        let mut kept = fold.get();
                        if minimized {
                            kept.minimized_h = h;
                        } else {
                            kept.open_h = h;
                        }
                        fold.set(kept);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .when_some(on_bounds, |d, f| {
                d.child(
                    canvas(
                        move |bounds, _, cx| {
                            // the canvas fills the padding box; the panel's
                            // bounds include its 1 px border
                            let h = f32::from(bounds.size.height) + 2.0;
                            let hidden = (content_h.get() - viewport_h.get()).max(0.0);
                            f(
                                [
                                    f32::from(bounds.origin.x) - 1.0,
                                    f32::from(bounds.origin.y) - 1.0,
                                    f32::from(bounds.size.width) + 2.0,
                                    h,
                                ],
                                h + hidden,
                                cx,
                            )
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .when_some(on_resize, |d, f| {
                d.children(resize_grips(
                    f,
                    on_reset,
                    f32::from(theme::corner_radius(px(radius), cx)),
                ))
            })
            .when_some(drop_hint, |d, kind| d.child(drop_outline(kind, radius, cx)))
    }
}

/// A split panel's body: the upper pane's body, a divider to drag, and the
/// lower section's header and body, sharing the height by the section's
/// fraction. The lower body fades in with its tab if `fade`; `enter` is
/// how far the upper one has. The upper body's heights go to `content_h`
/// and `viewport_h`.
#[allow(clippy::too_many_arguments)]
fn split_body<P: TabId>(
    key: &ElementId,
    upper: AnyElement,
    mut lower: LowerSection<P>,
    fade: bool,
    enter: f32,
    content_h: Rc<Cell<f32>>,
    viewport_h: Rc<Cell<f32>>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let owner = format!("{key:?}");
    let fraction = lower.fraction.clamp(0.05, 0.95);
    let lower_enter = motion::switched(
        child_id(key, "lower-tab"),
        format!("{:?}", lower.active),
        window,
        cx,
    );
    let lower_enter = if fade { lower_enter } else { 1.0 };
    let header = lower.header(&owner, window, cx);
    let lower_body = scroll_body(
        key,
        "lower",
        std::mem::replace(&mut lower.body, div().into_any_element()),
        true,
        lower_enter,
        Rc::new(Cell::new(0.0)),
        Rc::new(Cell::new(0.0)),
        window,
        cx,
    );
    let mut top = scroll_body(
        key, "body", upper, true, enter, content_h, viewport_h, window, cx,
    );
    top.style().flex_grow = Some(fraction);
    top.style().flex_basis = Some(px(0.0).into());
    let mut bottom = div()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(theme::sizes(cx).space_m)
        .child(header)
        .child(lower_body);
    bottom.style().flex_grow = Some(1.0 - fraction);
    bottom.style().flex_basis = Some(px(0.0).into());
    // the height the two sections share, for turning a divider drag into
    // a fraction
    let span = Rc::new(Cell::new(0.0f32));
    let measured = span.clone();
    let (press, reset) = (lower.on_divider.clone(), lower.on_divider_reset.clone());
    let p = pal(cx);
    let divider = div()
        .id(SharedString::from(format!("{owner}-divider")))
        .flex_none()
        .h(px(DIVIDER))
        .mx(px(-panel_pad(cx)))
        .flex()
        .items_center()
        .cursor(CursorStyle::ResizeUpDown)
        .child(div().w_full().h(px(1.0)).bg(p.hairline))
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            cx.stop_propagation();
            if e.click_count >= 2 {
                reset(window, cx);
            } else {
                press(
                    [f32::from(e.position.x), f32::from(e.position.y)],
                    measured.get(),
                    window,
                    cx,
                );
            }
        });
    div()
        .flex_1()
        .min_h_0()
        .relative()
        .flex()
        .flex_col()
        .child(top)
        .child(divider)
        .child(bottom)
        .child(
            canvas(
                move |bounds, _, _| span.set(f32::from(bounds.size.height) - DIVIDER),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
}

/// A dialog's backing: a near-solid ground under the glass, so the panels
/// behind a centered dialog do not show through it.
pub fn dialog_backing(panel: impl IntoElement, cx: &App) -> Div {
    div()
        .skin(
            Skin::new(px(theme::R_PANEL)).fill(theme::fade(pal(cx).ground, 0.92)),
            cx,
        )
        .child(panel)
}
