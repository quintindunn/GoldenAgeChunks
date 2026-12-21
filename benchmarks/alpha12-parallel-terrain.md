# Alpha 1.2 Terrain Parallelization Benchmark

This compares the serial alpha 1.2 terrain path at commit `1bca10e` with the
worker-local parallel path in this change. Both runs used the release build,
seed `12345`, the same benchmark implementation, and the same host. The
benchmark reports wall-clock time per measured iteration; checksums are the
terrain result checksum.

| Version | Workload | Serial median | Parallel median | Checksum |
|---|---|---:|---:|---|
| `a1.2.6` | Exact 4x4 terrain region | 25.125 ms | 7.064 ms | `13613639022472410076` |
| `a1.2.6` | Radius-32 terrain view, LOD 16 | 6700.104 ms | 925.581 ms | `10110729793082440640` |
| `a1.2.6` | Radius-32 terrain view, LOD 4 | 7019.377 ms | 890.652 ms | `1864471330437856168` |

The radius-32 workloads are approximately 7.2x and 7.9x faster respectively,
with identical checksums. The worker count is selected from Rust's available
parallelism and capped by the number of chunks. Population remains ordered and
serial because legacy population RNG and cross-chunk edits must stay exact.
