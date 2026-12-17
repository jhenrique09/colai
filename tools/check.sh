#!/usr/bin/env bash
# Runs every check a commit must pass. There are no Git hooks: run this before
# every commit. Without arguments it checks the whole working tree; --staged makes
# the repository guard read the Git index instead.
#
# On Linux (the CI for every push) the macOS-only app crate is skipped; the engine,
# the core and the UI are checked in full. On a Mac everything is checked.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
mode="${1:---all}"

echo "==> repository guard tests"
python3 -m unittest discover -s tools/tests -q

echo "==> repository guard ($mode)"
python3 tools/repo_guard.py "$mode"

echo "==> shell scripts"
git ls-files '*.sh' | while read -r script; do
    bash -n "$script"
done

echo "==> UI: install, type check, build, translations"
(
    cd app
    pnpm install --frozen-lockfile --silent
    pnpm check
    pnpm build
    pnpm check-i18n
)

echo "==> Tauri versions (the Rust crate and the JS API must share major.minor)"
python3 - << 'PY'
import json, re, sys
lock = open("Cargo.lock").read()
rust = re.search(r'name = "tauri"\nversion = "(\d+\.\d+)', lock).group(1)
js = json.load(open("app/node_modules/@tauri-apps/api/package.json"))["version"]
if not js.startswith(rust + "."):
    sys.exit(f"tauri crate {rust}.x but @tauri-apps/api {js}: update them together")
PY

exclude=()
if [[ "$(uname -s)" != Darwin ]]; then
    exclude=(--exclude colai-app)
fi

echo "==> cargo fmt"
cargo fmt --all -- --check

echo "==> cargo clippy"
cargo clippy --workspace ${exclude[@]+"${exclude[@]}"} --all-targets --all-features --locked -- -D warnings

echo "==> cargo test"
cargo test --workspace ${exclude[@]+"${exclude[@]}"} --all-features --locked

echo "==> all checks passed"
