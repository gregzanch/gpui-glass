# Releasing gpui-glass

The version lives in one place, the `version` line of `Cargo.toml`. A release is that line changing on `main`: the Release workflow then tags the commit `vX.Y.Z` and makes the GitHub release, with the version's part of `CHANGELOG.md` as its notes. Nobody pushes a tag by hand.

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

1. On an up-to-date `main` (or a branch from it), with everything for the release merged:

   ```bash
   scripts/release.sh notes unreleased   # what the release will say
   scripts/release.sh prepare minor      # or patch, major, or a number like 0.3.0
   ```

   `prepare` sets the version in `Cargo.toml` and `Cargo.lock`, turns `Unreleased` into the version with today's date, and updates the links at the bottom of the changelog. It commits, tags and pushes nothing, and refuses if there is nothing unreleased or the number does not go up.

2. Read `git diff`, then commit it as `Release X.Y.Z`.

3. Get that commit onto `main`, by a pull request or a push. The Release workflow does the rest; the release appears under the repository's Releases.

If the workflow fails after the commit is on `main`, fix what it reports and run the failed job again from the Actions page. It does not release a version twice.

## Checking

```bash
scripts/release.sh check     # Cargo.toml, Cargo.lock and CHANGELOG.md agree
scripts/test-release.sh      # the script's own tests, on a throwaway copy
```

The Release workflow runs both on Linux and on macOS for every pull request that touches the version files or the scripts. The scripts need bash, awk and git; on Windows, Git Bash has them.

## Not set up

- Publishing to crates.io. Apps depend on the repository by tag (the README's "Versions" section).
- Pre-release versions such as `0.3.0-rc.1`. The scripts take three numbers only.
