use gpui_kit::test::TestQueryExt;

/// Press the middle of what has this label.
fn press(label: &str, cx: &mut VisualTestContext) {
    let at = cx.update(|window, _| window.find_by_label(label).bounds().center());
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_switch_mutes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
    let (view, cx) = cx.add_window_view(|_, _| Main::new());
    cx.run_until_parked();

    press("Muted", cx);

    assert!(view.read_with(cx, |main, _| main.muted));
}
