//! Styled text, code and math: words in bold, italic, struck out and
//! highlighted in a paragraph and in the labels of controls, snippets in
//! a few languages, and formulas in a line and on their own.
//!
//! ```text
//! cargo run --example text
//! ```
//!
//! Try it:
//!
//! - type markup into the box at the bottom left; `$..$` is math
//! - choose another language over the code, or a tall one to scroll
//! - select code with the pointer, or press its copy button
//! - make the window narrower: words and formulas wrap together
//!
//! `GLASS_TEXT_LANGUAGE=<name>` starts with that language's snippet.

mod common;

use gpui_glass::controls::checkbox_row;
use gpui_glass::feedback::{badge, Tone};
use gpui_glass::prelude::*;

/// One snippet for each language the example offers.
const SNIPPETS: [(&str, &str, &str); 6] = [
    (
        "Rust",
        "wave.rs",
        r#"/// One step of the wave equation.
pub fn step(now: &[f64], before: &mut [f64], c: f64) {
    let r2 = (c * DT / DX).powi(2);
    for i in 1..now.len() - 1 {
        let bend = now[i - 1] - 2.0 * now[i] + now[i + 1];
        before[i] = 2.0 * now[i] - before[i] + r2 * bend;
    }
    println!("done: {} cells\n", now.len());
}
"#,
    ),
    (
        "Python",
        "spectrum.py",
        r#"import numpy as np

@cache
def spectrum(x: np.ndarray, rate: float = 48_000.0):
    """Magnitude in dB, and its frequencies."""
    window = np.hanning(len(x))  # tame the leakage
    mag = np.abs(np.fft.rfft(x * window))
    return 20 * np.log10(mag + 1e-12), f"{rate / 2} Hz"
"#,
    ),
    (
        "TypeScript",
        "player.ts",
        r#"interface Clip { id: number; title?: string }

export async function load(id: number): Promise<Clip> {
  const reply = await fetch(`/clips/${id}`);
  if (!reply.ok) throw new Error("no such clip");
  return (await reply.json()) as Clip; // trusted
}
"#,
    ),
    (
        "C++",
        "biquad.cpp",
        r#"#include <vector>

template <typename T>
struct Biquad {
    T b0{1}, b1{0}, b2{0}, a1{0}, a2{0};
    T operator()(T x) noexcept {
        const T y = b0 * x + z1;  // direct form II
        z1 = b1 * x - a1 * y + z2;
        return y;
    }
private:
    T z1 = 0, z2 = 0;
};
"#,
    ),
    (
        "TOML",
        "Cargo.toml",
        r#"[package]
name = "wave"      # what cargo calls it
version = "0.1.0"
edition = "2021"

[dependencies]
gpui-glass = { version = "0.2", default-features = false }
"#,
    ),
    (
        "Bash",
        "render.sh",
        r#"#!/usr/bin/env bash
set -euo pipefail

for take in takes/*.wav; do
  out="${take%.wav}.png"
  [ -f "$out" ] || wave --in "$take" --out "$out" | tee -a log
done
"#,
    ),
];

const NOTES: &str = "The peak sits at *f* = $\\frac{1}{2\\pi\\sqrt{LC}}$, which is \
==within 0.3 dB== of the **measured** value. The first run was ~~4.1 kHz~~ 3.9 kHz; \
see `response.csv` for the rest.";

const DISPLAY: &str = "A damped wave obeys $$\\frac{\\partial^2 u}{\\partial t^2} \
+ 2\\gamma\\frac{\\partial u}{\\partial t} = c^2 \\nabla^2 u$$ where $\\gamma \\geq 0$ \
is the ++loss++ and $c = \\sqrt{T/\\mu}$ the ***speed***.";

const FORMULAS: [&str; 5] = [
    r"\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}",
    r"\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}",
    r"A = \begin{pmatrix} \cos\theta & -\sin\theta \\ \sin\theta & \cos\theta \end{pmatrix}",
    r"|x| = \begin{cases} x & \text{if } x \geq 0 \\ -x & \text{otherwise} \end{cases}",
    r"\mathcal{F}\{f\}(\xi) = \lim_{T \to \infty} \int_{-T}^{T} f(t)\, e^{-2\pi i \xi t}\, dt",
];

struct TextExample {
    shot: common::Shot,
    language: usize,
    typed: String,
    gain: f64,
    normalize: bool,
}

/// A paragraph in the example's size and color.
fn paragraph(text: RichText, cx: &App) -> Div {
    div()
        .text_size(pt(14.0, cx))
        .line_height(pt(23.0, cx))
        .text_color(pal(cx).ink_2)
        .child(text)
}

fn column(cx: &App) -> Div {
    div().flex().flex_col().gap(sizes(cx).space_xl)
}

impl TextExample {
    fn words(&self, cx: &mut Context<Self>) -> Div {
        column(cx)
            .child(paragraph(RichText::markup(NOTES), cx))
            .child(paragraph(RichText::markup(DISPLAY), cx))
            .child(
                div()
                    .flex()
                    .gap(sizes(cx).space_s)
                    .child(badge(
                        RichText::new().bold("3").text(" new"),
                        Tone::Accent,
                        cx,
                    ))
                    .child(badge("stale".strike(), Tone::Warn, cx))
                    .child(badge(RichText::markup("$\\Delta t$ ok"), Tone::Good, cx)),
            )
            .child(
                SliderRow::new(
                    "gain",
                    RichText::markup("Gain $g_0$"),
                    self.gain,
                    SliderSpec::new(0.0, 1.0, |v| format!("{v:.2}")),
                )
                .on_change(cx.bind_value(|view, v| view.gain = v)),
            )
            .child(checkbox_row(
                "normalize",
                RichText::markup("Normalize to **0 dB** (*slow*)"),
                self.normalize,
                cx.bind(|view, on| view.normalize = on),
                cx,
            ))
            .child(widgets::text_row(
                "typed",
                RichText::markup("Try it: `**bold**`, `$x^2$`"),
                &self.typed,
                cx.bind(|view, typed| view.typed = typed),
            ))
            .child(paragraph(RichText::markup(&self.typed), cx))
    }

    fn code(&self, cx: &mut Context<Self>) -> Div {
        let (language, title, code) = SNIPPETS[self.language];
        let names: Vec<(usize, &str)> = SNIPPETS
            .iter()
            .enumerate()
            .map(|(i, (name, ..))| (i, *name))
            .collect();
        column(cx)
            .child(
                Segmented::new("language", self.language, &names)
                    .on_change(cx.bind(|view, language| view.language = language)),
            )
            .child(
                CodeBlock::new("snippet", code)
                    .language(language)
                    .title(title)
                    .line_numbers()
                    .highlight_lines(5..=6),
            )
            .child(widgets::caption(
                RichText::markup("Without a title or numbers, and no taller than *60 points*:"),
                cx,
            ))
            .child(
                CodeBlock::new(
                    "short",
                    "{\n  \"gain\": 0.5,\n  \"muted\": false,\n  \"take\": null\n}",
                )
                .language("json")
                .max_height(60.0),
            )
            .child(CodeBlock::new("bare", "$ cargo add gpui-glass").bare())
    }

    fn formulas(&self, cx: &App) -> Div {
        column(cx)
            .text_size(pt(15.0, cx))
            .children(FORMULAS.map(Math::display))
            .child(widgets::hairline(cx))
            .child(widgets::caption(
                "What does not parse is shown as written:",
                cx,
            ))
            .child(
                div()
                    .text_size(pt(13.0, cx))
                    .child(Math::inline(r"\frac{1}{2")),
            )
    }
}

impl Render for TextExample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.shot.frame(window, cx);
        app::root(cx).child(
            Layout::row("text")
                .child(
                    Section::new("words")
                        .title(RichText::markup("**Styled** *text*"))
                        .size(360.0)
                        .content(self.words(cx)),
                )
                .child(Section::new("code").title("Code").content(self.code(cx)))
                .child(
                    Section::new("math")
                        .title("Math")
                        .size(360.0)
                        .content(self.formulas(cx)),
                ),
        )
    }
}

fn main() {
    let language = std::env::var("GLASS_TEXT_LANGUAGE")
        .ok()
        .and_then(|name| {
            SNIPPETS
                .iter()
                .position(|(known, ..)| known.eq_ignore_ascii_case(&name))
        })
        .unwrap_or(0);
    common::run(
        "Text, code and math",
        [1240.0, 760.0],
        Assets::new(),
        |_| {},
        move |_, _| TextExample {
            shot: common::Shot::default(),
            language,
            typed: "Now **you**: $e^{i\\pi} + 1 = 0$".into(),
            gain: 0.5,
            normalize: true,
        },
    );
}
