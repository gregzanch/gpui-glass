#!/usr/bin/env bash
# Build Morph Lab for macOS: dist/Morph Lab.app, and the same in a disk
# image, dist/Morph-Lab-VERSION-ARCH.dmg.
#
#   apps/morph-lab/scripts/build_macos_app.sh [--universal]
#
# --universal builds for Apple and Intel processors in one app. It needs
# both targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin
#
# The app is signed ad hoc: it runs on this Mac, and on another one only
# after its user allows it in System Settings, Privacy & Security. To give
# it to others, sign and notarize it with an Apple developer account:
#
#   SIGN_IDENTITY="Developer ID Application: .."   an identity in the keychain
#   NOTARY_PROFILE=name                            made with
#                                                  xcrun notarytool store-credentials

set -euo pipefail

app_name="Morph Lab"
binary="morph-lab"
bundle_id="io.github.gregzanch.morph-lab"

die() {
  echo "build_macos_app: $*" >&2
  exit 1
}

[ "$(uname -s)" = Darwin ] || die "this needs a Mac; build_linux.sh is for Linux"

here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$here/../.." && pwd)"
dist="$root/dist"

universal=false
for arg in "$@"; do
  case "$arg" in
    --universal) universal=true ;;
    -h | --help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit ;;
    *) die "what is $arg?" ;;
  esac
done
if [ -n "${NOTARY_PROFILE:-}" ] && [ -z "${SIGN_IDENTITY:-}" ]; then
  die "NOTARY_PROFILE needs a SIGN_IDENTITY too"
fi

version="$(awk -F'"' '/^\[/ { p = ($0 == "[package]") } p && /^version/ { print $2; exit }' "$here/Cargo.toml")"
[ -n "$version" ] || die "no version in $here/Cargo.toml"

cd "$root"
target="$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
if $universal; then
  arch=universal
  for triple in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked -p morph-lab --target "$triple"
  done
  lipo -create -output "$work/$binary" \
    "$target/aarch64-apple-darwin/release/$binary" "$target/x86_64-apple-darwin/release/$binary"
else
  arch="$(uname -m)"
  cargo build --release --locked -p morph-lab
  cp "$target/release/$binary" "$work/$binary"
fi

app="$work/image/$app_name.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$work/$binary" "$app/Contents/MacOS/$binary"
cp "$here/assets/icon.icns" "$app/Contents/Resources/icon.icns"
cp "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$app/Contents/Resources/"
cp "$root/assets/fonts/OFL.txt" "$app/Contents/Resources/LICENSE-Geist-OFL.txt"
printf 'APPL????' >"$app/Contents/PkgInfo"
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$app_name</string>
  <key>CFBundleDisplayName</key><string>$app_name</string>
  <key>CFBundleIdentifier</key><string>$bundle_id</string>
  <key>CFBundleExecutable</key><string>$binary</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Copyright © 2026 Greg Zanchelli. MIT or Apache-2.0.</string>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"

if [ -n "${SIGN_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$app"
else
  codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"

ln -s /Applications "$work/image/Applications"
dmg="$work/image.dmg"
hdiutil create -quiet -volname "$app_name" -srcfolder "$work/image" -fs HFS+ -format UDZO "$dmg"
if [ -n "${NOTARY_PROFILE:-}" ]; then
  codesign --timestamp --sign "$SIGN_IDENTITY" "$dmg"
  xcrun notarytool submit "$dmg" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$dmg"
  xcrun stapler staple "$app"
fi

# only what this script made before is replaced
mkdir -p "$dist"
rm -rf "$dist/$app_name.app"
cp -R "$app" "$dist/"
mv -f "$dmg" "$dist/Morph-Lab-$version-$arch.dmg"

echo "$dist/$app_name.app"
echo "$dist/Morph-Lab-$version-$arch.dmg"
if [ -z "${NOTARY_PROFILE:-}" ]; then
  echo "Not notarized: another Mac will ask before it opens it." >&2
fi
