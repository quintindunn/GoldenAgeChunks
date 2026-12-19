#!/usr/bin/env bash
set -euo pipefail

# Validate a1.0.17_02 against its compiled reference. The release extracts
# the existing cave carver into MapGenBase/MapGenCaves but does not change the
# terrain, cave, or population byte stream.
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A1017_02:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.17_02" >&2
    exit 2
fi

project_root=$(cd "$script_dir/.." && pwd)
reference_bin="$reference_root/minecraft_server/bin"
if [[ ! -d "$reference_bin" ]]; then
    reference_bin="$reference_root/minecraft/bin"
fi
if [[ ! -d "$reference_bin" ]]; then
    echo "reference classes not found below $reference_root" >&2
    exit 2
fi

command -v cargo >/dev/null || { echo "cargo is required" >&2; exit 2; }
source "$project_root/tools/validate/java_runtime.sh"
select_java_runtime 8

build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

"$JAVAC_BIN" -cp "$reference_bin" -d "$build_dir" \
    "$script_dir/validate_a1017_02/ReferenceChunkDump.java" \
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
for populated in 0 1; do
    for seed in "${seeds[@]}"; do
        for coordinate in "${coordinates[@]}"; do
            read -r chunk_x chunk_z <<<"$coordinate"
            for snow in 0 1; do
                rust_output="$build_dir/rust.bin"
                java_output="$build_dir/java.bin"
                if [[ "$populated" == 1 ]]; then
                    "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" populated a1.0.17_02 >"$rust_output"
                    java_class=net.minecraft.src.ReferencePopulatedChunkDump
                else
                    "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" normal a1.0.17_02 >"$rust_output"
                    java_class=net.minecraft.src.ReferenceChunkDump
                fi
                "$JAVA_BIN" -cp "$build_dir:$reference_bin" "$java_class" \
                    "$seed" "$chunk_x" "$chunk_z" "$snow" >"$java_output"

                if ! cmp -s "$rust_output" "$java_output"; then
                    echo "FAIL populated=$populated seed=$seed chunk=($chunk_x,$chunk_z) snow=$snow" >&2
                    cmp -l "$rust_output" "$java_output" | head -5 >&2 || true
                    exit 1
                fi

                checks=$((checks + 1))
                echo "PASS populated=$populated seed=$seed chunk=($chunk_x,$chunk_z) snow=$snow"
            done
        done
    done
done

echo "Validated $checks terrain/populated chunks against the a1.0.17_02 reference."
