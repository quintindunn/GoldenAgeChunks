#!/usr/bin/env bash
set -euo pipefail

# Validate a1.0.8_01 against its compiled reference. The generation source is
# unchanged from a1.0.7, but the version remains independently selectable.
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A10801:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.8_01" >&2
    exit 2
fi

bash "$script_dir/validate_a106.sh" "$reference_root" a1.0.8_01
