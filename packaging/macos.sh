#!/bin/bash
set -euo pipefail

arch=$(uname -m)
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
if [[ ${GITHUB_REF_TYPE:-} == tag ]]; then
    version=${GITHUB_REF_NAME#v}
fi
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
work=$(mktemp -d)
keychain="$work/signing.keychain-db"
cleanup() {
    if [[ -f "$keychain" ]]; then
        security delete-keychain "$keychain" || true
    fi
    rm -r "$work"
}
trap cleanup EXIT

app="$work/volume/rus3b.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$work/icon.iconset" dist
cp target/release/rus3b "$app/Contents/MacOS/"
cp LICENSE "$app/Contents/Resources/"
ln -s /Applications "$work/volume/Applications"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" packaging/rus3b.png --out "$work/icon.iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" packaging/rus3b.png --out "$work/icon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/icon.iconset" -o "$app/Contents/Resources/rus3b.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>rus3b</string>
  <key>CFBundleIdentifier</key><string>com.github.rising-systems.rus3b</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>rus3b</string>
  <key>CFBundleIconFile</key><string>rus3b</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

if [[ -n "${MAC_CSC_LINK:-}${MAC_CSC_KEY_PASSWORD:-}${APPLE_ID:-}${APPLE_APP_SPECIFIC_PASSWORD:-}${APPLE_TEAM_ID:-}" ]]; then
    : "${MAC_CSC_LINK:?}" "${MAC_CSC_KEY_PASSWORD:?}" "${APPLE_ID:?}" "${APPLE_APP_SPECIFIC_PASSWORD:?}" "${APPLE_TEAM_ID:?}"
    password=$(openssl rand -hex 32)
    security create-keychain -p "$password" "$keychain"
    security unlock-keychain -p "$password" "$keychain"
    printf '%s' "$MAC_CSC_LINK" | base64 -D > "$work/identity.p12"
    security import "$work/identity.p12" -k "$keychain" -P "$MAC_CSC_KEY_PASSWORD" -T /usr/bin/codesign
    security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
    identity=$(security find-identity -v -p codesigning "$keychain" |
        awk -v team="($APPLE_TEAM_ID)" '/Developer ID Application/ && index($0,team) {print $2; exit}')
    : "${identity:?Missing Developer ID Application certificate for this team}"
    codesign --force --keychain "$keychain" --sign "$identity" --timestamp --options runtime "$app"
else
    echo "No Apple credentials supplied. Using an ad hoc signature."
    codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"
dmg="dist/rus3b-macos-$arch.dmg"
hdiutil create -ov -format UDZO -volname rus3b -srcfolder "$work/volume" "$dmg"
if [[ -n ${identity:-} ]]; then
    codesign --keychain "$keychain" --sign "$identity" --timestamp "$dmg"
    xcrun notarytool submit "$dmg" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" \
        --password "$APPLE_APP_SPECIFIC_PASSWORD" --wait
    xcrun stapler staple "$dmg"
    xcrun stapler validate "$dmg"
fi
hdiutil verify "$dmg"
