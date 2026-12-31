//! The numbers of the Morph Lab: what each slider sets, the presets that
//! come with the bench and the ones saved to files, and a random throw.

use std::io;
use std::path::{Path, PathBuf};

use gpui_glass::help::Help;
use gpui_glass::transition::{MorphAlone, MorphEase, MorphStyle, MorphText};

/// How a number is written on its slider.
#[derive(Clone, Copy)]
pub enum As {
    Seconds,
    Points,
    Degrees,
    /// A share of the time, or an amount from none to all.
    Share,
    Plain,
}

impl As {
    pub fn text(self, v: f64) -> String {
        match self {
            As::Seconds => format!("{v:.2} s"),
            As::Points => format!("{v:.1} pt"),
            As::Degrees => format!("{v:.0}\u{b0}"),
            As::Share => format!("{:.0}%", v * 100.0),
            As::Plain => format!("{v:.1}"),
        }
    }
}

/// One number of a style and its slider.
pub struct Knob {
    /// The field's name, in the code and in the saved line.
    pub name: &'static str,
    /// The slider's label, and what it says when the pointer rests on it.
    pub help: Help,
    pub range: [f64; 2],
    /// The part of the range a random style is drawn from: the far ends
    /// rarely look like anything.
    likely: [f64; 2],
    pub shown: As,
    pub field: fn(&mut MorphStyle) -> &mut f32,
}

impl Knob {
    pub fn read(&self, style: &MorphStyle) -> f32 {
        *(self.field)(&mut { *style })
    }

    /// Set the number, held to the slider's range.
    fn write(&self, style: &mut MorphStyle, v: f32) {
        let [lo, hi] = self.range.map(|v| v as f32);
        *(self.field)(style) = v.clamp(lo, hi);
    }
}

/// The help of a number of a style, which the guide has a table of.
pub const fn help(label: &'static str, text: &'static str) -> Help {
    Help {
        label,
        text,
        page: "view-transitions.html#the-numbers",
    }
}

macro_rules! knobs {
    ($($name:ident $label:literal $lo:literal $hi:literal ($from:literal $to:literal) $shown:ident $text:literal)*) => {
        &[$(Knob {
            name: stringify!($name),
            help: help($label, $text),
            range: [$lo, $hi],
            likely: [$from, $to],
            shown: As::$shown,
            field: |s| &mut s.$name,
        }),*]
    };
}

pub const TIMING: &[Knob] = knobs! {
    seconds "Duration" 0.1 4.0 (0.3 1.6) Seconds
        "How long the whole change takes. The times below are shares of it. Every example shows it."
    meet "Drops meet at" 0.05 0.9 (0.25 0.6) Share
        "When drops that merge touch and snap together. Earlier leaves more time to run into one shape. Best seen in: Three into one, Burst."
    pinch "A drop parts at" 0.05 0.9 (0.25 0.7) Share
        "When a drop that splits comes apart. Later stretches it for longer first. Best seen in: One into two, Burst."
    settle "Time to settle" 0.0 0.9 (0.15 0.65) Share
        "How much of the time is left for the wobble, after a drop came apart or a part arrived. Best seen in: Circles to rows, Slider to two."
    stagger "Stagger" 0.0 0.8 (0.0 0.4) Share
        "How far apart in time the drops of a group arrive or leave. At 0% they go together. Best seen in: Burst, One into three."
    lag "Back trails front" 0.0 0.7 (0.0 0.45) Share
        "How far the back of a part trails its front, which stretches it along its way. Best seen in: Circles to rows, Two into three."
    arc "Arc" -120.0 120.0 (-50.0 50.0) Points
        "How far a part swings out of the straight line on its way. Below 0 it swings to the other side. Best seen in: Burst, Circles to rows."
    fade "Content gone at" 0.05 1.0 (0.3 0.7) Share
        "When what the old parts hold has faded. What the new ones hold comes up as long before the end. Best seen in: Mixed controls, Rows with no partner."
};
pub const DROP: &[Knob] = knobs! {
    join "Reach to join" 0.0 40.0 (2.0 20.0) Points
        "The gap across which two drops reach for each other. A neck forms over it once Neck is more than twice as much. Best seen in: Burst, Drag the drops."
    release "Reach to let go" 0.0 60.0 (6.0 40.0) Points
        "The gap at which a drop that splits lets go. With water it is more than the reach to join. Best seen in: Burst, One into three."
    neck "Neck" 0.0 120.0 (16.0 90.0) Points
        "How thick the bridge between two drops is: the distance over which their outlines blend. Best seen in: Burst, Slider to two."
    snap "Neck opens in" 0.005 0.6 (0.02 0.4) Share
        "How long a neck takes to open, and what is left of one to draw back. Low is a snap, high is a slow ooze. Best seen in: Burst, Speed dial."
    roundness "Roundness" 0.0 1.0 (0.0 1.0) Share
        "How round a part is drawn up on its way. 0% keeps its shape, 100% makes it a ball. Best seen in: Circles to rows, Three into one."
    volume "Keep the area" 0.0 1.0 (0.6 1.0) Share
        "How well drops keep their area as they run together. With less, the shape shrinks or swells in between. Best seen in: Burst, Speed dial."
    bead "Bead left behind" 0.0 20.0 (0.0 12.0) Points
        "The size of the small drop left behind when a neck breaks. 0 leaves none. Best seen in: Burst, Speed dial."
};
pub const SETTLE: &[Knob] = knobs! {
    wobble "Wobble" 0.0 20.0 (0.0 11.0) Points
        "How far the edge of a drop swings after it merged, split or arrived. Best seen in: Burst, Speed dial."
    bounces "Bounces" 0.0 6.0 (0.5 4.0) Plain
        "How many times the edge swings. Shows only with some Wobble. Best seen in: Burst, Speed dial."
    damping "Damping" 0.0 12.0 (1.5 6.0) Plain
        "How fast the swinging dies down. At 0 it keeps its strength until it has to land. Best seen in: Burst, Speed dial."
};
pub const LIGHT: &[Knob] = knobs! {
    shine "Rim light" 0.0 1.0 (0.0 0.9) Share
        "How bright the light on the rim of a moving shape is. It is gone at both ends of the change. Best seen in: Circles to rows, Two into three."
    light "Light from" -180.0 180.0 (-70.0 70.0) Degrees
        "Where the light comes from, clockwise from straight above. The rim, the glint, the shade and the shadow follow it. Best seen in: Drag the drops, Button to card."
    rim "Rim width" 0.25 8.0 (0.75 3.0) Points
        "How wide the light on the rim is. Best seen in: Drag the drops, Button to card."
    rim_reach "Rim reaches" 0.05 1.0 (0.3 1.0) Share
        "How far across the shape the light on the rim goes before it is gone. Best seen in: Drag the drops, Button to card."
    glint "Glint" 0.0 1.0 (0.0 0.7) Share
        "A bright crescent just inside the rim, on the side of the light. Best seen in: Drag the drops, Button to card."
    backlight "Light on the far side" 0.0 1.0 (0.0 0.6) Share
        "The light that comes out opposite, as it does from a drop of water. Best seen in: Drag the drops, Button to card."
    shade "Shade inside" 0.0 1.0 (0.0 0.5) Share
        "How dark the inside gets on the side away from the light. It gives the shape a body. Best seen in: Drag the drops, Button to card."
    shadow "Shadow" 0.0 1.0 (0.0 0.7) Share
        "How dark the shadow is that a moving shape casts. Best seen in: Drag the drops, Button to card."
    shadow_far "Shadow falls" 0.0 40.0 (2.0 16.0) Points
        "How far from the shape the shadow falls, away from the light. Best seen in: Drag the drops, Button to card."
    shadow_soft "Shadow softness" 0.0 40.0 (8.0 30.0) Points
        "How wide the soft edge of the shadow is. Best seen in: Drag the drops, Button to card."
};
pub const WORDS: &[Knob] = knobs! {
    squeeze "Keep to the shape" 0.0 1.0 (0.5 1.0) Share
        "How well a block of text is pressed together and drawn out with the shape it is in. Best seen in: Paragraph to paragraph, Button to article."
    refraction "Refraction" -20.0 20.0 (-10.0 14.0) Points
        "How strongly the curved edge bends the text behind it. Above 0 the middle is magnified, below 0 it is made smaller. Best seen in: Paragraph to paragraph, Button to article."
    lens "Curved for" 4.0 120.0 (20.0 90.0) Points
        "How far in from its edge the drop is curved. Past half the shape all of it is a lens. Best seen in: Paragraph to paragraph, Button to article."
    ripple "Ripple" 0.0 16.0 (0.0 7.0) Points
        "How far the ring of waves that runs across the text moves it. Best seen in: Paragraph to paragraph, Button to article."
    ripple_length "Wave length" 8.0 200.0 (28.0 110.0) Points
        "How long the waves of that ring are. Short ones bend single letters, long ones whole lines. Best seen in: Paragraph to paragraph, Button to article."
    dispersion "Colors come apart" 0.0 1.0 (0.0 0.7) Share
        "How far bent text comes apart into red and blue, as light does in water. Best seen in: Paragraph to paragraph, Button to article."
};

pub const EASE_HELP: Help = help(
    "Speed on the way",
    "How parts speed up and slow down. Linear keeps one speed, Gentle starts and stops \
     softly, Quick starts at once and slows into place. Best seen in: Circles to rows, Slider \
     to two.",
);
pub const ALONE_HELP: Help = help(
    "Parts with no partner",
    "What a named part does that turns into nothing: fade where it is, slide, scale from \
     its middle, or bud off the nearest part that is changing. Best seen in: Icon to panel, \
     Pill to notice, Rows with no partner.",
);
pub const TEXT_HELP: Help = help(
    "Words",
    "What a block of text does on its way: fade, drift as whole letters, bend like something \
     seen through the drop, or bend and change where a wave runs across it. \
     Best seen in: Paragraph to paragraph, Button to article.",
);
pub const DROPS_HELP: Help = help(
    "Move as drops",
    "Shapes move as drops of water do. Off, they blend evenly, and only Duration, Neck, \
     Content gone at, light, words and what parts with no partner do count. Best seen in: \
     Burst, Circles to rows.",
);

fn all_knobs() -> impl Iterator<Item = &'static Knob> {
    TIMING
        .iter()
        .chain(DROP)
        .chain(SETTLE)
        .chain(LIGHT)
        .chain(WORDS)
}

pub const EASES: [(MorphEase, &str); 3] = [
    (MorphEase::Linear, "Linear"),
    (MorphEase::Gentle, "Gentle"),
    (MorphEase::Quick, "Quick"),
];
pub const ALONES: [(MorphAlone, &str); 4] = [
    (MorphAlone::Fade, "Fade"),
    (MorphAlone::Slide, "Slide"),
    (MorphAlone::Scale, "Scale"),
    (MorphAlone::Bud, "Bud"),
];
pub const TEXTS: [(MorphText, &str); 4] = [
    (MorphText::Fade, "Fade"),
    (MorphText::Drift, "Drift"),
    (MorphText::Lens, "Lens"),
    (MorphText::Wave, "Wave"),
];

/// The styles the crate has a function for, which copied code starts from.
const CRATE: [&str; 4] = ["classic", "rain", "syrup", "snappy"];

fn crate_style(root: usize) -> MorphStyle {
    match root {
        0 => MorphStyle::classic(),
        2 => MorphStyle::syrup(),
        3 => MorphStyle::snappy(),
        _ => MorphStyle::rain(),
    }
}

/// The presets that come with the bench: a name, and the style as a saved
/// line has it.
const BUILT_IN: [(&str, &str); 31] = [
    ("classic", "classic"),
    ("rain", "rain"),
    ("syrup", "syrup"),
    ("snappy", "snappy"),
    // heavy and bright: snaps together, then rings
    (
        "mercury",
        "rain seconds=0.75 meet=0.4 pinch=0.5 settle=0.55 join=8 release=20 neck=48 \
         snap=0.04 roundness=0.85 bead=9 wobble=8 bounces=3 damping=2.2 shine=0.9",
    ),
    // thicker than syrup, and in no hurry
    (
        "honey",
        "syrup seconds=1.8 pinch=0.75 stagger=0.25 lag=0.35 release=40 neck=96 snap=0.45 \
         roundness=0.6 wobble=0 shine=0.5",
    ),
    // keeps its shape and shakes for a long time
    (
        "jelly",
        "rain seconds=0.95 meet=0.3 pinch=0.32 settle=0.65 roundness=0.2 bead=0 \
         wobble=12 bounces=4 damping=1.6 shine=0.2",
    ),
    // balls that rise one after another
    (
        "bubbles",
        "rain seconds=1.1 stagger=0.45 arc=24 neck=24 roundness=1 bead=12 wobble=4 \
         shine=0.6 alone=Bud",
    ),
    // reaches far and jumps the gap
    (
        "magnet",
        "snappy seconds=0.55 meet=0.5 pinch=0.55 join=26 release=44 neck=72 snap=0.02 \
         wobble=3",
    ),
    // a long tail on a curved way
    (
        "comet",
        "rain seconds=0.9 ease=Quick stagger=0.3 lag=0.6 arc=70 roundness=0.9 bead=0 \
         wobble=3 alone=Slide",
    ),
    // slow blobs with thick necks
    (
        "lava",
        "syrup seconds=3 meet=0.45 stagger=0.4 lag=0.4 arc=-30 release=50 neck=110 \
         snap=0.5 roundness=0.95 wobble=3 alone=Bud",
    ),
    // hardly a drop at all
    (
        "crisp",
        "snappy seconds=0.28 settle=0.1 neck=16 roundness=0.1 wobble=0 alone=Fade",
    ),
    // the even blend, slower and stickier
    ("glide", "classic seconds=0.7 neck=60 alone=Slide"),
    // nothing swings: it arrives and that is that
    (
        "damped",
        "rain seconds=0.7 meet=0.44 settle=0.05 stagger=0.1 neck=40 snap=0.16 \
         roundness=0.35 bead=0 wobble=0 shine=0.15",
    ),
    // the same for a change that is made often
    (
        "damped-quick",
        "rain seconds=0.42 meet=0.42 settle=0 stagger=0 lag=0.1 neck=30 snap=0.18 \
         roundness=0.25 bead=0 wobble=0 shine=0 alone=Fade",
    ),
    // long and even, as if under water
    (
        "damped-slow",
        "syrup seconds=1.6 meet=0.46 pinch=0.52 settle=0 stagger=0.1 lag=0.25 \
         neck=70 snap=0.35 roundness=0.45 wobble=0 shine=0.2",
    ),
    // soft all through, with a wide neck and no light on it
    (
        "velvet",
        "rain seconds=0.9 meet=0.4 pinch=0.55 settle=0.1 stagger=0.2 neck=80 \
         snap=0.4 roundness=0.6 bead=0 wobble=0 shine=0",
    ),
    // a little too far, once, and back
    (
        "overshoot",
        "rain seconds=0.7 settle=0.4 stagger=0.08 roundness=0.4 bead=0 wobble=3 \
         bounces=1 damping=3.5",
    ),
    // the same with a brisk start
    (
        "overshoot-quick",
        "snappy seconds=0.45 meet=0.36 settle=0.45 roundness=0.3 wobble=3.5 \
         bounces=1 damping=3",
    ),
    // leans past its place and sinks back into it
    (
        "overshoot-soft",
        "rain seconds=1.1 meet=0.4 settle=0.5 neck=56 snap=0.25 roundness=0.5 \
         bead=0 wobble=4 bounces=0.5 damping=2",
    ),
    // a thread that breaks early
    (
        "neck-hair",
        "rain seconds=0.9 pinch=0.5 settle=0.3 join=2 release=6 neck=14 snap=0.05 \
         bead=3 wobble=2 bounces=1",
    ),
    // reaches far and holds on for long
    (
        "neck-long",
        "rain seconds=1.2 pinch=0.7 settle=0.25 join=10 release=60 neck=90 \
         snap=0.2 bead=7 wobble=2 bounces=1",
    ),
    // hardly narrows before it lets go
    (
        "neck-wide",
        "syrup seconds=1 pinch=0.55 settle=0.2 join=8 release=18 neck=116 \
         snap=0.35 roundness=0.35 wobble=1 shine=0.25",
    ),
    // one body until just before the end
    (
        "neck-late",
        "rain seconds=1 meet=0.6 pinch=0.78 settle=0.15 release=30 neck=60 \
         snap=0.12 bead=4 wobble=1.5 bounces=1",
    ),
    // joined almost at once, then one smooth growth
    (
        "neck-early",
        "rain seconds=0.8 meet=0.2 pinch=0.24 settle=0.2 stagger=0 join=14 \
         release=16 neck=64 snap=0.3 bead=0 wobble=0",
    ),
    // pulled out thin, then it gives
    (
        "taffy",
        "syrup seconds=1.4 meet=0.4 pinch=0.72 settle=0.3 lag=0.5 join=6 \
         release=58 neck=120 snap=0.15 roundness=0.25 bead=6 wobble=3 bounces=1 \
         damping=4",
    ),
    // a drop on a page of print: it magnifies, and has a light of its own
    (
        "lens",
        "rain seconds=1.1 roundness=0.35 bead=0 wobble=3 shine=0.6 light=-35 \
         glint=0.55 backlight=0.4 shade=0.25 shadow=0.45 shadow_far=8 \
         refraction=12 lens=90 ripple=2 ripple_length=70 dispersion=0.5",
    ),
    // the new words come up where a wave has been
    (
        "tide",
        "rain seconds=1.3 meet=0.34 settle=0.35 roundness=0.2 bead=0 wobble=2 \
         shine=0.4 light=-20 glint=0.25 text=Wave refraction=4 ripple=6 \
         ripple_length=60 dispersion=0.35",
    ),
    // morning light on something heavy and clear
    (
        "dew",
        "rain seconds=1 settle=0.5 roundness=0.7 wobble=4 shine=0.8 light=-50 rim=2 \
         rim_reach=0.4 glint=0.8 backlight=0.7 shade=0.35 shadow=0.6 shadow_far=12 \
         shadow_soft=24 refraction=9 lens=60 dispersion=0.7",
    ),
    // print in the wind: short waves and no colors
    (
        "shiver",
        "rain seconds=0.9 roundness=0.15 bead=0 wobble=2 shine=0.2 refraction=0 \
         ripple=3.5 ripple_length=26 dispersion=0",
    ),
    // letters afloat, for any font
    (
        "afloat",
        "syrup seconds=1.2 roundness=0.3 shine=0.3 glint=0.2 shadow=0.3 text=Drift \
         ripple=5 ripple_length=80",
    ),
];

/// The fields of `style` that differ from `plain`, as they are written in
/// Rust.
fn changes(style: &MorphStyle, plain: &MorphStyle) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&str, String)> = all_knobs()
        .filter(|knob| (knob.read(style) - knob.read(plain)).abs() > 5e-4)
        .map(|knob| (knob.name, number(knob.read(style))))
        .collect();
    if style.ease != plain.ease {
        out.push(("ease", format!("MorphEase::{:?}", style.ease)));
    }
    if style.alone != plain.alone {
        out.push(("alone", format!("MorphAlone::{:?}", style.alone)));
    }
    if style.text != plain.text {
        out.push(("text", format!("MorphText::{:?}", style.text)));
    }
    if style.drops != plain.drops {
        out.push(("drops", style.drops.to_string()));
    }
    out
}

fn number(v: f32) -> String {
    format!("{:?}", (v * 1000.0).round() / 1000.0)
}

/// Set the field `name` from text. What is not known is left as it is.
fn set(style: &mut MorphStyle, name: &str, value: &str) {
    let last = value.rsplit("::").next().unwrap_or(value);
    match name {
        "ease" => {
            let found = EASES.iter().find(|(_, n)| *n == last);
            style.ease = found.map_or(style.ease, |(e, _)| *e);
        }
        "alone" => {
            let found = ALONES.iter().find(|(_, n)| *n == last);
            style.alone = found.map_or(style.alone, |(a, _)| *a);
        }
        "text" => {
            let found = TEXTS.iter().find(|(_, n)| *n == last);
            style.text = found.map_or(style.text, |(t, _)| *t);
        }
        "drops" => style.drops = value.parse().unwrap_or(style.drops),
        _ => {
            let knob = all_knobs().find(|k| k.name == name);
            let value = value.parse::<f32>().ok().filter(|v| v.is_finite());
            if let (Some(knob), Some(v)) = (knob, value) {
                knob.write(style, v);
            }
        }
    }
}

/// A style and what it began as.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuned {
    /// The style of the crate that code and saved lines start from.
    root: usize,
    /// The name of the preset it was picked as.
    pub from: String,
    pub style: MorphStyle,
}

impl Tuned {
    /// The style as Rust code, which needs nothing but the crate.
    pub fn code(&self) -> String {
        let base = format!("MorphStyle::{}()", CRATE[self.root]);
        let fields: String = changes(&self.style, &crate_style(self.root))
            .iter()
            .map(|(name, value)| format!("    {name}: {value},\n"))
            .collect();
        if fields.is_empty() {
            base
        } else {
            format!("MorphStyle {{\n{fields}    ..{base}\n}}")
        }
    }

    /// The crate's style, what differs from it, and the preset it was
    /// picked as if that is another: `rain neck=42.0 from=mercury`.
    pub fn line(&self) -> String {
        let mut line = CRATE[self.root].to_string();
        for (name, value) in changes(&self.style, &crate_style(self.root)) {
            line += &format!(" {name}={value}");
        }
        if self.from != CRATE[self.root] {
            line += &format!(" from={}", self.from);
        }
        line
    }

    /// What [`line`](Self::line) wrote, or a preset's file: words apart by
    /// spaces or lines. A word it does not know is left out; `None` if it
    /// does not start with a style of the crate.
    pub fn from_line(line: &str) -> Option<Tuned> {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let root = CRATE.iter().position(|p| *p == name)?;
        let mut tuned = Tuned {
            root,
            from: name.to_string(),
            style: crate_style(root),
        };
        for (name, value) in words.filter_map(|w| w.split_once('=')) {
            match name {
                "from" => tuned.from = value.to_string(),
                _ => set(&mut tuned.style, name, value),
            }
        }
        Some(tuned)
    }

    /// What a preset's file holds: every number, a line each, so that it
    /// stays the same if a later version tunes the crate's styles.
    fn file_text(&self) -> String {
        let MorphStyle {
            ease,
            alone,
            text,
            drops,
            ..
        } = self.style;
        let numbers: String = all_knobs()
            .map(|knob| format!("{}={}\n", knob.name, number(knob.read(&self.style))))
            .collect();
        format!(
            "{}\n{numbers}ease={ease:?}\nalone={alone:?}\ntext={text:?}\ndrops={drops}\n",
            CRATE[self.root]
        )
    }

    /// The style that a preset's file holds, called what the file is.
    ///
    /// # Errors
    ///
    /// Why it could not be opened, in words to show.
    pub fn open(file: &Path) -> Result<Tuned, String> {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let size = std::fs::metadata(file).map(|m| m.len());
        let text = size
            .and_then(|size| match size > MOST_BYTES {
                true => Ok(String::new()),
                false => std::fs::read_to_string(file),
            })
            .map_err(|e| format!("Could not open {name}: {e}"))?;
        let tuned = Tuned::from_line(&text).ok_or_else(|| format!("{name} is not a preset."))?;
        Ok(Tuned {
            from: tidy_name(&name),
            ..tuned
        })
    }

    /// Write it to a preset's file.
    ///
    /// # Errors
    ///
    /// Why it could not be written, in words to show.
    pub fn export(&self, file: &Path) -> Result<(), String> {
        write_whole(file, &self.file_text())
            .map_err(|e| format!("Could not save {}: {e}", file.display()))
    }

    /// Throw every number again. `roll` gives a new one from 0 to 1 at
    /// each call. The preset stays the one it was, to go back to.
    pub fn randomize(&mut self, mut roll: impl FnMut() -> f32) {
        let hundredths = |v: f32| (v * 100.0).round() / 100.0;
        let style = &mut self.style;
        for knob in all_knobs() {
            let [lo, hi] = knob.likely.map(|v| v as f32);
            let v = lo + (hi - lo) * roll();
            knob.write(style, hundredths(v));
        }
        // a drop lets go further off than it joins, and its neck only
        // forms when it is more than twice as thick as that reach
        style.release = style.release.max(hundredths(style.join * 1.5));
        style.neck = style.neck.max(hundredths(style.join * 2.5));
        let pick = |n: usize, r: f32| ((r * n as f32) as usize).min(n - 1);
        style.ease = EASES[pick(EASES.len(), roll())].0;
        style.alone = ALONES[pick(ALONES.len(), roll())].0;
        style.text = TEXTS[pick(TEXTS.len(), roll())].0;
        // most of the numbers say nothing without it
        style.drops = true;
    }
}

/// A random number from 0 to 1.
pub fn roll() -> f32 {
    use std::hash::{BuildHasher, Hasher};
    // the standard library's one source of randomness: each state has
    // keys of its own
    let hash = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (hash >> 40) as f32 / (1u32 << 24) as f32
}

/// A file larger than this is not a preset.
const MOST_BYTES: u64 = 64 * 1024;

/// The most characters in a preset's name.
const NAME_LEN: usize = 40;

/// `typed` as the name of a preset and of its file: small letters and
/// digits, with a dash for whatever is between them. Empty if there are
/// none.
pub fn tidy_name(typed: &str) -> String {
    let small = typed.to_lowercase();
    let words: Vec<&str> = small
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let name: String = words.join("-").chars().take(NAME_LEN).collect();
    name.trim_end_matches('-').to_string()
}

/// Write a file so that it is there whole or not at all.
pub fn write_whole(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("tmp");
    std::fs::write(&beside, text)?;
    std::fs::rename(&beside, file)
}

/// The presets there are: those of the bench, then the saved ones by name.
pub struct Shelf {
    /// Where presets are saved, if there is a folder for settings.
    folder: Option<PathBuf>,
    presets: Vec<Tuned>,
}

impl Shelf {
    /// The bench's own presets and those in `folder`. Also gives the names
    /// of the files there that could not be read as one.
    pub fn open(folder: Option<PathBuf>) -> (Shelf, Vec<String>) {
        let built_in = BUILT_IN.iter().filter_map(|(name, line)| {
            let from = name.to_string();
            Some(Tuned {
                from,
                ..Tuned::from_line(line)?
            })
        });
        let mut shelf = Shelf {
            presets: built_in.collect(),
            folder,
        };
        let mut bad = Vec::new();
        // no folder yet is a shelf with nothing saved
        let files = shelf
            .folder
            .as_ref()
            .and_then(|f| std::fs::read_dir(f).ok());
        for file in files.into_iter().flatten().flatten().map(|e| e.path()) {
            if file.extension().is_none_or(|e| e != "txt") {
                continue;
            }
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            let read = std::fs::read_to_string(&file).ok();
            match read.and_then(|text| Tuned::from_line(&text)) {
                Some(tuned) if tidy_name(&name) == name && !is_built_in(&name) => {
                    shelf.put(Tuned {
                        from: name.into_owned(),
                        ..tuned
                    });
                }
                _ => bad.push(format!("{name}.txt")),
            }
        }
        bad.sort();
        (shelf, bad)
    }

    /// Where presets are saved.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Read the folder again: another window may have saved there.
    pub fn reload(&mut self) {
        *self = Shelf::open(self.folder.take()).0;
    }

    fn put(&mut self, preset: Tuned) {
        self.presets.retain(|p| p.from != preset.from);
        self.presets.push(preset);
        self.presets[BUILT_IN.len()..].sort_by(|a, b| a.from.cmp(&b.from));
    }

    pub fn names(&self) -> Vec<String> {
        self.presets.iter().map(|p| p.from.clone()).collect()
    }

    pub fn at(&self, i: usize) -> Option<&Tuned> {
        self.presets.get(i)
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.presets.iter().position(|p| p.from == name)
    }

    /// Whether `name` is a preset with a file.
    pub fn is_saved(&self, name: &str) -> bool {
        !is_built_in(name) && self.position(name).is_some()
    }

    /// The preset `tuned` was picked as, or the crate's style it is written
    /// from if that preset is gone.
    pub fn plain(&self, tuned: &Tuned) -> Tuned {
        let found = self.position(&tuned.from).and_then(|i| self.at(i));
        found.cloned().unwrap_or_else(|| Tuned {
            root: tuned.root,
            from: CRATE[tuned.root].to_string(),
            style: crate_style(tuned.root),
        })
    }

    /// How many fields of `tuned` differ from its preset.
    pub fn changed(&self, tuned: &Tuned) -> usize {
        changes(&tuned.style, &self.plain(tuned).style).len()
    }

    /// Save `tuned` as the preset `typed`, over the one of that name if
    /// there is one, and give it back as that preset.
    ///
    /// # Errors
    ///
    /// Why it was not saved, in words to show.
    pub fn save(&mut self, typed: &str, tuned: &Tuned) -> Result<Tuned, String> {
        let name = tidy_name(typed);
        if name.is_empty() {
            return Err("Type a name to save it under.".into());
        }
        if is_built_in(&name) {
            return Err(format!("{name} is built in. Pick another name."));
        }
        let Some(folder) = &self.folder else {
            return Err("There is no folder for settings to save it in.".into());
        };
        let file = folder.join(format!("{name}.txt"));
        tuned.export(&file)?;
        let preset = Tuned {
            from: name,
            ..tuned.clone()
        };
        self.put(preset.clone());
        Ok(preset)
    }
}

fn is_built_in(name: &str) -> bool {
    BUILT_IN.iter().any(|(n, _)| *n == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for one test, gone when the test is over.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Folder {
            let name = format!("gpui-glass-morph-lab-{}-{test}", std::process::id());
            Folder(std::env::temp_dir().join(name))
        }

        fn shelf(&self) -> (Shelf, Vec<String>) {
            Shelf::open(Some(self.0.join("presets")))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn preset(name: &str) -> Tuned {
        let (shelf, _) = Shelf::open(None);
        let i = shelf.position(name).expect("a preset of the bench");
        shelf.at(i).expect("it is there").clone()
    }

    #[test]
    fn every_word_of_a_built_in_preset_is_known_and_in_range() {
        for (name, line) in BUILT_IN {
            assert_eq!(tidy_name(name), name);
            let tuned = Tuned::from_line(line).expect(name);
            for (field, value) in line.split_whitespace().filter_map(|w| w.split_once('=')) {
                match all_knobs().find(|k| k.name == field) {
                    Some(knob) => {
                        let v: f32 = value.parse().expect(field);
                        assert_eq!(knob.read(&tuned.style), v, "{name}: {field}");
                    }
                    None if field == "ease" => {
                        assert_eq!(format!("{:?}", tuned.style.ease), value, "{name}");
                    }
                    None if field == "alone" => {
                        assert_eq!(format!("{:?}", tuned.style.alone), value, "{name}");
                    }
                    None if field == "text" => {
                        assert_eq!(format!("{:?}", tuned.style.text), value, "{name}");
                    }
                    None => panic!("{name}: no field {field}"),
                }
            }
        }
    }

    #[test]
    fn every_number_is_explained_under_a_name_of_its_own() {
        let mut labels: Vec<&str> = all_knobs().map(|k| k.help.label).collect();
        assert!(all_knobs().all(|k| k.help.text.ends_with('.')));
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), all_knobs().count());
    }

    #[test]
    fn the_examples_named_in_the_help_are_there() {
        let all = all_knobs()
            .map(|k| k.help)
            .chain([EASE_HELP, ALONE_HELP, DROPS_HELP, TEXT_HELP]);
        for help in all.filter(|h| h.label != "Duration") {
            let (_, names) = help.text.split_once("Best seen in: ").expect(help.label);
            for name in names.trim_end_matches('.').split(", ") {
                assert!(crate::scenes::is_tile(name), "{}: {name}", help.label);
            }
        }
    }

    #[test]
    fn built_in_presets_all_differ() {
        for (i, (a, _)) in BUILT_IN.iter().enumerate() {
            for (b, _) in &BUILT_IN[i + 1..] {
                assert_ne!(preset(a).style, preset(b).style, "{a} and {b}");
            }
        }
    }

    #[test]
    fn a_line_brings_back_the_style_and_its_preset() {
        let mut tuned = preset("mercury");
        tuned.style.neck = 42.5;
        assert_eq!(Tuned::from_line(&tuned.line()), Some(tuned));
        // as the Lab wrote it before there were more presets
        let old = Tuned::from_line("syrup seconds=0.357").expect("an old line");
        assert_eq!((old.from.as_str(), old.style.seconds), ("syrup", 0.357));
        assert_eq!(Tuned::from_line(""), None);
        assert_eq!(Tuned::from_line("tar neck=3"), None);
        let odd = Tuned::from_line("rain neck=NaN wobble=900 drops=maybe what=1 x");
        let odd = odd.expect("the rest is left out").style;
        assert_eq!((odd.neck, odd.wobble, odd.drops), (36.0, 20.0, true));
    }

    #[test]
    fn copied_code_needs_only_the_crate() {
        assert_eq!(preset("rain").code(), "MorphStyle::rain()");
        let code = preset("glide").code();
        assert_eq!(
            code,
            "MorphStyle {\n    seconds: 0.7,\n    neck: 60.0,\n    \
             alone: MorphAlone::Slide,\n    ..MorphStyle::classic()\n}"
        );
    }

    #[test]
    fn a_saved_preset_is_there_the_next_time() {
        let folder = Folder::new("saved");
        let (mut shelf, bad) = folder.shelf();
        assert!(bad.is_empty());
        let mut tuned = preset("honey");
        tuned.style.wobble = 3.25;
        tuned.style.drops = false;
        let saved = shelf.save("  My Best, #2 ", &tuned).expect("it is saved");
        assert_eq!(saved.from, "my-best-2");
        assert_eq!(shelf.changed(&saved), 0);

        let (again, bad) = folder.shelf();
        assert!(bad.is_empty());
        assert!(again.is_saved("my-best-2"));
        assert_eq!(again.plain(&saved), saved);
    }

    #[test]
    fn saving_under_a_name_again_replaces_it() {
        let folder = Folder::new("replaced");
        let (mut shelf, _) = folder.shelf();
        shelf.save("b", &preset("rain")).expect("saved");
        shelf.save("a", &preset("rain")).expect("saved");
        shelf.save("b", &preset("lava")).expect("saved again");
        assert_eq!(shelf.names()[BUILT_IN.len()..], ["a", "b"]);
        let (again, _) = folder.shelf();
        assert_eq!(again.names(), shelf.names());
        let b = again.position("b").and_then(|i| again.at(i)).expect("b");
        assert_eq!(b.style, preset("lava").style);
    }

    #[test]
    fn a_name_that_cannot_be_used_writes_nothing() {
        let folder = Folder::new("refused");
        let (mut shelf, _) = folder.shelf();
        for name in ["", " ../ ", "Rain", "mercury"] {
            assert!(shelf.save(name, &preset("rain")).is_err(), "{name:?}");
        }
        assert!(!folder.0.exists());
        assert_eq!(tidy_name("../../etc/passwd"), "etc-passwd");
        assert_eq!(tidy_name(&"x".repeat(300)).len(), NAME_LEN);
        assert!(Shelf::open(None).0.save("a", &preset("rain")).is_err());
    }

    #[test]
    fn files_that_are_no_presets_are_named_and_passed_over() {
        let folder = Folder::new("bad");
        let (mut shelf, _) = folder.shelf();
        shelf.save("good", &preset("rain")).expect("saved");
        let presets = folder.0.join("presets");
        for (file, text) in [
            ("broken.txt", "nothing here"),
            ("rain.txt", "syrup"),
            ("Two Words.txt", "rain"),
            ("notes.md", "rain"),
        ] {
            std::fs::write(presets.join(file), text).expect("written");
        }
        let (shelf, bad) = folder.shelf();
        assert_eq!(bad, ["Two Words.txt", "broken.txt", "rain.txt"]);
        assert_eq!(shelf.names()[BUILT_IN.len()..], ["good"]);
    }

    #[test]
    fn a_style_whose_preset_is_gone_falls_back_to_the_crates() {
        let (shelf, _) = Shelf::open(None);
        let tuned = Tuned::from_line("syrup neck=50 from=deleted").expect("a line");
        assert_eq!(shelf.plain(&tuned).from, "syrup");
        assert_eq!(shelf.changed(&tuned), 1);
    }

    #[test]
    fn random_styles_stay_in_range_and_keep_their_preset() {
        let mut ends = [0.0, 1.0].map(|r| {
            let mut tuned = preset("classic");
            tuned.randomize(|| r);
            tuned
        });
        let mut thrown = preset("glide");
        for _ in 0..500 {
            let before = thrown.style;
            thrown.randomize(roll);
            assert_ne!(thrown.style, before);
            assert_eq!(thrown.from, "glide");
            check(&thrown);
        }
        ends.iter_mut().for_each(|t| check(t));

        fn check(tuned: &Tuned) {
            let style = &tuned.style;
            for knob in all_knobs() {
                let v = f64::from(knob.read(style));
                let [lo, hi] = knob.range;
                assert!(v >= lo - 1e-6 && v <= hi + 1e-6, "{}: {v}", knob.name);
            }
            assert!(style.drops && style.release > style.join);
            assert!(style.neck > style.join * 2.0);
            assert_eq!(Tuned::from_line(&tuned.line()).as_ref(), Some(tuned));
        }
    }
}
