# Viewport and camera

`Viewport` is the scene's place in the window. It shows the scene through a `Camera`, turns drags and the wheel into camera changes, and hands you a painter. Like the other controls it keeps nothing: you store the camera.

![A wave on a membrane, drawn in a viewport](images/simulation.webp)

```rust,no_run
use gpui_glass::prelude::*;

struct Scene {
    camera: Camera,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = pal(cx).blue;
        app::root(cx).child(
            Viewport::new("scene", self.camera)
                .home(Camera::new(110.0))
                .on_change(cx.listener(|scene, camera: &Camera, _, cx| {
                    scene.camera = *camera;
                    cx.notify();
                }))
                .paint(move |draw, _| {
                    draw.ground(3, 1.0);
                    draw.axes(1.5);
                    draw.polyline([[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]], 2.0, line);
                }),
        )
    }
}
```

## Gestures

| Input | What it does |
| --- | --- |
| Left or middle drag | Orbits |
| Right drag, or Shift with an orbit drag | Pans |
| Wheel, pinch | Zooms about the pointer |
| Double click | Goes back to `home`, if you gave one |

| Method | Changes |
| --- | --- |
| `.drag(button, gesture)` | What a mouse button does: `Gesture::Orbit`, `Pan` or `Zoom`. `None` leaves the button to you |
| `.flat()` | The view never turns, and orbit drags pan. For a scene in a plane |
| `.trackpad()` | Two fingers move the view, and zoom only with Cmd or Ctrl held |
| `.scale_range(min, max)` | How far gestures zoom, in points per scene unit |

`.drag` is how a toolbar's Pan and Zoom tools work: choose the gesture from the tool in use.

## The camera

The view is orthographic: parallel lines stay parallel. A `Camera` is plain data that you can also change yourself.

| Constructor | View |
| --- | --- |
| `Camera::new(scale)` | Three quarter view of the origin, at `scale` points per unit |
| `Camera::flat(scale)` | Straight onto the x, y plane |
| `.with_up(Up::Z)` | z points up instead of y |
| `.looking_at(point)`, `.turned(yaw, pitch)` | Another center or angle, in radians |

`fit` centers a box and scales it to a view, for a Fit button:

```rust
use gpui_glass::viewport::Camera;

let mut camera = Camera::new(110.0);
// a unit cube, in a view of 800 by 600 points, 40 points from the edges
camera.fit([0.0; 3], [1.0; 3], [800.0, 600.0], 40.0);
```

`project` and `unproject` go between scene points and screen points, for picking and for labels you place yourself.

## Painting

The `Draw` handed to `.paint` has `line`, `polyline`, `dot`, `grid`, `ground` and `axes`, all in scene coordinates. It draws in the order you call it, with no depth test. Sort by `camera.depth(point)` where that matters.

For anything else, `draw.at(point)` is where a scene point lands in the window and `draw.window()` gives you gpui's own paint calls.

## A scene drawn on the GPU

`Camera::clip_matrix(size, depth)` is the matrix from scene points to clip space, column major, with z from 0 to 1. It gives your renderer the same view. Show its picture under the panels, and offer it to the [glass](glass.md#the-frosted-backdrop).
