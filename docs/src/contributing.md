# Contributing

## Build and try

```bash
git clone https://github.com/gregzanch/gpui-glass
cd gpui-glass
cargo run --example workspace
```

`rust-toolchain.toml` installs the right Rust, with rustfmt and clippy.

## Checks

CI runs these for every pull request and every push to `staging` or `main`, on Linux. The tests are run on macOS by hand before a release:

```bash
cargo fmt --all --check
cargo clippy --all-targets --features test-support -- -D warnings
cargo test --features test-support
cargo check --all-targets
cargo clippy --all-targets --no-default-features --features test-support -- -D warnings
cargo check --all-targets --features driver
cargo clippy -p morph-lab --all-targets --features test-support -- -D warnings
cargo test -p morph-lab --features test-support
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
```

`cargo test` alone runs the tests that need no window.

## Where things go

- Work lands on `staging`. It goes into `main` once CI has passed there.
- A change an app can notice gets a line under "Unreleased" in `CHANGELOG.md`.
- A change to how something looks is also made in the [design library](design-library.md).
- A new widget, or a setter or doc comment that changes, is also in the [widget catalog](catalog.md#keeping-it-up-to-date): write the file again.
- A change to what something does, or a new part, is described in this guide.

`AGENTS.md` has the full conventions, for people and for coding agents. `RELEASING.md` has how a release is cut.

## This guide

The guide is an [mdBook](https://rust-lang.github.io/mdBook/) in `docs/`. Each page is a Markdown file in `docs/src`, listed in `SUMMARY.md`.

```bash
cargo install mdbook --version 0.5.4 --locked
mdbook serve docs --open
```

**Samples are compiled.** `cargo test --doc` builds every `rust` block in the guide, and runs those not marked `no_run`. Lines that start with `# ` are part of the sample but hidden on the page. A new page is added to the list at the end of `src/lib.rs`, and `tests/guide.rs` fails if one is missing there or in `SUMMARY.md`, or if a link leads nowhere.

**Screenshots come from the examples.** To take one again:

```bash
GLASS_SCREENSHOT=shot.png cargo run --features test-support --example plots
cwebp -q 82 -resize 1600 0 shot.png -o docs/src/images/plots.webp
```

The site is built and published from `main` by `.github/workflows/docs.yml`.
