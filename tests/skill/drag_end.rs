struct Main {
    gain: f64,
    history: History<f64>,
}

impl Main {
    fn row(&self, cx: &mut Context<Self>) -> SliderRow {
        let spec = SliderSpec::with_unit(-60.0, 12.0, Unit::DECIBEL);
        SliderRow::new("gain", "Gain", self.gain, spec)
            .on_change(cx.bind_value(|main: &mut Self, value| main.gain = value))
            .on_change_end(cx.bind_value(|main: &mut Self, value| {
                main.gain = value;
                main.history
                    .record(value, |_| "Gain".to_string(), Instant::now());
            }))
    }
}
