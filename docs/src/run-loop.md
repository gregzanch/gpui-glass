# Run loop

`RunLoop` plays, pauses and steps a simulation at a rate of its own, whatever the display's rate. `run::drive` makes one and connects it to your view:

```rust,no_run
use gpui_glass::prelude::*;

struct Sim {
    run: Entity<RunLoop>,
    angle: f64,
}

impl Sim {
    fn new(cx: &mut Context<Self>) -> Self {
        Sim {
            // 120 steps a second, on a 60 Hz display or a 144 Hz one
            run: run::drive(120.0, cx, |sim: &mut Sim, steps, _| {
                for _ in 0..steps {
                    sim.angle += 0.01;
                }
            }),
            angle: 0.0,
        }
    }
}

impl Render for Sim {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .child(format!("{:.2}", self.angle))
            // Play (or Pause) and Step
            .child(Toolbar::new("bar").tools(run::transport(&self.run, cx)))
    }
}
```

It starts paused. From code:

| Method | What it does |
| --- | --- |
| `play(window, cx)`, `pause(cx)`, `toggle(window, cx)` | Start and stop |
| `step(cx)` | One step, while paused |
| `reset(cx)` | Count from zero again |
| `set_speed(factor, cx)` | 2 runs twice as fast, 0.5 half |
| `playing()`, `steps()` | What it is doing. `steps() as f64 / rate` is simulated time |

```rust,no_run
# use gpui_glass::prelude::*;
# struct Sim { run: Entity<RunLoop> }
# impl Sim {
# fn f(&self, cx: &mut Context<Self>) {
self.run.update(cx, |run, cx| run.set_speed(0.25, cx));
# }}
```

## When steps are slow

Steps run on the app's thread between frames, so a step has to be short. At most 8 run in one frame, unless you change it with `set_max_steps`. Beyond that the simulation falls behind the clock and the window stays responsive. `run.clock().behind()` tells you when that happens.

A solver too slow for this belongs on a worker thread, with the run loop only saying whether it should run.

The loop follows its window's frames, so a hidden or covered window pauses the simulation.

## Resting

An app that draws on every frame keeps a CPU core and the GPU busy even when nothing moves. `Pacer` asks for frames only while there is a reason to:

```rust,no_run
use gpui_glass::prelude::*;
use gpui_glass::rest::Rest;
use gpui_glass::run::Pacer;

struct Main {
    pacer: Pacer,
    run: Entity<RunLoop>,
}

# impl Main {
# fn new(cx: &mut Context<Self>) -> Self {
Main {
    // setting MYAPP_NO_REST turns resting off
    pacer: Pacer::new(Rest::from_env("MYAPP_NO_REST")),
    run: cx.new(|_| RunLoop::new(60.0)),
}
# }}

impl Render for Main {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.run.read(cx).playing();
        self.pacer.frame(busy, window, cx);
        app::root(cx)
    }
}
```

While `busy`, and for a moment after anything happens, the window draws at the display's rate. After that it draws four times a second. Call `pacer.touch(cx)` when something changed that the window cannot know about, such as a result from a worker thread.

You need this only if your view draws continuously. A view that redraws when its state changes already rests.

## The clock alone

`Clock` is the arithmetic without gpui: tell it the time with `advance(now)` and it answers how many steps are due.
