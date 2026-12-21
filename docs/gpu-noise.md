# Optional GPU noise backend

The project keeps the CPU generator as the authoritative default for exact
library and feature-query work. Terrain-only web requests automatically use a
hardware GPU when available, with CPU fallback, so GPU use is not a requirement
for running the app.

## Current prototype

`src/gpu_noise.rs` contains a WebGPU diagnostic for the first a1.0.4 3-D
Perlin octave field. It is exposed through `probe_noise_gpu` and can be run
with:

```sh
cargo run --release --bin benchmark_gpu_noise
```

The normal generator uses the same backend for terrain-only surface/view
requests. The web API selects `Auto` only when no population overlays are
requested; populated generation and feature queries remain on CPU. The shader
matches an independent scalar f32 reference, including the old Java vertical
interpolation cache behavior.

The current benchmark environment reports `llvmpipe`, which is a software
adapter. Its timings are useful for exercising the dispatch and readback path,
but they are not representative of a physical GPU.

## Final backend contract

The eventual generation settings should provide three modes:

- `Cpu`: the exact path used for validation, structures, caves,
  feature queries, and any request that needs authoritative block data;
- `Gpu`: explicitly request GPU terrain acceleration, with an automatic CPU
  fallback if WebGPU initialization or an eligible shader path is unavailable;
- `Auto`: the web viewer's default terrain-only mode. It chooses GPU when the
  runtime reports a suitable hardware adapter, otherwise using CPU.

GPU terrain is allowed to use f32 arithmetic for the visual terrain field. The
GPU path must not silently replace exact structure searches or overlay queries:
dungeons, monolith detection, and future structures remain on their exact
query path unless they receive their own validation and backend support.

The reusable library keeps CPU as its constructor default so differential
validators remain exact and deterministic. A failed GPU request returns a
usable CPU result. `SEEDMAP_ALLOW_SOFTWARE_GPU=1` exists only for local shader
testing; normal automatic selection rejects software adapters such as
`llvmpipe`.

## Acceptance rules

The remaining hardening work for the GPU backend is:

1. a terrain-level comparison against the existing f32 experiment over fixed
   seeds and radius-32 fields;
2. CPU/GPU parity tests for every generated field used by the selected terrain
   version;
3. a benchmark on a real hardware adapter, separate from software adapters;
4. a fallback test proving that an unavailable adapter never breaks CPU map
   generation;
5. explicit handling of overlay and structure requests so no structure can be
   omitted by terrain LOD or GPU batching.
