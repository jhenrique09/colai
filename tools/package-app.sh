#!/usr/bin/env bash
# Builds the universal (Apple silicon + Intel) Colaí.app and its disk image into
# dist/: Colai-<version>.dmg, Colai-<version>.zip (the .app, what the updater
# installs) and SHA256SUMS.
#
#   VERSION=0.2.0 tools/package-app.sh
#
# Without VERSION the version in app/src-tauri/tauri.conf.json is used.
#
# Signing, in order of preference:
# - APPLE_CERTIFICATE (+ APPLE_CERTIFICATE_PASSWORD, APPLE_SIGNING_IDENTITY, and
#   APPLE_ID/APPLE_PASSWORD/APPLE_TEAM_ID to notarize): a Developer ID, by Tauri.
# - COLAI_SIGNING_P12 (base64) + COLAI_SIGNING_PASSWORD: the project's self-signed
#   certificate. Gatekeeper still asks once on the first install, but the
#   Accessibility permission survives updates, because every release satisfies the
#   same designated requirement (bundle id + this certificate).
# - Neither: ad hoc. The permission must be granted again after every update.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
root="$PWD"

version="${VERSION:-$(python3 -c 'import json; print(json.load(open("app/src-tauri/tauri.conf.json"))["version"])')}"

# GitHub passes unset secrets as empty strings; Tauri must not see those.
for var in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_SIGNING_IDENTITY \
    APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID COLAI_SIGNING_P12 COLAI_SIGNING_PASSWORD; do
    if [[ -z "${!var:-}" ]]; then unset "$var"; fi
done

keychain=""
identity=""
original_keychains=()
cleanup() {
    if [[ -n "$keychain" ]]; then
        security list-keychains -d user -s ${original_keychains[@]+"${original_keychains[@]}"} 2> /dev/null || true
        security delete-keychain "$keychain" 2> /dev/null || true
    fi
}
trap cleanup EXIT

if [[ -n "${APPLE_CERTIFICATE:-}" ]]; then
    config="{\"version\":\"$version\"}"
    echo "==> signing with a Developer ID (Tauri)"
else
    config="{\"version\":\"$version\",\"bundle\":{\"macOS\":{\"signingIdentity\":\"-\"}}}"
    unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID
    if [[ -n "${COLAI_SIGNING_P12:-}" ]]; then
        echo "==> signing with the project's self-signed certificate"
        keychain="$(mktemp -d)/colai-signing.keychain-db"
        keychain_password="$(uuidgen)"
        p12="$(dirname "$keychain")/cert.p12"
        echo "$COLAI_SIGNING_P12" | base64 --decode > "$p12"
        security create-keychain -p "$keychain_password" "$keychain"
        security set-keychain-settings -lut 21600 "$keychain"
        security unlock-keychain -p "$keychain_password" "$keychain"
        security import "$p12" -k "$keychain" -P "${COLAI_SIGNING_PASSWORD:-}" \
            -T /usr/bin/codesign -f pkcs12 > /dev/null
        security set-key-partition-list -S apple-tool:,apple: -k "$keychain_password" \
            "$keychain" > /dev/null
        rm -f "$p12"
        # codesign looks the private key up through the search list.
        while IFS= read -r line; do
            original_keychains+=("$(echo "$line" | tr -d '" ')")
        done < <(security list-keychains -d user)
        security list-keychains -d user -s "$keychain" ${original_keychains[@]+"${original_keychains[@]}"}
        # Untrusted (self-signed), so without -v.
        identity="$(security find-identity -p codesigning "$keychain" \
            | sed -n 's/.*) \([0-9A-F]\{40\}\) ".*/\1/p' | head -1)"
        [[ -n "$identity" ]] || { echo "no identity in COLAI_SIGNING_P12" >&2; exit 1; }
    else
        echo "==> no certificate: ad hoc signature"
    fi
fi

rustup target add aarch64-apple-darwin x86_64-apple-darwin > /dev/null

echo "==> building Colaí $version (universal)"
(
    cd app
    pnpm install --frozen-lockfile --silent
    pnpm tauri build --target universal-apple-darwin --bundles app --config "$config"
)

bundle="$root/target/universal-apple-darwin/release/bundle"
app="$(find "$bundle/macos" -maxdepth 1 -name '*.app' | head -1)"
[[ -d "$app" ]] || { echo "no .app under $bundle/macos" >&2; exit 1; }

if [[ -n "$identity" ]]; then
    codesign --force --deep --timestamp=none --sign "$identity" --keychain "$keychain" "$app"
fi

echo "==> verifying the signature"
codesign --verify --deep --strict --verbose=2 "$app"
codesign -d -r- "$app" 2>&1 | grep designated
lipo -archs "$app/Contents/MacOS/colai"

rm -rf dist
mkdir -p dist
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/Colai-$version.zip"

echo "==> disk image"
staging="$(mktemp -d)"
ditto "$app" "$staging/$(basename "$app")"
ln -s /Applications "$staging/Applications"
for attempt in 1 2 3; do
    # hdiutil sometimes fails with "Resource busy" on CI machines.
    if hdiutil create -volname "Colaí" -srcfolder "$staging" -fs HFS+ -format UDZO \
        -ov "dist/Colai-$version.dmg" > /dev/null; then
        break
    fi
    [[ $attempt -lt 3 ]] || exit 1
    sleep 5
done
rm -rf "$staging"

(cd dist && shasum -a 256 ./*.dmg ./*.zip | sed 's# \./# #' > SHA256SUMS)
cat dist/SHA256SUMS
