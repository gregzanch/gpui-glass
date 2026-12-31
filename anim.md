# Raindrop morphs, richer view transitions, and a Morph Lab

**Goal:** parts merge and split like raindrops on glass, every aspect is tunable, and a sandbox lets you find the values to ship.

## What limits it today
- One clock drives everything, so shapes blend evenly. Real drops wait, snap together on contact, then wobble.
- The only controls are `seconds` and `stretch`. A split is a merge played backwards.
- Only neighbors in list order can join, and boxes are clipped to straight edges, which prevents a round neck.
- `src/transition/mod.rs` rebuilds the matching every frame, and `fluid.rs` allocates a new grid for every outline.
- gpui offers no custom shaders or blur, so outlines stay on the CPU, drawn as paths. Real refraction is out of scope.

## 1. Raindrop motion (`src/transition/drops.rs`, new)
- **Merge:** drift closer, touch, a neck snaps open fast, the body rounds up, then a damped wobble settles into the final shape.
- **Split:** bulge, stretch, thin to a neck, pinch off, then each half recoils. An optional small bead is left behind and absorbed.
- Shapes join at a short distance but let go at a longer one, as water does. Area is roughly conserved, so drops don't swell or vanish.
- Any nearby shapes in a group can join, whatever their order. Both ends land exactly on the real controls.
- It stays a formula of progress, not a live simulation: repeatable, scrubbable, testable, and the same at any frame rate.

## 2. Controls (`MorphStyle`, public)
- **Timing:** duration, easing, stagger, content fade window.
- **Drop:** join distance, break distance, neck width, neck speed, roundness, area conservation, bead size.
- **Settle:** wobble amount, frequency, damping. **Path:** arc. **Look:** optional rim highlight.
- Presets: `classic()` (today's look), `rain()`, `syrup()`, `snappy()`. Set one for a whole transition, or for one pair with `morph_with`.
- `seconds` and `stretch` keep working. All additions, so this fits a 2.1 release.

## 3. View transitions
- Parts with no partner can fade, slide, scale, or bud off a neighboring part, with stagger.
- `.progress(t)` lets an app drive a transition by hand, for scrubbing or gestures.
- Turning back midway stays smooth. Switching to a third view continues from the shapes on screen instead of jumping.
- Reduced motion still switches instantly. `Panels::morphs` gets all of this too.

## 4. Speed
- Keep the matching between frames until a measurement changes, reuse grid buffers, and skip retracing when nothing moved.
- Use a coarser grid with points snapped to the true curve: fewer samples, smoother edges.
- Target: at or below today's cost for `classic`, and under 1 ms a frame for the busiest Lab scene. The log's 0.2 ms mean and 0.5 ms worst came from another machine, so I'll record a baseline here first.

## 5. Morph Lab (`examples/morph_lab.rs`)
- **Scenes:** 2→1, 3→1, 1→2, 1→3, 2→3, button→card, icon→panel, slider→two sliders, mixed controls, and plain draggable drops.
- **Playback:** play, reverse, loop, scrub, slow motion. **Tuning:** a slider for every parameter, presets, reset, A/B compare.
- **Output:** copy the settings as Rust code, and keep them between runs. **Debug:** outline points, necks, ms per frame.

## 6. Order and checks
- Baseline → motion and style → speed → view transitions → Lab → docs. I'd commit each step on a `morph-lab` branch.
- Tests: exact end shapes, no jumps between frames, area limits, one join and one break, reversal, extreme values, old API unchanged.
- I'd run the Lab and inspect frames of every scene, then update the guide, screenshots, `API.md`, `CHANGELOG.md` and `changes.md`. The FigCraft library changes only if a control looks different at rest.

## Needed from you
- **System packages:** this crate can't build here yet, and sudo needs your password: `sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libfreetype-dev xvfb`
- **Default look:** I suggest keeping `classic` as the default until you've picked values in the Lab, then switching. Or should `rain` be the default from the start?
