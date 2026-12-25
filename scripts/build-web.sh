#!/bin/sh
# Build an app as a web page into web/dist/APP, which the next build of
# drongo takes into its program (build.rs).  Needs the Rust target
# wasm32-unknown-unknown and wasm-bindgen of the version in the app's
# Cargo.lock.
#
# Usage: scripts/build-web.sh [APP]
#   APP  manager (the default): a folder here with the program drongo-APP,
#        its page in web/ and its icon in src/ui/
set -eu
cd "$(dirname "$0")/.."
app=${1:-manager}
want=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' "$app/Cargo.lock")
have=$(wasm-bindgen --version 2>/dev/null | cut -d' ' -f2 || true)
if [ "$have" != "$want" ]; then
    echo "build-web: needs wasm-bindgen $want: cargo install wasm-bindgen-cli --version $want --locked" >&2
    exit 1
fi
# A small program.  Not a profile in Cargo.toml: Dunnock, which has the apps
# as dependencies, would warn of it at each build.
(cd "$app" && CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_PANIC=abort CARGO_PROFILE_RELEASE_STRIP=debuginfo \
    cargo build --release --target wasm32-unknown-unknown --bin "drongo-$app" --locked)
out=web/dist/$app
rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-name "$app" --out-dir "$out" \
    "${CARGO_TARGET_DIR:-$app/target}/wasm32-unknown-unknown/release/drongo-$app.wasm"
cp "$app/web/index.html" "$app/web/page.css" "$app/web/page.js" "$out/"
cp "$app/src/ui/icon-256.png" "$out/icon.png"
ls -l "$out"
