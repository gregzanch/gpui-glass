use super::{chip_button, text_row, ChangeHandler};
use crate::{
    controls::checkbox_row,
    motion::child_id,
    theme::{self, pal, pt},
    transition::{probe, Kind, Look},
};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::BTreeSet;
use std::rc::Rc;

/// A searchable dropdown. Selections use original option indices, even
/// when labels repeat or the search hides earlier choices.
#[derive(IntoElement)]
pub struct MultiSelect {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: BTreeSet<usize>,
    change: ChangeHandler<Vec<usize>>,
}
impl MultiSelect {
    /// Reports unique selected indices in display order.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: &[usize],
        change: impl Fn(Vec<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        let options: Vec<_> = options.into_iter().map(Into::into).collect();
        let selected = selected
            .iter()
            .copied()
            .filter(|&i| i < options.len())
            .collect();
        Self {
            id: id.into(),
            label: label.into(),
            options,
            selected,
            change: Rc::new(change),
        }
    }
    fn toggle(
        &self,
        indices: impl IntoIterator<Item = usize>,
        check: bool,
        w: &mut Window,
        cx: &mut App,
    ) {
        let mut selected = self.selected.clone();
        for i in indices {
            if check {
                selected.insert(i);
            } else {
                selected.remove(&i);
            }
        }
        (self.change)(selected.into_iter().collect(), w, cx)
    }
    fn content(self: &Rc<Self>, query: &Entity<String>, cx: &App) -> Div {
        let filter = query.read(cx).to_lowercase();
        let items: Vec<_> = self
            .options
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.to_lowercase().contains(&filter).then_some(i))
            .collect();
        let checked = !items.is_empty() && items.iter().all(|i| self.selected.contains(i));
        let selection = self.clone();
        let search = query.clone();
        let mut list = div()
            .id(child_id(&self.id, "options"))
            .max_h(pt(210., cx))
            .overflow_y_scroll();
        if items.is_empty() {
            list = list.child(super::caption("No matches", cx));
        }
        for &i in &items {
            let selection = self.clone();
            list = list.child(checkbox_row(
                ("option", i),
                self.options[i].clone(),
                self.selected.contains(&i),
                move |on, w, cx| selection.toggle([i], on, w, cx),
                cx,
            ));
        }
        div()
            .flex()
            .flex_col()
            .w(pt(246., cx))
            .gap(pt(5., cx))
            .child(
                text_row(
                    child_id(&self.id, "search"),
                    "",
                    query.read(cx),
                    move |s, _, cx| {
                        search.update(cx, |q, cx| {
                            *q = s;
                            cx.notify();
                        })
                    },
                )
                .placeholder("Filter options"),
            )
            .when(!items.is_empty(), |d| {
                d.child(checkbox_row(
                    "all-matching",
                    if filter.is_empty() {
                        "Select all"
                    } else {
                        "Select matches"
                    },
                    checked,
                    move |on, w, cx| selection.toggle(items.iter().copied(), on, w, cx),
                    cx,
                ))
            })
            .child(super::hairline(cx))
            .child(list)
    }
}
impl RenderOnce for MultiSelect {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let query = w.use_keyed_state(child_id(&self.id, "query"), cx, |_, _| String::new());
        let chips = crate::motion::switched(child_id(&self.id, "chips"), &self.selected, w, cx);
        let this = Rc::new(self);
        let (chip, radius) = (pal(cx).chip, theme::sizes(cx).r_control.into());
        let select = this.clone();
        let trigger = Button::new(child_id(&this.id, "open"))
            .ghost()
            .bg(pal(cx).chip)
            .label(format!("{} ({}) ▾", this.label, this.selected.len()));
        let popover = Popover::new(child_id(&this.id, "picker"))
            .anchor(Anchor::TopLeft)
            .bg(pal(cx).glass_rgb)
            .trigger(trigger)
            .content(move |_, _, cx| {
                select.content(&query, cx).with_animation(
                    "open-options",
                    crate::motion::animation(),
                    |d, t| d.opacity(t).relative().top(px(-4. * (1. - t))),
                )
            });
        div()
            .id(this.id.clone())
            .flex()
            .items_center()
            .flex_wrap()
            .gap(pt(4., cx))
            .child(probe(popover, move |bounds| {
                vec![(bounds, Look::own(Kind::Body, radius, chip))]
            }))
            .children(this.selected.iter().map(|&i| {
                let select = this.clone();
                chip_button(
                    ("remove", i),
                    format!("{} ×", this.options[i]),
                    move |w, cx| select.toggle([i], false, w, cx),
                    cx,
                )
                .opacity(0.72 + 0.28 * chips)
            }))
    }
}
