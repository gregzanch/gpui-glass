struct Solver {
    result: Option<Rc<Vec<f64>>>,
    running: Option<Task<()>>, // dropping the task cancels it
}

impl Solver {
    fn solve(&mut self, input: Vec<f64>, cx: &mut Context<Self>) {
        self.running = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { heavy(&input) })
                .await;
            // the view may be gone by now
            let _ = this.update(cx, |solver, cx| {
                solver.result = Some(Rc::new(result));
                solver.running = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}
