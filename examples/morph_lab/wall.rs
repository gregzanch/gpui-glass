//! A second window with a panel for each scene that runs by itself, all of
//! them looping in the style that is on show in the Lab.

use std::time::Instant;

use gpui_glass::prelude::*;
use gpui_glass::window_frame;

use super::{common, since, Lab, Run, BY_HAND, REST_S, SCENES};

/// The width of what a scene is shown in, and its least height: that of the
/// tallest, so that no panel changes its size.
const STAGE: [f32; 2] = [300.0, 196.0];
/// The size of a panel around a stage.
const PANEL: [f32; 2] = [STAGE[0] + 28.0, STAGE[1] + 68.0];
/// The room around the panels.
const EDGE: f32 = 20.0;

pub struct Wall {
    lab: Entity<Lab>,
    runs: [Run; BY_HAND],
    last: Option<Instant>,
    _seen: Subscription,
}

impl Wall {
    fn new(lab: Entity<Lab>, cx: &mut Context<Self>) -> Wall {
        // each at the end of a change and a little later than the one
        // before, so that they do not all move at once
        let runs = std::array::from_fn(|i| Run {
            t: 1.0,
            from_second: true,
            backward: false,
            rested: REST_S - i as f32 * 0.12,
        });
        let seen = cx.observe(&lab, |_, _, cx| cx.notify());
        Wall {
            lab,
            runs,
            last: None,
            _seen: seen,
        }
    }
}

impl Render for Wall {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.request_animation_frame();
        let step = since(&mut self.last);
        let runs = &mut self.runs;
        let (picture, stages) = self.lab.update(cx, |lab, cx| {
            let seconds = lab.tuned().style.seconds;
            let step = step * lab.speed as f32;
            let stages: Vec<AnyElement> = runs
                .iter_mut()
                .enumerate()
                .map(|(scene, run)| {
                    run.advance(step, seconds, true);
                    lab.change(scene, *run, STAGE[1], cx).into_any_element()
                })
                .collect();
            (lab.picture.clone(), stages)
        });
        let panels = SCENES
            .iter()
            .zip(stages)
            .map(|(&name, stage)| GlassPanel::<()>::new(name, STAGE[0], name).body(stage));
        common::root(cx)
            .child(common::scene(picture, common::PICTURE))
            .child(
                div()
                    .id("wall")
                    .absolute()
                    .inset_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .p(px(EDGE))
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(sizes(cx).space_l)
                            .children(panels),
                    ),
            )
    }
}

/// Open the wall beside the Lab's `window`, as far as the screen has room.
/// It closes with that window.
pub fn open(
    lab: Entity<Lab>,
    window: &Window,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Wall>)>> {
    let gap = f32::from(sizes(cx).space_l);
    let beside = window.bounds();
    let screen = window
        .display(cx)
        .map_or(beside, |display| display.bounds());
    // three by three, or as much of that as fits
    let [w, h] = PANEL.map(|side| px(3.0 * side + 2.0 * gap + 2.0 * EDGE));
    let room = size(
        w.min(screen.size.width),
        h.min(screen.bottom() - beside.top()),
    );
    let left = (beside.right() + px(gap))
        .min(screen.right() - room.width)
        .max(screen.left());
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(left, beside.top()),
            room,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("gpui-glass: morph lab examples".into()),
            ..Default::default()
        }),
        window_min_size: Some(size(px(PANEL[0] + 2.0 * EDGE), px(300.0))),
        ..Default::default()
    };
    window_frame::open(options, cx, |_, cx| cx.new(|cx| Wall::new(lab, cx)))
}

/// Close the wall when the Lab's `window` closes: it shows what is tuned
/// there, and would keep the app running.
pub fn close_with(lab: WeakEntity<Lab>, window: &Window, cx: &mut App) {
    let main = window.window_handle().window_id();
    cx.on_window_closed(move |cx, closed| {
        let wall = lab.read_with(cx, |lab, _| lab.wall).ok().flatten();
        if let Some(wall) = wall.filter(|_| closed == main) {
            // an error is a wall that was closed before
            let _ = wall.update(cx, |_, window, _| window.remove_window());
        }
    })
    .detach();
}
