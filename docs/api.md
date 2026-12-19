# API reference

The project exposes two APIs:

- a Rust library for fast in-process generation and queries;
- a small local HTTP API used by the web viewer.

All currently supported versions share the verified a1.0.4 terrain/cave path.
Population behavior is version-aware: a1.0.5 uses its snow-placement change,
a1.0.6 and a1.0.6_01 additionally support big trees and cactus generation;
a1.0.6_01 has the same generated chunk bytes as a1.0.6, despite its separate
client-side leaf-decay changes.

## Rust API

Add the library from this repository and import the public types from the
`seedmap` crate:

```rust
use seedmap::{A104TerrainGenerator, FeatureLayer, MinecraftVersion};

let mut generator = A104TerrainGenerator::new(12345);
let chunk = generator.generate_terrain_chunk_blocks(0, 0);
let dungeons = generator.query_features(
    -32,
    -32,
    64,
    64,
    &[FeatureLayer::Dungeons],
);
```

The generator is stateful and methods take `&mut self`, but queries are
deterministic and may be made in any order. Coordinates passed to generation
methods are chunk coordinates, not block coordinates. Chunk `(x, z)` covers
world blocks `x * 16..x * 16 + 15` and `z * 16..z * 16 + 15`.

### Construction

```rust
pub fn A104TerrainGenerator::new(world_seed: i64) -> Self
pub fn A104TerrainGenerator::with_snow_covered(
    world_seed: i64,
    snow_covered: bool,
) -> Self
pub fn A104TerrainGenerator::with_version(
    world_seed: i64,
    version: MinecraftVersion,
    snow_covered: bool,
) -> Self
```

`new` creates a normal world. `with_snow_covered` reproduces the old
world-level `snowCovered` setting when it is known from a save. Use
`with_version` when population behavior must match a specific supported
version; terrain-only methods remain shared where the reference versions have
identical terrain code.

Supported version values are `MinecraftVersion::A104`, `A105`, `A106`, and
`A10601`.

### Chunk generation

```rust
pub fn generate_terrain_chunk_blocks(&mut self, chunk_x: i32, chunk_z: i32)
    -> ChunkBlocks
pub fn generate_chunk_blocks(&mut self, chunk_x: i32, chunk_z: i32)
    -> ChunkBlocks
pub fn generate_populated_chunk(&mut self, chunk_x: i32, chunk_z: i32)
    -> ChunkBlocks
```

- `generate_terrain_chunk_blocks`: terrain and surface replacement; no caves
  or population.
- `generate_chunk_blocks`: terrain, surface replacement, and caves.
- `generate_populated_chunk`: terrain, caves, and the population pass.

`ChunkBlocks.blocks` contains 32,768 block IDs using the original layout:

```text
(local_x << 11) | (local_z << 7) | y
```

where `local_x` and `local_z` are `0..15`, and `y` is `0..127`.

### Surface generation

```rust
pub fn generate_terrain_surface(&mut self, chunk_x: i32, chunk_z: i32)
    -> ChunkSurface
pub fn generate_chunk_surface(&mut self, chunk_x: i32, chunk_z: i32)
    -> ChunkSurface
pub fn generate_populated_surface(&mut self, chunk_x: i32, chunk_z: i32)
    -> ChunkSurface
pub fn generate_terrain_region(
    &mut self, min_chunk_x: i32, min_chunk_z: i32,
    width_chunks: u32, depth_chunks: u32,
) -> SurfaceRegion
pub fn generate_region(
    &mut self, min_chunk_x: i32, min_chunk_z: i32,
    width_chunks: u32, depth_chunks: u32,
) -> SurfaceRegion
pub fn generate_populated_region(
    &mut self, min_chunk_x: i32, min_chunk_z: i32,
    width_chunks: u32, depth_chunks: u32,
) -> SurfaceRegion
pub fn generate_terrain_view(
    &mut self, min_chunk_x: i32, min_chunk_z: i32,
    width_chunks: u32, depth_chunks: u32, sample_step: u32,
) -> SurfaceView
```

`SurfaceCell` contains absolute world `x`/`z`, the top non-air `height`, and
the top `block_id`. `generate_terrain_view` returns only columns at the
requested sample interval; it does not run caves or population. Use a
`sample_step` of `1` when every surface column is required.

### Feature queries

Available layers are:

```rust
FeatureLayer::Ores
FeatureLayer::Trees
FeatureLayer::Vegetation
FeatureLayer::Dungeons
FeatureLayer::Liquids
```

```rust
pub fn query_chunk_features(
    &mut self, chunk_x: i32, chunk_z: i32,
    layers: &[FeatureLayer],
) -> FeatureRegion
pub fn query_features(
    &mut self, min_chunk_x: i32, min_chunk_z: i32,
    width_chunks: u32, depth_chunks: u32,
    layers: &[FeatureLayer],
) -> FeatureRegion
pub fn query_features_sampled(
    &mut self, min_chunk_x: i32, min_chunk_z: i32,
    width_chunks: u32, depth_chunks: u32,
    layers: &[FeatureLayer], chunk_stride: u32,
) -> FeatureRegion
```

`FeaturePoint` uses absolute world block coordinates and includes `y` and the
original block ID. `query_features` searches the complete requested rectangle.
`query_features_sampled` decimates non-structure overlays, but dungeons are
always queried over the complete rectangle so a structure cannot disappear
because of a visual LOD setting.

For a query that needs only dungeons, use `query_features` with
`&[FeatureLayer::Dungeons]`; it uses the structure-specific path and avoids
unrelated population work.

## HTTP API

Run the local server with:

```sh
cargo run --release --bin seedmap
```

It listens on `http://127.0.0.1:7878`. Set `PORT` to use another local port.
The HTTP server is intentionally local and is not an external service.

### Common query parameters

`/map` and `/features` accept these parameters:

| Parameter | Default | Meaning |
|---|---:|---|
| `seed` | `0` | Numeric or text world seed. |
| `version` | `a1.0.4` | `a1.0.4`, `a1.0.5`, `a1.0.6`, `a1.0.6_01`, or alias `a1.0.5-2149`. Unknown values fall back to `a1.0.4`. |
| `x` | `0` | Center chunk X coordinate. |
| `z` | `0` | Center chunk Z coordinate. |
| `radius` | `4` | Half-width/half-depth in chunks; clamped to `1..256`. The result is `2 * radius` chunks wide and deep. |
| `layers` | endpoint-specific | Comma-separated feature layers. |
| `snow` | off | `snow=1` or `snow=true` enables the snow-covered world setting. |
| `feature_stride` | `1` or `lod` | Sampling stride for non-structure overlays; clamped to `1..64`. |

`/map` also accepts `lod`, defaulting to `1` and clamped to `1..16`. At `lod=1`
the response contains every surface column. At larger values it contains one
surface sample per `lod` world blocks. Terrain LOD never makes dungeon queries
incomplete.

### `GET /map`

Example exact terrain-only request:

```text
/map?seed=12345&version=a1.0.4&x=0&z=0&radius=2&layers=&lod=1
```

Example sampled map with exact dungeon overlay points:

```text
/map?seed=12345&version=a1.0.5&x=0&z=0&radius=32&layers=dungeons&lod=16&feature_stride=16
```

The a1.0.6 version is selected the same way:

```text
/map?seed=12345&version=a1.0.6&x=0&z=0&radius=2&layers=trees,vegetation&lod=1
```

The a1.0.6_01 version is also selectable. It intentionally shares the
verified a1.0.6 generation implementation because the reference branch's
changes do not affect generated chunk bytes:

```text
/map?seed=12345&version=a1.0.6_01&x=0&z=0&radius=2&layers=trees,vegetation&lod=1
```

The response has this shape:

```json
{
  "min_x": -32,
  "min_z": -32,
  "width": 1024,
  "depth": 1024,
  "sample_step": 16,
  "sample_width": 64,
  "sample_depth": 64,
  "cells_packed": "...base64...",
  "features": [
    {"layer":"dungeons", "x":12, "y":48, "z":-7, "b":52}
  ]
}
```

`min_x` and `min_z` are the minimum chunk coordinates. `width` and `depth`
are world-block dimensions. `cells_packed` is base64-encoded binary data with
two bytes per returned cell: `block_id`, then `height`.

For `lod=1`, cells are ordered by chunk Z, chunk X, local Z, local X. For a
sampled response, cells are row-major by sampled Z then sampled X. The
`features` array contains absolute world block coordinates.

When `layers` is omitted, `/map` requests terrain only. When layers are
enabled, the endpoint runs only the population stages needed by those layers.

### `GET /features`

Example exact dungeon search centered on chunk `(0, 0)` across a 64×64 chunk
square:

```text
/features?seed=12345&version=a1.0.4&x=0&z=0&radius=32&layers=dungeons
```

The response is:

```json
{
  "min_x": -32,
  "min_z": -32,
  "width": 1024,
  "depth": 1024,
  "features": [
    {"layer":"dungeons", "x":12, "y":48, "z":-7, "b":52}
  ]
}
```

If `layers` is omitted, all currently supported layers are requested. Use an
explicit comma-separated list to avoid generating unrelated features. The
HTTP endpoint returns JSON strings directly because this is a small local
server; callers that need maximum throughput should use the Rust API instead.
