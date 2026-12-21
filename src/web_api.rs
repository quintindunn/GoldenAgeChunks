//! The JSON map endpoints shared by the small HTTP server and integration tests.

use crate::{
    parse_seed, A104TerrainGenerator, FeatureLayer, GenerationOptions, MinecraftVersion,
    TerrainBackend,
};
use std::collections::HashMap;

pub const SUPPORTED_VERSIONS: [&str; 16] = [
    "a1.0.4",
    "a1.0.5",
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
    "a1.2.3",
    "a1.2.6",
];

pub fn render_map_query(query: &str) -> String {
    let parameters = query_parameters(query);
    let version = requested_version(&parameters);
    let seed = parse_seed(parameters.get("seed").map(String::as_str).unwrap_or("0"));
    let center_x = parameters
        .get("x")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(0);
    let center_z = parameters
        .get("z")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(0);
    let radius = parameters
        .get("radius")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(4)
        .clamp(1, 256);
    let snow_covered = snow_parameter(&parameters);
    let diameter = radius * 2;
    let layers = requested_feature_layers(&parameters, false);
    let generation_options = mushroom_light_options(&parameters, &layers);
    let terrain_backend = if layers.is_empty() && !snow_covered {
        TerrainBackend::Auto
    } else {
        TerrainBackend::Cpu
    };
    let mut generator = generator_for_version(version, seed, snow_covered, terrain_backend);
    let min_chunk_x = center_x - radius as i32;
    let min_chunk_z = center_z - radius as i32;
    let sample_step = parameters
        .get("lod")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1)
        .clamp(1, 16);
    let row_major = parameters.get("pack").is_some_and(|value| value == "rows");

    if sample_step > 1 {
        let view = generator.generate_terrain_view(
            min_chunk_x,
            min_chunk_z,
            diameter,
            diameter,
            sample_step,
        );
        let feature_stride = parameters
            .get("feature_stride")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(sample_step)
            .clamp(1, 64);
        let features = generator.query_features_sampled_with_options(
            min_chunk_x,
            min_chunk_z,
            diameter,
            diameter,
            &layers,
            feature_stride,
            generation_options,
        );
        return view.to_json_with_features(&features);
    }

    let (region, features) = generator.generate_populated_region_with_features_with_options(
        min_chunk_x,
        min_chunk_z,
        diameter,
        diameter,
        &layers,
        generation_options,
    );
    if row_major {
        region.to_json_with_features_row_major(&features)
    } else {
        region.to_json_with_features(&features)
    }
}

pub fn render_features_query(query: &str) -> String {
    let parameters = query_parameters(query);
    let version = requested_version(&parameters);
    let seed = parse_seed(parameters.get("seed").map(String::as_str).unwrap_or("0"));
    let center_x = parameters
        .get("x")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(0);
    let center_z = parameters
        .get("z")
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(0);
    let radius = parameters
        .get("radius")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(4)
        .clamp(1, 256);
    let layers = requested_feature_layers(&parameters, true);
    let generation_options = mushroom_light_options(&parameters, &layers);
    let feature_stride = parameters
        .get("feature_stride")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1)
        .clamp(1, 64);
    let diameter = radius * 2;
    let mut generator = generator_for_version(
        version,
        seed,
        snow_parameter(&parameters),
        TerrainBackend::Cpu,
    );
    let features = if feature_stride > 1 {
        generator.query_features_sampled_with_options(
            center_x - radius as i32,
            center_z - radius as i32,
            diameter,
            diameter,
            &layers,
            feature_stride,
            generation_options,
        )
    } else {
        generator.query_features_with_options(
            center_x - radius as i32,
            center_z - radius as i32,
            diameter,
            diameter,
            &layers,
            generation_options,
        )
    };
    features.to_json()
}

fn requested_version(parameters: &HashMap<String, String>) -> &'static str {
    match parameters.get("version").map(String::as_str) {
        Some("a1.0.5") | Some("a1.0.5-2149") => SUPPORTED_VERSIONS[1],
        Some("a1.0.4") => SUPPORTED_VERSIONS[0],
        Some("a1.0.6") => SUPPORTED_VERSIONS[2],
        Some("a1.0.6_01") => SUPPORTED_VERSIONS[3],
        Some("a1.0.6_03") => SUPPORTED_VERSIONS[4],
        Some("a1.0.7") => SUPPORTED_VERSIONS[5],
        Some("a1.0.8_01") => SUPPORTED_VERSIONS[6],
        Some("a1.0.9") => SUPPORTED_VERSIONS[7],
        Some("a1.0.10") => SUPPORTED_VERSIONS[8],
        Some("a1.0.11") => SUPPORTED_VERSIONS[9],
        Some("a1.0.12") => SUPPORTED_VERSIONS[10],
        Some("a1.0.13") => SUPPORTED_VERSIONS[11],
        Some("a1.0.15") => SUPPORTED_VERSIONS[12],
        Some("a1.0.17_02") => SUPPORTED_VERSIONS[13],
        Some("a1.2.3") => SUPPORTED_VERSIONS[14],
        Some("a1.2.6") => SUPPORTED_VERSIONS[15],
        _ => SUPPORTED_VERSIONS[0],
    }
}

fn generator_for_version(
    version: &str,
    seed: i64,
    snow_covered: bool,
    backend: TerrainBackend,
) -> A104TerrainGenerator {
    match version {
        "a1.0.4" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A104,
            snow_covered,
            backend,
        ),
        "a1.0.5" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A105,
            snow_covered,
            backend,
        ),
        "a1.0.6" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A106,
            snow_covered,
            backend,
        ),
        "a1.0.6_01" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A10601,
            snow_covered,
            backend,
        ),
        "a1.0.6_03" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A10603,
            snow_covered,
            backend,
        ),
        "a1.0.7" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A107,
            snow_covered,
            backend,
        ),
        "a1.0.8_01" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A10801,
            snow_covered,
            backend,
        ),
        "a1.0.9" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A109,
            snow_covered,
            backend,
        ),
        "a1.0.10" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A1010,
            snow_covered,
            backend,
        ),
        "a1.0.11" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A1011,
            snow_covered,
            backend,
        ),
        "a1.0.12" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A1012,
            snow_covered,
            backend,
        ),
        "a1.0.13" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A1013,
            snow_covered,
            backend,
        ),
        "a1.0.15" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A1015,
            snow_covered,
            backend,
        ),
        "a1.0.17_02" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A1017_02,
            snow_covered,
            backend,
        ),
        "a1.2.3" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A123,
            snow_covered,
            backend,
        ),
        "a1.2.6" => A104TerrainGenerator::with_version_and_backend(
            seed,
            MinecraftVersion::A126,
            snow_covered,
            backend,
        ),
        _ => unreachable!("version was normalized before generator creation"),
    }
}

fn snow_parameter(parameters: &HashMap<String, String>) -> bool {
    matches!(
        parameters.get("snow").map(String::as_str),
        Some("1") | Some("true")
    )
}

fn mushroom_light_options(
    parameters: &HashMap<String, String>,
    layers: &[FeatureLayer],
) -> GenerationOptions {
    GenerationOptions {
        process_mushroom_light: layers.contains(&FeatureLayer::Vegetation)
            && matches!(
                parameters.get("mushroom_light").map(String::as_str),
                Some("1") | Some("true")
            ),
    }
}

fn requested_feature_layers(
    parameters: &HashMap<String, String>,
    default_all: bool,
) -> Vec<FeatureLayer> {
    match parameters.get("layers") {
        Some(value) => value.split(',').filter_map(FeatureLayer::parse).collect(),
        None if default_all => FeatureLayer::ALL.to_vec(),
        None => Vec::new(),
    }
}

fn query_parameters(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            Some((key.to_string(), percent_decode(value)))
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    let mut decoded = String::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = hex_value(bytes[index + 1]);
            let low = hex_value(bytes[index + 2]);
            if let (Some(high), Some(low)) = (high, low) {
                decoded.push((high * 16 + low) as char);
                index += 3;
                continue;
            }
        }
        decoded.push(if bytes[index] == b'+' {
            ' '
        } else {
            bytes[index] as char
        });
        index += 1;
    }
    decoded
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
