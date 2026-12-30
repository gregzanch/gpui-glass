#!/usr/bin/env bash
# Installs this repository's agent skills for every project of this user:
#
#   gpui-glass-code     write apps with gpui-glass
#   gpui-glass-verify   test, drive and inspect gpui apps
#   gpui-glass-figcraft build and maintain FigCraft (.figcraft) design files
#                       for them
#
# Each skill is copied to ~/.agents/skills/<name>, the directory agents
# share, and linked from ~/.claude/skills, where Claude Code looks. Nothing
# else is touched, and running it again replaces the earlier copy. Installing
# or removing gpui-glass-figcraft also removes gpui-glass-lunacy, the skill it
# replaced, if this script had installed it.
#
#   scripts/install-skill.sh                 copy every skill and link it
#   scripts/install-skill.sh NAME...         only the named skills
#   scripts/install-skill.sh --link          link to this checkout instead of
#                                            copying, so edits here are live
#   scripts/install-skill.sh --agent-dir D   also link them from D (a skills
#                                            directory of another agent);
#                                            may be given more than once
#   scripts/install-skill.sh --uninstall     remove what this script installed
#
# AGENTS_HOME (default ~/.agents) and CLAUDE_HOME (default ~/.claude) move
# the two directories.

set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
agents_skills="${AGENTS_HOME:-$HOME/.agents}/skills"
claude_skills="${CLAUDE_HOME:-$HOME/.claude}/skills"

mode=copy
uninstall=false
extra_dirs=()
names=()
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
      sed -n '2,25p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    -*)
      echo "unknown option: $1 (see --help)" >&2
      exit 2
      ;;
    *) names+=("$1") ;;
  esac
  shift
done

# with no name given, every skill of this checkout
if [ ${#names[@]} -eq 0 ]; then
  for dir in "$here"/skills/*/; do
    [ -f "$dir/SKILL.md" ] && names+=("$(basename "$dir")")
  done
fi
for name in "${names[@]}"; do
  case "$name" in
    */* | .* | "") echo "not a skill name: $name" >&2; exit 2 ;;
  esac
  [ -f "$here/skills/$name/SKILL.md" ] || { echo "no skill named $name in $here/skills" >&2; exit 1; }
done

# is_ours PATH NAME: PATH is the skill NAME (a link, or a directory whose
# SKILL.md names it), so replacing or removing it loses nothing of the user's
is_ours() {
  [ -L "$1" ] && return 0
  [ -f "$1/SKILL.md" ] && grep -q "^name: $2\$" "$1/SKILL.md"
}

# remove_ours PATH NAME: remove an earlier install, and refuse anything else
remove_ours() {
  if [ ! -e "$1" ] && [ ! -L "$1" ]; then
    return 0
  fi
  if ! is_ours "$1" "$2"; then
    echo "$1 exists and is not the $2 skill: left alone" >&2
    exit 1
  fi
  rm -rf "$1"
}

# link_into DIR NAME TARGET: DIR/NAME becomes a link to TARGET
link_into() {
  mkdir -p "$1"
  remove_ours "$1/$2" "$2"
  ln -s "$3" "$1/$2"
  echo "linked    $1/$2 -> $3"
}

# the skill gpui-glass-figcraft replaced, which is no longer in skills/
for name in "${names[@]}"; do
  [ "$name" = gpui-glass-figcraft ] || continue
  for dir in "$agents_skills" "$claude_skills" ${extra_dirs[@]+"${extra_dirs[@]}"}; do
    old="$dir/gpui-glass-lunacy"
    if is_ours "$old" gpui-glass-lunacy; then
      rm -rf "$old"
      echo "removed   $old (replaced by $name)"
    fi
  done
done

if $uninstall; then
  for name in "${names[@]}"; do
    for dir in "$agents_skills" "$claude_skills" ${extra_dirs[@]+"${extra_dirs[@]}"}; do
      if [ -e "$dir/$name" ] || [ -L "$dir/$name" ]; then
        remove_ours "$dir/$name" "$name"
        echo "removed   $dir/$name"
      fi
    done
  done
  exit 0
fi

mkdir -p "$agents_skills"
for name in "${names[@]}"; do
  source_dir="$here/skills/$name"
  remove_ours "$agents_skills/$name" "$name"
  if [ "$mode" = link ]; then
    ln -s "$source_dir" "$agents_skills/$name"
    echo "linked    $agents_skills/$name -> $source_dir"
  else
    cp -R "$source_dir" "$agents_skills/$name"
    # a leftover of running a helper from the checkout
    rm -rf "$agents_skills/$name/scripts/__pycache__"
    echo "installed $agents_skills/$name"
  fi
  if [ -d "$agents_skills/$name/scripts" ]; then
    find "$agents_skills/$name/scripts/" -maxdepth 1 -type f -exec chmod +x {} +
  fi

  # Claude Code reads ~/.claude/skills; the other directories are the caller's
  if [ "$claude_skills" != "$agents_skills" ]; then
    link_into "$claude_skills" "$name" "$agents_skills/$name"
  fi
  for dir in ${extra_dirs[@]+"${extra_dirs[@]}"}; do
    link_into "$dir" "$name" "$agents_skills/$name"
  done
done

echo "done: start a new agent session to use ${names[*]}"
