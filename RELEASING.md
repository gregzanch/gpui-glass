# Releasing gpui-glass

The version lives in one place, the `version` line of `Cargo.toml`. A release is that line changing on `main`: the Release workflow then tags the commit `vX.Y.Z` and makes the GitHub release, with the version's part of `CHANGELOG.md` as its notes, and publishes the crate to crates.io from that tag. Nobody pushes a tag or runs `cargo publish` by hand, except for the very first version (below).

## Branches

Work lands on `staging`, by a pull request, without waiting for CI. CI runs on every push to `staging`, and `staging` goes into `main` only once it has passed there. CI runs on Linux alone, so the tests are run on a Mac by hand before a release (below).

## While you work

- A change that an app can notice gets a line under `## [Unreleased]` in `CHANGELOG.md`, under `Added`, `Changed`, `Deprecated`, `Removed` or `Fixed`, in the pull request that makes it. Say what an app's author sees, in a line or two; `changes.md` keeps the longer notes.
- The version in `Cargo.toml` stays as it is. It changes when a release is cut, not with every piece of work.

## Picking the number

gpui-glass follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html) the way Cargo reads it.

| What the release holds | Before 1.0 | From 1.0 |
| --- | --- | --- |
| A change that can break an app: a public name removed or renamed, a signature changed, a saved line that no longer reads | `minor` (0.2.3 to 0.3.0) | `major` |
| New things, and nothing an app has to change for | `patch` (0.2.3 to 0.2.4) | `minor` |
| Fixes only | `patch` | `patch` |

Before 1.0 Cargo treats 0.2 and 0.3 as incompatible and 0.2.3 and 0.2.4 as compatible, which is why the middle number carries the breaking changes there.

## Cutting a release

1. On an up-to-date `staging`, with everything for the release merged:

   ```bash
   scripts/release.sh notes unreleased   # what the release will say
   scripts/release.sh prepare minor      # or patch, major, or a number like 0.3.0
   ```

   `prepare` sets the version in `Cargo.toml` and `Cargo.lock`, turns `Unreleased` into the version with today's date, and updates the links at the bottom of the changelog. It commits, tags and pushes nothing, and refuses if there is nothing unreleased or the number does not go up.

2. Read `git diff`, then commit it as `Release X.Y.Z`. On a Mac, run what CI does not:

   ```bash
   cargo test --features test-support
   cargo check --all-targets --features driver
   scripts/test-release.sh
   ```

3. Push it to `staging`, and once CI has passed on it, get that same commit onto `main`, by a push that only moves `main` forward (`git push origin origin/staging:main`). The Release workflow does the rest; the release appears under the repository's Releases and the version on crates.io.

A version on crates.io is there for good: it can be yanked, not replaced. The workflow does not wait for CI, so CI has to be green on the commit itself before it goes to `main`.

If the workflow fails after the commit is on `main`, fix what it reports and run the failed job again from the Actions page. It does not release or publish a version twice.

## crates.io

`gpui-glass` X.Y.Z on crates.io is the tag `vX.Y.Z`: the workflow checks the tag out and publishes that, and cargo writes the commit into the crate (`.cargo_vcs_info.json`). `main` is ahead of crates.io between releases. `exclude` in `Cargo.toml` keeps out what only this repository needs.

The workflow signs in by [trusted publishing](https://crates.io/docs/trusted-publishing), so no token is stored. That can only be set up for a crate that exists, so the first version goes up by hand, and until then the workflow leaves crates.io alone:

```bash
git fetch --tags && git checkout vX.Y.Z
cargo login                  # a token from crates.io with the publish-new scope
cargo publish --locked       # never --allow-dirty
cargo logout && git checkout main
```

Then, in the crate's settings on crates.io, add a GitHub trusted publisher: owner `gregzanch`, repository `gpui-glass`, workflow `release.yml`, no environment. The token can be revoked.

## Checking

```bash
scripts/release.sh check     # Cargo.toml, Cargo.lock and CHANGELOG.md agree
scripts/release.sh crate     # is this version on crates.io?
scripts/test-release.sh      # the script's own tests, on a throwaway copy
```

The Release workflow runs both on Linux for every pull request that touches the version files or the scripts. The scripts need bash, awk and git; on Windows, Git Bash has them.

## Not set up

- Pre-release versions such as `0.3.0-rc.1`. The scripts take three numbers only.
