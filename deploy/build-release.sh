#!/bin/bash
# Production release build for RustMin.
#
# Why not a bare `cargo build --release`?
# - The shared build dir (see .cargo/config.toml) accumulates incremental
#   session directories without bound. This script deletes the incremental
#   dirs before and after every build (the EXIT trap also runs on failure)
#   and exports CARGO_INCREMENTAL=0 for the whole build.
# - Dependency artifacts in the shared build dir are kept on purpose, so a
#   rebuild only recompiles local crates. Do not `cargo clean` before
#   building; that forces a full dependency rebuild (minutes).
# - If `mold` is installed it is used for linking (much faster than GNU ld
#   for this binary; measured rebuild 2m31s vs 3m26s). A failed mold build
#   retries once with the default linker instead of failing the release.
#   Note: mold's output has no .symtab (stripped, ~31% smaller binary), so
#   panic backtraces lose function names. To keep symbols, force GNU ld:
#   RUSTFLAGS="-C link-arg=-fuse-ld=bfd" ./deploy/build-release.sh
set -euo pipefail

cd "$(dirname "$0")/.."

export CARGO_INCREMENTAL=0

cargo_home="${CARGO_HOME:-$HOME/.cargo}"
build_dir="$cargo_home/build/laravel-rust"
target_dir="$PWD/target"

# Resolve the configured directories from Cargo itself (handles
# {cargo-cache-home} expansion and any config.local.toml override).
if command -v python3 >/dev/null 2>&1; then
    meta=$(cargo metadata --no-deps --format-version 1 2>/dev/null \
        | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("build_directory","") + "\t" + d.get("target_directory",""))' 2>/dev/null) || meta=""
    if [ -n "$meta" ]; then
        IFS=$'\t' read -r meta_build meta_target <<< "$meta"
        [ -n "${meta_build:-}" ] && build_dir="$meta_build"
        [ -n "${meta_target:-}" ] && target_dir="$meta_target"
    fi
fi

cleanup_incremental() {
    local base profile inc
    for base in "$build_dir" "$target_dir"; do
        [ -n "$base" ] && [ "$base" != "/" ] || continue
        for profile in debug release; do
            inc="$base/$profile/incremental"
            if [ -d "$inc" ]; then
                echo "build-release: menghapus $inc"
                rm -rf -- "$inc"
            fi
        done
    done
}
trap cleanup_incremental EXIT

echo "build-release: build_dir=$build_dir"
echo "build-release: target_dir=$target_dir"
cleanup_incremental

use_mold=0
if command -v mold >/dev/null 2>&1; then
    case " ${RUSTFLAGS:-} " in
        *" -fuse-ld="*) ;;
        *)
            export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-fuse-ld=mold"
            use_mold=1
            ;;
    esac
fi

build_release() {
    cargo build --release --locked
}

start=$(date +%s)
if [ "$use_mold" -eq 1 ]; then
    echo "build-release: mold terdeteksi, dipakai untuk linking"
    if ! build_release; then
        echo "build-release: build dengan mold gagal, mengulang dengan linker default" >&2
        RUSTFLAGS="${RUSTFLAGS% -C link-arg=-fuse-ld=mold}"
        export RUSTFLAGS
        cleanup_incremental
        build_release
    fi
else
    build_release
fi
elapsed=$(( $(date +%s) - start ))

binary="$target_dir/release/rustmin"
if [ -x "$binary" ]; then
    size=$(stat -c %s "$binary")
    echo "build-release: selesai dalam ${elapsed}s — $binary (${size} bytes)"
    sha256sum "$binary" | awk '{print "build-release: sha256 " $1}'
else
    echo "build-release: binary tidak ditemukan di $binary" >&2
    exit 1
fi
