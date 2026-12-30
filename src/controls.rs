//! Three small controls that panels of engineering apps keep needing:
//! a checkbox row, a group of rows that folds away under its heading,
//! and a progress row.
//!
//! They sit beside the rows of [`crate::widgets`] and follow the same
//! rules: the app owns the value and hears about a change through a
//! callback. The box, the reveal and the bar themselves are
//! gpui-component's, in the glass colors.
//!
//! ```no_run
//! use gpui_glass::controls::{checkbox_row, progress_row, Collapsing};
//! use gpui_kit::{App, ParentElement};
//!
//! fn solver(damping: bool, done: f32, cx: &App) -> Collapsing {
//!     Collapsing::new("solver", "Solver")
//!         .child(checkbox_row(
//!             "damping",
//!             "Damping",
//!             damping,
//!             |on, _, _| println!("damping {on}"),
//!             cx,
//!         ))
//!         .child(progress_row("solve", "Solving", done))
//! }
//! ```

use std::rc::Rc;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Icon, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::debug::{Mark, Marked};
use crate::motion::{self, child_id, Reveal};
use crate::rich_text::RichText;
use crate::theme::{self, accent, pal, pt};
use crate::transition::{probe, Kind, Look};

/// Test selector of a [`Collapsing`] group's heading.
pub const COLLAPSING_HEAD: &str = "collapsing-head";
/// Test selector of a [`Collapsing`] group's rows, present while open.
pub const COLLAPSING_BODY: &str = "collapsing-body";

/// A checkbox and its label, for an option that is on or off. A click on
/// the box or on the label changes it.
pub fn checkbox_row(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    on: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let label: RichText = label.into();
    let p = pal(cx);
    let (fill, edge) = if on {
        (accent(cx), accent(cx))
    } else {
        (p.chip, p.faint)
    };
    let checkbox = Checkbox::new(id).checked(on);
    let checkbox = match label.as_plain() {
        Some(text) => checkbox.label(text.clone()),
        None => checkbox
            .accessibility_label(label.plain_text())
            .child(label),
    };
    div()
        .flex()
        .items_center()
        .h(theme::sizes(cx).row_h)
        .text_size(pt(theme::TEXT_BODY, cx))
        .child(probe(
            checkbox.on_click(move |on: &bool, window, cx| on_change(*on, window, cx)),
            move |bounds| {
                // the stock box: a point smaller than a line, at the left
                let side = px(16.0);
                let at = point(bounds.left(), bounds.center().y - side * 0.5);
                vec![(
                    Bounds::new(at, size(side, side)),
                    Look::own(Kind::Body, 4.0, fill).edged(edge),
                )]
            },
        ))
}

type OnToggle = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A heading with rows under it that a click on the heading folds away:
/// the collapsing header of an inspector.
///
/// Whether it is open is kept under its id unless the app passes
/// [`Collapsing::open`], which makes it the app's.
#[derive(IntoElement)]
pub struct Collapsing {
    id: ElementId,
    title: RichText,
    detail: Option<RichText>,
    starts_open: bool,
    open: Option<bool>,
    on_toggle: Option<OnToggle>,
    children: Vec<AnyElement>,
}

impl Collapsing {
    pub fn new(id: impl Into<ElementId>, title: impl Into<RichText>) -> Self {
        Collapsing {
            id: id.into(),
            title: title.into(),
            detail: None,
            starts_open: true,
            open: None,
            on_toggle: None,
            children: Vec::new(),
        }
    }

    /// Starts folded. A group starts open unless told.
    pub fn closed(mut self) -> Self {
        self.starts_open = false;
        self
    }

    /// Whether it is open, when the app keeps that itself. The group
    /// then shows what it is told and reports clicks through
    /// [`Collapsing::on_toggle`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the new state when the heading is clicked.
    pub fn on_toggle(mut self, on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(on_toggle));
        self
    }

    /// Quiet text at the right end of the heading: a count, a status.
    pub fn detail(mut self, text: impl Into<RichText>) -> Self {
        self.detail = Some(text.into());
        self
    }
}

impl ParentElement for Collapsing {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Collapsing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        let starts_open = self.starts_open;
        let kept = window.use_keyed_state(self.id.clone(), cx, move |_, _| starts_open);
        let open = self.open.unwrap_or(*kept.read(cx));
        let on_toggle = self.on_toggle;
        let head = div()
            .id(self.id.clone())
            .debug_selector(|| COLLAPSING_HEAD.into())
            .mark(Mark::button(self.title.plain_text()).expanded(open))
            .flex()
            .items_center()
            .gap(theme::sizes(cx).space_s)
            .h(theme::sizes(cx).button_h)
            .cursor_pointer()
            .text_color(p.muted)
            .hover(|s| s.text_color(p.ink))
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .xsmall(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(pt(theme::TEXT_CAPTION, cx))
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.title.uppercase()),
            )
            .when_some(self.detail, |d, text| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(pt(theme::TEXT_CAPTION, cx))
                        .text_color(p.faint)
                        .child(text),
                )
            })
            .on_click(move |_, window, cx| {
                let next = !open;
                kept.update(cx, |kept, cx| {
                    *kept = next;
                    cx.notify();
                });
                if let Some(on_toggle) = &on_toggle {
                    on_toggle(next, window, cx);
                }
            });
        // the rows slide open and shut under the heading
        div().w_full().child(head).child(
            Reveal::new(child_id(&self.id, "rows"), open).child(
                div()
                    .debug_selector(|| COLLAPSING_BODY.into())
                    .flex()
                    .flex_col()
                    .w_full()
                    .pb(theme::sizes(cx).space_s)
                    .children(self.children),
            ),
        )
    }
}

/// A label, a bar and a percentage, for work under way. See
/// [`progress_row`].
#[derive(IntoElement)]
pub struct ProgressRow {
    id: ElementId,
    label: RichText,
    fraction: f32,
    text: Option<SharedString>,
    busy: bool,
    color: Option<Rgba>,
}

/// A progress row: `fraction` runs from 0 to 1.
pub fn progress_row(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    fraction: f32,
) -> ProgressRow {
    ProgressRow {
        id: id.into(),
        label: label.into(),
        fraction: clamp_fraction(fraction),
        text: None,
        busy: false,
        color: None,
    }
}

/// A fraction kept inside 0..1; anything that is not a number reads 0.
fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

/// The percentage a fraction shows as, rounded down so that 100 % only
/// appears when the work is done.
fn percent_text(fraction: f32) -> String {
    format!("{} %", (clamp_fraction(fraction) * 100.0).floor() as u32)
}

impl ProgressRow {
    /// Text at the right end in place of the percentage: `12 / 40`, a
    /// time left.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Work whose end is not known: the bar slides and no percentage is
    /// shown.
    pub fn busy(mut self) -> Self {
        self.busy = true;
        self
    }

    /// The bar's color. The accent unless told.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for ProgressRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        // the bar glides to a new value; the percentage says the real one
        let shown = motion::eased(child_id(&self.id, "value"), self.fraction, window, cx);
        let color = self.color.unwrap_or_else(|| accent(cx));
        let track = theme::fade(color, 0.2);
        let text = match (self.text, self.busy) {
            (Some(text), _) => Some(text),
            (None, true) => None,
            (None, false) => Some(percent_text(self.fraction).into()),
        };
        let mut mark = Mark::new(Role::ProgressIndicator, self.label.plain_text())
            .id(self.id.clone())
            // the fraction as written, without the digits a float adds on its
            // way to double precision
            .numeric((f64::from(self.fraction) * 1e6).round() / 1e6);
        if let Some(text) = &text {
            mark = mark.value(text.clone());
        }
        div()
            .flex()
            .items_center()
            .gap(theme::sizes(cx).space_l)
            .h(theme::sizes(cx).row_h)
            .mark(mark)
            .child(
                div()
                    .flex_none()
                    .max_w(relative(0.5))
                    .text_size(pt(theme::TEXT_BODY, cx))
                    .text_color(p.ink_2)
                    .truncate()
                    .child(self.label),
            )
            .child(
                div().flex_1().min_w(theme::scaled(24.0, cx)).child(probe(
                    Progress::new(self.id)
                        .value(shown * 100.0)
                        .loading(self.busy)
                        .color(color)
                        .small(),
                    move |bounds| {
                        let round = f32::from(bounds.size.height) * 0.5;
                        let done = size(bounds.size.width * shown, bounds.size.height);
                        vec![
                            (bounds, Look::own(Kind::Track, round, track)),
                            (
                                Bounds::new(bounds.origin, done),
                                Look::own(Kind::Fill, round, color),
                            ),
                        ]
                    },
                )),
            )
            .when_some(text, |d, text| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(pt(theme::TEXT_SMALL, cx))
                        .font_family(theme::FONT_MONO)
                        .text_color(p.muted)
                        .child(text),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the gpui glob brings its own `test` macro
    use core::prelude::v1::test;

    #[test]
    fn a_fraction_is_kept_between_nothing_and_all() {
        assert_eq!(clamp_fraction(-0.2), 0.0);
        assert_eq!(clamp_fraction(1.7), 1.0);
        assert_eq!(clamp_fraction(f32::NAN), 0.0);
        assert_eq!(clamp_fraction(0.25), 0.25);
    }

    #[test]
    fn a_hundred_percent_shows_only_when_done() {
        assert_eq!(percent_text(0.0), "0 %");
        assert_eq!(percent_text(0.5), "50 %");
        assert_eq!(percent_text(0.999), "99 %");
        assert_eq!(percent_text(1.0), "100 %");
    }
}
