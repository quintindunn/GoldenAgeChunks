#!/usr/bin/env bash
set -euo pipefail

# Compare the Rust a1.0.6 terrain and population paths against the original
# compiled a1.0.6 reference. The reference checkout is read-only input.

project_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A106:-}}
version=${2:-a1.0.6}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.6 [version]" >&2
    exit 2
fi

reference_bin="$reference_root/minecraft/bin"
if [[ ! -d "$reference_bin" ]]; then
    echo "reference classes not found: $reference_bin" >&2
    exit 2
fi

command -v cargo >/dev/null || { echo "cargo is required" >&2; exit 2; }
source "$project_root/tools/validate/java_runtime.sh"
select_java_runtime 8

build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

"$JAVAC_BIN" -cp "$reference_bin" -d "$build_dir" \
    "$project_root/tools/validate_a104/ReferenceChunkDump.java" \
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
                    "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" populated "$version" >"$rust_output"
                    java_class=net.minecraft.src.ReferencePopulatedChunkDump
                    java_args=("$seed" "$chunk_x" "$chunk_z" "$snow")
                else
                    "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" normal "$version" >"$rust_output"
                    java_class=net.minecraft.src.ReferenceChunkDump
                    java_args=("$seed" "$chunk_x" "$chunk_z" "$snow")
                fi
                "$JAVA_BIN" -cp "$build_dir:$reference_bin" "$java_class" "${java_args[@]}" >"$java_output"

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

echo "Validated $checks terrain/populated chunks against the $version reference."
