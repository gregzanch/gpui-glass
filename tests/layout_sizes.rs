//! A tiled `Layout` whose dragged sizes the app holds in a `LayoutSizes`:
//! dividers dragged in one headless window, the saved line read back in a
//! second one.
//!
//! ```text
//! cargo test -p gpui-glass --features test-support --test layout_sizes
//! ```
#![cfg(feature = "test-support")]

use gpui_glass::app_layout::{Layout, LayoutSizes, Section};
use gpui_glass::theme;
use gpui_kit::*;
// the gpui glob brings its own `test` macro; the gpui test names its in full
use core::prelude::v1::test;

/// A left panel, a middle split in two, and a right panel, with the sizes
/// kept in the app's `LayoutSizes`.
struct Tiled {
    sizes: Entity<LayoutSizes>,
}

impl Render for Tiled {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        gpui_glass::app::root(cx).child(
            Layout::row("app")
                .sizes(&self.sizes)
                .child(Section::new("left").title("Left").size(200.0))
                .child(
                    Layout::column("middle")
                        .child(Section::new("top").plain())
                        .child(Section::new("bottom").size(120.0)),
                )
                .child(Section::new("right").size(240.0).max(300.0)),
        )
    }
}

fn start(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_glass::init(cx);
    });
}

/// Where the section named `key` was drawn, `[x, y, w, h]`.
fn section(cx: &mut VisualTestContext, key: &str) -> [f32; 4] {
    let selector: &'static str = Box::leak(Section::selector(key).into_boxed_str());
    let b = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{key} was drawn"));
    [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from)
}

/// Press at `from`, move to `to` with the button held, and let go.
fn drag_between(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
}

const SECTIONS: [&str; 4] = ["left", "top", "bottom", "right"];

#[gpui_kit::test]
fn dragged_sizes_reach_the_app_and_a_saved_line_puts_them_back(cx: &mut TestAppContext) {
    start(cx);
    let line = {
        let (view, cx) = cx.add_window_view(|_, cx| Tiled {
            sizes: cx.new(|_| LayoutSizes::new()),
        });
        cx.run_until_parked();
        let sizes = view.read_with(cx, |v, _| v.sizes.clone());
        let viewport = cx.update(|window, _| window.viewport_size());
        let vh = f32::from(viewport.height);
        let (edge, gap) = (theme::EDGE, theme::GAP);
        assert_eq!(section(cx, "left")[2], 200.0);
        assert!(sizes.read_with(cx, |s, _| s.is_empty()));

        // widen the left panel by 50: the app's sizes hear of it, once
        let grip = point(px(edge + 200.0 + gap / 2.0), px(vh / 2.0));
        drag_between(cx, grip, point(grip.x + px(50.0), grip.y));
        assert_eq!(section(cx, "left")[2], 250.0);
        sizes.read_with(cx, |s, _| {
            assert_eq!(s.length("app", "left"), Some(250.0));
            assert_eq!(s.revision(), 1, "one drag, one thing to save");
            assert_eq!(s.length("middle", "bottom"), None);
        });

        // the nested column keeps its sizes in the same place
        let top = section(cx, "top");
        let grip = point(px(top[0] + top[2] / 2.0), px(top[1] + top[3] + gap / 2.0));
        drag_between(cx, grip, point(grip.x, grip.y - px(30.0)));
        assert_eq!(section(cx, "bottom")[3], 150.0);
        sizes.read_with(cx, |s, _| {
            assert_eq!(s.length("middle", "bottom"), Some(150.0));
            assert_eq!(s.length("app", "left"), Some(250.0));
            assert_eq!(s.revision(), 2);
        });

        // a double click on the column's gap puts the column back, and
        // that is worth saving too
        let top = section(cx, "top");
        let grip = point(px(top[0] + top[2] / 2.0), px(top[1] + top[3] + gap / 2.0));
        cx.simulate_mouse_move(grip, None, Modifiers::none());
        cx.simulate_event(MouseDownEvent {
            position: grip,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_mouse_up(grip, MouseButton::Left, Modifiers::none());
        assert_eq!(section(cx, "bottom")[3], 120.0);
        sizes.read_with(cx, |s, _| {
            assert_eq!(s.length("middle", "bottom"), None);
            assert_eq!(s.revision(), 3);
        });

        // drag it again so the line holds both layouts
        let top = section(cx, "top");
        let grip = point(px(top[0] + top[2] / 2.0), px(top[1] + top[3] + gap / 2.0));
        drag_between(cx, grip, point(grip.x, grip.y - px(45.0)));
        assert_eq!(section(cx, "bottom")[3], 165.0);

        // a change the app makes itself (a "reset layout" command) shows
        // at once
        let before: Vec<[f32; 4]> = SECTIONS.iter().map(|key| section(cx, key)).collect();
        let saved = sizes.read_with(cx, |s, _| s.clone());
        sizes.update(cx, |s, cx| {
            s.clear();
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(section(cx, "left")[2], 200.0);
        assert_eq!(section(cx, "bottom")[3], 120.0);
        sizes.update(cx, |s, cx| {
            *s = saved;
            cx.notify();
        });
        cx.run_until_parked();
        let after: Vec<[f32; 4]> = SECTIONS.iter().map(|key| section(cx, key)).collect();
        assert_eq!(after, before);

        let line = sizes.read_with(cx, |s, _| s.to_pref());
        assert!(
            line.starts_with("1|app:") && line.contains(" / middle:"),
            "{line}"
        );
        (line, before)
    };
    let (line, before) = line;

    // the next run: a new window that starts from the saved line
    let (_, cx) = cx.add_window_view(|_, cx| Tiled {
        sizes: cx.new(|_| LayoutSizes::from_pref(&line).expect("the saved line reads")),
    });
    cx.run_until_parked();
    let restored: Vec<[f32; 4]> = SECTIONS.iter().map(|key| section(cx, key)).collect();
    for (key, (now, then)) in SECTIONS.iter().zip(restored.iter().zip(&before)) {
        for (a, b) in now.iter().zip(then) {
            assert!((a - b).abs() < 0.01, "{key}: {now:?} was {then:?}");
        }
    }
}
