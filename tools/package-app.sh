#!/usr/bin/env bash
# Builds the universal (Apple silicon + Intel) Colaí.app and its disk image into
# dist/: Colai-<version>.dmg, Colai-<version>.zip (the .app) and SHA256SUMS.
#
#   VERSION=0.2.0 tools/package-app.sh
#
# Without VERSION the version in app/src-tauri/tauri.conf.json is used. Without
# APPLE_CERTIFICATE (see .github/workflows/release.yml) the app is signed ad hoc and
# not notarized.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
root="$PWD"

version="${VERSION:-$(python3 -c 'import json; print(json.load(open("app/src-tauri/tauri.conf.json"))["version"])')}"

# GitHub passes unset secrets as empty strings; Tauri must not see those.
for var in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_SIGNING_IDENTITY \
    APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID; do
    if [[ -z "${!var:-}" ]]; then unset "$var"; fi
done

if [[ -n "${APPLE_CERTIFICATE:-}" ]]; then
    config="{\"version\":\"$version\"}"
    echo "==> signing with a Developer ID"
else
    config="{\"version\":\"$version\",\"bundle\":{\"macOS\":{\"signingIdentity\":\"-\"}}}"
    unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID
    echo "==> no certificate: ad hoc signature, no notarization"
fi

rustup target add aarch64-apple-darwin x86_64-apple-darwin > /dev/null

echo "==> building Colaí $version (universal)"
(
    cd app
    pnpm install --frozen-lockfile --silent
    pnpm tauri build --target universal-apple-darwin --bundles app,dmg --config "$config"
)

bundle="$root/target/universal-apple-darwin/release/bundle"
app="$(find "$bundle/macos" -maxdepth 1 -name '*.app' | head -1)"
dmg="$(find "$bundle/dmg" -maxdepth 1 -name '*.dmg' | head -1)"
[[ -d "$app" && -f "$dmg" ]] || { echo "bundle not found under $bundle" >&2; exit 1; }

echo "==> verifying the signature"
codesign --verify --deep --strict --verbose=2 "$app"
lipo -archs "$app/Contents/MacOS/colai"

rm -rf dist
mkdir -p dist
cp "$dmg" "dist/Colai-$version.dmg"
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/Colai-$version.zip"
(cd dist && shasum -a 256 ./*.dmg ./*.zip | sed 's# \./# #' > SHA256SUMS)
cat dist/SHA256SUMS
