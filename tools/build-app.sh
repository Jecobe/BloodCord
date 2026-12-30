#!/bin/sh
# Builds ./bloodcord-ui (Blood) and ./bloodcord-guard (Rust). Linux; see README for what it needs.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.blood/bin:$PATH"
prefix="${WGPU_NATIVE:-$HOME/.local/wgpu-native}"
[ -f "$prefix/include/webgpu/webgpu.h" ] || { echo "wgpu-native v29 not found in $prefix"; exit 1; }
# Blood trusts headers in the include/ beside the compiler's bin/, so the wrapper goes there.
mkdir -p "$prefix/bin"
cp tools/wgpu-clang "$prefix/bin/wgpu-clang"
# The app shares these with the benchmark. Blood does not follow links, so copy them.
for f in markdown emoji perms search highlight highlight_words emoji_search; do cp "blood/$f.blood" "app/$f.blood"; done
(cd app && BLOOD_CC="$prefix/bin/wgpu-clang" blood build --lto thin -o ../bloodcord-ui)
cargo build --release --manifest-path guard/Cargo.toml
cargo build --release --manifest-path login-window/Cargo.toml
cp --remove-destination guard/target/release/bloodcord-guard login-window/target/release/bloodcord-login .
