#!/usr/bin/env bash
set -euo pipefail

# Validate a1.0.6_03 against its compiled reference. The generation code is
# intentionally shared with a1.0.6 after source and byte-for-byte comparison.
reference_root=${1:-${MINECRAFT_VERSIONS_A10603:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.6_03" >&2
    exit 2
fi

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
bash "$script_dir/validate_a106.sh" "$reference_root" a1.0.6_03
