/// A label and a value on one line, as tall as a switch row.
fn readout(label: &'static str, value: String, cx: &App) -> Div {
    let s = theme::sizes(cx);
    div()
        .h(s.row_h)
        .flex()
        .items_center()
        .justify_between()
        .gap(s.space_m)
        .child(widgets::field_label(label, cx))
        .child(
            div()
                .font_family(theme::FONT_MONO)
                .text_size(pt(theme::TEXT_BODY, cx))
                .text_color(pal(cx).ink)
                .child(value),
        )
}
