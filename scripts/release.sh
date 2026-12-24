#!/usr/bin/env bash
# The version tooling for gpui-glass. RELEASING.md says how a release is cut.
#
#   scripts/release.sh version             the version in Cargo.toml
#   scripts/release.sh check               Cargo.toml, Cargo.lock and CHANGELOG.md agree
#   scripts/release.sh notes [VERSION]     a version's part of CHANGELOG.md
#                                          (the current one, or "unreleased")
#   scripts/release.sh prepare VERSION     write the files of a release; VERSION
#                                          is 1.2.3, or major, minor or patch
#   scripts/release.sh publish [--since REV]
#                                          tag the version and make its GitHub
#                                          release; the Release workflow runs this
#   scripts/release.sh crate               where the version stands on crates.io:
#                                          "published", "unpublished", or "new"
#                                          when the crate is not there at all
#
# It needs bash, awk and git, `publish` needs the GitHub CLI and `crate`
# needs curl. Nothing here builds the crate. It is written for the bash 3.2 and the awk that
# macOS ships as well as for Linux.

set -euo pipefail

cd "$(dirname "$0")/.."

manifest=Cargo.toml
lockfile=Cargo.lock
changelog=CHANGELOG.md

die() {
  echo "release: $*" >&2
  exit 1
}

usage() {
  # the comment block at the top of this file, without its "# "
  awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"
}

# The value of a string key in the [package] table of the Cargo.toml on
# standard input.
package_field() {
  awk -v key="$1" '
    { sub(/\r$/, "") }
    /^\[/ { in_package = ($0 == "[package]") }
    in_package && !done && $0 ~ ("^" key "[ \t]*=") {
      sub(/^[^"]*"/, ""); sub(/".*$/, "")
      print
      # no exit: whatever writes to this pipe is read to its end
      done = 1
    }'
}

current_version() {
  package_field version <"$manifest"
}

package_name() {
  package_field name <"$manifest"
}

# The version Cargo.lock records for this package.
locked_version() {
  awk -v name="$(package_name)" '
    { sub(/\r$/, "") }
    $0 == "name = \"" name "\"" { found = 1; next }
    found && /^version = / {
      sub(/^[^"]*"/, ""); sub(/".*$/, "")
      print
      exit
    }
    found && /^$/ { exit }' "$lockfile"
}

# Three numbers with dots between them, and nothing else: no pre-release
# or build suffix.
is_version() {
  case "$1" in
    *[!0-9.]* | .* | *. | *..*) return 1 ;;
  esac
  local rest=${1//[0-9]/}
  [ "$rest" = ".." ]
}

# Is version $1 after version $2?
newer() {
  local a1 a2 a3 b1 b2 b3
  IFS=. read -r a1 a2 a3 <<EOF
$1
EOF
  IFS=. read -r b1 b2 b3 <<EOF
$2
EOF
  # 10# so that a part with a leading zero is not read as octal
  if [ "$((10#$a1))" -ne "$((10#$b1))" ]; then
    [ "$((10#$a1))" -gt "$((10#$b1))" ]
  elif [ "$((10#$a2))" -ne "$((10#$b2))" ]; then
    [ "$((10#$a2))" -gt "$((10#$b2))" ]
  else
    [ "$((10#$a3))" -gt "$((10#$b3))" ]
  fi
}

# Version $1 with its major, minor or patch part ($2) raised.
bumped() {
  local major minor patch
  IFS=. read -r major minor patch <<EOF
$1
EOF
  case "$2" in
    major) echo "$((10#$major + 1)).0.0" ;;
    minor) echo "$((10#$major)).$((10#$minor + 1)).0" ;;
    patch) echo "$((10#$major)).$((10#$minor)).$((10#$patch + 1))" ;;
  esac
}

# The lines of one part of the changelog, "Unreleased" or a version,
# without its heading and without blank lines at either end.
section_body() {
  awk -v want="$1" '
    { sub(/\r$/, "") }
    /^## \[/ {
      if (on) exit
      on = (index($0, "## [" want "]") == 1)
      next
    }
    on && /^\[[^]]*\]: / { exit }
    on { lines[++n] = $0 }
    END {
      first = 1
      while (first <= n && lines[first] ~ /^[ \t]*$/) first++
      last = n
      while (last >= first && lines[last] ~ /^[ \t]*$/) last--
      for (i = first; i <= last; i++) print lines[i]
    }' "$changelog"
}

has_entries() {
  # not grep -q: it would stop reading and fail the pipe
  section_body "$1" | grep -E '^[-*] ' >/dev/null
}

cmd_check() {
  local version locked
  [ -f "$changelog" ] || die "$changelog is missing"
  version=$(current_version)
  is_version "$version" ||
    die "$manifest: the version \"$version\" is not three numbers like 1.2.3"
  locked=$(locked_version)
  [ "$locked" = "$version" ] ||
    die "$lockfile has $(package_name) $locked but $manifest has $version (cargo check writes it again)"

  # the headings: Unreleased first, then versions, newest first, each with
  # its date, and the newest one is the version in Cargo.toml
  awk -v version="$version" -v changelog="$changelog" '
    function fail(message) {
      print "release: " changelog ": " message > "/dev/stderr"
      failed = 1
    }
    # 1 if version a is after version b
    function after(a, b,    x, y, i) {
      split(a, x, "."); split(b, y, ".")
      for (i = 1; i <= 3; i++) {
        if (x[i] + 0 > y[i] + 0) return 1
        if (x[i] + 0 < y[i] + 0) return 0
      }
      return 0
    }
    { sub(/\r$/, "") }
    /^\[[^]]*\]: / {
      name = $0
      sub(/^\[/, "", name); sub(/\]: .*$/, "", name)
      link[name] = 1
    }
    !/^## \[/ { next }
    {
      headings++
      if (headings == 1) {
        if ($0 != "## [Unreleased]") fail("the first heading has to be \"## [Unreleased]\"")
        next
      }
      if ($0 !~ /^## \[[0-9]+\.[0-9]+\.[0-9]+\] - [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]$/) {
        fail("\"" $0 "\" is not of the form \"## [1.2.3] - 2026-12-31\"")
        next
      }
      this = $2
      sub(/^\[/, "", this); sub(/\]$/, "", this)
      if (newest == "") {
        newest = this
      } else if (!after(previous, this)) {
        fail(this " is listed under " previous ", which is not a later version")
      }
      previous = this
    }
    END {
      if (headings == 0) fail("it has no \"## [Unreleased]\" heading")
      if (newest == "") {
        fail("it has no heading for a version")
      } else if (newest != version) {
        fail("its newest version is " newest " but Cargo.toml has " version)
      }
      if (!("Unreleased" in link)) fail("the \"[Unreleased]: ...\" link at the bottom is missing")
      if (newest != "" && !(newest in link)) fail("the \"[" newest "]: ...\" link at the bottom is missing")
      exit failed
    }' "$changelog" || exit 1

  has_entries "$version" || die "$changelog lists nothing under $version"
  echo "$(package_name) $version: $manifest, $lockfile and $changelog agree"
}

cmd_notes() {
  local which=${1:-$(current_version)}
  case "$which" in
    unreleased | Unreleased) which=Unreleased ;;
    v*) which=${which#v} ;;
  esac
  grep -q -F "## [$which]" "$changelog" || die "$changelog has no part for $which"
  section_body "$which"
}

cmd_prepare() {
  [ $# -eq 1 ] || die "prepare takes the new version: 1.2.3, or major, minor or patch"
  local current to today name
  cmd_check >/dev/null
  current=$(current_version)
  name=$(package_name)
  case "$1" in
    major | minor | patch) to=$(bumped "$current" "$1") ;;
    *) to=${1#v} ;;
  esac
  is_version "$to" || die "\"$1\" is not a version like 1.2.3, nor major, minor or patch"
  newer "$to" "$current" || die "$to is not after the current version, $current"
  has_entries Unreleased ||
    die "$changelog lists nothing under Unreleased, so there is nothing to release"
  if git rev-parse -q --verify "refs/tags/v$to" >/dev/null; then
    die "the tag v$to already exists"
  fi
  git diff --quiet HEAD -- "$manifest" "$lockfile" "$changelog" ||
    die "$manifest, $lockfile or $changelog has changes that are not committed; commit them or put them away first"

  # RELEASE_DATE is for the tests of this script
  today=${RELEASE_DATE:-$(date +%Y-%m-%d)}

  local scratch
  scratch=$(mktemp -d)
  # shellcheck disable=SC2064
  trap "rm -rf '$scratch'" EXIT

  # Cargo.toml: the version of [package], and no other version in the file
  awk -v to="$to" '
    { line = $0; sub(/\r$/, "", line) }
    line ~ /^\[/ { in_package = (line == "[package]") }
    in_package && !done && line ~ /^version[ \t]*=/ {
      sub(/"[^"]*"/, "\"" to "\"")
      done = 1
    }
    { print }
    END { exit !done }' "$manifest" >"$scratch/manifest" ||
    die "found no version in the [package] table of $manifest"

  # Cargo.lock: this package among the packages
  awk -v to="$to" -v name="$name" '
    { line = $0; sub(/\r$/, "", line) }
    line == "name = \"" name "\"" { found = 1 }
    found && !done && line ~ /^version = / {
      sub(/"[^"]*"/, "\"" to "\"")
      done = 1
    }
    { print }
    END { exit !done }' "$lockfile" >"$scratch/lockfile" ||
    die "found no $name in $lockfile"

  # CHANGELOG.md: what was Unreleased becomes this version with its date,
  # under an empty Unreleased, and the links at the bottom follow
  awk -v to="$to" -v today="$today" '
    { line = $0; sub(/\r$/, "", line) }
    line == "## [Unreleased]" && !headed {
      print
      print ""
      print "## [" to "] - " today
      headed = 1
      next
    }
    line ~ /^\[Unreleased\]: / && !linked {
      url = line
      sub(/^\[Unreleased\]: /, "", url)
      at = index(url, "/compare/")
      if (at > 0 && url ~ /\.\.\.HEAD$/) {
        base = substr(url, 1, at - 1)
        from = substr(url, at + 9)
        sub(/\.\.\.HEAD$/, "", from)
        print "[Unreleased]: " base "/compare/v" to "...HEAD"
        print "[" to "]: " base "/compare/" from "...v" to
        linked = 1
        next
      }
    }
    { print }
    END { exit !(headed && linked) }' "$changelog" >"$scratch/changelog" ||
    die "$changelog needs a \"## [Unreleased]\" heading and a \"[Unreleased]: .../compare/...HEAD\" link"

  cat "$scratch/manifest" >"$manifest"
  cat "$scratch/lockfile" >"$lockfile"
  cat "$scratch/changelog" >"$changelog"

  cmd_check
  cat <<EOF

$name $current -> $to is written to $manifest, $lockfile and $changelog.
Nothing is committed, tagged or pushed. Next:

  git diff                                   # read it over
  git commit -am "Release $to"
  # then get that commit onto main, by a pull request or a push

The Release workflow tags v$to and makes the GitHub release when main gets it.
EOF
}

cmd_publish() {
  local since="" version tag name before target notes
  while [ $# -gt 0 ]; do
    case "$1" in
      --since)
        [ $# -ge 2 ] || die "--since takes a commit"
        since=$2
        shift 2
        ;;
      *) die "publish does not take \"$1\"" ;;
    esac
  done

  version=$(current_version)
  name=$(package_name)
  tag="v$version"

  # with --since, only a version that changed after that commit is released
  if [ -n "$since" ]; then
    if ! git cat-file -e "$since:$manifest" 2>/dev/null; then
      echo "Cannot read $manifest at $since, so nothing is released."
      return 0
    fi
    before=$(git show "$since:$manifest" | package_field version)
    if [ "$before" = "$version" ]; then
      echo "The version is still $version: nothing to release."
      return 0
    fi
    if is_version "$before" && is_version "$version" && ! newer "$version" "$before"; then
      die "the version went back from $before to $version"
    fi
  fi

  cmd_check

  if gh release view "$tag" >/dev/null 2>&1; then
    echo "$tag is already released."
    return 0
  fi

  notes=$(mktemp)
  # shellcheck disable=SC2064
  trap "rm -f '$notes'" EXIT
  section_body "$version" >"$notes"

  if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
    # someone pushed the tag by hand: the release goes on that tag as it is
    echo "The tag $tag is already there; making its release."
    gh release create "$tag" --verify-tag --title "$name $version" --notes-file "$notes"
  else
    target=${GITHUB_SHA:-$(git rev-parse HEAD)}
    gh release create "$tag" --target "$target" --title "$name $version" --notes-file "$notes"
  fi
  echo "Released $name $version as $tag."
}

# Asks the crates.io index, which has one line of JSON for each version. Any
# answer but "found" and "not found" is an error, not a guess: the Release
# workflow decides from this whether to publish.
cmd_crate() {
  [ $# -eq 0 ] || die "crate takes no arguments"
  local version name url status index
  version=$(current_version)
  name=$(package_name)
  # the index files a name of four letters or more under its first two pairs
  url="https://index.crates.io/${name:0:2}/${name:2:2}/$name"
  index=$(mktemp)
  # shellcheck disable=SC2064
  trap "rm -f '$index'" EXIT
  status=$(curl -sS --retry 3 --max-time 30 -o "$index" -w '%{http_code}' "$url") ||
    die "cannot reach the crates.io index"
  case "$status" in
    200)
      if grep -F "\"vers\":\"$version\"" "$index" >/dev/null; then
        echo published
      else
        echo unpublished
      fi
      ;;
    404) echo new ;;
    *) die "the crates.io index answered $status for $name" ;;
  esac
}

command=${1:-}
[ $# -gt 0 ] && shift
case "$command" in
  version) current_version ;;
  check) cmd_check ;;
  notes) cmd_notes "$@" ;;
  prepare) cmd_prepare "$@" ;;
  publish) cmd_publish "$@" ;;
  crate) cmd_crate "$@" ;;
  help | -h | --help) usage ;;
  "")
    usage >&2
    exit 2
    ;;
  *) die "there is no \"$command\" command; scripts/release.sh help lists them" ;;
esac
