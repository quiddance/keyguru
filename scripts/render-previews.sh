#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
preview="$PWD/build/KeyGuruPreviews.app"
mkdir -p "$preview/Contents/MacOS" "$preview/Contents/Resources" "$PWD/.impeccable/review"
python3 scripts/generate-keyboard-geometry.py --check
cp macos/Resources/Info.plist "$preview/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleIdentifier io.keyguru.preview' "$preview/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleName KeyGuru Design Preview' "$preview/Contents/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleDisplayName KeyGuru Preview' "$preview/Contents/Info.plist"
rm -f "$preview/Contents/Resources/AppIcon.icns"
cp macos/Resources/AppIcon.png "$preview/Contents/Resources/AppIcon.png"
cp macos/Resources/Acknowledgments.json "$preview/Contents/Resources/"
cp macos/Tests/Fixtures/voyager.json "$preview/Contents/Resources/"
cp macos/Tests/Fixtures/geometry.json "$preview/Contents/Resources/"
cp macos/Sources/KeyGuru/Resources/KeyboardBlueprints.json "$preview/Contents/Resources/KeyboardBlueprints.json.pending"
mv -f "$preview/Contents/Resources/KeyboardBlueprints.json.pending" "$preview/Contents/Resources/KeyboardBlueprints.json"
export CLANG_MODULE_CACHE_PATH="$PWD/build/clang-cache"
sources=()
for file in macos/Sources/KeyGuru/*.swift; do
    if [[ "$file" != */KeyGuruApp.swift ]]; then sources+=("$file"); fi
done
swiftc -parse-as-library -swift-version 5 -target "$(uname -m)-apple-macos14" "${sources[@]}" scripts/RenderPreviews.swift -o "$preview/Contents/MacOS/KeyGuru"
codesign --force --sign - "$preview"
echo "$preview"
