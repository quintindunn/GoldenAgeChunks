# Minecraft Seed Map

Local Chunkbase-style tooling for early Minecraft world generation, written in Rust.

## First milestone

The current milestone ports the terrain and noise path from the `a1.0.4` branch of the local `MinecraftVersions` repository. It also verifies that the next `a1.0.5-2149` terrain implementation is unchanged, so both versions can share this terrain path while later population differences remain isolated. It provides:

- a reusable Rust library for deterministic chunk and rectangular range queries;
- explicit terrain-only and cave-aware generation APIs, so callers do not pay
  for cave carving unless their query requires it;
- numeric and text seed parsing compatible with Java's old string hash behavior;
- a local web viewer with persistent seed input, version selection, world-coordinate navigation with automatic chunk translation, buffered viewport loading, panning, zooming, hover inspection, a chunk grid, and height shading;
- a top-down surface map using the original terrain, cave, and population algorithms;
- a distant overview renderer that uses a deliberately approximate packed
  terrain tile at high LOD, avoiding 3D density, caves, and population work;
- a populated-chunk API covering a1.0.4 ores, dungeons, trees, flowers, mushrooms,
  liquid springs, and snow placement;
- a feature query API for world-space ore, tree, vegetation, dungeon, and liquid
  points across arbitrary chunk ranges; the web viewer requests only enabled
  overlay layers and shares the population pass with the surface map;
- staged population execution that stops at the last requested feature stage
  and advances the RNG without materializing irrelevant minable veins when a
  later requested stage still depends on the original RNG sequence;
- an explicit a1.0.4 `snowCovered` setting for the frozen water layer. It defaults to off because the original game stores that world-level flag in `level.dat` rather than deriving it from the seed.

Biomes, slime chunks, additional versions, and other overlays are intentionally
separate future milestones. Monolith and Far Lands colors are available in the
approximate distant overview; exact block-level support remains future work.

## Run locally

You need a recent Rust toolchain. From this directory:

```sh
cargo run --release
```

Then open <http://127.0.0.1:7878>.

Run the library tests with:

```sh
cargo test
```

The generation API is re-exported from `src/lib.rs` and intentionally uses chunk coordinates; the local viewer is a thin presentation layer that translates user-entered world block coordinates before querying it.

## Code layout

The generator is split by responsibility so new Minecraft versions and query
planners can be added without mixing algorithms together:

- `src/types.rs` contains the public chunk, surface, region, and feature types.
- `src/noise.rs` contains Java-compatible random, trigonometry, and noise code.
- `src/features.rs` extracts surfaces and classifies requested overlays.
- `src/population.rs` contains ores, trees, vegetation, liquids, and dungeons.
- `src/generator.rs` coordinates the public chunk, region, and feature APIs.
- `src/terrain.rs` and `src/caves.rs` contain terrain density and cave carving.
- `src/constants.rs`, `src/seed.rs`, and `src/render.rs` contain shared constants,
  seed parsing, and viewer colors.
- `src/lib.rs` is the small public facade; `src/tests.rs` contains generator tests.

The web viewer transfers surface cells as a compact block/height buffer rather
than one JSON object per block, and renders the loaded surface through a single
bitmap so panning does not redraw every block individually. At `LOD >= 8`, the
web endpoint uses the approximate overview path. Exact terrain remains
available through `generate_terrain_view`, and structure overlays such as
dungeons are queried over the full requested range rather than decimated.

## Differential validation

The full block array can be compared byte-for-byte with the original a1.0.4
generator when the local reference checkout is available. This validates both
terrain noise and surface replacement, including negative chunk coordinates and
the `snowCovered` flag:

```sh
bash tools/validate_a104.sh /path/to/MinecraftVersions-a1.0.4
```

The script compiles a tiny adapter against the reference checkout's existing
`minecraft/bin` classes, builds the Rust dump helper, and compares exact 32,768
byte chunk arrays. It only reads the reference checkout and does not modify or
push to Forgejo. `a1.0.4` validation requires Java 8; set `REFERENCE_JAVA_HOME`
if Java 8 is not installed in a standard location. The shared
`tools/validate/java_runtime.sh` selector lets each future game-version
validator declare its own required Java major instead of inheriting the system
default.

To validate the full populated world pipeline, run:

```sh
bash tools/validate_a104_population.sh /path/to/MinecraftVersions-a1.0.4
```

That comparison includes the original population ordering and exact block edits
across chunk borders.

The a1.0.5-2149 and a1.0.5_01 sources have the same `generateTerrain`
implementation as a1.0.4. The dedicated validator protects that compatibility
against either next-version reference, including caves and both snow flag
states:

```sh
bash tools/validate_a105.sh /path/to/MinecraftVersions-a1.0.5-reference
```

The a1.0.5 population pass changes snow placement lookup, but it does not
change terrain generation. That population-specific change will be added when
the version's population API is promoted rather than being mixed into the
shared terrain implementation.

## Version benchmarks

Run the ten-workload version benchmark with:

```sh
cargo run --release --bin benchmark_versions
```

The recorded a1.0.4 and a1.0.5-2149 results are in
[`benchmarks/version-benchmarks.md`](benchmarks/version-benchmarks.md).
