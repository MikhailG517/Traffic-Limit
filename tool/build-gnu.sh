#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
: "${WEBVIEW2_LOADER:?Specify the x64 WebView2Loader.dll for the locked webview2-com-sys version}"
version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-gnu
mkdir -p build dist
cp target/x86_64-pc-windows-gnu/release/traffic_limit.exe target/x86_64-pc-windows-gnu/release/TrafficLimitService.exe build/
cp "$WEBVIEW2_LOADER" build/WebView2Loader.dll
makensis -DVERSION="$version" -DDYNAMIC_LOADER installer/TrafficLimit.nsi
