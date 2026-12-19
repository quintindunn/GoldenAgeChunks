# Minecraft Seed Map Version Benchmarks

Recorded 2026-12-19 with Rust `1.99.1` on Linux `7.0.0-48-generic x86_64`.

- Seed: `12345`
- Command: `cargo run --release --bin benchmark_versions`
- Each case ran one warmup followed by the measured iterations below.
- Times are local wall-clock milliseconds; lower is better.
- a1.0.5-2149 shares the verified a1.0.4 terrain path.
- a1.0.6 shares the terrain path but includes its version-specific population behavior.
- a1.0.17_02 shares the verified a1.0.15 generation path; its cave refactor does not change the output bytes.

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
| a1.0.4 | `terrain_chunk_origin` | 12 | 0.881 | 0.976 | 1.067 | 1.930 | `3454659807738996970` |
| a1.0.4 | `terrain_chunk_negative_far` | 12 | 0.877 | 0.964 | 0.971 | 1.180 | `10606639463681622210` |
| a1.0.4 | `terrain_region_4x4_exact` | 6 | 9.258 | 10.123 | 9.936 | 10.533 | `17275614274961202134` |
| a1.0.4 | `cave_chunk_origin` | 6 | 0.946 | 1.217 | 1.288 | 2.010 | `3435006966198772912` |
| a1.0.4 | `terrain_view_radius32_lod16` | 4 | 94.100 | 99.649 | 100.220 | 108.550 | `11024024572366657417` |
| a1.0.4 | `terrain_view_radius32_lod4` | 4 | 1578.907 | 1633.283 | 1647.040 | 1773.156 | `5776497523564180438` |
| a1.0.4 | `populated_chunk_all_stages` | 3 | 7.247 | 7.253 | 7.298 | 7.394 | `16677449409842332708` |
| a1.0.4 | `dungeon_query_radius32` | 2 | 516.264 | 563.344 | 539.804 | 563.344 | `11058528227191926387` |
| a1.0.4 | `ore_tree_query_8x8` | 3 | 71.683 | 74.089 | 74.120 | 76.587 | `10827250226613772677` |
| a1.0.4 | `populated_region_dungeons_trees` | 2 | 71.444 | 73.881 | 72.663 | 73.881 | `8918105480663805516` |
| a1.0.5-2149 | `terrain_chunk_origin` | 12 | 0.917 | 1.012 | 1.018 | 1.244 | `3454659807738996970` |
| a1.0.5-2149 | `terrain_chunk_negative_far` | 12 | 0.885 | 0.951 | 0.947 | 1.050 | `10606639463681622210` |
| a1.0.5-2149 | `terrain_region_4x4_exact` | 6 | 9.093 | 9.422 | 9.359 | 9.604 | `17275614274961202134` |
| a1.0.5-2149 | `cave_chunk_origin` | 6 | 1.001 | 1.078 | 1.091 | 1.242 | `3435006966198772912` |
| a1.0.5-2149 | `terrain_view_radius32_lod16` | 4 | 90.542 | 92.780 | 93.417 | 98.205 | `11024024572366657417` |
| a1.0.5-2149 | `terrain_view_radius32_lod4` | 4 | 1592.815 | 1638.070 | 1649.839 | 1742.231 | `5776497523564180438` |
| a1.0.5-2149 | `populated_chunk_all_stages` | 3 | 7.598 | 7.703 | 7.731 | 7.892 | `16677449409842332708` |
| a1.0.5-2149 | `dungeon_query_radius32` | 2 | 520.429 | 521.284 | 520.857 | 521.284 | `11058528227191926387` |
| a1.0.5-2149 | `ore_tree_query_8x8` | 3 | 67.305 | 68.293 | 69.528 | 72.985 | `10827250226613772677` |
| a1.0.5-2149 | `populated_region_dungeons_trees` | 2 | 71.563 | 73.269 | 72.416 | 73.269 | `8918105480663805516` |
| a1.0.6 | `terrain_chunk_origin` | 12 | 0.885 | 0.970 | 0.987 | 1.105 | `3454659807738996970` |
| a1.0.6 | `terrain_chunk_negative_far` | 12 | 0.873 | 0.984 | 0.965 | 1.067 | `10606639463681622210` |
| a1.0.6 | `terrain_region_4x4_exact` | 6 | 8.969 | 9.893 | 9.618 | 10.168 | `17275614274961202134` |
| a1.0.6 | `cave_chunk_origin` | 6 | 1.069 | 1.156 | 1.124 | 1.190 | `3435006966198772912` |
| a1.0.6 | `terrain_view_radius32_lod16` | 4 | 89.356 | 94.514 | 92.423 | 95.294 | `11024024572366657417` |
| a1.0.6 | `terrain_view_radius32_lod4` | 4 | 1512.238 | 1531.564 | 1548.685 | 1630.265 | `5776497523564180438` |
| a1.0.6 | `populated_chunk_all_stages` | 3 | 7.271 | 7.322 | 7.415 | 7.653 | `16571035251259627478` |
| a1.0.6 | `dungeon_query_radius32` | 2 | 491.412 | 504.570 | 497.991 | 504.570 | `11058528227191926387` |
| a1.0.6 | `ore_tree_query_8x8` | 3 | 65.895 | 66.884 | 66.619 | 67.077 | `7239204532918785488` |
| a1.0.6 | `populated_region_dungeons_trees` | 2 | 66.373 | 73.382 | 69.878 | 73.382 | `12164415973868777712` |

The following a1.0.6_01 measurements were recorded with the same command and
workloads on 2026-12-19:

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.6_01 | `terrain_chunk_origin` | 12 | 0.894 | 0.945 | 0.955 | 1.033 | `3454659807738996970` |
| a1.0.6_01 | `terrain_chunk_negative_far` | 12 | 0.855 | 0.972 | 0.961 | 1.019 | `10606639463681622210` |
| a1.0.6_01 | `terrain_region_4x4_exact` | 6 | 8.961 | 9.365 | 9.243 | 9.447 | `17275614274961202134` |
| a1.0.6_01 | `cave_chunk_origin` | 6 | 0.955 | 1.072 | 1.044 | 1.112 | `3435006966198772912` |
| a1.0.6_01 | `terrain_view_radius32_lod16` | 4 | 91.147 | 92.351 | 92.143 | 92.960 | `11024024572366657417` |
| a1.0.6_01 | `terrain_view_radius32_lod4` | 4 | 1534.628 | 1546.105 | 1553.398 | 1596.360 | `5776497523564180438` |
| a1.0.6_01 | `populated_chunk_all_stages` | 3 | 7.229 | 7.349 | 7.325 | 7.396 | `16571035251259627478` |
| a1.0.6_01 | `dungeon_query_radius32` | 2 | 501.769 | 548.429 | 525.099 | 548.429 | `11058528227191926387` |
| a1.0.6_01 | `ore_tree_query_8x8` | 3 | 69.415 | 69.530 | 70.904 | 73.767 | `7239204532918785488` |
| a1.0.6_01 | `populated_region_dungeons_trees` | 2 | 66.986 | 67.549 | 67.267 | 67.549 | `12164415973868777712` |

The following a1.0.6_03 measurements were recorded with the same command and
workloads on 2026-12-19:

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.6_03 | `terrain_chunk_origin` | 12 | 0.899 | 1.033 | 1.012 | 1.164 | `3454659807738996970` |
| a1.0.6_03 | `terrain_chunk_negative_far` | 12 | 0.859 | 0.936 | 0.945 | 1.045 | `10606639463681622210` |
| a1.0.6_03 | `terrain_region_4x4_exact` | 6 | 8.837 | 9.079 | 9.343 | 10.046 | `17275614274961202134` |
| a1.0.6_03 | `cave_chunk_origin` | 6 | 0.928 | 1.039 | 1.024 | 1.114 | `3435006966198772912` |
| a1.0.6_03 | `terrain_view_radius32_lod16` | 4 | 91.923 | 94.909 | 96.576 | 107.416 | `11024024572366657417` |
| a1.0.6_03 | `terrain_view_radius32_lod4` | 4 | 1659.223 | 1713.198 | 1712.571 | 1772.900 | `5776497523564180438` |
| a1.0.6_03 | `populated_chunk_all_stages` | 3 | 7.150 | 7.435 | 7.561 | 8.097 | `16571035251259627478` |
| a1.0.6_03 | `dungeon_query_radius32` | 2 | 579.623 | 658.414 | 619.018 | 658.414 | `11058528227191926387` |
| a1.0.6_03 | `ore_tree_query_8x8` | 3 | 74.757 | 75.472 | 75.827 | 77.251 | `7239204532918785488` |
| a1.0.6_03 | `populated_region_dungeons_trees` | 2 | 73.301 | 78.214 | 75.758 | 78.214 | `12164415973868777712` |

The following a1.0.7 measurements were recorded with the same command and
workloads on 2026-12-19:

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.7 | `terrain_chunk_origin` | 12 | 0.838 | 0.937 | 0.942 | 1.079 | `3454659807738996970` |
| a1.0.7 | `terrain_chunk_negative_far` | 12 | 0.872 | 1.065 | 1.003 | 1.152 | `10606639463681622210` |
| a1.0.7 | `terrain_region_4x4_exact` | 6 | 9.418 | 9.709 | 9.632 | 9.809 | `17275614274961202134` |
| a1.0.7 | `cave_chunk_origin` | 6 | 0.983 | 1.022 | 1.037 | 1.149 | `3435006966198772912` |
| a1.0.7 | `terrain_view_radius32_lod16` | 4 | 97.778 | 98.245 | 99.289 | 102.950 | `11024024572366657417` |
| a1.0.7 | `terrain_view_radius32_lod4` | 4 | 1599.370 | 1664.923 | 1649.663 | 1675.153 | `5776497523564180438` |
| a1.0.7 | `populated_chunk_all_stages` | 3 | 7.274 | 8.537 | 8.373 | 9.309 | `16571035251259627478` |
| a1.0.7 | `dungeon_query_radius32` | 2 | 590.007 | 592.954 | 591.481 | 592.954 | `11058528227191926387` |
| a1.0.7 | `ore_tree_query_8x8` | 3 | 72.798 | 75.152 | 74.800 | 76.450 | `7239204532918785488` |
| a1.0.7 | `populated_region_dungeons_trees` | 2 | 74.174 | 75.469 | 74.821 | 75.469 | `12164415973868777712` |

Terrain-only checksums remain identical across the versions. The populated
checksums diverge for a1.0.6 and a1.0.6_01 as expected because their population
passes include big trees and cactus. a1.0.6_01 matches a1.0.6 because its
reference-only changes do not affect generated chunk bytes. a1.0.6_03 matches
the same generation path, as does a1.0.7. Timing differences are normal local
variance; this file is intended for trend comparisons after future version or
optimizer changes.

The following a1.0.8_01 measurements were recorded with the same command and
workloads on 2026-12-19. Its generation checksum matches a1.0.7 because the
reference comparison found no terrain, cave, or population changes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.8_01 | `terrain_chunk_origin` | 12 | 0.878 | 0.971 | 0.971 | 1.129 | `3454659807738996970` |
| a1.0.8_01 | `terrain_chunk_negative_far` | 12 | 0.854 | 0.894 | 0.917 | 1.013 | `10606639463681622210` |
| a1.0.8_01 | `terrain_region_4x4_exact` | 6 | 8.946 | 9.409 | 9.252 | 9.577 | `17275614274961202134` |
| a1.0.8_01 | `cave_chunk_origin` | 6 | 0.990 | 1.069 | 1.064 | 1.224 | `3435006966198772912` |
| a1.0.8_01 | `terrain_view_radius32_lod16` | 4 | 94.067 | 96.299 | 96.245 | 99.017 | `11024024572366657417` |
| a1.0.8_01 | `terrain_view_radius32_lod4` | 4 | 1675.772 | 1838.847 | 1771.325 | 1858.671 | `5776497523564180438` |
| a1.0.8_01 | `populated_chunk_all_stages` | 3 | 7.555 | 7.959 | 7.851 | 8.038 | `16571035251259627478` |
| a1.0.8_01 | `dungeon_query_radius32` | 2 | 573.894 | 734.640 | 654.267 | 734.640 | `11058528227191926387` |
| a1.0.8_01 | `ore_tree_query_8x8` | 3 | 73.486 | 75.459 | 75.867 | 78.655 | `7239204532918785488` |
| a1.0.8_01 | `populated_region_dungeons_trees` | 2 | 74.220 | 76.917 | 75.568 | 76.917 | `12164415973868777712` |

The following a1.0.9 measurements were recorded with the same command and
workloads on 2026-12-19. Its generation checksum matches a1.0.8_01 because the
reference comparison found no terrain, cave, or population changes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.9 | `terrain_chunk_origin` | 12 | 1.032 | 1.190 | 1.169 | 1.260 | `3454659807738996970` |
| a1.0.9 | `terrain_chunk_negative_far` | 12 | 0.954 | 1.162 | 1.152 | 1.365 | `10606639463681622210` |
| a1.0.9 | `terrain_region_4x4_exact` | 6 | 11.068 | 11.935 | 11.966 | 13.326 | `17275614274961202134` |
| a1.0.9 | `cave_chunk_origin` | 6 | 2.268 | 2.854 | 3.224 | 5.026 | `3435006966198772912` |
| a1.0.9 | `terrain_view_radius32_lod16` | 4 | 106.290 | 110.765 | 109.316 | 112.911 | `11024024572366657417` |
| a1.0.9 | `terrain_view_radius32_lod4` | 4 | 1868.883 | 2007.530 | 2004.806 | 2150.943 | `5776497523564180438` |
| a1.0.9 | `populated_chunk_all_stages` | 3 | 9.138 | 9.310 | 9.283 | 9.401 | `16571035251259627478` |
| a1.0.9 | `dungeon_query_radius32` | 2 | 733.588 | 766.580 | 750.084 | 766.580 | `11058528227191926387` |
| a1.0.9 | `ore_tree_query_8x8` | 3 | 85.827 | 94.983 | 96.515 | 108.734 | `7239204532918785488` |
| a1.0.9 | `populated_region_dungeons_trees` | 2 | 87.382 | 99.973 | 93.678 | 99.973 | `12164415973868777712` |

The following a1.0.10 measurements were recorded with the same command and
workloads on 2026-12-19. Its generation checksum matches a1.0.9 because the
reference comparison found no terrain, cave, or population changes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.10 | `terrain_chunk_origin` | 12 | 1.084 | 1.171 | 1.169 | 1.320 | `3454659807738996970` |
| a1.0.10 | `terrain_chunk_negative_far` | 12 | 0.924 | 1.079 | 1.055 | 1.159 | `10606639463681622210` |
| a1.0.10 | `terrain_region_4x4_exact` | 6 | 10.738 | 12.101 | 11.659 | 12.607 | `17275614274961202134` |
| a1.0.10 | `cave_chunk_origin` | 6 | 1.208 | 1.662 | 1.537 | 1.731 | `3435006966198772912` |
| a1.0.10 | `terrain_view_radius32_lod16` | 4 | 108.897 | 118.763 | 118.486 | 131.836 | `11024024572366657417` |
| a1.0.10 | `terrain_view_radius32_lod4` | 4 | 1800.043 | 1837.630 | 1827.615 | 1843.638 | `5776497523564180438` |
| a1.0.10 | `populated_chunk_all_stages` | 3 | 9.011 | 9.160 | 9.415 | 10.073 | `16571035251259627478` |
| a1.0.10 | `dungeon_query_radius32` | 2 | 697.002 | 794.968 | 745.985 | 794.968 | `11058528227191926387` |
| a1.0.10 | `ore_tree_query_8x8` | 3 | 77.559 | 82.877 | 82.471 | 86.978 | `7239204532918785488` |
| a1.0.10 | `populated_region_dungeons_trees` | 2 | 82.147 | 92.095 | 87.121 | 92.095 | `12164415973868777712` |

The following a1.0.11 measurements were recorded with the same command and
workloads on 2026-12-19. Its terrain and cave checksums remain identical to
a1.0.10; the populated checksums diverge because a1.0.11 adds clay and reed
population passes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.11 | `terrain_chunk_origin` | 12 | 1.070 | 1.291 | 1.389 | 1.985 | `3454659807738996970` |
| a1.0.11 | `terrain_chunk_negative_far` | 12 | 1.175 | 1.413 | 1.456 | 2.118 | `10606639463681622210` |
| a1.0.11 | `terrain_region_4x4_exact` | 6 | 10.562 | 11.285 | 11.053 | 11.447 | `17275614274961202134` |
| a1.0.11 | `cave_chunk_origin` | 6 | 1.120 | 1.339 | 1.278 | 1.407 | `3435006966198772912` |
| a1.0.11 | `terrain_view_radius32_lod16` | 4 | 118.848 | 139.052 | 132.142 | 142.287 | `11024024572366657417` |
| a1.0.11 | `terrain_view_radius32_lod4` | 4 | 1835.490 | 1911.620 | 1908.109 | 1997.057 | `5776497523564180438` |
| a1.0.11 | `populated_chunk_all_stages` | 3 | 9.327 | 9.598 | 10.176 | 11.602 | `17747618052574352136` |
| a1.0.11 | `dungeon_query_radius32` | 2 | 750.968 | 842.888 | 796.928 | 842.888 | `11058528227191926387` |
| a1.0.11 | `ore_tree_query_8x8` | 3 | 82.972 | 87.916 | 86.692 | 89.187 | `8992717877670345924` |
| a1.0.11 | `populated_region_dungeons_trees` | 2 | 84.102 | 86.146 | 85.124 | 86.146 | `2711112124613079402` |

The following a1.0.12 measurements were recorded with the same command and
workloads on 2026-12-19. Its generation checksums match a1.0.11 because the
reference comparison found only client/entity/API changes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.12 | `terrain_chunk_origin` | 12 | 1.011 | 1.089 | 1.098 | 1.214 | `3454659807738996970` |
| a1.0.12 | `terrain_chunk_negative_far` | 12 | 0.912 | 1.136 | 1.102 | 1.324 | `10606639463681622210` |
| a1.0.12 | `terrain_region_4x4_exact` | 6 | 9.751 | 10.186 | 10.399 | 11.250 | `17275614274961202134` |
| a1.0.12 | `cave_chunk_origin` | 6 | 1.140 | 1.291 | 1.300 | 1.532 | `3435006966198772912` |
| a1.0.12 | `terrain_view_radius32_lod16` | 4 | 105.216 | 105.567 | 108.206 | 116.690 | `11024024572366657417` |
| a1.0.12 | `terrain_view_radius32_lod4` | 4 | 1807.551 | 1825.414 | 1882.908 | 2088.261 | `5776497523564180438` |
| a1.0.12 | `populated_chunk_all_stages` | 3 | 8.371 | 8.389 | 8.383 | 8.390 | `17747618052574352136` |
| a1.0.12 | `dungeon_query_radius32` | 2 | 771.619 | 779.479 | 775.549 | 779.479 | `11058528227191926387` |
| a1.0.12 | `ore_tree_query_8x8` | 3 | 83.378 | 87.004 | 89.344 | 97.650 | `8992717877670345924` |
| a1.0.12 | `populated_region_dungeons_trees` | 2 | 89.637 | 90.914 | 90.276 | 90.914 | `2711112124613079402` |

The following a1.0.13 measurements were recorded with the same command and
workloads on 2026-12-19. Its generation checksums match a1.0.12 because the
reference comparison found only client/network/session-lock changes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.13 | `terrain_chunk_origin` | 12 | 0.869 | 0.909 | 0.920 | 1.036 | `3454659807738996970` |
| a1.0.13 | `terrain_chunk_negative_far` | 12 | 0.859 | 0.920 | 0.933 | 1.040 | `10606639463681622210` |
| a1.0.13 | `terrain_region_4x4_exact` | 6 | 9.311 | 10.129 | 10.120 | 11.286 | `17275614274961202134` |
| a1.0.13 | `cave_chunk_origin` | 6 | 0.993 | 1.037 | 1.037 | 1.098 | `3435006966198772912` |
| a1.0.13 | `terrain_view_radius32_lod16` | 4 | 97.027 | 112.169 | 111.549 | 133.220 | `11024024572366657417` |
| a1.0.13 | `terrain_view_radius32_lod4` | 4 | 1823.117 | 2013.312 | 1983.677 | 2130.255 | `5776497523564180438` |
| a1.0.13 | `populated_chunk_all_stages` | 3 | 7.783 | 8.280 | 8.576 | 9.666 | `17747618052574352136` |
| a1.0.13 | `dungeon_query_radius32` | 2 | 629.686 | 833.753 | 731.720 | 833.753 | `11058528227191926387` |
| a1.0.13 | `ore_tree_query_8x8` | 3 | 94.494 | 97.890 | 104.279 | 120.453 | `8992717877670345924` |
| a1.0.13 | `populated_region_dungeons_trees` | 2 | 88.172 | 100.409 | 94.290 | 100.409 | `2711112124613079402` |

The following a1.0.15 measurements were recorded with the same command and
workloads on 2026-12-19. Terrain-only checksums remain identical to a1.0.13;
population checksums diverge because the reference doubles dungeon attempts,
which advances the shared population RNG.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.15 | `terrain_chunk_origin` | 12 | 0.931 | 0.972 | 0.996 | 1.251 | `3454659807738996970` |
| a1.0.15 | `terrain_chunk_negative_far` | 12 | 0.872 | 0.982 | 0.990 | 1.276 | `10606639463681622210` |
| a1.0.15 | `terrain_region_4x4_exact` | 6 | 9.258 | 9.531 | 9.597 | 10.120 | `17275614274961202134` |
| a1.0.15 | `cave_chunk_origin` | 6 | 1.016 | 1.085 | 1.078 | 1.163 | `3435006966198772912` |
| a1.0.15 | `terrain_view_radius32_lod16` | 4 | 88.947 | 104.200 | 101.734 | 120.658 | `11024024572366657417` |
| a1.0.15 | `terrain_view_radius32_lod4` | 4 | 1593.560 | 1653.873 | 1655.728 | 1768.617 | `5776497523564180438` |
| a1.0.15 | `populated_chunk_all_stages` | 3 | 7.445 | 7.941 | 7.844 | 8.146 | `17121338238221342081` |
| a1.0.15 | `dungeon_query_radius32` | 2 | 668.066 | 691.095 | 679.580 | 691.095 | `17061997315275481356` |
| a1.0.15 | `ore_tree_query_8x8` | 3 | 74.161 | 74.550 | 74.905 | 76.003 | `16017645458475934859` |
| a1.0.15 | `populated_region_dungeons_trees` | 2 | 75.007 | 75.230 | 75.118 | 75.230 | `4489338959260836828` |

The following a1.0.17_02 measurements were recorded with the same command and
workloads on 2026-12-19. Its checksums match a1.0.15 because the reference
only extracts the existing cave generator into separate map-generation
classes.

| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |
|---|---|---:|---:|---:|---:|---:|---:|
| a1.0.17_02 | `terrain_chunk_origin` | 12 | 0.890 | 0.987 | 1.036 | 1.404 | `3454659807738996970` |
| a1.0.17_02 | `terrain_chunk_negative_far` | 12 | 0.887 | 0.997 | 0.994 | 1.159 | `10606639463681622210` |
| a1.0.17_02 | `terrain_region_4x4_exact` | 6 | 9.115 | 9.327 | 9.393 | 9.828 | `17275614274961202134` |
| a1.0.17_02 | `cave_chunk_origin` | 6 | 0.967 | 1.071 | 1.059 | 1.168 | `3435006966198772912` |
| a1.0.17_02 | `terrain_view_radius32_lod16` | 4 | 90.049 | 93.470 | 93.988 | 100.354 | `11024024572366657417` |
| a1.0.17_02 | `terrain_view_radius32_lod4` | 4 | 1524.773 | 1553.648 | 1557.092 | 1604.503 | `5776497523564180438` |
| a1.0.17_02 | `populated_chunk_all_stages` | 3 | 7.182 | 7.382 | 7.328 | 7.420 | `17121338238221342081` |
| a1.0.17_02 | `dungeon_query_radius32` | 2 | 576.833 | 577.848 | 577.340 | 577.848 | `17061997315275481356` |
| a1.0.17_02 | `ore_tree_query_8x8` | 3 | 68.709 | 73.159 | 72.233 | 74.829 | `16017645458475934859` |
| a1.0.17_02 | `populated_region_dungeons_trees` | 2 | 73.782 | 73.979 | 73.880 | 73.979 | `4489338959260836828` |
