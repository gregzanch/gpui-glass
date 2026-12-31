//! Text rows: one line ([`text_row`]) and several ([`text_area_row`]).

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::{row_label, ChangeHandler};
use crate::rich_text::RichText;
use crate::theme;
use crate::transition::{probe, Kind, Look};

/// A stock text box, with its box reported to a view transition.
fn boxed(input: impl IntoElement, cx: &App) -> AnyElement {
    let stock = cx.theme();
    let look = Look::own(
        Kind::Body,
        stock.radius.into(),
        stock.input_background().into(),
    )
    .edged(stock.input.into());
    probe(input, move |bounds| vec![(bounds, look)])
}

/// The text box behind a [`text_row`], kept per field across frames.
pub struct TextEditor {
    input: Entity<InputState>,
    placeholder: Option<SharedString>,
    on_change: Option<ChangeHandler<String>>,
    _subscription: Subscription,
}

impl TextEditor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this: &mut TextEditor, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    if let Some(f) = this.on_change.clone() {
                        f(text, window, cx);
                    }
                }
            },
        );
        TextEditor {
            input,
            placeholder: None,
            on_change: None,
            _subscription: subscription,
        }
    }
}

/// A label over a one-line text box that reports every change. The box
/// follows `value` while it does not have the keyboard.
#[derive(IntoElement)]
pub struct TextRow {
    id: ElementId,
    label: RichText,
    value: String,
    placeholder: Option<SharedString>,
    box_height: Option<f32>,
    on_change: ChangeHandler<String>,
}

impl TextRow {
    /// Make the box `height` design points tall (they grow with the
    /// interface scale), to line up with controls beside it.
    pub fn box_height(mut self, height: f32) -> Self {
        self.box_height = Some(height);
        self
    }

    /// Gray text shown while the box is empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }
}

/// A label over a one-line text box holding `value`, which reports every
/// change.
pub fn text_row(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    value: &str,
    on_change: impl Fn(String, &mut Window, &mut App) + 'static,
) -> TextRow {
    TextRow {
        id: id.into(),
        label: label.into(),
        value: value.to_string(),
        placeholder: None,
        box_height: None,
        on_change: Rc::new(on_change),
    }
}

impl RenderOnce for TextRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editor = window.use_keyed_state(self.id, cx, TextEditor::new);
        let on_change = self.on_change;
        editor.update(cx, |e, _| e.on_change = Some(on_change));
        let input = editor.read(cx).input.clone();
        let typing = input.read(cx).focus_handle(cx).is_focused(window);
        if !typing && input.read(cx).value() != self.value {
            let value = self.value;
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        if let Some(text) = self.placeholder {
            if editor.read(cx).placeholder.as_ref() != Some(&text) {
                editor.update(cx, |e, _| e.placeholder = Some(text.clone()));
                input.update(cx, |state, cx| state.set_placeholder(text, window, cx));
            }
        }
        let box_height = self.box_height.map(|h| theme::scaled(h, cx));
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xs)
            .when(!self.label.is_empty(), |d| {
                d.child(row_label(self.label, cx))
            })
            .child(boxed(
                Input::new(&input)
                    .small()
                    // `Input::h` sizes multi-line boxes only
                    .when_some(box_height, Styled::h),
                cx,
            ))
    }
}

/// The multi-line box behind a [`TextAreaRow`], kept per field.
pub struct AreaEditor {
    area: Entity<TextareaState>,
    on_change: Option<ChangeHandler<String>>,
    _subscription: Subscription,
}

impl AreaEditor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| TextareaState::new(window, cx));
        let subscription = cx.subscribe_in(
            &area,
            window,
            |this: &mut AreaEditor, area, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = area.read(cx).value().to_string();
                    if let Some(f) = this.on_change.clone() {
                        f(text, window, cx);
                    }
                }
            },
        );
        AreaEditor {
            area,
            on_change: None,
            _subscription: subscription,
        }
    }
}

/// A label over a multi-line text box (a callout's note). Like
/// [`TextRow`], the box follows `value` while it does not have the keyboard.
#[derive(IntoElement)]
pub struct TextAreaRow {
    id: ElementId,
    label: RichText,
    value: String,
    rows: f32,
    on_change: ChangeHandler<String>,
}

/// A label over a text box of several lines, `rows` of them showing, which
/// reports every change.
pub fn text_area_row(
    id: impl Into<ElementId>,
    label: impl Into<RichText>,
    value: &str,
    rows: usize,
    on_change: impl Fn(String, &mut Window, &mut App) + 'static,
) -> TextAreaRow {
    TextAreaRow {
        id: id.into(),
        label: label.into(),
        value: value.to_string(),
        rows: rows.max(1) as f32,
        on_change: Rc::new(on_change),
    }
}

impl RenderOnce for TextAreaRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editor = window.use_keyed_state(self.id, cx, AreaEditor::new);
        let on_change = self.on_change;
        editor.update(cx, |e, _| e.on_change = Some(on_change));
        let area = editor.read(cx).area.clone();
        let typing = area.read(cx).focus_handle(cx).is_focused(window);
        if !typing && area.read(cx).value().as_ref() != self.value {
            let value = self.value;
            area.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(theme::sizes(cx).space_xs)
            .child(row_label(self.label, cx))
            // 18 pt a line and the box's own padding; text does not
            // tighten with the density, so neither does this
            .child(boxed(
                Textarea::new(&area).h(theme::scaled(self.rows * 18.0 + 16.0, cx)),
                cx,
            ))
    }
}
