/// A question over the window, as the root's last child but for the command
/// runner. Nothing under it can be pressed.
fn question(cx: &mut Context<Main>) -> Div {
    let buttons = div()
        .flex()
        .justify_end()
        .gap(theme::sizes(cx).space_s)
        .child(widgets::chip_button(
            "keep",
            "Keep",
            cx.press(|main| main.asking = false),
            cx,
        ))
        .child(widgets::primary_button(
            "delete",
            "Delete",
            cx.press(|main| {
                main.asking = false;
                main.parts = 0;
            }),
            cx,
        ));
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::fade(pal(cx).ground, 0.6))
        .child(GlassPanel::<()>::new("ask", 320.0, "Delete all parts?").body(buttons))
}
