#!/usr/bin/env bash
set -euo pipefail

# Validate a1.0.11 against its compiled reference. This release adds clay and
# reed population passes after the a1.0.10 terrain/cave path.
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A1011:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.11" >&2
    exit 2
fi

bash "$script_dir/validate_a106.sh" "$reference_root" a1.0.11
