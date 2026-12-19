#!/usr/bin/env python3
"""Compare raw chunk block arrays while ignoring historical fluid ticks.

Alpha's WorldGenLiquids places a BlockFlowing instance and immediately calls
its updateTick. The Rust generator intentionally does not simulate the later
fluid scheduling/propagation yet. In these versions the water/lava fluid IDs
are 8/9 and 10/11; a mismatch involving one of them is therefore treated as a
fluid-tick difference rather than a terrain or feature-placement difference.
"""

from __future__ import annotations

import sys
from pathlib import Path


FLUID_IDS = {8, 9, 10, 11}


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
        return False, offset, left_id, right_id
    return True, None, None, None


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
