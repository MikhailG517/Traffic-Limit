#!/bin/sh
set -eu
. ./tool/relay/env.sh
mkdir -p out dist build
test ! -e target
# Keep the isolated job under the 2500 MiB workspace limit. The relay has
# already installed the packages. Only rust-src/library is used by build-std.
test -f "$prefix/lib/rustlib/src/rust/library/Cargo.lock"
rm -f relay-packages/*.deb
rm -rf "$prefix"/src/rustc-*/src "$prefix"/src/rustc-*/compiler
export CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0
du -sm .
test ! -e build/traffic_limit.exe
test ! -e build/TrafficLimitService.exe
sha256sum -c inputs.sha256 >out/sources.log
cp revision.txt out/
rustc -Vv >out/compiler.txt
cargo -V >>out/compiler.txt
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
target=x86_64-pc-windows-gnu
# Build the Windows standard library from the matching Debian Rust sources.
# Cargo uses its build-std flag only for this cross-compilation.
cargo test --locked --offline --tests >out/tests.log
cat out/tests.log
rm -rf "$CARGO_TARGET_DIR/debug"
du -sm .
RUSTC_BOOTSTRAP=1 cargo build --locked --offline -Zbuild-std=std,panic_abort --release --target "$target"
du -sm .
for bin in traffic_limit TrafficLimitService; do
    cp "target/$target/release/$bin.exe" build/
    x86_64-w64-mingw32-objdump -p "build/$bin.exe" >"out/$bin.headers"
    grep 'DLL Name' "out/$bin.headers"
done
cp "$CARGO_HOME"/registry/src/*/webview2-com-sys-*/x64/WebView2Loader.dll build/
makensis -V3 -DVERSION="$version" -DDYNAMIC_LOADER installer/TrafficLimit.nsi
cp "dist/TrafficLimit-Setup-$version.exe" out/
sha256sum build/* third_party/WinDivert/x64/WinDivert.dll third_party/WinDivert/x64/WinDivert64.sys >out/files.sha256
(cd out && sha256sum *.exe >installer.sha256)
