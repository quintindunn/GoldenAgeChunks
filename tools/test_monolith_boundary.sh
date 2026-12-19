#!/usr/bin/env bash
set -euo pipefail

# Verify the known alpha monolith coordinate against the first available
# post-monolith reference branches. Alpha 1.2.0 itself is not present as a
# Forgejo branch, so a1.2.3 is the first available compiled reference after
# that removal and is tested together with its direct patch releases.

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ $# -lt 2 ]]; then
    echo "usage: $0 /path/to/a1.0.4 [ /path/to/a1.2.x ... ]" >&2
    exit 2
fi

source "$script_dir/validate/java_runtime.sh"
select_java_runtime 8
build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT

legacy_root=$1
shift
legacy_bin="$legacy_root/minecraft/bin"
[[ -f "$legacy_bin/net/minecraft/src/ChunkProviderGenerate.class" ]] || legacy_bin="$legacy_root/minecraft_server/bin"
mkdir -p "$build_dir/legacy"
"$JAVAC_BIN" -cp "$legacy_bin" -d "$build_dir/legacy" \
    "$script_dir/validate_alpha/ReferenceColumnHeight.java"
legacy_height=$("$JAVA_BIN" -cp "$build_dir/legacy:$legacy_bin" \
    net.minecraft.src.ReferenceColumnHeight 1234 -10050 -1943 0 | awk '{print $1}')
if [[ "$legacy_height" -lt 120 ]]; then
    echo "FAIL legacy monolith height was $legacy_height, expected a tall column" >&2
    exit 1
fi
echo "PASS a1.0.4 monolith at (-10050,-1943): height=$legacy_height"

for reference_root in "$@"; do
    reference_bin="$reference_root/minecraft/bin"
    [[ -f "$reference_bin/net/minecraft/src/ChunkProviderGenerate.class" ]] || reference_bin="$reference_root/minecraft_server/bin"
    class_dir="$build_dir/$(basename "$reference_root")"
    mkdir -p "$class_dir"
    "$JAVAC_BIN" -cp "$reference_bin" -d "$class_dir" \
        "$script_dir/validate_alpha/ReferenceColumnHeight.java"
    height=$("$JAVA_BIN" -cp "$class_dir:$reference_bin" \
        net.minecraft.src.ReferenceColumnHeight 1234 -10050 -1943 0 | awk '{print $1}')
    if [[ "$height" -ge 100 ]]; then
        echo "FAIL $(basename "$reference_root") retained a monolith-like height=$height" >&2
        exit 1
    fi
    echo "PASS $(basename "$reference_root") monolith removed at (-10050,-1943): height=$height"
done
