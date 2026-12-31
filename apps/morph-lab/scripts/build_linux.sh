#!/usr/bin/env bash
# Build Morph Lab for Linux: dist/morph-lab-VERSION-linux-ARCH.tar.gz, laid
# out as it is installed. For one user:
#
#   tar -xzf morph-lab-VERSION-linux-ARCH.tar.gz --strip-components=1 -C ~/.local
#
# and it is in the desktop's list of apps (~/.local/bin has to be in PATH).
#
#   apps/morph-lab/scripts/build_linux.sh
#
# It needs the libraries gpui builds with; .github/workflows/ci.yml has
# their names on Ubuntu. The app then runs on systems with the same glibc
# or a later one.

set -euo pipefail

die() {
  echo "build_linux: $*" >&2
  exit 1
}

case "${1:-}" in
  "") ;;
  -h | --help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit ;;
  *) die "what is $1?" ;;
esac
[ "$(uname -s)" = Linux ] || die "this needs Linux; build_macos_app.sh is for a Mac"

here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$here/../.." && pwd)"
dist="$root/dist"
id="io.github.gregzanch.morph-lab"

version="$(awk -F'"' '/^\[/ { p = ($0 == "[package]") } p && /^version/ { print $2; exit }' "$here/Cargo.toml")"
[ -n "$version" ] || die "no version in $here/Cargo.toml"

cd "$root"
target="$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')"
cargo build --release --locked -p morph-lab

name="morph-lab-$version-linux-$(uname -m)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
tree="$work/$name"

install -d "$tree/bin" "$tree/share/applications" "$tree/share/doc/morph-lab"
install -m 755 "$target/release/morph-lab" "$tree/bin/morph-lab"
for size in 256 512; do
  icons="$tree/share/icons/hicolor/${size}x${size}/apps"
  install -d "$icons"
  install -m 644 "$here/assets/icon-$size.png" "$icons/$id.png"
done
install -m 644 "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$here/CHANGELOG.md" "$tree/share/doc/morph-lab/"
install -m 644 "$root/assets/fonts/OFL.txt" "$tree/share/doc/morph-lab/LICENSE-Geist-OFL.txt"
cat >"$tree/share/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Morph Lab
Comment=Tune the morphs of gpui-glass
Exec=morph-lab
Icon=$id
Terminal=false
Categories=Development;Graphics;
DESKTOP

mkdir -p "$dist"
tar -C "$work" -czf "$dist/$name.tar.gz" "$name"
echo "$dist/$name.tar.gz"
