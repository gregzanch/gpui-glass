//! The color control: a swatch that opens a picker drawn in the glass
//! style (the palette's ink and tracks) rather than gpui-component's,
//! whose segmented tabs take colors this theme does not set.
//!
//! The picker shows the color and its hex code (type one and press Enter),
//! hue, saturation and lightness bars to drag, and a grid of ready colors.
//! Every change is reported at once through the swatch's callback; the
//! caller's value is the source of truth and is shown back on the next frame.

use std::rc::Rc;
use std::sync::{PoisonError, RwLock};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::Sizable;
use gpui_kit::*;

use super::corners::{Skin, Skinned};
use super::theme::{self, pal, pt};
use super::transition::{probe, Kind, Look};

/// Called with a control's new color.
type ColorHandler = Rc<dyn Fn([u8; 3], &mut Window, &mut App)>;
/// Called with a bar's new position, 0..1.
type BarHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Part of the id of the swatches whose picker starts open.
static OPEN_ON_START: RwLock<Option<String>> = RwLock::new(None);

/// Open the picker of every swatch whose element id contains `part` as soon
/// as it is drawn, so a screenshot run can show a picker without a click.
/// `None` (the default) opens none.
pub fn open_on_start(part: Option<String>) {
    *OPEN_ON_START
        .write()
        .unwrap_or_else(PoisonError::into_inner) = part;
}

/// Side of a color swatch in points at the comfortable density, the
/// height of a text box beside it. The live side follows the density and
/// the interface scale: `theme::sizes(cx).swatch`.
pub const SWATCH: f32 = theme::Metrics::COMFORTABLE.swatch;
/// Content width of the picker, in points.
const PICKER_W: f32 = 264.0;
/// Columns and side of the ready-color grid.
const GRID_COLS: usize = 12;
const GRID_CELL: f32 = 18.0;
/// Height of a hue, saturation or lightness bar, and its handle's radius.
const BAR_H: f32 = 14.0;
const HANDLE_R: f32 = 8.0;

/// An sRGB color as bytes.
pub fn rgb_bytes(c: Rgba) -> [u8; 3] {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [b(c.r), b(c.g), b(c.b)]
}

/// Bytes as a gpui color.
fn rgba_of([r, g, b]: [u8; 3]) -> Rgba {
    rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32)
}

/// `#rrggbb` for a color.
pub fn hex_text([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// A typed hex color: `#rgb`, `#rrggbb`, with or without the `#`.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().trim_start_matches('#');
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 => hex.to_string(),
        _ => return None,
    };
    let v = u32::from_str_radix(&full, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Hue, saturation and lightness, each 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsl {
    pub h: f32,
    pub s: f32,
    pub l: f32,
}

impl Hsl {
    pub fn of(c: [u8; 3]) -> Hsl {
        let h: Hsla = rgba_of(c).into();
        Hsl {
            h: h.h,
            s: h.s,
            l: h.l,
        }
    }

    pub fn bytes(self) -> [u8; 3] {
        rgb_bytes(
            Hsla {
                h: self.h.rem_euclid(1.0),
                s: self.s.clamp(0.0, 1.0),
                l: self.l.clamp(0.0, 1.0),
                a: 1.0,
            }
            .to_rgb(),
        )
    }

    /// The color of `c` that keeps this one's hue and saturation where
    /// `c` has none of its own (a gray, black or white), so dragging
    /// lightness or saturation to an end and back does not lose the hue.
    fn following(self, c: [u8; 3]) -> Hsl {
        let mut next = Hsl::of(c);
        if next.s <= 1e-4 || next.l <= 1e-4 || next.l >= 1.0 - 1e-4 {
            next.h = self.h;
            if next.l <= 1e-4 || next.l >= 1.0 - 1e-4 {
                next.s = self.s;
            }
        }
        next
    }
}

/// The ready colors: a row of grays, then twelve hues at four lightnesses.
pub fn grid_colors() -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = (0..GRID_COLS)
        .map(|i| {
            let v = (i as f32 / (GRID_COLS - 1) as f32 * 255.0).round() as u8;
            [v, v, v]
        })
        .collect();
    for l in [0.78, 0.64, 0.5, 0.34] {
        for i in 0..GRID_COLS {
            out.push(
                Hsl {
                    h: i as f32 / GRID_COLS as f32,
                    s: 0.78,
                    l,
                }
                .bytes(),
            );
        }
    }
    out
}

/// The picker's state behind one swatch, kept across frames.
pub struct ColorEditor {
    /// The color as edited; its hue survives grays.
    hsl: Hsl,
    /// The caller's value last shown.
    shown: Option<[u8; 3]>,
    hex: Entity<InputState>,
    on_change: Option<ColorHandler>,
    _subscription: Subscription,
}

impl ColorEditor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hex = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(
            &hex,
            window,
            |this: &mut ColorEditor, input, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    return;
                }
                let text = input.read(cx).value().to_string();
                match parse_hex(&text) {
                    Some(c) => this.set(c, window, cx),
                    // a typo goes back to the color on show
                    None => {
                        let shown = this.hsl.bytes();
                        input.update(cx, |st, cx| st.set_value(hex_text(shown), window, cx));
                    }
                }
            },
        );
        ColorEditor {
            hsl: Hsl {
                h: 0.0,
                s: 0.0,
                l: 0.5,
            },
            shown: None,
            hex,
            on_change: None,
            _subscription: subscription,
        }
    }

    /// Take on the caller's `value` when it changed elsewhere.
    fn sync(&mut self, value: [u8; 3], window: &mut Window, cx: &mut Context<Self>) {
        if self.shown == Some(value) {
            return;
        }
        self.shown = Some(value);
        if self.hsl.bytes() != value {
            self.hsl = self.hsl.following(value);
        }
        let text = hex_text(value);
        self.hex.update(cx, |st, cx| {
            if st.value().as_ref() != text {
                st.set_value(text, window, cx)
            }
        });
    }

    /// Choose color `c` and report it.
    fn set(&mut self, c: [u8; 3], window: &mut Window, cx: &mut Context<Self>) {
        self.hsl = self.hsl.following(c);
        self.report(window, cx);
    }

    /// Change the edited hue, saturation or lightness and report it.
    fn set_hsl(&mut self, hsl: Hsl, window: &mut Window, cx: &mut Context<Self>) {
        self.hsl = hsl;
        self.report(window, cx);
    }

    fn report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let c = self.hsl.bytes();
        let text = hex_text(c);
        self.hex.update(cx, |st, cx| st.set_value(text, window, cx));
        cx.notify();
        if let Some(f) = self.on_change.clone() {
            f(c, window, cx);
        }
    }
}

/// A swatch that opens the picker and reports each chosen color.
#[derive(IntoElement)]
pub struct ColorSwatch {
    id: ElementId,
    value: [u8; 3],
    on_change: ColorHandler,
}

/// A swatch of `value` that opens a picker with a hex field, sliders and
/// ready colors, and reports each color as it is chosen.
pub fn color_swatch(
    id: impl Into<ElementId>,
    value: [u8; 3],
    on_change: impl Fn([u8; 3], &mut Window, &mut App) + 'static,
) -> ColorSwatch {
    ColorSwatch {
        id: id.into(),
        value,
        on_change: Rc::new(on_change),
    }
}

impl RenderOnce for ColorSwatch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let editor = window.use_keyed_state(self.id.clone(), cx, ColorEditor::new);
        let value = self.value;
        let on_change = self.on_change;
        editor.update(cx, |e, cx| {
            e.on_change = Some(on_change);
            e.sync(value, window, cx);
        });
        let color = rgba_of(value);
        let p = pal(cx);
        let trigger = Button::new(SharedString::from(format!("{:?}-swatch", self.id)))
            .ghost()
            .size(theme::sizes(cx).swatch)
            .rounded(theme::corner_radius(
                theme::sizes(cx).r_control + px(1.0),
                cx,
            ))
            .bg(color)
            .border_1()
            .border_color(p.glass_stroke)
            .tooltip(hex_text(value));
        // dev screenshots: a swatch named by `open_on_start` starts open
        let open = OPEN_ON_START
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref()
            .is_some_and(|want| !want.is_empty() && format!("{:?}", self.id).contains(want));
        let round = f32::from(theme::sizes(cx).r_control) + 1.0;
        let look = Look::own(Kind::Body, round, color).edged(p.glass_stroke);
        let popover = Popover::new(SharedString::from(format!("{:?}-picker", self.id)))
            .anchor(Anchor::TopRight)
            .default_open(open)
            // a solid fill: through the panels' glass the rows behind the
            // picker would show between its bars
            .bg(p.glass_rgb)
            .trigger(trigger)
            .content(move |_, window, cx| picker(&editor, window, cx));
        probe(popover, move |bounds| vec![(bounds, look)])
    }
}

/// The picker's body for `editor`.
fn picker(editor: &Entity<ColorEditor>, window: &mut Window, cx: &mut App) -> Div {
    let p = pal(cx);
    let body_size = pt(theme::TEXT_BODY, cx);
    let e = editor.read(cx);
    let hsl = e.hsl;
    let color = hsl.bytes();
    let hex = e.hex.clone();
    // a copy of the tokens: the bars below borrow `cx` for themselves
    let t = theme::tokens(cx);
    let preview = div().size(t.scaled(SWATCH + 4.0)).flex_none().skin(
        Skin::new(t.scaled(8.0))
            .fill(rgba_of(color))
            .edge(px(1.0), p.glass_stroke),
        cx,
    );
    let mut bar =
        |name: &str, label: &str, value: f32, track: Track, apply: fn(Hsl, f32) -> Hsl| {
            let editor = editor.clone();
            let readout = match track {
                Track::Hue => format!("{:.0}\u{b0}", value * 360.0),
                _ => format!("{:.0}%", value * 100.0),
            };
            div()
                .flex()
                .flex_col()
                .gap(t.scaled(4.0))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(pt(theme::TEXT_CAPTION, cx))
                        .child(div().text_color(p.muted).child(label.to_string()))
                        .child(
                            div()
                                .font_family(theme::FONT_MONO)
                                .text_color(p.ink_2)
                                .child(readout),
                        ),
                )
                .child(color_bar(
                    ElementId::from(SharedString::from(name.to_string())),
                    value,
                    track,
                    hsl,
                    Rc::new(move |t, window, cx| {
                        editor.update(cx, |e, cx| {
                            let next = apply(e.hsl, t);
                            e.set_hsl(next, window, cx)
                        })
                    }),
                    window,
                    cx,
                ))
        };
    // the picker is a popover: it grows with the interface scale and
    // keeps its spacing at either density. Rounded cells must still fit
    // twelve to a row.
    let (cell, gap) = (t.scaled(GRID_CELL), t.scaled(4.0));
    let grid_w = cell * GRID_COLS as f32 + gap * (GRID_COLS - 1) as f32;
    let picker_w = t.scaled(PICKER_W).max(grid_w);
    let mut grid = div().flex().flex_wrap().gap(gap).w(picker_w);
    for (i, c) in grid_colors().into_iter().enumerate() {
        let editor = editor.clone();
        let chosen = c == color;
        grid = grid.child(
            div()
                .id(("picker-cell", i))
                .size(cell)
                .rounded(gap)
                .bg(rgba_of(c))
                .border_1()
                .border_color(if chosen { p.ink } else { p.glass_stroke })
                .cursor_pointer()
                .hover(|s| s.border_color(p.ink_2))
                .on_click(move |_, window, cx| editor.update(cx, |e, cx| e.set(c, window, cx))),
        );
    }
    div()
        .w(picker_w)
        .flex()
        .flex_col()
        .gap(t.scaled(12.0))
        .text_color(p.ink)
        .font_family(theme::FONT)
        .text_size(body_size)
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.scaled(10.0))
                .child(preview)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(theme::FONT_MONO)
                        .child(Input::new(&hex).small()),
                ),
        )
        .child(bar("picker-hue", "Hue", hsl.h, Track::Hue, |c, t| Hsl {
            h: t.min(0.9999),
            ..c
        }))
        .child(bar(
            "picker-saturation",
            "Saturation",
            hsl.s,
            Track::Saturation,
            |c, t| Hsl { s: t, ..c },
        ))
        .child(bar(
            "picker-lightness",
            "Lightness",
            hsl.l,
            Track::Lightness,
            |c, t| Hsl { l: t, ..c },
        ))
        .child(div().h(px(1.0)).bg(p.hairline))
        .child(grid)
}

/// What a color bar's track shows.
#[derive(Clone, Copy, PartialEq)]
enum Track {
    Hue,
    Saturation,
    Lightness,
}

#[derive(Default)]
struct BarState {
    dragging: bool,
}

/// A bar whose track shows the colors along it and whose handle sits at
/// `value` (0..1). A press jumps the handle to the pointer and drags it;
/// `on_change` gets each new value.
fn color_bar(
    id: ElementId,
    value: f32,
    track: Track,
    hsl: Hsl,
    on_change: BarHandler,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = window.use_keyed_state(id, cx, |_, _| BarState::default());
    let strip_h = theme::scaled(2.0 * HANDLE_R + 2.0, cx);
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, cx| {
            // the bar and its handle at the interface scale, in points
            let handle_r = f32::from(theme::scaled(HANDLE_R, cx));
            let bar_h = f32::from(theme::scaled(BAR_H, cx));
            let left = bounds.origin.x + px(handle_r);
            let width = (bounds.size.width - px(2.0 * handle_r)).max(px(1.0));
            let cy = bounds.center().y;
            let top = cy - px(bar_h * 0.5);
            // the track: two-stop gradients side by side
            let stops: Vec<[u8; 3]> = match track {
                Track::Hue => (0..=6)
                    .map(|i| {
                        Hsl {
                            h: i as f32 / 6.0,
                            s: 1.0,
                            l: 0.5,
                        }
                        .bytes()
                    })
                    .collect(),
                Track::Saturation => {
                    vec![Hsl { s: 0.0, ..hsl }.bytes(), Hsl { s: 1.0, ..hsl }.bytes()]
                }
                Track::Lightness => vec![[0, 0, 0], Hsl { l: 0.5, ..hsl }.bytes(), [255, 255, 255]],
            };
            let n = stops.len() - 1;
            let seg = width / n as f32;
            for (i, pair) in stops.windows(2).enumerate() {
                let x0 = left + seg * i as f32;
                // overlap a hair so no seam shows between segments
                let w = seg + if i + 1 < n { px(0.5) } else { px(0.0) };
                let mut corners = Corners::all(px(0.0));
                if i == 0 {
                    corners.top_left = px(bar_h * 0.5);
                    corners.bottom_left = px(bar_h * 0.5);
                }
                if i + 1 == n {
                    corners.top_right = px(bar_h * 0.5);
                    corners.bottom_right = px(bar_h * 0.5);
                }
                window.paint_quad(
                    fill(
                        Bounds::new(point(x0, top), size(w, px(bar_h))),
                        linear_gradient(
                            90.0,
                            linear_color_stop(rgba_of(pair[0]), 0.0),
                            linear_color_stop(rgba_of(pair[1]), 1.0),
                        ),
                    )
                    .corner_radii(corners),
                );
            }
            // the handle: the color at the handle, ringed in white
            let hx = left + width * value.clamp(0.0, 1.0);
            let here = match track {
                Track::Hue => Hsl {
                    h: value,
                    s: 1.0,
                    l: 0.5,
                },
                Track::Saturation => Hsl { s: value, ..hsl },
                Track::Lightness => Hsl { l: value, ..hsl },
            };
            let circle = |r: f32, c: Rgba| {
                fill(
                    Bounds::new(
                        point(hx - px(r), cy - px(r)),
                        size(px(2.0 * r), px(2.0 * r)),
                    ),
                    c,
                )
                .corner_radii(px(r))
            };
            window.paint_quad(circle(handle_r + 1.0, theme::black(0.35)));
            window.paint_quad(circle(handle_r, pal(cx).pure_white));
            window.paint_quad(circle(handle_r - 2.5, rgba_of(here.bytes())));
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);

            let value_at = move |x: Pixels| ((x - left) / width).clamp(0.0, 1.0);
            {
                let (state, on_change, hitbox) = (state.clone(), on_change.clone(), hitbox.clone());
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        cx.stop_propagation();
                        state.update(cx, |s, _| s.dragging = true);
                        on_change(value_at(e.position.x), window, cx);
                    }
                });
            }
            {
                let (state, on_change) = (state.clone(), on_change.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && state.read(cx).dragging {
                        if e.dragging() {
                            on_change(value_at(e.position.x), window, cx);
                        } else {
                            state.update(cx, |s, _| s.dragging = false);
                        }
                    }
                });
            }
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && state.read(cx).dragging {
                    state.update(cx, |s, _| s.dragging = false);
                }
            });
        },
    )
    .w_full()
    .h(strip_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn hex_codes_read_in_short_and_long_forms() {
        assert_eq!(parse_hex("#FF8A4C"), Some([0xFF, 0x8A, 0x4C]));
        assert_eq!(parse_hex(" ff8a4c "), Some([0xFF, 0x8A, 0x4C]));
        assert_eq!(parse_hex("#f80"), Some([0xFF, 0x88, 0x00]));
        for bad in ["", "#12345", "#gggggg", "#1234567", "+-12ab"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
        assert_eq!(hex_text([0xFF, 0x8A, 0x4C]), "#FF8A4C");
    }

    #[test]
    fn colors_round_trip_through_hsl() {
        for c in [
            [255, 138, 76],
            [0, 0, 0],
            [255, 255, 255],
            [12, 200, 99],
            [128, 128, 128],
        ] {
            assert_eq!(Hsl::of(c).bytes(), c, "{c:?}");
        }
    }

    #[test]
    fn a_gray_keeps_the_hue_being_edited() {
        let orange = Hsl::of([255, 138, 76]);
        let gray = orange.following([128, 128, 128]);
        assert_eq!(gray.h, orange.h);
        // black keeps saturation too, so lightening it brings the color back
        let black = orange.following([0, 0, 0]);
        assert_eq!((black.h, black.s), (orange.h, orange.s));
        let back = Hsl {
            l: orange.l,
            ..black
        }
        .bytes();
        assert_eq!(back, [255, 138, 76]);
    }

    #[test]
    fn the_grid_holds_grays_then_four_rows_of_hues() {
        let g = grid_colors();
        assert_eq!(g.len(), GRID_COLS * 5);
        assert_eq!(g[0], [0, 0, 0]);
        assert_eq!(g[GRID_COLS - 1], [255, 255, 255]);
        assert!(g[GRID_COLS..]
            .iter()
            .all(|c| !(c[0] == c[1] && c[1] == c[2])));
    }
}
