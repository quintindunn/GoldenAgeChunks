# Minecraft Seed Map

Local Chunkbase-style tooling for early Minecraft world generation, written in Rust.

## First milestone

The current milestone ports the terrain and noise path from the `a1.0.4` branch of the local `MinecraftVersions` repository, verifies the unchanged terrain path through `a1.0.6`, and adds the a1.0.6 population differences. It provides:

- a reusable Rust library for deterministic chunk and rectangular range queries;
- explicit terrain-only and cave-aware generation APIs, so callers do not pay
  for cave carving unless their query requires it;
- numeric and text seed parsing compatible with Java's old string hash behavior;
- a local web viewer with persistent seed input, version selection, world-coordinate navigation with automatic chunk translation, buffered viewport loading, panning, zooming, hover inspection, a chunk grid, and height shading;
- a top-down surface map using the original terrain, cave, and population algorithms;
- a populated-chunk API covering a1.0.4–a1.0.13, a1.0.15, and a1.0.17_02 ores, dungeons, monoliths, trees, flowers,
  mushrooms, clay deposits, reeds, liquid springs, snow placement, a1.0.6 big
  trees, and cactus;
- a feature query API for world-space ore, tree, vegetation, dungeon, monolith,
  clay, reed, and liquid points across arbitrary chunk ranges; the web viewer requests only enabled
  overlay layers and shares the population pass with the surface map;
- staged population execution that stops at the last requested feature stage
  and advances the RNG without materializing irrelevant minable veins when a
  later requested stage still depends on the original RNG sequence;
- an explicit a1.0.4 `snowCovered` setting for the frozen water layer. It defaults to off because the original game stores that world-level flag in `level.dat` rather than deriving it from the seed.

Biomes, slime chunks, Far Lands, additional versions, and other overlays are intentionally separate future milestones.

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

The complete Rust and HTTP API reference is in
[`docs/api.md`](docs/api.md).

The repeatable procedure for adding another Minecraft version is in
[`docs/version-porting.md`](docs/version-porting.md).

The optional GPU noise backend and its CPU fallback contract are documented in
[`docs/gpu-noise.md`](docs/gpu-noise.md). The reusable library defaults to exact
CPU generation; terrain-only web requests use the GPU automatically when a
hardware adapter is available and fall back to CPU otherwise.

The generation API is re-exported from `src/lib.rs` and intentionally uses chunk coordinates; the local viewer is a thin presentation layer that translates user-entered world block coordinates before querying it.

## Code layout

The generator is split by responsibility so new Minecraft versions and query
planners can be added without mixing algorithms together:

- `src/types.rs` contains the public chunk, surface, region, and feature types.
- `src/noise.rs` contains Java-compatible random, trigonometry, and noise code.
- `src/features.rs` extracts surfaces and classifies requested overlays.
- `src/population.rs` contains ores, trees, vegetation, liquids, dungeons, clay,
  and reeds.
- `src/monoliths.rs` contains the noise-only monolith detector.
- `src/generator.rs` coordinates the public chunk, region, and feature APIs.
- `src/terrain.rs` and `src/caves.rs` contain terrain density and cave carving.
- `src/constants.rs`, `src/seed.rs`, and `src/render.rs` contain shared constants,
  seed parsing, and viewer colors.
- `src/lib.rs` is the small public facade; `src/tests.rs` contains generator tests.

The web viewer transfers surface cells as a compact block/height buffer rather
than one JSON object per block, and renders the loaded surface through a single
bitmap so panning does not redraw every block individually.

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

The a1.2.3 mushroom-light option is validated against the original Java
population pipeline with the same representative seeds, coordinates, and
snow states:

```sh
bash tools/validate_a123_mushroom_light.sh /path/to/MinecraftVersions-a1.2.3
```

This runs 60 populated chunk comparisons. The validator keeps the three known
non-mushroom a1.2.3 flower differences explicit and fails on any other block
difference, including a mushroom placement mismatch.

That comparison includes the original population ordering and exact block edits
across chunk borders.

The a1.0.5-2149 and a1.0.5_01 sources have the same `generateTerrain`
implementation as a1.0.4. The a1.0.6 source also keeps that terrain/cave path,
but changes population with big-tree selection, cactus placement, and its snow
lookup. The a1.0.6_01 source changes client-side leaf decay and falling-sand
behavior but does not change generated terrain or population bytes. It is
therefore exposed as a distinct version while sharing the verified a1.0.6
generator path. The a1.0.6_03 source only adjusts client-side leaf decay
bookkeeping and also shares that generation path. The a1.0.7 source changes
client/network and world APIs but leaves terrain and population generation
unchanged, so it shares the same path. The a1.0.8_01 source adds client/entity
code but leaves terrain and population generation unchanged, so it shares that
same path. The dedicated validators protect these compatibility
boundaries, including caves, population, and both snow flag states:

```sh
bash tools/validate_a105.sh /path/to/MinecraftVersions-a1.0.5-reference
bash tools/validate_a106.sh /path/to/MinecraftVersions-a1.0.6
bash tools/validate_a10601.sh /path/to/MinecraftVersions-a1.0.6_01
bash tools/validate_a10603.sh /path/to/MinecraftVersions-a1.0.6_03
bash tools/validate_a107.sh /path/to/MinecraftVersions-a1.0.7
bash tools/validate_a10801.sh /path/to/MinecraftVersions-a1.0.8_01
bash tools/validate_a109.sh /path/to/MinecraftVersions-a1.0.9
bash tools/validate_a1010.sh /path/to/MinecraftVersions-a1.0.10
bash tools/validate_a1011.sh /path/to/MinecraftVersions-a1.0.11
bash tools/validate_a1012.sh /path/to/MinecraftVersions-a1.0.12
bash tools/validate_a1013.sh /path/to/MinecraftVersions-a1.0.13
bash tools/validate_a1015.sh /path/to/MinecraftVersions-a1.0.15
bash tools/validate_a1017_02.sh /path/to/MinecraftVersions-a1.0.17_02
```

The a1.0.11 validator checks its clay and reed population passes against the
matching compiled reference branch. a1.0.12 has no terrain or population
changes relative to a1.0.11, and its validator independently confirms that.

The a1.0.13 validator checks the unchanged terrain, cave, and population paths
against the a1.0.13 compiled reference using Java 8. Its source changes are
limited to client, network, and session-lock behavior.

The a1.0.15 validator checks the shared terrain and non-dungeon population
paths plus the changed dungeon population count against the a1.0.15 compiled
reference using Java 8. Its `ChunkProviderGenerate` population pass makes
eight dungeon attempts instead of four.

a1.0.17_02 is selectable and shares the verified a1.0.15 terrain, cave, and
population implementation. Its reference source extracts cave generation into
`MapGenBase`/`MapGenCaves` without changing generated chunk bytes. Its dedicated
validator compares terrain-only and populated chunks against the compiled
reference using Java 8.

The a1.0.5 and a1.0.6 population passes use the newer top-solid-or-liquid snow
lookup. a1.0.6 also selects the original big-tree generator on 10% of
population passes and adds its cactus pass. These differences are isolated
behind the version-aware population mode.

## Version benchmarks

Run the ten-workload version benchmark with:

```sh
cargo run --release --bin benchmark_versions
```

The recorded a1.0.4, a1.0.5-2149, a1.0.6, a1.0.6_01, a1.0.6_03, a1.0.7, a1.0.8_01, a1.0.9, a1.0.10, a1.0.11, a1.0.12, a1.0.13, a1.0.15, and a1.0.17_02 results are in
[`benchmarks/version-benchmarks.md`](benchmarks/version-benchmarks.md).

The web/API benchmark covers the radius-32 terrain and overlay request paths:

```sh
cargo run --release --bin benchmark_web
```

Its latest measurements are recorded in
[`benchmarks/web-api-benchmarks.md`](benchmarks/web-api-benchmarks.md).
