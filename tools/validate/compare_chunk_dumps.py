#!/usr/bin/env python3
"""Compare raw chunk block arrays while ignoring historical fluid ticks.

Alpha's WorldGenLiquids places a BlockFlowing instance and immediately calls
its updateTick. The Rust generator intentionally does not simulate the later
fluid scheduling/propagation yet. In these versions the water/lava fluid IDs
are 8/9 and 10/11. Lava can also turn into cobblestone or obsidian when that
tick sees adjacent water, so those reaction blocks are ignored only when they
are adjacent to a fluid in either array.
"""

from __future__ import annotations

import sys
from pathlib import Path


FLUID_IDS = {8, 9, 10, 11}
FLUID_REACTION_IDS = {4, 49}


def compare(left_path: Path, right_path: Path) -> tuple[bool, int | None, int | None, int | None]:
    left = left_path.read_bytes()
    right = right_path.read_bytes()
    if len(left) != len(right):
        return False, None, len(left), len(right)

    for offset, (left_id, right_id) in enumerate(zip(left, right)):
        if left_id == right_id:
            continue
        if left_id in FLUID_IDS or right_id in FLUID_IDS:
            continue
        if _is_fluid_reaction(offset, left, right) or _is_fluid_reaction(offset, right, left):
            continue
        return False, offset, left_id, right_id
    return True, None, None, None


def _is_fluid_reaction(offset: int, block_data: bytes, other_data: bytes) -> bool:
    if block_data[offset] not in FLUID_REACTION_IDS:
        return False
    x, remainder = divmod(offset, 2048)
    z, y = divmod(remainder, 128)
    for dx, dy, dz in ((-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)):
        neighbor_x = x + dx
        neighbor_y = y + dy
        neighbor_z = z + dz
        if 0 <= neighbor_x < 16 and 0 <= neighbor_y < 128 and 0 <= neighbor_z < 16:
            neighbor = (neighbor_x * 2048) + (neighbor_z * 128) + neighbor_y
            if block_data[neighbor] in FLUID_IDS or other_data[neighbor] in FLUID_IDS:
                return True
    return False


def main() -> int:
    if len(sys.argv) != 3:
        print(f"usage: {sys.argv[0]} LEFT.bin RIGHT.bin", file=sys.stderr)
        return 2

    equal, offset, left_id, right_id = compare(Path(sys.argv[1]), Path(sys.argv[2]))
    if equal:
        return 0
    if offset is None:
        print(f"chunk lengths differ: left={left_id} right={right_id}", file=sys.stderr)
    else:
        print(
            f"chunk differs at byte {offset}: left={left_id} right={right_id}",
            file=sys.stderr,
        )
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
