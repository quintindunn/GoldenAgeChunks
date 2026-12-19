use seedmap::{A104TerrainGenerator, FeatureLayer, MinecraftVersion};
use std::hint::black_box;
use std::time::{Duration, Instant};

const SEED: i64 = 12345;

struct BenchmarkCase {
    name: &'static str,
    description: &'static str,
    iterations: usize,
    run: fn(&str, i64) -> u64,
}

struct BenchmarkResult {
    version: &'static str,
    case: &'static str,
    iterations: usize,
    min: Duration,
    median: Duration,
    mean: Duration,
    max: Duration,
    checksum: u64,
}

fn main() {
    let cases = benchmark_cases();
    let versions = [
        "a1.0.4",
        "a1.0.5-2149",
        "a1.0.6",
        "a1.0.6_01",
        "a1.0.6_03",
        "a1.0.7",
        "a1.0.8_01",
        "a1.0.9",
        "a1.0.10",
        "a1.0.11",
        "a1.0.12",
        "a1.0.13",
        "a1.0.15",
        "a1.0.17_02",
    ];
    let mut results = Vec::with_capacity(cases.len() * versions.len());

    for version in versions {
        for case in &cases {
            results.push(run_case(version, case));
        }
    }

    print_report(&cases, &results);
}

fn benchmark_cases() -> Vec<BenchmarkCase> {
    vec![
        BenchmarkCase {
            name: "terrain_chunk_origin",
            description: "One terrain-only chunk at (0, 0)",
            iterations: 12,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let chunk = generator.generate_terrain_chunk_blocks(0, 0);
                checksum_bytes(&chunk.blocks)
            },
        },
        BenchmarkCase {
            name: "terrain_chunk_negative_far",
            description: "One terrain-only chunk at (-2048, 2049)",
            iterations: 12,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let chunk = generator.generate_terrain_chunk_blocks(-2048, 2049);
                checksum_bytes(&chunk.blocks)
            },
        },
        BenchmarkCase {
            name: "terrain_region_4x4_exact",
            description: "Exact terrain surface for a 4x4 chunk region",
            iterations: 6,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let region = generator.generate_terrain_region(-2, 3, 4, 4);
                checksum_cells(&region.cells)
            },
        },
        BenchmarkCase {
            name: "cave_chunk_origin",
            description: "One full terrain+cave chunk at (0, 0)",
            iterations: 6,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let chunk = generator.generate_chunk_blocks(0, 0);
                checksum_bytes(&chunk.blocks)
            },
        },
        BenchmarkCase {
            name: "terrain_view_radius32_lod16",
            description: "Radius-32 sampled terrain view at 16-block sampling",
            iterations: 4,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let view = generator.generate_terrain_view(-32, -32, 64, 64, 16);
                checksum_cells(&view.cells)
            },
        },
        BenchmarkCase {
            name: "terrain_view_radius32_lod4",
            description: "Radius-32 sampled terrain view at 4-block sampling",
            iterations: 4,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let view = generator.generate_terrain_view(-32, -32, 64, 64, 4);
                checksum_cells(&view.cells)
            },
        },
        BenchmarkCase {
            name: "populated_chunk_all_stages",
            description: "One fully populated chunk at (0, 0)",
            iterations: 3,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let chunk = generator.generate_populated_chunk(0, 0);
                checksum_bytes(&chunk.blocks)
            },
        },
        BenchmarkCase {
            name: "dungeon_query_radius32",
            description: "Exact dungeon search across a 64x64 chunk square",
            iterations: 2,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let region = generator.query_features(-32, -32, 64, 64, &[FeatureLayer::Dungeons]);
                checksum_features(&region.points)
            },
        },
        BenchmarkCase {
            name: "ore_tree_query_8x8",
            description: "Combined ore and tree feature query across 8x8 chunks",
            iterations: 3,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let region = generator.query_features(
                    -4,
                    -4,
                    8,
                    8,
                    &[FeatureLayer::Ores, FeatureLayer::Trees],
                );
                checksum_features(&region.points)
            },
        },
        BenchmarkCase {
            name: "populated_region_dungeons_trees",
            description: "Shared populated 8x8 region with dungeon and tree overlays",
            iterations: 2,
            run: |version, seed| {
                let mut generator = generator_for(version, seed);
                let (surface, features) = generator.generate_populated_region_with_features(
                    -4,
                    -4,
                    8,
                    8,
                    &[FeatureLayer::Dungeons, FeatureLayer::Trees],
                );
                checksum_cells(&surface.cells) ^ checksum_features(&features.points)
            },
        },
    ]
}

fn generator_for(version: &str, seed: i64) -> A104TerrainGenerator {
    match version {
        "a1.0.4" => A104TerrainGenerator::with_version(seed, MinecraftVersion::A104, false),
        "a1.0.5-2149" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A105, false)
        }
        "a1.0.6" => A104TerrainGenerator::with_version(seed, MinecraftVersion::A106, false),
        "a1.0.6_01" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A10601, false)
        }
        "a1.0.6_03" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A10603, false)
        }
        "a1.0.7" => A104TerrainGenerator::with_version(seed, MinecraftVersion::A107, false),
        "a1.0.8_01" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A10801, false)
        }
        "a1.0.9" => A104TerrainGenerator::with_version(seed, MinecraftVersion::A109, false),
        "a1.0.10" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A1010, false)
        }
        "a1.0.11" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A1011, false)
        }
        "a1.0.12" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A1012, false)
        }
        "a1.0.13" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A1013, false)
        }
        "a1.0.15" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A1015, false)
        }
        "a1.0.17_02" => {
            A104TerrainGenerator::with_version(seed, MinecraftVersion::A1017_02, false)
        }
        _ => panic!("unsupported benchmark version: {version}"),
    }
}

fn run_case(version: &'static str, case: &BenchmarkCase) -> BenchmarkResult {
    black_box((case.run)(version, SEED));
    let mut samples = Vec::with_capacity(case.iterations);
    let mut checksum: u64 = 0;
    for _ in 0..case.iterations {
        let start = Instant::now();
        checksum = checksum
            .wrapping_add(black_box((case.run)(version, SEED)))
            .rotate_left(1);
        samples.push(start.elapsed());
    }
    samples.sort_unstable();
    let total = samples.iter().copied().sum::<Duration>();
    BenchmarkResult {
        version,
        case: case.name,
        iterations: case.iterations,
        min: samples[0],
        median: samples[samples.len() / 2],
        mean: total / case.iterations as u32,
        max: samples[samples.len() - 1],
        checksum,
    }
}

fn print_report(cases: &[BenchmarkCase], results: &[BenchmarkResult]) {
    println!("# Minecraft Seed Map Version Benchmarks");
    println!();
    println!("- Seed: `{SEED}`");
    println!("- Build: `cargo run --release --bin benchmark_versions`");
    println!("- Each case includes one warmup, then the measured iterations shown below.");
    println!("- Times are local wall-clock milliseconds; lower is better.");
    println!("- a1.0.5-2149 is currently routed through the verified shared a1.0.4 terrain implementation because its terrain source is unchanged.");
    println!();
    println!("## Workloads");
    println!();
    println!("| # | Case | Workload |");
    println!("|---:|---|---|");
    for (index, case) in cases.iter().enumerate() {
        println!("| {} | `{}` | {} |", index + 1, case.name, case.description);
    }
    println!();
    println!("## Results");
    println!();
    println!("| Version | Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Max (ms) | Checksum |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    for result in results {
        println!(
            "| {} | `{}` | {} | {:.3} | {:.3} | {:.3} | {:.3} | `{}` |",
            result.version,
            result.case,
            result.iterations,
            milliseconds(result.min),
            milliseconds(result.median),
            milliseconds(result.mean),
            milliseconds(result.max),
            result.checksum,
        );
    }
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

fn checksum_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        hash.wrapping_mul(0x100000001b3).wrapping_add(*byte as u64)
    })
}

fn checksum_cells(cells: &[seedmap::SurfaceCell]) -> u64 {
    cells.iter().fold(0u64, |hash, cell| {
        hash.wrapping_add(cell.world_x as u64)
            .rotate_left(5)
            .wrapping_add(cell.world_z as u64)
            .rotate_left(5)
            .wrapping_add(cell.height as u64)
            .rotate_left(5)
            .wrapping_add(cell.block_id as u64)
    })
}

fn checksum_features(points: &[seedmap::FeaturePoint]) -> u64 {
    points.iter().fold(0u64, |hash, point| {
        hash.wrapping_add(point.world_x as u64)
            .rotate_left(5)
            .wrapping_add(point.world_y as u64)
            .rotate_left(5)
            .wrapping_add(point.world_z as u64)
            .rotate_left(5)
            .wrapping_add(point.block_id as u64)
    })
}
