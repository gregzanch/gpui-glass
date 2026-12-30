//! Text and rules: captions, notes, field labels and their help forms.
//! The words can be a string or [`RichText`]: some of them bold, struck
//! out, highlighted, or math.

use gpui_kit::*;

use crate::corners::{Skin, Skinned};
use crate::help::{Help, HelpExt};
use crate::rich_text::RichText;
use crate::theme::{self, pal, pt};
use crate::transition::{Kind, Shelled};

/// A caption, a prominent monospaced value, and an optional explanation.
/// Values are formatted by the caller so a row of tiles can mix units.
#[derive(IntoElement)]
pub struct MetricTile {
    label: SharedString,
    value: SharedString,
    detail: Option<SharedString>,
    color: Option<Rgba>,
}

impl MetricTile {
    /// Make a tile with a label and a formatted value.
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            detail: None,
            color: None,
        }
    }

    /// Add a caption under the value.
    pub fn detail(mut self, text: impl Into<SharedString>) -> Self {
        self.detail = Some(text.into());
        self
    }

    /// Override the color of the value.
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for MetricTile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = pal(cx);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .skin(
                Skin::new(theme::sizes(cx).r_group)
                    .fill(p.chip)
                    .shell(Kind::Body),
                cx,
            )
            .px(theme::scaled(12., cx))
            .py(theme::scaled(8., cx))
            .child(
                caption(self.label, cx)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
            )
            .child(
                div()
                    .font_family(theme::FONT_MONO)
                    .text_size(pt(22., cx))
                    .text_color(self.color.unwrap_or(p.ink))
                    .truncate()
                    .child(self.value),
            )
            .children(self.detail.map(|text| caption(text, cx).truncate()))
    }
}

/// Uppercase 11 px muted caption above a section or title.
pub fn eyebrow(text: impl Into<RichText>, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .font_weight(FontWeight::MEDIUM)
        .text_color(pal(cx).muted)
        .child(text.into().uppercase())
}

/// An 11 px muted label.
pub fn caption(text: impl Into<RichText>, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .text_color(pal(cx).muted)
        .child(text.into())
}

/// An 11 px muted line of analysis text.
pub fn note(text: impl Into<RichText>, cx: &App) -> Div {
    caption(text, cx)
}

/// A warning line, in the warning color.
pub fn warn_note(text: impl Into<RichText>, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_CAPTION, cx))
        .text_color(pal(cx).warn)
        .child(text.into())
}

/// A 1 px separator.
pub fn hairline(cx: &App) -> Div {
    div()
        .h(px(1.0))
        .w_full()
        .bg(pal(cx).hairline)
        .shell(Kind::Body, px(0.0))
}

/// A 13 px row label, for a control laid out by hand.
pub fn field_label(text: impl Into<RichText>, cx: &App) -> Div {
    row_label(text, cx)
}

/// A 13 px row label.
pub(super) fn row_label(text: impl Into<RichText>, cx: &App) -> Div {
    div()
        .text_size(pt(theme::TEXT_BODY, cx))
        .text_color(pal(cx).ink_2)
        .truncate()
        .child(text.into())
}

/// A 13 px row label that shows `help` when the pointer rests on it.
pub fn help_label(id: impl Into<ElementId>, help: Help, cx: &App) -> Stateful<Div> {
    row_label(help.label, cx)
        .id(id)
        .hover(|s| s.text_color(pal(cx).ink))
        .help(help)
}

/// An 11 px caption that shows `help` when the pointer rests on it.
pub fn help_caption(id: impl Into<ElementId>, help: Help, cx: &App) -> Stateful<Div> {
    // a caption fills its row; the box keeps the hover target to the words
    div().flex().id(id).child(
        caption(help.label, cx)
            .id("words")
            .hover(|s| s.text_color(pal(cx).ink_2))
            .help(help),
    )
}
