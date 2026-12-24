#!/usr/bin/env bash
# Tests scripts/release.sh on a throwaway copy of this repository's version
# files: nothing here is changed, tagged or sent anywhere. The Release
# workflow runs it on Linux; run it on a Mac before a release.
#
#   scripts/test-release.sh

set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

failures=0
fail() {
  echo "FAIL: $*" >&2
  failures=$((failures + 1))
}
pass() {
  echo "ok: $*"
}

# expect_ok NAME COMMAND...: the command has to succeed
expect_ok() {
  local name=$1
  shift
  if "$@" >"$work/out" 2>&1; then
    pass "$name"
  else
    fail "$name"
    sed 's/^/    /' "$work/out" >&2
  fi
}

# expect_fail NAME WORDS COMMAND...: the command has to fail and say WORDS
expect_fail() {
  local name=$1 words=$2
  shift 2
  if "$@" >"$work/out" 2>&1; then
    fail "$name: it succeeded"
  elif grep -q -F -- "$words" "$work/out"; then
    pass "$name"
  else
    fail "$name: it failed without saying \"$words\""
    sed 's/^/    /' "$work/out" >&2
  fi
}

# expect_equal NAME GOT WANT
expect_equal() {
  if [ "$2" = "$3" ]; then
    pass "$1"
  else
    fail "$1: got \"$2\", not \"$3\""
  fi
}

# expect_lacks NAME FILE WORDS: the file has no line with WORDS
expect_lacks() {
  if grep -q -F -- "$3" "$2"; then
    fail "$1: \"$3\" is in $(basename "$2")"
  else
    pass "$1"
  fi
}

# expect_has NAME FILE WORDS: the file has a line with WORDS
expect_has() {
  if grep -q -F -- "$3" "$2"; then
    pass "$1"
  else
    fail "$1: \"$3\" is not in $(basename "$2")"
  fi
}

# a repository of its own with this one's version files
repo=$work/repo
mkdir -p "$repo/scripts"
cp "$here/Cargo.toml" "$here/Cargo.lock" "$here/CHANGELOG.md" "$repo/"
cp "$here/scripts/release.sh" "$repo/scripts/"
cd "$repo"
git init -q .
git config user.name "release test"
git config user.email "release-test@example.invalid"
git config commit.gpgsign false
git config tag.gpgsign false

# an entry under Unreleased, so there is something to release whatever
# state the real changelog is in
awk '
  { print }
  $0 == "## [Unreleased]" && !done {
    print ""
    print "### Added"
    print ""
    print "- An entry that the release test wrote."
    done = 1
  }' CHANGELOG.md >CHANGELOG.new
mv CHANGELOG.new CHANGELOG.md
git add -A
git commit -q -m "Start"

release=scripts/release.sh
current=$($release version)
IFS=. read -r major minor patch <<EOF
$current
EOF
next_patch=$major.$minor.$((patch + 1))
next_minor=$major.$((minor + 1)).0
next_major=$((major + 1)).0.0
next_version() {
  case "$1" in
    patch) echo "$next_patch" ;;
    minor) echo "$next_minor" ;;
    major) echo "$next_major" ;;
  esac
}

expect_ok "check passes on the files as they are" $release check
$release notes unreleased >"$work/notes"
expect_has "notes prints what is unreleased" "$work/notes" "An entry that the release test wrote."

# what prepare refuses
expect_fail "prepare refuses the current version" "is not after" $release prepare "$current"
expect_fail "prepare refuses an earlier version" "is not after" $release prepare 0.0.0
expect_fail "prepare refuses a version with a suffix" "is not a version" $release prepare "$next_minor-rc.1"
expect_fail "prepare refuses two numbers" "is not a version" $release prepare 1.2
echo "# a change" >>Cargo.toml
expect_fail "prepare refuses uncommitted changes" "not committed" $release prepare patch
git checkout -q Cargo.toml
git tag "v$next_patch"
expect_fail "prepare refuses a version whose tag exists" "already exists" $release prepare patch
git tag -d "v$next_patch" >/dev/null
expect_equal "a refused prepare changes nothing" "$(git status --porcelain)" ""

# patch, minor and major name the right versions
for kind in patch minor major; do
  expect_ok "prepare $kind runs" env RELEASE_DATE=2031-02-03 $release prepare "$kind"
  expect_equal "prepare $kind gives $(next_version "$kind")" "$($release version)" "$(next_version "$kind")"
  git checkout -q .
done

# a release by its number
before=$(git rev-parse HEAD)
expect_ok "prepare writes a release" env RELEASE_DATE=2031-02-03 $release prepare "$next_minor"
expect_has "Cargo.toml has the new version" Cargo.toml "version = \"$next_minor\""
expect_equal "Cargo.toml changed in one line" "$(git diff --numstat Cargo.toml | awk '{ print $1 "+" $2 }')" "1+1"
expect_equal "Cargo.lock changed in one line" "$(git diff --numstat Cargo.lock | awk '{ print $1 "+" $2 }')" "1+1"
expect_has "the changelog has the version and its date" CHANGELOG.md "## [$next_minor] - 2031-02-03"
expect_has "the changelog links the version" CHANGELOG.md "...v$next_minor"
expect_has "the Unreleased link starts at the new tag" CHANGELOG.md "/compare/v$next_minor...HEAD"
expect_ok "check passes on the release" $release check
$release notes >"$work/notes"
expect_has "the entry moved under the version" "$work/notes" "An entry that the release test wrote."
expect_equal "Unreleased is empty again" "$($release notes unreleased)" ""
expect_fail "a second release needs new entries" "nothing to release" $release prepare patch
git commit -q -am "Release $next_minor"

# what check catches
cp Cargo.lock "$work/Cargo.lock"
git show "$before:Cargo.lock" >Cargo.lock
expect_fail "check catches a stale Cargo.lock" "Cargo.lock has" $release check
cp "$work/Cargo.lock" Cargo.lock
cp CHANGELOG.md "$work/CHANGELOG.md"
grep -v -F "## [$next_minor]" "$work/CHANGELOG.md" >CHANGELOG.md
expect_fail "check catches a version with no heading" "newest version is" $release check
sed "s/^## \[$next_minor\] - 2031-02-03\$/## [$next_minor]/" "$work/CHANGELOG.md" >CHANGELOG.md
expect_fail "check catches a heading with no date" "is not of the form" $release check
cp "$work/CHANGELOG.md" CHANGELOG.md

# publish, with a stand-in for the GitHub CLI that writes down what it is asked
mkdir "$work/bin"
cat >"$work/bin/gh" <<'EOF'
#!/usr/bin/env bash
echo "gh $*" >>"$GH_LOG"
if [ "$1 $2" = "release view" ]; then
  [ -n "${GH_RELEASED:-}" ] && exit 0
  exit 1
fi
if [ "$1 $2" = "release create" ]; then
  while [ $# -gt 0 ]; do
    [ "$1" = "--notes-file" ] && cp "$2" "$GH_LOG.notes"
    shift
  done
fi
exit 0
EOF
chmod +x "$work/bin/gh"
export GH_LOG=$work/gh.log
publish() {
  : >"$GH_LOG"
  PATH="$work/bin:$PATH" GITHUB_SHA=$(git rev-parse HEAD) $release publish "$@"
}

expect_ok "publish runs when the version changed" publish --since "$before"
expect_has "publish makes the release on the new tag" "$GH_LOG" "gh release create v$next_minor --target $(git rev-parse HEAD)"
expect_has "the release's notes are the version's entries" "$GH_LOG.notes" "An entry that the release test wrote."

expect_ok "publish runs when the version did not change" publish --since HEAD
expect_lacks "publish leaves an unchanged version alone" "$GH_LOG" "release create"

expect_ok "publish runs when the old commit is unknown" publish --since 0000000000000000000000000000000000000000
expect_lacks "publish releases nothing when it cannot read the old version" "$GH_LOG" "release create"

export GH_RELEASED=1
expect_ok "publish runs when the release exists" publish --since "$before"
expect_lacks "publish does not release a version twice" "$GH_LOG" "release create"
unset GH_RELEASED

# crate, with a stand-in for curl that answers as the crates.io index does
cat >"$work/bin/curl" <<'EOF'
#!/usr/bin/env bash
[ "$INDEX_STATUS" = "down" ] && exit 6
while [ $# -gt 0 ]; do
  [ "$1" = "-o" ] && printf '%s\n' "$INDEX_BODY" >"$2"
  last=$1
  shift
done
echo "$last" >"$CURL_LOG"
printf '%s' "$INDEX_STATUS"
EOF
chmod +x "$work/bin/curl"
export CURL_LOG=$work/curl.log
# crate_state STATUS BODY
crate_state() {
  PATH="$work/bin:$PATH" INDEX_STATUS=$1 INDEX_BODY=$2 $release crate
}

expect_equal "crate knows a crate that is not there" "$(crate_state 404 "")" "new"
expect_has "crate asks for this crate" "$CURL_LOG" "https://index.crates.io/gp/ui/gpui-glass"
index_line() {
  printf '{"name":"gpui-glass","vers":"%s","deps":[]}' "$1"
}
line=$(index_line "$next_minor")
expect_equal "crate finds the version" "$(crate_state 200 "$line")" "published"
line=$(index_line "1$next_minor")
expect_equal "crate sees that the version is missing" "$(crate_state 200 "$line")" "unpublished"
expect_fail "crate does not guess from an error" "answered 503" crate_state 503 ""
expect_fail "crate does not guess without a network" "cannot reach" crate_state down ""

echo
if [ "$failures" -gt 0 ]; then
  echo "$failures failed"
  exit 1
fi
echo "all passed"
