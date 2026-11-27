#!/usr/bin/env bash
# Run inside the focal image with the checkout mounted at /src (see README).
set -euo pipefail
cd "$(dirname "$0")/../../.."
if [[ "$(getconf GNU_LIBC_VERSION)" != 'glibc 2.31' || "$(uname -m)" != x86_64 ]]; then
  echo 'This build must run on x86_64 Ubuntu 20.04 / glibc 2.31.' >&2
  exit 1
fi
# Keep host compiler flags, modern pkg-config paths and build outputs isolated.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS PKG_CONFIG_PATH PKG_CONFIG_SYSROOT_DIR LD_LIBRARY_PATH ZZCLAWTERM_SPICE_RUNTIME
export CARGO_TARGET_DIR="$PWD/target/linux-focal"
export CARGO_HOME="${ZZCLAWTERM_FOCAL_CARGO_HOME:-$CARGO_TARGET_DIR/cargo}"
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export CARGO_PROFILE_RELEASE_STRIP=debuginfo
# Compatibility artifacts are upgraded manually from this same build channel.
# Bake both policy and installed-data isolation into every executable, including
# direct binary launches and MCP discovery, rather than relying on the wrapper.
export ZZCLAWTERM_PACKAGE_MANAGER='ZzClawTerm glibc 2.31 compatibility packages'
export ZZCLAWTERM_LINUX_COMPAT=glibc231
export ZZCLAWTERM_COMPONENT_TARGET=x86_64-unknown-linux-gnu
export ZZCLAWTERM_COMPONENT_RUNTIME=glibc-2.31
cargo build --release --locked --target x86_64-unknown-linux-gnu
rustc -Vv > "$CARGO_TARGET_DIR/compiler.txt"
binary_dir="$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release"
export ZZCLAWTERM_FOCAL_BINARY_DIR="$binary_dir"
bash scripts/compat/linux-focal/prepare-opengl.sh
package_options=()
if [[ "${ZZCLAWTERM_FOCAL_DEB:-0}" == 1 ]]; then
  package_options+=(--deb)
fi
if [[ -n "${ZZCLAWTERM_FOCAL_VERSION:-}" ]]; then
  package_options+=(--version "$ZZCLAWTERM_FOCAL_VERSION")
fi
python3 scripts/compat/linux-focal/package.py --binary-dir "$binary_dir" \
  --opengl "$CARGO_TARGET_DIR/opengl" --output "${ZZCLAWTERM_FOCAL_DIST:-dist}" "${package_options[@]}"
if [[ "${ZZCLAWTERM_FOCAL_TESTS:-1}" == 1 ]]; then
  cargo test --release --locked --target x86_64-unknown-linux-gnu -p zzclawterm-remote-desktop -p zzclawterm-android
fi
