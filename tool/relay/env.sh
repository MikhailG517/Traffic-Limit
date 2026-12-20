# The relay extracts the pinned Debian packages only inside this job.
set -eu
prefix="$PWD/.relay-root/usr"
lib="$prefix/lib/x86_64-linux-gnu"
export LD_LIBRARY_PATH="$lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$prefix/bin:$PATH"
export NSISDIR="$prefix/share/nsis"
export CARGO_HOME="$PWD/cargo-home" CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2
export RUSTC="$prefix/bin/rustc"
export CARGO_TARGET_DIR="$PWD/target"
export RUST_BACKTRACE=0
ln -sf x86_64-w64-mingw32-gcc-posix "$prefix/bin/x86_64-w64-mingw32-gcc"
ln -sf x86_64-linux-gnu-ld.bfd "$prefix/bin/ld"
ln -sf x86_64-linux-gnu-as "$prefix/bin/as"
# Use host glibc and the private archive of non-shared symbols.
sed -i "s|/usr/lib/x86_64-linux-gnu/libc_nonshared.a|$lib/libc_nonshared.a|g" "$lib/libc.so"
cat > "$prefix/bin/cc" <<END
#!/bin/sh
exec "$prefix/bin/x86_64-linux-gnu-gcc-14" -B"$prefix/bin/" -B"$lib/" -L"$lib" "\$@"
END
chmod +x "$prefix/bin/cc"
rustc -Vv
cargo -V
x86_64-w64-mingw32-gcc -dumpmachine
makensis -VERSION
