/// `rows` at their own height, and `rest` in all that is left.
fn above(rows: Div, rest: impl IntoElement, cx: &App) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(theme::sizes(cx).space_xl)
        .child(rows.flex_none())
        .child(div().flex_1().min_h_0().child(rest))
}
