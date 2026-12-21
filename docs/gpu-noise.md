# Optional GPU noise backend

The project keeps the CPU generator as the authoritative default. GPU use is
an opt-in optimization for zoomed-out terrain rendering, not a requirement for
running the app.

## Current prototype

`src/gpu_noise.rs` contains a WebGPU diagnostic for the first a1.0.4 3-D
Perlin octave field. It is exposed through `probe_noise_gpu` and can be run
with:

```sh
cargo run --release --bin benchmark_gpu_noise
```

The prototype is intentionally not called by the normal generator or the web
API yet. It verifies that the WGSL shader matches an independent scalar f32
reference, including the old Java vertical interpolation cache behavior.

The current benchmark environment reports `llvmpipe`, which is a software
adapter. Its timings are useful for exercising the dispatch and readback path,
but they are not representative of a physical GPU.

## Final backend contract

The eventual generation settings should provide three modes:

- `Cpu`: the default and exact path used for validation, structures, caves,
  feature queries, and any request that needs authoritative block data;
- `Gpu`: explicitly request GPU terrain acceleration, with an automatic CPU
  fallback if WebGPU initialization or an eligible shader path is unavailable;
- `Auto`: an optional convenience mode that chooses GPU only when the runtime
  reports a suitable adapter, otherwise using CPU.

GPU terrain is allowed to use f32 arithmetic for the visual terrain field. The
GPU path must not silently replace exact structure searches or overlay queries:
dungeons, monolith detection, and future structures remain on their exact
query path unless they receive their own validation and backend support.

The web viewer should expose the choice as an optional setting and preserve
the CPU default. A failed GPU request should be visible in diagnostics while
still returning a usable CPU result.

## Acceptance rules

Before the GPU backend is connected to normal map rendering, it needs:

1. a terrain-level comparison against the existing f32 experiment over fixed
   seeds and radius-32 fields;
2. CPU/GPU parity tests for every generated field used by the selected terrain
   version;
3. a benchmark on a real hardware adapter, separate from software adapters;
4. a fallback test proving that an unavailable adapter never breaks CPU map
   generation;
5. explicit handling of overlay and structure requests so no structure can be
   omitted by terrain LOD or GPU batching.
