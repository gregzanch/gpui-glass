/// Lets a playing `RunLoop` run in a test, a tenth of a second a frame. It
/// counts at most 0.25 s for one frame, and takes at most 8 steps in it
/// unless `set_max_steps` says more.
fn play(frames: usize, cx: &mut VisualTestContext) {
    for _ in 0..frames {
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
}
