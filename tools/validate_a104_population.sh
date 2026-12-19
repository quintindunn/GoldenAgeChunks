#!/usr/bin/env bash
set -euo pipefail

# Compare populated Rust chunks against the original a1.0.4 world pipeline.
# The reference checkout is read-only input; this script never writes to it.

project_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A104:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.4" >&2
    exit 2
fi

reference_bin="$reference_root/minecraft/bin"
if [[ ! -d "$reference_bin" ]]; then
    echo "reference classes not found: $reference_bin" >&2
    exit 2
fi

source "$project_root/tools/validate/java_runtime.sh"
select_java_runtime 8

build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

"$JAVAC_BIN" -cp "$reference_bin" -d "$build_dir" \
    "$project_root/tools/validate_a104/ReferencePopulatedChunkDump.java"
cargo build --manifest-path "$project_root/Cargo.toml" --release --bin dump_chunk >/dev/null

rust_dump="$project_root/target/release/dump_chunk"
seeds=(0 1 -1 12345 987654321 -9223372036854775808)
coordinates=(
    "0 0"
    "1 -1"
    "-1 2"
    "-32 47"
    "2048 -2049"
)

checks=0
for seed in "${seeds[@]}"; do
    for coordinate in "${coordinates[@]}"; do
        read -r chunk_x chunk_z <<<"$coordinate"
        for snow in 0 1; do
            rust_output="$build_dir/rust.bin"
            java_output="$build_dir/java.bin"
            "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" populated >"$rust_output"
            "$JAVA_BIN" -cp "$build_dir:$reference_bin" \
                net.minecraft.src.ReferencePopulatedChunkDump \
                "$seed" "$chunk_x" "$chunk_z" "$snow" >"$java_output"
            if ! cmp -s "$rust_output" "$java_output"; then
                echo "FAIL seed=$seed chunk=($chunk_x,$chunk_z) snow=$snow" >&2
                cmp -l "$rust_output" "$java_output" | head -5 >&2 || true
                exit 1
            fi
            checks=$((checks + 1))
            echo "PASS seed=$seed chunk=($chunk_x,$chunk_z) snow=$snow"
        done
    done
done

echo "Validated $checks populated chunks against the a1.0.4 reference."
