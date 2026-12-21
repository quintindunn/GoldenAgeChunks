//! Unit tests for the public generator facade and staged population paths.

use crate::constants::{BLOCK_LEAVES, BLOCK_PUMPKIN, BLOCK_STONE, WORLD_HEIGHT};
use crate::features::{chunk_seed, collect_feature_points, surface_from_blocks};
use crate::noise::JavaRandom;
use crate::population::{PopulationStage, PopulationWorld};
use crate::{parse_seed, A104TerrainGenerator, FeatureLayer, MinecraftVersion};

#[test]
fn java_random_matches_known_value() {
    let mut random = JavaRandom::new(0);
    assert_eq!(random.next(32), -1_155_484_576);
}

#[test]
fn alpha_leaves_are_transparent_to_sky_but_count_as_top_solid_blocks() {
    let mut world = PopulationWorld::new(0, 0, 1, 1);
    world.insert_chunk(0, 0, vec![0; 16 * 16 * 128]);
    world.set(2, 70, 2, BLOCK_LEAVES);

    assert_eq!(world.top_solid_or_liquid_height(2, 2), 71);
    assert!(world.can_see_sky(2, 69, 2));

    world.set(2, 71, 2, BLOCK_STONE);
    assert!(!world.can_see_sky(2, 69, 2));
}

#[test]
fn mushroom_light_value_applies_alpha_opacity_threshold() {
    let mut world = PopulationWorld::new(0, 0, 1, 1);
    world.insert_chunk(0, 0, vec![0; 16 * 16 * 128]);

    world.set(2, 71, 2, BLOCK_LEAVES);
    assert_eq!(world.mushroom_light_value(2, 70, 2), 14);

    world.set(2, 72, 2, BLOCK_LEAVES);
    assert_eq!(world.mushroom_light_value(2, 70, 2), 13);

    world.set(2, 73, 2, BLOCK_STONE);
    assert_eq!(world.mushroom_light_value(2, 70, 2), 0);
}

#[test]
fn mushroom_light_value_includes_alpha_initial_block_light_column() {
    let mut world = PopulationWorld::new(0, 0, 1, 1);
    world.insert_chunk(0, 0, vec![0; 16 * 16 * 128]);

    // ChunkProviderLoadOrGenerate seeds the old block-light map from y=31,
    // even in a cave. This is why a1.2.3 rejects a mushroom at light 14.
    world.set(2, 33, 2, BLOCK_STONE);
    assert_eq!(world.mushroom_light_value(2, 31, 2), 14);
    assert_eq!(world.mushroom_light_value(2, 32, 2), 13);
}

#[test]
fn text_seed_uses_java_hash_code() {
    assert_eq!(parse_seed("hello"), 99_162_322);
    assert_eq!(parse_seed("12345"), 12_345);
}

#[test]
fn chunk_generation_is_deterministic() {
    let mut first = A104TerrainGenerator::new(12345);
    let mut second = A104TerrainGenerator::new(12345);
    assert_eq!(
        first.generate_chunk_surface(0, 0),
        second.generate_chunk_surface(0, 0)
    );
    assert_ne!(
        first.generate_chunk_surface(0, 0),
        first.generate_chunk_surface(1, 0)
    );
}

#[test]
fn region_query_returns_expected_number_of_cells() {
    let mut generator = A104TerrainGenerator::new(0);
    let region = generator.generate_region(-1, -2, 2, 3);
    assert_eq!(region.cells.len(), 2 * 3 * 16 * 16);
    assert_eq!(region.cells[0].world_x, -16);
    assert_eq!(region.cells[0].world_z, -32);
}

#[test]
fn feature_query_returns_world_space_points() {
    assert_eq!(FeatureLayer::parse("ores"), Some(FeatureLayer::Ores));
    assert_eq!(FeatureLayer::parse("unknown"), None);

    let mut generator = A104TerrainGenerator::new(12345);
    let region = generator.query_features(-1, -1, 2, 2, &FeatureLayer::ALL);
    assert!(!region.points.is_empty());
    assert!(region
        .points
        .iter()
        .all(|point| (-16..32).contains(&point.world_x)
            && (-16..32).contains(&point.world_z)
            && point.world_y < WORLD_HEIGHT as u8));
    assert!(region.to_json().contains("\"features\":["));
}

#[test]
fn empty_feature_query_does_not_generate_chunks() {
    let mut generator = A104TerrainGenerator::new(0);
    let region = generator.query_chunk_features(7, -3, &[]);
    assert!(region.points.is_empty());
    assert_eq!(region.width_blocks(), 16);
    assert_eq!(region.depth_blocks(), 16);
}

#[test]
fn shared_populated_region_matches_individual_chunks() {
    let mut region_generator = A104TerrainGenerator::new(987654321);
    let region = region_generator.generate_populated_region(-1, 2, 2, 2);
    let mut individual_generator = A104TerrainGenerator::new(987654321);
    let mut expected = Vec::new();
    for chunk_z in 2..4 {
        for chunk_x in -1..1 {
            expected.extend(
                surface_from_blocks(
                    chunk_x,
                    chunk_z,
                    &individual_generator
                        .generate_populated_chunk(chunk_x, chunk_z)
                        .blocks,
                )
                .cells,
            );
        }
    }
    assert_eq!(region.cells, expected);
}

#[test]
fn empty_overlay_region_uses_terrain_only() {
    let mut optimized_generator = A104TerrainGenerator::new(12345);
    let (optimized, features) =
        optimized_generator.generate_populated_region_with_features(-2, 3, 2, 2, &[]);
    let mut terrain_generator = A104TerrainGenerator::new(12345);
    assert_eq!(
        optimized,
        terrain_generator.generate_terrain_region(-2, 3, 2, 2)
    );
    assert!(features.points.is_empty());
}

#[test]
fn terrain_chunk_path_is_deterministic() {
    let mut terrain_generator = A104TerrainGenerator::new(987654321);
    let first = terrain_generator.generate_terrain_chunk_blocks(3, -4);
    let mut second_generator = A104TerrainGenerator::new(987654321);
    let second = second_generator.generate_terrain_chunk_blocks(3, -4);
    assert_eq!(first, second);
}

#[test]
fn batched_terrain_matches_individual_chunks() {
    let mut batched_generator = A104TerrainGenerator::new(13579);
    let mut batched = batched_generator.generate_terrain_chunks_batched(-2, 3, 3, 2);
    let mut individual_generator = A104TerrainGenerator::new(13579);

    for (chunk_x, chunk_z, blocks) in &mut batched {
        batched_generator
            .rand
            .set_seed(chunk_seed(*chunk_x, *chunk_z));
        batched_generator.replace_surface_blocks(*chunk_x, *chunk_z, blocks);
        let expected = individual_generator.generate_terrain_chunk_blocks(*chunk_x, *chunk_z);
        assert_eq!(blocks, &expected.blocks);
    }
}

#[test]
fn surface_only_terrain_matches_full_block_surfaces() {
    let mut surface_generator = A104TerrainGenerator::new(97531);
    let surface_region = surface_generator.generate_terrain_region(-2, 3, 2, 2);
    let mut full_generator = A104TerrainGenerator::new(97531);
    let mut expected = Vec::new();
    for chunk_z in 3..5 {
        for chunk_x in -2..0 {
            expected.extend(
                surface_from_blocks(
                    chunk_x,
                    chunk_z,
                    &full_generator
                        .generate_terrain_chunk_blocks(chunk_x, chunk_z)
                        .blocks,
                )
                .cells,
            );
        }
    }
    for (index, (actual, expected)) in surface_region.cells.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "surface mismatch at index {index}");
    }
}

#[test]
fn surface_only_snow_matches_full_block_surfaces() {
    let mut surface_generator = A104TerrainGenerator::with_snow_covered(97531, true);
    let surface_region = surface_generator.generate_terrain_region(1, -2, 1, 1);
    let mut full_generator = A104TerrainGenerator::with_snow_covered(97531, true);
    let expected = surface_from_blocks(
        1,
        -2,
        &full_generator.generate_terrain_chunk_blocks(1, -2).blocks,
    );
    assert_eq!(surface_region.cells, expected.cells);
}

#[test]
fn sampled_surface_step_one_matches_exact_surface_cells() {
    let mut sampled_generator = A104TerrainGenerator::new(97531);
    let sampled = sampled_generator.generate_terrain_view(-2, 3, 2, 2, 1);
    let mut exact_generator = A104TerrainGenerator::new(97531);
    let exact = exact_generator.generate_terrain_region(-2, 3, 2, 2);

    let mut exact_by_position = std::collections::HashMap::new();
    for cell in exact.cells {
        exact_by_position.insert((cell.world_x, cell.world_z), cell);
    }
    assert_eq!(sampled.sample_width(), 32);
    assert_eq!(sampled.sample_depth(), 32);
    assert!(sampled.cells.iter().all(|cell| {
        exact_by_position
            .get(&(cell.world_x, cell.world_z))
            .is_some_and(|expected| expected == cell)
    }));
}

#[test]
fn coarse_surface_lods_match_exact_cells_at_sample_positions() {
    let mut exact_generator = A104TerrainGenerator::new(97531);
    let exact = exact_generator.generate_terrain_region(-2, 3, 2, 2);
    let exact_by_position = exact
        .cells
        .into_iter()
        .map(|cell| ((cell.world_x, cell.world_z), cell))
        .collect::<std::collections::HashMap<_, _>>();

    for step in [4, 8, 16] {
        let mut sampled_generator = A104TerrainGenerator::new(97531);
        let sampled = sampled_generator.generate_terrain_view(-2, 3, 2, 2, step);
        for cell in sampled.cells {
            let expected = exact_by_position
                .get(&(cell.world_x, cell.world_z))
                .expect("sample position exists in exact region");
            assert_eq!(
                cell, *expected,
                "sample step {step} at ({}, {})",
                cell.world_x, cell.world_z
            );
        }
    }
}

#[test]
fn alpha_12_parallel_surface_regions_match_serial_chunk_surfaces() {
    for version in [MinecraftVersion::A123, MinecraftVersion::A126] {
        let seed = 246813579;
        let mut region_generator = A104TerrainGenerator::with_version(seed, version, false);
        let region = region_generator.generate_terrain_region(-2, 3, 3, 2);

        let mut serial_generator = A104TerrainGenerator::with_version(seed, version, false);
        let mut expected = Vec::new();
        for chunk_z in 3..5 {
            for chunk_x in -2..1 {
                expected.extend(
                    serial_generator
                        .generate_terrain_surface(chunk_x, chunk_z)
                        .cells,
                );
            }
        }
        assert_eq!(
            region.cells, expected,
            "surface region mismatch for {version:?}"
        );

        let mut view_generator = A104TerrainGenerator::with_version(seed, version, false);
        let view = view_generator.generate_terrain_view(-2, 3, 3, 2, 4);
        let expected_by_position = expected
            .into_iter()
            .map(|cell| ((cell.world_x, cell.world_z), cell))
            .collect::<std::collections::HashMap<_, _>>();
        assert!(
            view.cells.iter().all(|cell| {
                expected_by_position
                    .get(&(cell.world_x, cell.world_z))
                    .is_some_and(|expected| expected == cell)
            }),
            "sampled surface mismatch for {version:?}"
        );
    }
}

#[test]
fn sampled_feature_queries_keep_structures_exact() {
    let mut sampled_generator = A104TerrainGenerator::new(12345);
    let sampled =
        sampled_generator.query_features_sampled(-2, -2, 4, 4, &[FeatureLayer::Dungeons], 4);
    let mut exact_generator = A104TerrainGenerator::new(12345);
    let exact = exact_generator.query_features(-2, -2, 4, 4, &[FeatureLayer::Dungeons]);
    assert_eq!(sampled.points, exact.points);
}

#[test]
fn sampled_population_queries_match_individual_chunk_queries() {
    let layers = [
        FeatureLayer::Ores,
        FeatureLayer::Trees,
        FeatureLayer::Vegetation,
        FeatureLayer::Liquids,
        FeatureLayer::Clay,
        FeatureLayer::Reeds,
        FeatureLayer::Pumpkins,
    ];
    let mut sampled_generator =
        A104TerrainGenerator::with_version(12345, MinecraftVersion::A126, false);
    let sampled = sampled_generator.query_features_sampled(-2, -2, 6, 6, &layers, 2);

    let mut expected_generator =
        A104TerrainGenerator::with_version(12345, MinecraftVersion::A126, false);
    let mut expected = Vec::new();
    for chunk_z in (-2..4).step_by(2) {
        for chunk_x in (-2..4).step_by(2) {
            expected.extend(
                expected_generator
                    .query_chunk_features(chunk_x, chunk_z, &layers)
                    .points,
            );
        }
    }
    assert_eq!(sampled.points, expected);
}

#[test]
fn dungeon_queries_match_full_population_surface_state() {
    for seed in [0, 1, 12345, -987654321] {
        let mut full = A104TerrainGenerator::new(seed);
        let expected = full
            .generate_populated_region_with_features(-2, -2, 4, 4, &[FeatureLayer::Dungeons])
            .1;
        let mut optimized = A104TerrainGenerator::new(seed);
        let actual = optimized.query_features(-2, -2, 4, 4, &[FeatureLayer::Dungeons]);
        assert_eq!(actual, expected, "seed {seed}");
    }
}

#[test]
fn staged_population_matches_full_generation_for_requested_layers() {
    let cases = [
        (PopulationStage::Dungeons, FeatureLayer::Dungeons),
        (PopulationStage::Clay, FeatureLayer::Clay),
        (PopulationStage::Ores, FeatureLayer::Ores),
        (PopulationStage::Trees, FeatureLayer::Trees),
        (PopulationStage::Vegetation, FeatureLayer::Vegetation),
        (PopulationStage::Reeds, FeatureLayer::Reeds),
        (PopulationStage::Pumpkins, FeatureLayer::Pumpkins),
        (PopulationStage::Liquids, FeatureLayer::Liquids),
    ];

    for (stage, layer) in cases {
        let mut staged_generator = A104TerrainGenerator::new(246813579);
        let staged_world = staged_generator.generate_populated_world(-1, 2, 2, 2, stage);
        let mut full_generator = A104TerrainGenerator::new(246813579);
        let full_world =
            full_generator.generate_populated_world(-1, 2, 2, 2, PopulationStage::Liquids);

        for chunk_z in 2..4 {
            for chunk_x in -1..1 {
                let staged_blocks = staged_world.chunk(chunk_x, chunk_z).unwrap();
                let full_blocks = full_world.chunk(chunk_x, chunk_z).unwrap();
                let mut staged_points = Vec::new();
                let mut full_points = Vec::new();
                collect_feature_points(
                    chunk_x,
                    chunk_z,
                    staged_blocks,
                    &[layer],
                    &mut staged_points,
                );
                collect_feature_points(chunk_x, chunk_z, full_blocks, &[layer], &mut full_points);
                assert_eq!(
                    staged_points, full_points,
                    "stage {stage:?}, layer {layer:?}"
                );
            }
        }
    }
}

#[test]
fn a123_pumpkins_are_queryable_and_stop_before_unrelated_population() {
    let mut found = None;
    for seed in 0..64_i64 {
        let mut generator = A104TerrainGenerator::with_version(seed, MinecraftVersion::A123, false);
        let features = generator.query_features(-4, -4, 8, 8, &[FeatureLayer::Pumpkins]);
        if let Some(point) = features.points.first().copied() {
            found = Some((seed, point));
            break;
        }
    }

    let (_seed, point) = found.expect("the deterministic pumpkin sample should contain a pumpkin");
    assert_eq!(point.layer, FeatureLayer::Pumpkins);
    assert_eq!(point.block_id, BLOCK_PUMPKIN);

    let mut staged_generator =
        A104TerrainGenerator::with_version(246813579, MinecraftVersion::A123, false);
    let staged_world =
        staged_generator.generate_populated_world(-1, 2, 2, 2, PopulationStage::Pumpkins);
    let mut full_generator =
        A104TerrainGenerator::with_version(246813579, MinecraftVersion::A123, false);
    let full_world = full_generator.generate_populated_world(-1, 2, 2, 2, PopulationStage::Liquids);

    for chunk_z in 2..4 {
        for chunk_x in -1..1 {
            let mut staged_points = Vec::new();
            let mut full_points = Vec::new();
            collect_feature_points(
                chunk_x,
                chunk_z,
                staged_world.chunk(chunk_x, chunk_z).unwrap(),
                &[FeatureLayer::Pumpkins],
                &mut staged_points,
            );
            collect_feature_points(
                chunk_x,
                chunk_z,
                full_world.chunk(chunk_x, chunk_z).unwrap(),
                &[FeatureLayer::Pumpkins],
                &mut full_points,
            );
            assert_eq!(staged_points, full_points);
        }
    }
}

#[test]
fn every_supported_version_exercises_every_feature_layer() {
    let versions = [
        MinecraftVersion::A104,
        MinecraftVersion::A105,
        MinecraftVersion::A106,
        MinecraftVersion::A10601,
        MinecraftVersion::A10603,
        MinecraftVersion::A107,
        MinecraftVersion::A10801,
        MinecraftVersion::A109,
        MinecraftVersion::A1010,
        MinecraftVersion::A1011,
        MinecraftVersion::A1012,
        MinecraftVersion::A1013,
        MinecraftVersion::A1015,
        MinecraftVersion::A1017_02,
        MinecraftVersion::A123,
        MinecraftVersion::A126,
    ];

    for version in versions {
        for layer in FeatureLayer::ALL {
            let mut queried = A104TerrainGenerator::with_version(12345, version, false);
            let actual = queried.query_features(-1, -1, 2, 2, &[layer]);

            let mut combined = A104TerrainGenerator::with_version(12345, version, false);
            let expected = combined
                .generate_populated_region_with_features(-1, -1, 2, 2, &[layer])
                .1;

            assert_eq!(
                actual.points,
                expected.points,
                "feature layer {layer:?} diverged for {}",
                version.as_str()
            );
            assert!(
                actual.points.iter().all(|point| point.layer == layer),
                "feature query returned another layer for {} / {layer:?}",
                version.as_str()
            );
        }
    }
}

#[test]
fn seed_1234_has_the_documented_monolith() {
    let generator = A104TerrainGenerator::new(1234);
    assert!(generator.is_monolith_at(-10050, -1943));
}

#[test]
fn horizontal_monolith_noise_matches_reference_sample() {
    let generator = A104TerrainGenerator::new(8676641231682978167);
    let hill_noise = generator
        .noise_gen6
        .generate_noise_horizontal_2d(-656.0, 1084.0);
    assert!((hill_noise - -523.681051).abs() < 1e-6);
}

#[test]
fn monolith_feature_queries_return_noise_samples_without_population() {
    let mut generator = A104TerrainGenerator::new(1234);
    let region = generator.query_features(-629, -122, 1, 1, &[FeatureLayer::Monoliths]);
    assert!(region.points.iter().any(|point| {
        point.layer == FeatureLayer::Monoliths
            && (point.world_x + 10050).abs() <= 3
            && (point.world_z + 1943).abs() <= 3
    }));
}

#[test]
fn a1017_02_reuses_the_verified_a1015_generation_path() {
    for seed in [0, 1, 12345, -987654321] {
        for (chunk_x, chunk_z) in [(0, 0), (1, -1), (-32, 47)] {
            let mut a1015 =
                A104TerrainGenerator::with_version(seed, MinecraftVersion::A1015, false);
            let mut a1017_02 =
                A104TerrainGenerator::with_version(seed, MinecraftVersion::A1017_02, false);
            assert_eq!(
                a1017_02.generate_chunk_blocks(chunk_x, chunk_z),
                a1015.generate_chunk_blocks(chunk_x, chunk_z),
                "terrain/caves differ for seed {seed} at ({chunk_x}, {chunk_z})"
            );

            let mut a1015 =
                A104TerrainGenerator::with_version(seed, MinecraftVersion::A1015, false);
            let mut a1017_02 =
                A104TerrainGenerator::with_version(seed, MinecraftVersion::A1017_02, false);
            assert_eq!(
                a1017_02.generate_populated_chunk(chunk_x, chunk_z),
                a1015.generate_populated_chunk(chunk_x, chunk_z),
                "population differs for seed {seed} at ({chunk_x}, {chunk_z})"
            );
        }
    }
}
