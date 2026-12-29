# Plots and waveforms

`Plot` draws numbers against numbers, and lets the user look closer and mark what they find. You give it the data on every draw.

See [Scientific plots](scientific.md) for polar plots, heatmaps, shaded bands and intervals, markers, stems, bars and histograms.

![A filter's response on a log axis, and a two channel recording](images/plots.webp)

```rust,no_run
# use gpui_glass::prelude::*;
# fn f(freq: &[f64], measured: &[f64], model: &[f64]) -> impl IntoElement {
Plot::new("response")
    .series(Series::xy("Measured", freq, measured))
    .series(Series::xy("Model", freq, model).dashed())
    .log_x()
    .x_label("Frequency (Hz)")
    .y_label("Level (dB)")
    .marker_x(1000.0, "f0")
    .height(260.0)
# }
```

## Series

| Constructor | Data |
| --- | --- |
| `Series::new(name, points)` | Anything that yields `[x, y]` |
| `Series::xy(name, xs, ys)` | Two slices |
| `Series::samples(name, x0, dx, ys)` | Evenly spaced values |
| `Series::shared(name, points)` | An `Rc<[[f64; 2]]>` you keep, without a copy |
| `Series::signal(name, signal)` | A long recording; see [below](#long-recordings) |

A series is a line unless you call `.steps()` or `.points()`. `.dashed()`, `.dotted()`, `.width(points)` and `.color(color)` style it. Colors are taken in turn from the theme if you give none.

Large data that does not change belongs in `Series::shared` or a `Signal`, so that a draw does not copy it.

## Axes

| Method | What it does |
| --- | --- |
| `.log_x()`, `.log_y()` | A logarithmic axis. Values of zero or less are left out |
| `.x_range(lo, hi)`, `.y_range(lo, hi)` | Show this instead of fitting the data |
| `.x_label(text)`, `.y_label(text)` | The axis name with its unit |
| `.x_format(f)`, `.y_format(f)` | How values read on ticks and at the pointer |
| `.lock_x()`, `.lock_y()` | Leave the axis alone when the user zooms or drags over the plot |
| `.link_x(&link)` | Share the span with other plots: an `Entity<AxisLink>` given to each |

`.fill()` takes the height of the container instead of a fixed one. `.legend(on)` shows or hides the legend, which otherwise appears with more than one series. `.interactive(false)` makes a picture of it.

## What the user can do

Hover over a plot or waveform lane to reveal the open padlock at the top right. Click it to lock zoom and pan on the plot and both axes. The closed lock stays visible until you click it again. While locked, double-click and the menu's **Fit** commands leave the view alone. You can still read samples, move annotations and toggle traces.

The lock applies to input on that plot. A linked x axis still follows other plots, and your app can still change the view. Set `PlotState::navigation_locked` to control the lock from code. `to_pref` saves it with the view.

| On the plot | What it does |
| --- | --- |
| Rest the pointer | Reads the nearest sample of every trace |
| Wheel | Zooms about the pointer. Over an axis, zooms that axis alone |
| Shift + wheel | Pans along x. Over an axis, pans that axis |
| Drag | Pans. A callout, its arrow tip or a marker line moves instead |
| Double click | Fits the data again. On an axis, that axis. On an annotation, opens its editor |
| Click a legend entry | Hides or shows its trace |
| Right click a trace or its legend entry | Edits its color, width, stroke and kind |
| Right click an axis | Linear or logarithmic |
| Right click the plot | Adds a callout or a line, fits the data, or opens the plot's style |

## Annotations

The user can add them, and so can you:

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::plot::Annotation;

# fn f(plot: Plot) -> Plot {
plot.annotation(Annotation::vertical(707.0, "-3 dB").dotted())
    .annotation(Annotation::horizontal(-60.0, "Noise floor"))
    .annotation(Annotation::callout([1000.0, 0.0], "Peak").on_trace("Measured"))
# }
```

Yours are drawn like the user's, but the user cannot move or delete them.

## Keep what the user did

Zoom, styles and annotations are a `PlotState`. The plot remembers it under its id while the window is open. To save it, or to change it from code, own it yourself:

```rust,no_run
# use gpui_glass::prelude::*;
use gpui_glass::plot::PlotState;

struct Main {
    response: Entity<PlotState>,
}

# impl Main {
# fn new(saved: &str, cx: &mut Context<Self>) -> Self {
let response = cx.new(|_| PlotState::from_pref(saved).unwrap_or_default());
# Main { response }
# }
# fn f(&self) -> impl IntoElement {
// in render
Plot::new("response").state(&self.response)
# }}
```

Observe the entity and save `state.to_pref()`. The line leaves out what is only in progress, such as a drag or an open editor. `reset_view()` fits the data again.

Annotations given with `.annotation(..)` are not part of the state. To start the user off with some they can move, put them in the state when you create it.

`.on_zoom(f)` tells you what the user zoomed to, so you can load finer data for it.

## Long recordings

A `Signal` holds a long, evenly sampled recording and an index of its peaks. Every pixel column is drawn from its lowest to its highest sample, so a click one sample long still shows among millions, and drawing costs the same for a second as for an hour.

Build it once, not on every draw:

```rust,no_run
use std::rc::Rc;
use gpui_glass::plot::{Signal, Waveform};
# use gpui_glass::prelude::*;

struct Take {
    left: Rc<Signal>,
    right: Rc<Signal>,
}

impl Take {
    fn new(left: Vec<f32>, right: Vec<f32>) -> Self {
        Take {
            left: Rc::new(Signal::from_rate(left, 48_000.0)),
            right: Rc::new(Signal::from_rate(right, 48_000.0)),
        }
    }

    fn draw(&self, playhead: f64) -> impl IntoElement {
        Waveform::new("take")
            .channel("Left", &self.left)
            .channel("Right", &self.right)
            .cursor(playhead)
    }
}
```

### Colored by frequency

![A two channel recording colored by frequency: tone bursts and a sweep that go from red to green as they rise](images/waveform-bands.webp)

Right click a lane and choose **Colored by frequency** to color all lanes by what is in the sound, and **Waveform** to go back. Low is red, the middle is green and high is blue. Sounds with several of these take the mix: low and middle together are yellow. A key over the first lane says where the bands meet.

Color says which bands are there, not how loud they are: height still shows that. The bands are weighed by their RMS level, so a strong bass does not hide the rest.

The bands meet at 300 Hz and 3 kHz, which suits voice and music. For another kind of signal, set your own:

```rust,no_run
# use std::rc::Rc;
# use gpui_glass::plot::{Signal, Waveform};
# fn f(left: &Rc<Signal>) -> Waveform {
Waveform::new("take").channel("Left", left).bands(5.0, 40.0)
# }
```

They are in hertz when the signal's x is in seconds. The filters are Linkwitz-Riley crossovers (24 dB an octave) without delay, so a color sits on its sound. Each color covers at least one period of the lower split. The bands are worked out in the background, once for each signal, and the waveform keeps its plain color until they are ready. Zoom, styles and annotations are the same as in the plain waveform.

### As a spectrogram

![Spectrograms with logarithmic frequency axes. The upper lane shows the hover readout and open lock. The lower lane is locked.](images/waveform-spectrogram.webp)

Right click a lane and choose **Spectrogram** to see all lanes by frequency, and **Waveform** to go back. There is nothing to add to your code.

- Time runs as before, with the same zoom and playhead. Frequency runs from zero at the bottom to half the sample rate. It is in hertz when the signal's x is in seconds, as `Signal::from_rate` makes it.
- Louder is brighter, from -96 dBFS to 0. The readout gives the frequency and level under the pointer. Levels take full scale to be 1.0.
- Right click the frequency axis and choose **Logarithmic** to spread out the low end. The wheel over that axis zooms it.
- It keeps its own lock, annotations, styles and frequency zoom, apart from the waveform's, while the window is open.

Each column is made of 4,096-sample Hann windows that overlap by at least 75% and keeps the loudest level, so a click still shows in a long recording. The picture is computed in the background for the part on screen. While you zoom, the last one stretches to fit until the next is ready.

`Waveform` draws a lane for each channel over one shared time axis. For a signal among other traces, use `Series::signal` in a `Plot`. For a short clip with play buttons, use a [`Player`](player.md).
