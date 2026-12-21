#!/usr/bin/env bash
set -euo pipefail

# Validate the opt-in a1.2.3 mushroom-light path against the original Java
# population pipeline using the standard representative matrix.

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
project_root=$(cd "$script_dir/.." && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A123:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.2.3" >&2
    exit 2
fi

source "$project_root/tools/validate/java_runtime.sh"
select_java_runtime 8

reference_bin="$reference_root"
if [[ ! -f "$reference_bin/net/minecraft/src/ChunkProviderGenerate.class" ]]; then
    reference_bin="$reference_root/minecraft/bin"
fi
if [[ ! -f "$reference_bin/net/minecraft/src/ChunkProviderGenerate.class" ]]; then
    echo "reference classes not found below $reference_root" >&2
    exit 2
fi

build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

cargo build --manifest-path "$project_root/Cargo.toml" --release --bin dump_chunk >/dev/null
rust_dump="$project_root/target/release/dump_chunk"
comparator="$project_root/tools/validate/compare_a123_mushroom_light.py"

"$JAVAC_BIN" -cp "$reference_bin" -d "$build_dir" \
    "$project_root/tools/validate_alpha/ReferencePopulatedChunkDump.java"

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
            "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" populated a1.2.3 mushroom_light \
                >"$build_dir/rust.bin"
            "$JAVA_BIN" -cp "$build_dir:$reference_bin" \
                net.minecraft.src.ReferencePopulatedChunkDump \
                "$seed" "$chunk_x" "$chunk_z" "$snow" >"$build_dir/java.bin"
            python3 "$comparator" "$build_dir/rust.bin" "$build_dir/java.bin" \
                "$seed" "$chunk_x" "$chunk_z" "$snow"
            checks=$((checks + 1))
        done
    done
done

echo "Validated $checks a1.2.3 populated chunks with mushroom light enabled."
