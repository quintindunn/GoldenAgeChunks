#!/usr/bin/env bash
set -euo pipefail

# Validate a1.0.13 against its compiled reference. Its terrain, cave, and
# population sources are unchanged from a1.0.12, but the version remains
# independently selectable and is checked against its own compiled classes.
script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
reference_root=${1:-${MINECRAFT_VERSIONS_A1013:-}}
if [[ -z "$reference_root" ]]; then
    echo "usage: $0 /path/to/MinecraftVersions-a1.0.13" >&2
    exit 2
fi

bash "$script_dir/validate_a106.sh" "$reference_root" a1.0.13
