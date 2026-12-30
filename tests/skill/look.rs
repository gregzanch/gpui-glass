/// The window at a scale and a density, given as a saved line.
fn open_at<'a>(
    look: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<Main>, &'a mut VisualTestContext) {
    let look = InterfaceSettings::from_pref(look).expect("a line that can be read");
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
        settings::init(cx, look);
    });
    let (view, cx) = cx.add_window_view(|_, _| Main::new());
    cx.run_until_parked();
    (view, cx)
}

#[gpui_kit::test]
fn the_controls_fit_at_a_large_scale(cx: &mut TestAppContext) {
    let (_, cx) = open_at("1|scale=1.25 density=compact", cx);
    let section = cx.update(|window, _| window.find("section:controls").bounds());
    for label in ["Cutoff", "Sine", "Pulse", "Muted", "Reset"] {
        let at = cx.update(|window, _| window.find_by_label(label).bounds());
        assert!(section.contains(&at.center()), "{label} is out of its section");
        assert!(at.right() <= section.right(), "{label} is cut off");
    }
}
