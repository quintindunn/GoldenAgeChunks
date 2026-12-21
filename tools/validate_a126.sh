#!/usr/bin/env bash
set -euo pipefail

# Differentially validate alpha 1.2.6 terrain and population against the
# original Java classes. Java 8 is intentional for this historical client.

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
project_root=$(cd "$script_dir/.." && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A126:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.2.6" >&2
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
reference_jar="$reference_root/minecraft/jars/deobfuscated.jar"

build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

cargo build --manifest-path "$project_root/Cargo.toml" --release --bin dump_chunk >/dev/null
rust_dump="$project_root/target/release/dump_chunk"
"$JAVAC_BIN" -cp "$reference_bin" -d "$build_dir" \
    "$project_root/tools/validate_alpha/ReferenceChunkDump.java" \
    "$project_root/tools/validate_alpha/ReferencePopulatedChunkDump.java"

java_classpath="$build_dir:$reference_bin"
if [[ -f "$reference_jar" ]]; then
    java_classpath="$java_classpath:$reference_jar"
fi

seeds=(0 1 -1 12345 987654321 -9223372036854775808)
coordinates=("0 0" "1 -1" "-1 2" "-32 47" "2048 -2049")
checks=0
for populated in 0 1; do
    for seed in "${seeds[@]}"; do
        for coordinate in "${coordinates[@]}"; do
            read -r chunk_x chunk_z <<<"$coordinate"
            rust_output="$build_dir/rust.bin"
            java_output="$build_dir/java.bin"
            if [[ "$populated" == 1 ]]; then
                "$rust_dump" "$seed" "$chunk_x" "$chunk_z" 0 populated a1.2.6 >"$rust_output"
                java_class=net.minecraft.src.ReferencePopulatedChunkDump
            else
                "$rust_dump" "$seed" "$chunk_x" "$chunk_z" 0 normal a1.2.6 >"$rust_output"
                java_class=net.minecraft.src.ReferenceChunkDump
            fi
            "$JAVA_BIN" -cp "$java_classpath" "$java_class" \
                "$seed" "$chunk_x" "$chunk_z" 0 >"$java_output"
            if ! python3 "$project_root/tools/validate/compare_chunk_dumps.py" \
                "$rust_output" "$java_output"; then
                echo "FAIL populated=$populated seed=$seed chunk=($chunk_x,$chunk_z)" >&2
                exit 1
            fi
            checks=$((checks + 1))
        done
    done
done

echo "Validated $checks alpha 1.2.6 chunks."
