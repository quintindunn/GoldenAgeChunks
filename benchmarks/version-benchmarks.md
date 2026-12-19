# Minecraft Seed Map Version Benchmarks

Recorded 2026-12-18 with Rust `1.99.1` on Linux `7.0.0-48-generic x86_64`.

- Seed: `12345`
- Command: `cargo run --release --bin benchmark_versions`
- Each case ran one warmup followed by the measured iterations below.
- Times are local wall-clock milliseconds; lower is better.
- a1.0.5-2149 is currently routed through the verified shared a1.0.4 terrain implementation because its terrain source is unchanged.

## Workloads

| # | Case | Workload |
|---:|---|---|
| 1 | `terrain_chunk_origin` | One terrain-only chunk at (0, 0) |
| 2 | `terrain_chunk_negative_far` | One terrain-only chunk at (-2048, 2049) |
| 3 | `terrain_region_4x4_exact` | Exact terrain surface for a 4x4 chunk region |
| 4 | `cave_chunk_origin` | One full terrain+cave chunk at (0, 0) |
| 5 | `terrain_view_radius32_lod16` | Radius-32 sampled terrain view at 16-block sampling |
| 6 | `terrain_view_radius32_lod4` | Radius-32 sampled terrain view at 4-block sampling |
| 7 | `populated_chunk_all_stages` | One fully populated chunk at (0, 0) |
| 8 | `dungeon_query_radius32` | Exact dungeon search across a 64x64 chunk square |
| 9 | `ore_tree_query_8x8` | Combined ore and tree feature query across 8x8 chunks |
| 10 | `populated_region_dungeons_trees` | Shared populated 8x8 region with dungeon and tree overlays |

## Results

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.4 | `terrain_chunk_origin` | 12 | 0.948 | 1.039 | 1.053 | 1.239 | `3454659807738996970` |
| a1.0.4 | `terrain_chunk_negative_far` | 12 | 1.002 | 1.252 | 1.227 | 1.847 | `10606639463681622210` |
| a1.0.4 | `terrain_region_4x4_exact` | 6 | 9.150 | 9.760 | 9.864 | 10.971 | `17275614274961202134` |
| a1.0.4 | `cave_chunk_origin` | 6 | 0.960 | 1.114 | 1.137 | 1.421 | `3435006966198772912` |
| a1.0.4 | `terrain_view_radius32_lod16` | 4 | 98.577 | 100.627 | 100.640 | 102.861 | `11024024572366657417` |
| a1.0.4 | `terrain_view_radius32_lod4` | 4 | 1695.220 | 1860.922 | 1815.530 | 1862.620 | `5776497523564180438` |
| a1.0.4 | `populated_chunk_all_stages` | 3 | 7.859 | 9.618 | 9.092 | 9.800 | `16677449409842332708` |
| a1.0.4 | `dungeon_query_radius32` | 2 | 612.605 | 664.181 | 638.393 | 664.181 | `11058528227191926387` |
| a1.0.4 | `ore_tree_query_8x8` | 3 | 83.797 | 89.437 | 94.647 | 110.707 | `10827250226613772677` |
| a1.0.4 | `populated_region_dungeons_trees` | 2 | 78.778 | 84.407 | 81.592 | 84.407 | `8918105480663805516` |
| a1.0.5-2149 | `terrain_chunk_origin` | 12 | 0.867 | 1.058 | 1.091 | 1.495 | `3454659807738996970` |
| a1.0.5-2149 | `terrain_chunk_negative_far` | 12 | 0.883 | 1.066 | 1.125 | 1.377 | `10606639463681622210` |
| a1.0.5-2149 | `terrain_region_4x4_exact` | 6 | 10.123 | 11.355 | 11.629 | 13.161 | `17275614274961202134` |
| a1.0.5-2149 | `cave_chunk_origin` | 6 | 0.999 | 1.165 | 1.168 | 1.372 | `3435006966198772912` |
| a1.0.5-2149 | `terrain_view_radius32_lod16` | 4 | 106.525 | 110.053 | 110.953 | 117.303 | `11024024572366657417` |
| a1.0.5-2149 | `terrain_view_radius32_lod4` | 4 | 1781.891 | 1808.679 | 1811.679 | 1857.796 | `5776497523564180438` |
| a1.0.5-2149 | `populated_chunk_all_stages` | 3 | 8.222 | 8.564 | 8.546 | 8.851 | `16677449409842332708` |
| a1.0.5-2149 | `dungeon_query_radius32` | 2 | 733.960 | 833.058 | 783.509 | 833.058 | `11058528227191926387` |
| a1.0.5-2149 | `ore_tree_query_8x8` | 3 | 77.058 | 77.190 | 77.291 | 77.623 | `10827250226613772677` |
| a1.0.5-2149 | `populated_region_dungeons_trees` | 2 | 78.838 | 85.002 | 81.920 | 85.002 | `8918105480663805516` |

The matching checksums confirm that the two versions currently produce the same
results for these workloads. Timing differences are normal local variance; the
benchmark is intended for trend comparisons after future version or optimizer
changes.
