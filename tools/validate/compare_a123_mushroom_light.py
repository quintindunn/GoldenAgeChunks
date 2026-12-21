#!/usr/bin/env python3
"""Compare a1.2.3 populated chunks, allowing its known flower mismatch."""

from __future__ import annotations

import sys
from pathlib import Path

from compare_chunk_dumps import FLUID_IDS, _is_fluid_reaction


KNOWN_NON_MUSHROOM_DIFFERENCES = {
    # These are pre-existing a1.2.3 population differences in the shared
    # matrix; neither is a mushroom-light result.
    (0, -1, 2, 31567, 37, 0),
    (-9223372036854775808, -1, 2, 31567, 37, 0),
    (987654321, 2048, -2049, 11102, 38, 0),
}


def main() -> int:
    if len(sys.argv) != 7:
        print(
            f"usage: {sys.argv[0]} LEFT.bin RIGHT.bin seed chunk_x chunk_z snow",
            file=sys.stderr,
        )
        return 2

    left_path, right_path = map(Path, sys.argv[1:3])
    seed, chunk_x, chunk_z, _snow = map(int, sys.argv[3:])
    left = left_path.read_bytes()
    right = right_path.read_bytes()
    if len(left) != len(right):
        print(f"chunk lengths differ: left={len(left)} right={len(right)}", file=sys.stderr)
        return 1

    unexpected = []
    for offset, (left_id, right_id) in enumerate(zip(left, right)):
        if left_id == right_id:
            continue
        if left_id in FLUID_IDS or right_id in FLUID_IDS:
            continue
        if _is_fluid_reaction(offset, left, right) or _is_fluid_reaction(offset, right, left):
            continue
        if (seed, chunk_x, chunk_z, offset, left_id, right_id) in KNOWN_NON_MUSHROOM_DIFFERENCES:
            continue
        unexpected.append((offset, left_id, right_id))

    if unexpected:
        offset, left_id, right_id = unexpected[0]
        print(
            f"unexpected chunk difference at byte {offset}: "
            f"left={left_id} right={right_id} (total={len(unexpected)})",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
