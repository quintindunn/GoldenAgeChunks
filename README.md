# Minecraft Seed Map

Local Chunkbase-style tooling for early Minecraft world generation, written in Rust.

## First milestone

The current milestone ports the terrain and noise path from the `a1.0.4` branch of the local `MinecraftVersions` repository. It provides:

- a reusable Rust library for deterministic chunk and rectangular range queries;
- numeric and text seed parsing compatible with Java's old string hash behavior;
- a local web viewer with seed input, version selection, world-coordinate navigation with automatic chunk translation, panning, zooming, a chunk grid, and height shading;
- a top-down surface map using the original terrain noise and surface-replacement algorithms;
- an explicit a1.0.4 `snowCovered` setting for the frozen water layer. It defaults to off because the original game stores that world-level flag in `level.dat` rather than deriving it from the seed.

Caves, biomes, structures, slime chunks, monoliths, Far Lands, additional versions, and other overlays are intentionally separate future milestones.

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

The generation API is in `src/lib.rs` and intentionally uses chunk coordinates; the local viewer is a thin presentation layer that translates user-entered world block coordinates before querying it.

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
