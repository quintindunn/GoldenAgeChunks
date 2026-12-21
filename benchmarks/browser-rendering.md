# Browser Rendering Benchmarks

These measurements were taken in the local in-app browser using seed `0`,
version `a1.0.4`, exact terrain LOD, and an 864×864-block loaded region. The
profiling hooks were query-gated and removed after the measurements.

| Stage | Before | After | Change |
|---|---:|---:|---:|
| Base64 decode | 133.0 ms | 9.0 ms | 93.2% faster |
| Decode + cell layout preparation | 138.5 ms | 9.2 ms | 93.4% faster |
| Bitmap rebuild | 45.4 ms | 6.5 ms | 85.7% faster |
| Canvas draw | 0.7 ms | 0.7 ms | unchanged |

The optimization decodes the row-major payload directly into an interleaved
typed array, eliminating the intermediate block/height copies. Bitmap colors
are selected from precomputed flat and height-shaded palettes, and the canvas
image buffer is filled through a `Uint32Array`. The legacy chunk-major payload
continues to use its compatibility remap path.
