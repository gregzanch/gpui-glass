use gpui_glass::bind::PressHandler;

/// `cx.press` for an action that also needs the window and the context.
fn press_with<V: 'static>(
    cx: &Context<V>,
    act: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> PressHandler {
    let run = cx.bind_with(move |view, (), window, cx| act(view, window, cx));
    Box::new(move |window, cx| run((), window, cx))
}
