#!/usr/bin/env bash
# Installs the gpui-glass-verify agent skill for every project of this user.
#
# The skill is copied to ~/.agents/skills/gpui-glass-verify, the directory
# agents share, and linked from ~/.claude/skills, where Claude Code looks.
# Nothing else is touched, and running it again replaces the earlier copy.
#
#   scripts/install-skill.sh                 copy the skill and link it
#   scripts/install-skill.sh --link          link to this checkout instead of
#                                            copying, so edits here are live
#   scripts/install-skill.sh --agent-dir D   also link it from D (a skills
#                                            directory of another agent);
#                                            may be given more than once
#   scripts/install-skill.sh --uninstall     remove what this script installed
#
# AGENTS_HOME (default ~/.agents) and CLAUDE_HOME (default ~/.claude) move
# the two directories.

set -euo pipefail

name=gpui-glass-verify
here=$(cd "$(dirname "$0")/.." && pwd)
source_dir="$here/skills/$name"
agents_skills="${AGENTS_HOME:-$HOME/.agents}/skills"
claude_skills="${CLAUDE_HOME:-$HOME/.claude}/skills"

mode=copy
uninstall=false
extra_dirs=()
while [ $# -gt 0 ]; do
  case "$1" in
    --link) mode=link ;;
    --uninstall) uninstall=true ;;
    --agent-dir)
      [ $# -ge 2 ] || { echo "--agent-dir needs a directory" >&2; exit 2; }
      extra_dirs+=("$2")
      shift
      ;;
    -h | --help)
      sed -n '2,19p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown option: $1 (see --help)" >&2
      exit 2
      ;;
  esac
  shift
done

# is_ours PATH: PATH is this skill (a link, or a directory whose SKILL.md
# names it), so replacing or removing it loses nothing of the user's
is_ours() {
  [ -L "$1" ] && return 0
  [ -f "$1/SKILL.md" ] && grep -q "^name: $name\$" "$1/SKILL.md"
}

# remove_ours PATH: remove an earlier install, and refuse anything else
remove_ours() {
  if [ ! -e "$1" ] && [ ! -L "$1" ]; then
    return 0
  fi
  if ! is_ours "$1"; then
    echo "$1 exists and is not the $name skill: left alone" >&2
    exit 1
  fi
  rm -rf "$1"
}

# link_into DIR TARGET: DIR/<name> becomes a link to TARGET
link_into() {
  mkdir -p "$1"
  remove_ours "$1/$name"
  ln -s "$2" "$1/$name"
  echo "linked    $1/$name -> $2"
}

if $uninstall; then
  for dir in "$agents_skills" "$claude_skills" ${extra_dirs[@]+"${extra_dirs[@]}"}; do
    if [ -e "$dir/$name" ] || [ -L "$dir/$name" ]; then
      remove_ours "$dir/$name"
      echo "removed   $dir/$name"
    fi
  done
  exit 0
fi

[ -f "$source_dir/SKILL.md" ] || { echo "no skill at $source_dir" >&2; exit 1; }

mkdir -p "$agents_skills"
remove_ours "$agents_skills/$name"
if [ "$mode" = link ]; then
  ln -s "$source_dir" "$agents_skills/$name"
  echo "linked    $agents_skills/$name -> $source_dir"
else
  cp -R "$source_dir" "$agents_skills/$name"
  # a leftover of running the helper from the checkout
  rm -rf "$agents_skills/$name/scripts/__pycache__"
  echo "installed $agents_skills/$name"
fi
chmod +x "$agents_skills/$name/scripts/glassctl"

# Claude Code reads ~/.claude/skills; the other directories are the caller's
if [ "$claude_skills" != "$agents_skills" ]; then
  link_into "$claude_skills" "$agents_skills/$name"
fi
for dir in ${extra_dirs[@]+"${extra_dirs[@]}"}; do
  link_into "$dir" "$agents_skills/$name"
done

echo "done: start a new agent session and ask it to verify a gpui app"
