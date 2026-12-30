use gpui_glass::plot::PlotState;

struct Response {
    points: Rc<[[f64; 2]]>, // Hz, dB
    plot: Entity<PlotState>,
}

impl Response {
    fn new(saved: &str, cx: &mut Context<Self>) -> Self {
        Response {
            points: Rc::new([]),
            plot: cx.new(|_| PlotState::from_pref(saved).unwrap_or_default()),
        }
    }

    fn set(&mut self, points: Vec<[f64; 2]>, cx: &mut Context<Self>) {
        self.points = points.into();
        cx.notify();
    }

    fn draw(&self) -> Plot {
        Plot::new("response")
            .state(&self.plot)
            .series(Series::shared("Measured", self.points.clone()))
            .log_x()
            .x_label("Frequency (Hz)")
            .y_label("Level (dB)")
            .fill()
    }
}
