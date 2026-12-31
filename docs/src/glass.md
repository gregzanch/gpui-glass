# Glass and the scene behind it

## Containers

`glass(radius, cx)` is a `div` with the panel fill, edge and shadow. `frosted_glass(radius, cx)` also blurs what is behind it. Both are ordinary gpui elements to add children and styles to:

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(cx: &mut App) -> impl IntoElement {
frosted_glass(15.0, cx)
    .h(theme::sizes(cx).row_h)
    .px(theme::sizes(cx).panel_pad)
    .flex()
    .items_center()
    .child("frame 48")
# }
```

Their corners are round, or [squircles](theme.md#squircle-corners) when your app turns those on.

## One panel

`GlassPanel` is the panel with a header and a scrolling body that both layouts are built on. Used by itself it stays where you place it:

![One glass panel over a picture](images/minimal.webp)

```rust,no_run
# use gpui_glass::prelude::*;
# struct Main { folded: bool }
# impl Main {
# fn f(&self, body: Div, cx: &mut Context<Self>) -> impl IntoElement {
div().absolute().left(px(40.0)).top(px(40.0)).child(
    // `()` names the tabs of a panel that has none
    GlassPanel::<()>::new("sound", 260.0, "Sound")
        .minimized(self.folded)
        .on_minimize(cx.press(|main| main.folded = !main.folded))
        .max_height(400.0)          // the body scrolls past this
        .body(body),
)
# }}
```

A minimize, close or pin button appears when you give the panel its handler (`on_minimize`, `on_close`, `pin`).

## The frosted backdrop

![A panel over a moving picture](images/frost.webp)

gpui cannot blur what lies under an element. So the view that draws the scene offers its picture on every frame, and each panel paints a blurred copy of the part under itself:

```rust,no_run
use std::sync::Arc;
use gpui_glass::frost::{self, Picture};
use gpui_glass::prelude::*;

/// `picture` (of `size` pixels) filling the window, and seen through the glass.
fn scene(picture: Arc<RenderImage>, size: [u32; 2]) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let _ = window.paint_image(bounds, bounds, Corners::default(), picture.clone(), 0, false);
            frost::offer(window, cx, Some(Picture { image: &picture, size }), bounds);
        },
    )
    .absolute()
    .inset_0()
}
```

- `frost::image_from_bgra(width, height, bytes)` makes the image from pixels in blue, green, red, alpha order.
- The blur runs on a worker thread, so it trails a moving picture by a frame or two.
- Offer `None` when there is nothing behind the panels.
- Every window has a backdrop of its own, so windows with different pictures do not disturb each other. An element that paints the blurred copy itself gets it from `frost::backdrop_in(window, cx)`.
- A picture you replace stays in gpui's memory until you call `window.drop_image(old)`. Do that for a scene that draws a new one each frame.

Without a picture the glass is a tint of the panel color. How strong the tint and the blur are is up to the user: see [Interface settings](settings.md).

## A moving backdrop

`live::LivePicture` is a view that does all of that for an animation. You give it a painter, which fills the pixels for a moment in time on a thread of its own, so a slow frame never holds up the app:

```rust,no_run
use gpui_glass::live::{Hopf, LivePicture};
use gpui_glass::prelude::*;

struct Main {
    backdrop: Entity<LivePicture>,
}

impl Main {
    fn new(cx: &mut Context<Self>) -> Self {
        Main { backdrop: cx.new(|_| LivePicture::new(Hopf::new())) }
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .child(self.backdrop.clone())
            .child(frosted_glass(15.0, cx).m(px(80.0)).p(px(20.0)).child("Over it"))
    }
}
```

`Hopf` is the one in the picture above: the Hopf fibration, circles that fill a sphere in four dimensions, turning. `.hue(turns)` and `.light(amount)` change its colors. For your own, implement `live::Painter`, or pass a closure that takes the time in seconds and a `live::Canvas`.

- It paints up to 60 frames a second, and at most 1.4 million pixels each; `.most_pixels(n)` changes that. The rest is enlarged.
- `set_running`, `set_speed` and `.starting_at(seconds)` control it. With [less motion](motion.md#less-motion) asked for it stands still.
- `Hopf` uses up to eight threads while it paints. On a laptop's battery you may want to hold it when the window is not in use.
- Paint in a release build: a debug build is many times slower.

`GLASS_BACKDROP=hopf` puts it behind any of the examples.

## Hold to hide

`hide::Chrome` lets the user hold `\` to see only the scene, and Shift+`\` to keep the status readouts as well. Your root view passes it the keys and asks what to draw:

```rust,no_run
use gpui_glass::hide::Chrome;
use gpui_glass::prelude::*;

struct Main {
    chrome: Chrome,
    focus: FocusHandle,
}

impl Main {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // a key let go while another app is in front is never reported
        cx.observe_window_activation(window, |main, window, cx| {
            if !window.is_window_active() && main.chrome.restore() {
                cx.notify();
            }
        })
        .detach();
        Main { chrome: Chrome::parse(""), focus: cx.focus_handle() }
    }
}

impl Render for Main {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::root(cx)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|main, e: &KeyDownEvent, _, cx| {
                if main.chrome.press(&e.keystroke.key, e.keystroke.modifiers.shift) {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_key_up(cx.listener(|main, e: &KeyUpEvent, _, cx| {
                if main.chrome.release(&e.keystroke.key) {
                    cx.notify();
                }
            }))
            // .child(scene)
            .children(self.chrome.panels().then(|| div().child("the panels")))
    }
}
```

`status_only()` says when to draw the readouts alone. The `frost` example has the whole of it.
