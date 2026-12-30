/// The work, one part at a time, so the row and a Cancel button keep up.
/// To cancel, set `main.working` to `None`: dropping the task stops it.
fn work(main: &mut Main, cx: &mut Context<Main>) {
    const PARTS: u32 = 20;
    main.done = 0.0;
    main.working = Some(cx.spawn(async move |this, cx| {
        for part in 0..PARTS {
            cx.background_executor()
                .spawn(async move { slow(part) })
                .await;
            let told = this.update(cx, |main, cx| {
                main.done = (part + 1) as f32 / PARTS as f32;
                cx.notify();
            });
            if told.is_err() {
                return; // the view is gone
            }
        }
        let _ = this.update(cx, |main, cx| {
            main.working = None;
            cx.notify();
        });
    }));
    cx.notify();
}
