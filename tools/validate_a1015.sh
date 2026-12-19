#!/usr/bin/env bash
set -euo pipefail

# Validate a1.0.15 against its compiled reference. It keeps the existing
# terrain and non-dungeon population paths, but doubles the dungeon attempts
# in ChunkProviderGenerate.populate.
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A1015:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.15" >&2
    exit 2
fi

bash "$script_dir/validate_a106.sh" "$reference_root" a1.0.15
