# Web API Benchmarks

These measurements use the release build, seed `12345`, version `a1.2.6`, and
the same radius-32 queries before and after parallelizing sampled overlay
chunks. Terrain-only cases are included to verify that the optimization does
not regress the no-overlay path.

| Case | Before median | After median | Response bytes | Checksum |
|---|---:|---:|---:|---|
| Terrain only, LOD 16 | 698.537 ms | 707.510 ms | 11,060 | `6975693152352920368` |
| Terrain only, LOD 4 | 684.422 ms | 702.797 ms | 174,901 | `17165282756301551296` |
| Terrain only, exact | 742.717 ms | 688.014 ms | 2,796,287 | `12790041046056228854` |
| All overlays, sampled stride 16 | 1,386.058 ms | 1,090.698 ms | 240,430 | `11294063368971943218` |
| Dungeons, exact | 1,070.181 ms | 739.315 ms | 5,168 | `11922726410219732362` |

The sampled-overlay optimization parallelizes independent one-chunk population
jobs, then joins their feature points in the original deterministic chunk
order. Exact structure queries remain unchanged. The terrain-only checksums and
overlay checksums are unchanged.

## Browser row-major payload

The web viewer now requests `pack=rows` for exact-resolution map responses, so
the browser can copy the packed cells directly into its row-major render
buffers instead of walking every chunk and local coordinate. In the same
release benchmark run, the exact radius-32 response measured 911.769 ms without
the flag and 868.680 ms with it. The payload remained 2,796,287 bytes; the
different checksum reflects the intentional wire-order change, not changed
terrain values. The public default remains chunk-major for compatibility.
