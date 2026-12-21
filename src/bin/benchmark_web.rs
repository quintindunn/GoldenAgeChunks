use seedmap::web_api::{render_features_query, render_map_query};
use std::hint::black_box;
use std::time::{Duration, Instant};

struct Case {
    name: &'static str,
    query: &'static str,
    run: fn(&str) -> String,
    iterations: usize,
}

fn main() {
    let cases = [
        Case {
            name: "map_terrain_only_radius32_lod16",
            query: "version=a1.2.6&seed=12345&x=0&z=0&radius=32&layers=&lod=16&feature_stride=16",
            run: render_map_query,
            iterations: 4,
        },
        Case {
            name: "map_terrain_only_radius32_lod4",
            query: "version=a1.2.6&seed=12345&x=0&z=0&radius=32&layers=&lod=4&feature_stride=4",
            run: render_map_query,
            iterations: 4,
        },
        Case {
            name: "map_terrain_only_radius32_exact",
            query: "version=a1.2.6&seed=12345&x=0&z=0&radius=32&layers=&lod=1",
            run: render_map_query,
            iterations: 2,
        },
        Case {
            name: "map_terrain_only_radius32_exact_row_major",
            query: "version=a1.2.6&seed=12345&x=0&z=0&radius=32&layers=&lod=1&pack=rows",
            run: render_map_query,
            iterations: 2,
        },
        Case {
            name: "features_all_overlays_radius32_stride16",
            query: "version=a1.2.6&seed=12345&x=0&z=0&radius=32&layers=ores,trees,vegetation,dungeons,monoliths,liquids,clay,reeds,pumpkins&feature_stride=16",
            run: render_features_query,
            iterations: 2,
        },
        Case {
            name: "features_dungeons_radius32_exact",
            query: "version=a1.2.6&seed=12345&x=0&z=0&radius=32&layers=dungeons&feature_stride=1",
            run: render_features_query,
            iterations: 2,
        },
    ];

    println!("# Web API benchmark");
    println!(
        "| Case | Iterations | Min (ms) | Median (ms) | Mean (ms) | Response bytes | Checksum |"
    );
    println!("|---|---:|---:|---:|---:|---:|---|");
    for case in cases {
        black_box((case.run)(case.query));
        let mut samples = Vec::with_capacity(case.iterations);
        let mut checksum = 0u64;
        let mut response_bytes = 0;
        for _ in 0..case.iterations {
            let start = Instant::now();
            let response = black_box((case.run)(case.query));
            response_bytes = response.len();
            checksum = checksum.wrapping_add(checksum_bytes(response.as_bytes()));
            samples.push(start.elapsed());
        }
        samples.sort_unstable();
        let total = samples.iter().copied().sum::<Duration>();
        println!(
            "| `{}` | {} | {:.3} | {:.3} | {:.3} | {} | `{}` |",
            case.name,
            case.iterations,
            milliseconds(samples[0]),
            milliseconds(samples[samples.len() / 2]),
            milliseconds(total / case.iterations as u32),
            response_bytes,
            checksum
        );
    }
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn checksum_bytes(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}
