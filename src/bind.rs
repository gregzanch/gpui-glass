//! One-line value binding: the handler a control wants, made from the one
//! line that stores its value.
//!
//! The widgets keep no state. Each shows the value it is given and reports
//! a change, and the view stores it and redraws. Written by hand that is a
//! clone of the view's handle, an `update`, the assignment and a `notify`
//! for every row. [`Bind`] writes all of it but the assignment:
//!
//! ```no_run
//! use gpui_glass::bind::Bind;
//! use gpui_glass::widgets::{self, SliderRow, SliderSpec};
//! use gpui_kit::*;
//!
//! struct Sound {
//!     volume: f64,
//!     muted: bool,
//!     plays: u32,
//! }
//!
//! impl Render for Sound {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         div()
//!             .child(
//!                 SliderRow::new(
//!                     "volume",
//!                     "Volume",
//!                     self.volume,
//!                     SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")),
//!                 )
//!                 // a slider or number chip: its new number
//!                 .on_change(cx.bind_value(|s, v| s.volume = v)),
//!             )
//!             // any other control: whatever it reports
//!             .child(widgets::switch_row(
//!                 "muted",
//!                 "Muted",
//!                 self.muted,
//!                 cx.bind(|s, on| s.muted = on),
//!                 cx,
//!             ))
//!             // a button: nothing to store but the press
//!             .child(widgets::chip_button(
//!                 "play",
//!                 "Play",
//!                 cx.press(|s| s.plays += 1),
//!                 cx,
//!             ))
//!     }
//! }
//! ```
//!
//! They are on a view's [`Context`], which is what `render` is handed, and
//! on any [`Entity`], for a row that edits a model other than the view
//! that draws it (`layout.press(|l| *l = Default::default())`).
//!
//! A change that needs more than the view (a global to update, focus to
//! move) takes [`Bind::bind_with`], whose closure is also handed the window
//! and the view's context, like gpui's `cx.listener`.
//!
//! A handler keeps a weak handle: a control that outlives its view (a text
//! box keeps its handler between frames) does not keep the view alive, and
//! a change that arrives after the view is gone is dropped.

use gpui_kit::*;

use crate::widgets::SliderEdit;

/// What [`Bind`] makes for a control that reports a `T`. Every control's
/// `on_change` takes one as it is, and being a named type it can also be
/// returned from a function or kept in a field.
pub type Handler<T> = Box<dyn Fn(T, &mut Window, &mut App)>;

/// What [`Bind::press`] makes for a button.
pub type PressHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Handlers that store what a control reports in `V` and redraw it. On a
/// view's [`Context`] and on an [`Entity`]; the module's page has an
/// example.
pub trait Bind<V: 'static> {
    /// The view or model the handlers write to.
    fn bind_target(&self) -> Entity<V>;

    /// A handler for a control that reports a `T` (a switch its `bool`, a
    /// segmented control its option, a dropdown its index, a text box its
    /// `String`, a color swatch its `[u8; 3]`): `set` stores it, then the
    /// view is redrawn.
    ///
    /// `T` comes from the control the handler is given to, so the closure
    /// needs no types: `cx.bind(|view, on| view.enabled = on)`.
    fn bind<T: 'static>(&self, set: impl Fn(&mut V, T) + 'static) -> Handler<T> {
        store(self.bind_target(), move |view, value, _, _| {
            set(view, value)
        })
    }

    /// [`bind`](Bind::bind) for a change that needs the window or the app:
    /// `set` is also given the window and the view's context, as gpui's
    /// `cx.listener` gives them. The view is still redrawn afterwards.
    fn bind_with<T: 'static>(
        &self,
        set: impl Fn(&mut V, T, &mut Window, &mut Context<V>) + 'static,
    ) -> Handler<T> {
        store(self.bind_target(), set)
    }

    /// A handler for a slider or a number chip, which report a
    /// [`SliderEdit`]: `set` is given the new number.
    ///
    /// A row that keeps typed `=expressions` wants the whole edit; give it
    /// [`bind`](Bind::bind) with a closure that takes the `SliderEdit`.
    fn bind_value(&self, set: impl Fn(&mut V, f64) + 'static) -> Handler<SliderEdit> {
        store(self.bind_target(), move |view, edit: SliderEdit, _, _| {
            set(view, edit.value)
        })
    }

    /// A handler for a button, which reports only that it was pressed:
    /// `act` runs, then the view is redrawn.
    fn press(&self, act: impl Fn(&mut V) + 'static) -> PressHandler {
        let set = store(self.bind_target(), move |view, (), _, _| act(view));
        Box::new(move |window, cx| set((), window, cx))
    }
}

impl<V: 'static> Bind<V> for Context<'_, V> {
    fn bind_target(&self) -> Entity<V> {
        self.entity()
    }
}

impl<V: 'static> Bind<V> for Entity<V> {
    fn bind_target(&self) -> Entity<V> {
        self.clone()
    }
}

/// The handler behind them all: store, then redraw.
fn store<V: 'static, T: 'static>(
    target: Entity<V>,
    set: impl Fn(&mut V, T, &mut Window, &mut Context<V>) + 'static,
) -> Handler<T> {
    // weak, so a handler some control keeps does not keep the view
    let target = target.downgrade();
    Box::new(move |value, window, cx| {
        if let Some(target) = target.upgrade() {
            target.update(cx, |view, cx| {
                set(view, value, window, cx);
                cx.notify();
            });
        }
    })
}

// gpui test windows need its test-support
#[cfg(all(test, feature = "test-support"))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::*;
    // the gpui glob brings its own `test` macro; the gpui tests name theirs in full
    #[allow(unused_imports)]
    use core::prelude::v1::test;

    use super::Bind;
    use crate::widgets::{self, SliderEdit, SliderRow, SliderSpec};

    /// Width of the slider row.
    const ROW_W: f32 = 300.0;

    #[derive(Default)]
    struct Bench {
        level: f64,
        on: bool,
        name: String,
        presses: u32,
        /// The whole edit, as `bind` hands it over.
        last: Option<SliderEdit>,
    }

    impl Render for Bench {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .relative()
                .child(
                    div().absolute().top_0().left_0().w(px(ROW_W)).child(
                        SliderRow::new(
                            "level",
                            "Level",
                            self.level,
                            SliderSpec::new(0.0, 300.0, |v| format!("{v:.0}")),
                        )
                        .on_change(cx.bind_value(|b, v| b.level = v)),
                    ),
                )
                .child(div().absolute().top(px(100.0)).left_0().w(px(ROW_W)).child(
                    widgets::switch_row("on", "On", self.on, cx.bind(|b, on| b.on = on), cx),
                ))
        }
    }

    fn bench(cx: &mut TestAppContext) -> (Entity<Bench>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
        });
        let (bench, vcx) = cx.add_window_view(|_, _| Bench::default());
        vcx.run_until_parked();
        (bench, vcx)
    }

    /// How often `bench` was told to redraw from here on.
    fn redraws(bench: &Entity<Bench>, cx: &mut VisualTestContext) -> Rc<Cell<u32>> {
        let count = Rc::new(Cell::new(0));
        let seen = count.clone();
        cx.update(|_, cx| {
            cx.observe(bench, move |_, _| seen.set(seen.get() + 1))
                .detach()
        });
        count
    }

    #[gpui_kit::test]
    fn a_bound_slider_stores_its_value_in_the_view(cx: &mut TestAppContext) {
        let (bench, cx) = bench(cx);
        // a press on the rail jumps the value to the pointer
        let on_rail = point(px(250.0), px(30.0));
        cx.simulate_mouse_move(on_rail, None, Modifiers::none());
        cx.simulate_mouse_down(on_rail, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(on_rail, MouseButton::Left, Modifiers::none());
        let level = bench.read_with(cx, |b, _| b.level);
        assert!(
            level > 200.0,
            "the slider's value reached the view: {level}"
        );
    }

    #[gpui_kit::test]
    fn each_handler_stores_and_asks_for_one_redraw(cx: &mut TestAppContext) {
        let (bench, cx) = bench(cx);
        let count = redraws(&bench, cx);
        // made the two ways an app makes them: from the view's context...
        let (text, number) = bench.update(cx, |_, cx| {
            (
                cx.bind(|b, t: String| b.name = t),
                cx.bind_value(|b, v| b.level = v),
            )
        });
        // ...and from a handle to it
        let whole = bench.bind(|b, e: SliderEdit| b.last = Some(e));
        let press = bench.press(|b| b.presses += 1);

        cx.update(|window, cx| text("Layer 1".into(), window, cx));
        assert_eq!(bench.read_with(cx, |b, _| b.name.clone()), "Layer 1");
        assert_eq!(count.get(), 1);

        let edit = SliderEdit {
            value: 12.5,
            expression: Some(Some("= 25 / 2".into())),
        };
        cx.update(|window, cx| number(edit.clone(), window, cx));
        assert_eq!(bench.read_with(cx, |b, _| b.level), 12.5);
        assert_eq!(count.get(), 2);

        // `bind` passes a slider's whole edit through, expression included
        cx.update(|window, cx| whole(edit.clone(), window, cx));
        assert_eq!(bench.read_with(cx, |b, _| b.last.clone()), Some(edit));
        assert_eq!(count.get(), 3);

        cx.update(|window, cx| press(window, cx));
        cx.update(|window, cx| press(window, cx));
        assert_eq!(bench.read_with(cx, |b, _| b.presses), 2);
        assert_eq!(count.get(), 5);
    }

    #[gpui_kit::test]
    fn bind_with_is_handed_the_window_and_the_context(cx: &mut TestAppContext) {
        struct Seen(Vec<bool>);
        impl Global for Seen {}

        let (bench, cx) = bench(cx);
        cx.update(|_, cx| cx.set_global(Seen(Vec::new())));
        let count = redraws(&bench, cx);
        let handler = bench.bind_with(|b, on: bool, window, cx| {
            b.on = on;
            // the context reaches the app's globals, the window is the real one
            let drawn = window.viewport_size().width > px(0.0);
            cx.global_mut::<Seen>().0.push(drawn);
        });
        cx.update(|window, cx| handler(true, window, cx));
        assert!(bench.read_with(cx, |b, _| b.on));
        assert_eq!(cx.update(|_, cx| cx.global::<Seen>().0.clone()), [true]);
        assert_eq!(count.get(), 1, "redrawn without a notify in the closure");
    }

    #[gpui_kit::test]
    fn a_handler_does_not_keep_its_model_alive(cx: &mut TestAppContext) {
        struct Model {
            hits: u32,
        }
        let (_, cx) = bench(cx);
        let model = cx.new(|_| Model { hits: 0 });
        let weak = model.downgrade();
        let (set, press) = (
            model.bind(|m, n: u32| m.hits += n),
            model.press(|m| m.hits += 1),
        );
        cx.update(|window, cx| {
            set(2, window, cx);
            press(window, cx);
        });
        assert_eq!(model.read_with(cx, |m, _| m.hits), 3);

        drop(model);
        cx.run_until_parked();
        assert!(weak.upgrade().is_none(), "the handlers held it weakly");
        // a change that arrives late is dropped
        cx.update(|window, cx| {
            set(1, window, cx);
            press(window, cx);
        });
    }
}
