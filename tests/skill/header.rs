use gpui_glass::panels::PaneContent;

fn pane(body: Div, add: PressHandler, cx: &App) -> PaneContent {
    let button = widgets::icon_button("add", Glyph::Plus, 26.0, ButtonLook::Chip, add, cx)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    PaneContent::new(body).actions(button)
}
