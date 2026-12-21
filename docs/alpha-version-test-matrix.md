# Alpha version test matrix

Every alpha branch available in the reference repository has a row in this
matrix. A row is either compared byte-for-byte with an implemented Rust
generator or run as a reference-only regression until that version is ported.
Reference-only is intentional: comparing an older or newer algorithm to the
wrong Rust implementation would make the test appear green while hiding a
real version difference.

Run the matrix with:

```sh
bash tools/validate_alpha_matrix.sh VERSION=/path/to/MinecraftVersions-checkout
```

The differential cases use six seeds, five positive/negative chunk locations,
both snow-covered states, unpopulated terrain, and populated terrain. Each
case compares all 32,768 block bytes. The populated comparison therefore
covers every population-backed feature currently represented by the generator:
ores, trees, vegetation, dungeons, liquids, clay, and reeds. The comparator
ignores mismatches involving alpha's water/lava block IDs (8/9 and 10/11),
because the Rust implementation does not simulate the original scheduled
fluid update ticks. It also ignores cobblestone/obsidian reaction blocks only
when they touch a fluid in either array. All other bytes remain strict,
including dungeon blocks.

The matrix also protects two historical placement details that are easy to
regress while sharing population code between releases: leaves count as the
top solid block for alpha snow placement, but remain transparent for sky
visibility checks used by flowers and trees. Those rules are tested through
the compiled-reference matrix rather than inferred from modern Minecraft
behavior.

| Reference branch | Rust target | Coverage |
| --- | --- | --- |
| `a1.0.1_01`, `a1.0.2_01`, `a1.0.2_02`, `a1.0.3` | Reference-only | Full reference harness; port pending |
| `a1.0.4` | `a1.0.4` | Full byte-for-byte terrain and population matrix |
| `a1.0.5-2149`, `a1.0.5_01` | `a1.0.5` | Full byte-for-byte terrain and population matrix |
| `a1.0.6`, `a1.0.6_01`, `a1.0.6_03`, `a1.0.7`, `a1.0.8_01`, `a1.0.9`, `a1.0.10`, `a1.0.11`, `a1.0.12`, `a1.0.13` | Same-named Rust version | Full byte-for-byte terrain and population matrix |
| `a1.0.13_01-1038`, `a1.0.13_01-1444`, `a1.0.14-1603`, `a1.0.14-1659`, `a1.0.16`, `a1.0.16_01`, `a1.0.16_02`, `a1.0.17_03`, `a1.0.17_04`, `a1.1.0-101847`, `a1.1.1`, `a1.1.2`, `a1.1.2_01` | Reference-only | Full reference harness; port or verified alias pending |
| `a1.0.15`, `a1.0.17_02` | Same-named Rust version | Full byte-for-byte terrain and population matrix |
| `a1.2.3` | `a1.2.3` | Full terrain/non-fluid population matrix; biome climate and alpha-specific snow are included |
| `a1.2.3_01-0958`, `a1.2.3_02`, `a1.2.3_04`, `a1.2.5` | No generation change | Source-checked against `a1.2.3`; no separate generator or tests needed |
| `a1.2.6` | `a1.2.6` | Full terrain and population matrix; adds lakes and preserves the alpha 1.2 population RNG sequence |

## Monolith boundary

Monoliths are a terrain-generation anomaly, so they are checked independently
from population. The test uses seed `1234` at world coordinate `(-10050,-1943)`:

```sh
bash tools/test_monolith_boundary.sh \
  /path/to/a1.0.4 \
  /path/to/a1.2.3 \
  /path/to/a1.2.3_01 \
  /path/to/a1.2.3_02 \
  /path/to/a1.2.3_04 \
  /path/to/a1.2.5 \
  /path/to/a1.2.6
```

The known alpha 1.0.4 location must reach height 127. The first available
post-alpha-1.2.0 references must not reach monolith height. The currently
available references show height 63 for all post-removal rows. The repository
does not contain a separate `a1.2.0` checkout, so `a1.2.3` is the first direct
runtime proof available here for the stated alpha 1.2.0 boundary.

## What must be added for a future port

When a reference-only row is implemented, change only its target classification
after the full matrix passes. Add version-specific assertions for any changed
feature or RNG ordering before doing that. A terrain-only source change still
requires both unpopulated and populated checks, because population consumes and
can expose terrain RNG differences. A version with no generation change keeps
its row and its differential checks; it is not silently skipped.
