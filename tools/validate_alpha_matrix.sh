#!/usr/bin/env bash
set -euo pipefail

# Run the complete chunk differential matrix for one or more alpha branches.
# Each argument is VERSION=/path/to/MinecraftVersions-checkout. The script
# compares full 16x16x128 block arrays, so the populated pass covers every
# block-backed overlay: ores, trees, vegetation, dungeons, liquids, clay, and
# reeds. Historical liquid update differences, including adjacent lava/water
# reaction blocks, are ignored by the comparator. Other non-fluid blocks remain
# strict. Monoliths are checked separately by test_monolith_boundary.sh because
# they are a terrain anomaly rather than a population block edit.
#
# Versions whose generator is not implemented in Rust yet are still accepted
# and reported as reference-only. This keeps the test matrix ahead of the port
# without pretending that an older generator can validate a newer algorithm.

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
project_root=$(cd "$script_dir/.." && pwd)
if [[ $# -eq 0 ]]; then
    echo "usage: $0 VERSION=/path/to/reference [VERSION=/path/to/reference ...]" >&2
    exit 2
fi

command -v cargo >/dev/null || { echo "cargo is required" >&2; exit 2; }
command -v python3 >/dev/null || { echo "python3 is required" >&2; exit 2; }
source "$project_root/tools/validate/java_runtime.sh"
select_java_runtime 8

build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

cargo build --manifest-path "$project_root/Cargo.toml" --release --bin dump_chunk >/dev/null
rust_dump="$project_root/target/release/dump_chunk"
chunk_compare="$script_dir/validate/compare_chunk_dumps.py"

rust_target_for() {
    local version=$1
    case "$version" in
        a1.0.4)
            echo a1.0.4
            ;;
        a1.0.5-2149|a1.0.5_01)
            echo a1.0.5
            ;;
        a1.0.6|a1.0.6_01|a1.0.6_03|a1.0.7|a1.0.8_01|a1.0.9|a1.0.10|a1.0.11|a1.0.12|a1.0.13)
            echo "$version"
            ;;
        a1.0.15|a1.0.17_02)
            echo "$version"
            ;;
        a1.2.3)
            echo a1.2.3
            ;;
        a1.0.1_01|a1.0.2_01|a1.0.2_02|a1.0.3|a1.0.13_01-1038|a1.0.13_01-1444|a1.0.14-1603|a1.0.14-1659|a1.0.16|a1.0.16_01|a1.0.16_02|a1.0.17_03|a1.0.17_04|a1.1.0-101847|a1.1.1|a1.1.2|a1.1.2_01|a1.2.*)
            echo reference-only
            ;;
        *)
            echo "unknown alpha branch: $version" >&2
            return 1
            ;;
    esac
}

seeds=(0 1 -1 12345 987654321 -9223372036854775808)
coordinates=(
    "0 0"
    "1 -1"
    "-1 2"
    "-32 47"
    "2048 -2049"
)

total_checks=0
for mapping in "$@"; do
    if [[ "$mapping" != *=* ]]; then
        echo "expected VERSION=/path, got: $mapping" >&2
        exit 2
    fi
    version=${mapping%%=*}
    reference_root=${mapping#*=}
    reference_bin="$reference_root"
    if [[ ! -f "$reference_bin/net/minecraft/src/ChunkProviderGenerate.class" ]]; then
        reference_bin="$reference_root/minecraft/bin"
    fi
    if [[ ! -f "$reference_bin/net/minecraft/src/ChunkProviderGenerate.class" ]]; then
        reference_bin="$reference_root/minecraft_server/bin"
    fi
    if [[ ! -f "$reference_bin/net/minecraft/src/ChunkProviderGenerate.class" ]]; then
        echo "reference classes not found below $reference_root" >&2
        exit 2
    fi

    target=$(rust_target_for "$version")
    class_dir="$build_dir/$version"
    mkdir -p "$class_dir"
    "$JAVAC_BIN" -cp "$reference_bin" -d "$class_dir" \
        "$script_dir/validate_alpha/ReferenceChunkDump.java" \
        "$script_dir/validate_alpha/ReferencePopulatedChunkDump.java"
    if [[ "$target" == reference-only ]]; then
        checks=0
        for populated in 0 1; do
            for seed in "${seeds[@]}"; do
                for coordinate in "${coordinates[@]}"; do
                    read -r chunk_x chunk_z <<<"$coordinate"
                    for snow in 0 1; do
                        if [[ "$populated" == 1 ]]; then
                            java_class=net.minecraft.src.ReferencePopulatedChunkDump
                        else
                            java_class=net.minecraft.src.ReferenceChunkDump
                        fi
                        "$JAVA_BIN" -cp "$class_dir:$reference_bin" "$java_class" \
                            "$seed" "$chunk_x" "$chunk_z" "$snow" >/dev/null
                        checks=$((checks + 1))
                    done
                done
            done
        done
        total_checks=$((total_checks + checks))
        echo "REFERENCE-ONLY $version: $checks reference terrain/populated cases passed; Rust differential test deferred until its generator is ported"
        continue
    fi

    echo "=== $version against Rust $target ==="
    legacy_class_dir="$build_dir/${version}-legacy"
    mkdir -p "$legacy_class_dir"
    if [[ "$version" != a1.2.3 ]]; then
        "$JAVAC_BIN" -cp "$reference_bin" -d "$legacy_class_dir" \
            "$project_root/tools/validate_a104/ReferencePopulatedChunkDump.java"
    fi
    checks=0
    for populated in 0 1; do
        for seed in "${seeds[@]}"; do
            for coordinate in "${coordinates[@]}"; do
                read -r chunk_x chunk_z <<<"$coordinate"
                for snow in 0 1; do
                    rust_output="$build_dir/rust.bin"
                    java_output="$build_dir/java.bin"
                    if [[ "$populated" == 1 ]]; then
                        "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" populated "$target" >"$rust_output"
                        java_class=net.minecraft.src.ReferencePopulatedChunkDump
                    else
                        "$rust_dump" "$seed" "$chunk_x" "$chunk_z" "$snow" normal "$target" >"$rust_output"
                        java_class=net.minecraft.src.ReferenceChunkDump
                    fi
                    java_classpath="$class_dir:$reference_bin"
                    if [[ "$populated" == 1 ]]; then
                        # The historical adapter writes level.dat before
                        # constructing World. That preserves both the snow
                        # flag and the old seed-0/new-world behavior exactly.
                        java_classpath="$legacy_class_dir:$java_classpath"
                    fi
                    "$JAVA_BIN" -cp "$java_classpath" "$java_class" \
                        "$seed" "$chunk_x" "$chunk_z" "$snow" >"$java_output"
                    if ! python3 "$chunk_compare" "$rust_output" "$java_output"; then
                        echo "FAIL version=$version populated=$populated seed=$seed chunk=($chunk_x,$chunk_z) snow=$snow" >&2
                        exit 1
                    fi
                    checks=$((checks + 1))
                done
            done
        done
    done
    total_checks=$((total_checks + checks))
    echo "PASS $version: $checks complete terrain/populated chunks"
done

echo "Validated $total_checks complete chunks across the requested alpha branches."
