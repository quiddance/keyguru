#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
configuration="${1:-release}"
if [[ "$configuration" != "release" && "$configuration" != "debug" ]]; then
    echo "Usage: scripts/build-macos.sh [release|debug]" >&2
    exit 2
fi
sign_identity="${KEYGURU_SIGN_IDENTITY:-}"
if [[ -z "$sign_identity" ]]; then
    sign_identity=$(security find-identity -v -p codesigning | awk '/"Apple Development:/ {print $2; exit}')
    sign_identity="${sign_identity:--}"
fi
if [[ "$sign_identity" == "-" ]]; then
    echo "Ad-hoc signing: remembered Keychain access cannot persist across changed builds." >&2
fi
python3 scripts/generate-keyboard-geometry.py --check
cargo fetch --locked
if [[ "$configuration" == "release" ]]; then
    cargo build --locked --release -p keygurud ${KEYGURU_LOCAL_BUILDS:+--features local-builds}
else
    cargo build --locked -p keygurud ${KEYGURU_LOCAL_BUILDS:+--features local-builds}
fi
python3 scripts/generate-acknowledgments.py --check
export CLANG_MODULE_CACHE_PATH="$PWD/build/clang-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$PWD/build/swift-cache"
swift build --package-path macos --scratch-path build/swift --disable-sandbox --configuration "$configuration"
app="$PWD/build/KeyGuru.app"
build_number=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$app/Contents/Info.plist" 2>/dev/null || echo 0)
[[ "$build_number" =~ ^[0-9]+$ ]] || build_number=0
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Library/LaunchAgents"
# Replace executables atomically so a running app or independent service keeps its existing image.
cp "target/$configuration/keygurud" "$app/Contents/MacOS/keygurud.pending"
mv -f "$app/Contents/MacOS/keygurud.pending" "$app/Contents/MacOS/keygurud"
# Keep the CLI distinct from the GUI's KeyGuru name on case-insensitive disks.
cp "target/$configuration/keyguru" "$app/Contents/MacOS/keyguru-cli.pending"
mv -f "$app/Contents/MacOS/keyguru-cli.pending" "$app/Contents/MacOS/keyguru-cli"
swift_bin=$(swift build --package-path macos --scratch-path build/swift --disable-sandbox --configuration "$configuration" --show-bin-path)
cp macos/Sources/KeyGuru/Resources/KeyboardBlueprints.json "$app/Contents/Resources/KeyboardBlueprints.json.pending"
mv -f "$app/Contents/Resources/KeyboardBlueprints.json.pending" "$app/Contents/Resources/KeyboardBlueprints.json"
cp "$swift_bin/KeyGuru" "$app/Contents/MacOS/KeyGuru.pending"
mv -f "$app/Contents/MacOS/KeyGuru.pending" "$app/Contents/MacOS/KeyGuru"
cp macos/Resources/Info.plist "$app/Contents/Info.plist"
# Advance the local build number so Launch Services refreshes cached bundle metadata.
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $((build_number+1))" "$app/Contents/Info.plist"
cp macos/Resources/io.keyguru.service.plist "$app/Contents/Library/LaunchAgents/"
cp macos/Resources/Acknowledgments.json THIRD_PARTY_NOTICES.md "$app/Contents/Resources/"
# The PNG matches the preview; macOS adds an extra system tile around the legacy ICNS.
rm -f "$app/Contents/Resources/AppIcon.icns"
cp macos/Resources/AppIcon.png "$app/Contents/Resources/AppIcon.png"
codesign --force --sign "$sign_identity" "$app/Contents/MacOS/keygurud"
codesign --force --sign "$sign_identity" "$app/Contents/MacOS/keyguru-cli"
codesign --force --sign "$sign_identity" "$app"
# Refresh the bundle location before SMAppService resolves its relative helper path.
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
echo "$app"
