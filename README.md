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
