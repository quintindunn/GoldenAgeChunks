//! Reusable world-generation primitives for the Minecraft seed map.
//!
//! The first implementation ports the terrain/noise path from the
//! `a1.0.4` source branch.  It deliberately exposes a library API instead
//! of making the web viewer the source of truth: future versions and tools can
//! query chunks directly without going through HTTP.

mod constants;
mod features;
mod noise;
mod population;
mod render;
mod seed;
mod types;

pub use render::block_color;
pub use seed::parse_seed;
pub use types::*;

use constants::*;
use features::{block_index, chunk_seed, collect_feature_points, surface_from_blocks};
use noise::{cos_table, floor_double, sin_table, JavaRandom, NoiseGeneratorOctaves};
use population::{
    generate_dungeon, generate_flower, generate_liquid, generate_minable, generate_tree,
    skip_minable, PopulationStage, PopulationWorld,
};

/// The a1.0.4 terrain generator.
///
/// This is intentionally stateful because that mirrors the original Java
/// implementation's noise-generator ownership.  Each chunk resets the Java
/// random stream to the chunk-derived seed, making chunk and range queries
/// deterministic regardless of the order in which they are requested.
pub struct A104TerrainGenerator {
    world_seed: i64,
    snow_covered: bool,
    rand: JavaRandom,
    noise_gen1: NoiseGeneratorOctaves,
    noise_gen2: NoiseGeneratorOctaves,
    noise_gen3: NoiseGeneratorOctaves,
    noise_gen4: NoiseGeneratorOctaves,
    noise_gen5: NoiseGeneratorOctaves,
    noise_gen6: NoiseGeneratorOctaves,
    noise_gen7: NoiseGeneratorOctaves,
    mob_spawner_noise: NoiseGeneratorOctaves,
}

impl A104TerrainGenerator {
    pub fn new(world_seed: i64) -> Self {
        Self::with_snow_covered(world_seed, false)
    }

    /// Construct a generator with the world-level snow flag used by a1.0.4.
    /// New worlds choose this flag outside the chunk generator and save it in
    /// level.dat, so callers must supply it when reproducing an existing save.
    pub fn with_snow_covered(world_seed: i64, snow_covered: bool) -> Self {
        let mut rand = JavaRandom::new(world_seed);
        Self {
            world_seed,
            snow_covered,
            rand: JavaRandom::new(world_seed),
            noise_gen1: NoiseGeneratorOctaves::new(&mut rand, 16),
            noise_gen2: NoiseGeneratorOctaves::new(&mut rand, 16),
            noise_gen3: NoiseGeneratorOctaves::new(&mut rand, 8),
            noise_gen4: NoiseGeneratorOctaves::new(&mut rand, 4),
            noise_gen5: NoiseGeneratorOctaves::new(&mut rand, 4),
            noise_gen6: NoiseGeneratorOctaves::new(&mut rand, 10),
            noise_gen7: NoiseGeneratorOctaves::new(&mut rand, 16),
            mob_spawner_noise: NoiseGeneratorOctaves::new(&mut rand, 8),
        }
    }

    pub fn world_seed(&self) -> i64 {
        self.world_seed
    }

    pub fn snow_covered(&self) -> bool {
        self.snow_covered
    }

    /// Generate terrain and surface replacement without carving caves.
    /// This is the fast path for a top-down map that does not request cave
    /// data or population features.
    pub fn generate_terrain_chunk_blocks(&mut self, chunk_x: i32, chunk_z: i32) -> ChunkBlocks {
        self.rand.set_seed(chunk_seed(chunk_x, chunk_z));

        let mut blocks = vec![BLOCK_AIR; BLOCKS_PER_CHUNK];
        self.generate_terrain(chunk_x, chunk_z, &mut blocks);
        self.replace_surface_blocks(chunk_x, chunk_z, &mut blocks);

        ChunkBlocks {
            chunk_x,
            chunk_z,
            blocks,
        }
    }

    /// Generate a chunk with terrain, surface replacement, and caves.
    pub fn generate_chunk_blocks(&mut self, chunk_x: i32, chunk_z: i32) -> ChunkBlocks {
        let mut chunk = self.generate_terrain_chunk_blocks(chunk_x, chunk_z);
        self.carve_caves(chunk_x, chunk_z, &mut chunk.blocks);
        chunk
    }

    /// Generate a chunk after a1.0.4's population pass. Population is allowed
    /// to spill across chunk borders, so the four population origins that can
    /// affect the requested chunk are applied to a small terrain-backed world.
    pub fn generate_populated_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> ChunkBlocks {
        let mut world =
            self.generate_populated_world(chunk_x, chunk_z, 1, 1, PopulationStage::Liquids);

        ChunkBlocks {
            chunk_x,
            chunk_z,
            blocks: world
                .chunks
                .remove(&(chunk_x, chunk_z))
                .expect("requested terrain chunk exists"),
        }
    }

    fn generate_populated_world(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        stage: PopulationStage,
    ) -> PopulationWorld {
        let mut world = PopulationWorld::default();
        let max_chunk_x = min_chunk_x + width_chunks as i32;
        let max_chunk_z = min_chunk_z + depth_chunks as i32;

        // Each target chunk can receive population edits from the chunk to
        // its west/north and from itself. Build one-cell terrain padding so
        // the whole requested rectangle can share one population world.
        for x in (min_chunk_x - 1)..=max_chunk_x {
            for z in (min_chunk_z - 1)..=max_chunk_z {
                let chunk = self.generate_chunk_blocks(x, z);
                world.chunks.insert((x, z), chunk.blocks);
            }
        }

        // Keep the same x/z order used by generate_populated_chunk. This is
        // observable when population edits overlap at chunk borders.
        for x in (min_chunk_x - 1)..max_chunk_x {
            for z in (min_chunk_z - 1)..max_chunk_z {
                self.populate_one(x, z, &mut world, stage);
            }
        }
        world
    }

    fn populate_one(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        world: &mut PopulationWorld,
        stage: PopulationStage,
    ) {
        self.rand.set_seed(self.world_seed);
        let odd_x = self.rand.next_long() / 2 * 2 + 1;
        let odd_z = self.rand.next_long() / 2 * 2 + 1;
        self.rand.set_seed(
            (chunk_x as i64)
                .wrapping_mul(odd_x)
                .wrapping_add((chunk_z as i64).wrapping_mul(odd_z))
                ^ self.world_seed,
        );

        let origin_x = chunk_x * 16;
        let origin_z = chunk_z * 16;
        for _ in 0..4 {
            let x = origin_x + self.rand.next_int(16) + 8;
            let y = self.rand.next_int(128);
            let z = origin_z + self.rand.next_int(16) + 8;
            let _ = generate_dungeon(world, &mut self.rand, x, y, z);
        }
        if stage == PopulationStage::Dungeons {
            return;
        }

        let generate_ores = stage >= PopulationStage::Ores;
        for _ in 0..20 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 128, 0);
            if generate_ores {
                generate_minable(world, &mut self.rand, x, y, z, BLOCK_DIRT, 32);
            } else {
                skip_minable(&mut self.rand, 32);
            }
        }
        for _ in 0..10 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 128, 0);
            if generate_ores {
                generate_minable(world, &mut self.rand, x, y, z, BLOCK_GRAVEL, 32);
            } else {
                skip_minable(&mut self.rand, 32);
            }
        }
        for _ in 0..20 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 128, 0);
            if generate_ores {
                generate_minable(world, &mut self.rand, x, y, z, BLOCK_COAL_ORE, 16);
            } else {
                skip_minable(&mut self.rand, 16);
            }
        }
        for _ in 0..20 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 64, 0);
            if generate_ores {
                generate_minable(world, &mut self.rand, x, y, z, BLOCK_IRON_ORE, 8);
            } else {
                skip_minable(&mut self.rand, 8);
            }
        }
        for _ in 0..2 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 32, 0);
            if generate_ores {
                generate_minable(world, &mut self.rand, x, y, z, BLOCK_GOLD_ORE, 8);
            } else {
                skip_minable(&mut self.rand, 8);
            }
        }
        for _ in 0..8 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 16, 0);
            if generate_ores {
                generate_minable(world, &mut self.rand, x, y, z, BLOCK_REDSTONE_ORE, 7);
            } else {
                skip_minable(&mut self.rand, 7);
            }
        }
        let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 16, 0);
        if generate_ores {
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_DIAMOND_ORE, 7);
        } else {
            skip_minable(&mut self.rand, 7);
        }

        if stage == PopulationStage::Ores {
            return;
        }

        let noise = self
            .mob_spawner_noise
            .generate_noise_2d(origin_x as f64 * 0.5, origin_z as f64 * 0.5);
        let mut tree_count = ((noise / 8.0 + self.rand.next_double() * 4.0 + 4.0) / 3.0) as i32;
        if tree_count < 0 {
            tree_count = 0;
        }
        if self.rand.next_int(10) == 0 {
            tree_count += 1;
        }
        for _ in 0..tree_count {
            let x = origin_x + self.rand.next_int(16) + 8;
            let z = origin_z + self.rand.next_int(16) + 8;
            let y = world.height_value(x, z);
            generate_tree(world, &mut self.rand, x, y, z);
        }

        if stage == PopulationStage::Trees {
            return;
        }

        for _ in 0..2 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(world, &mut self.rand, x, y, z, BLOCK_YELLOW_FLOWER);
        }
        if self.rand.next_int(2) == 0 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(world, &mut self.rand, x, y, z, BLOCK_RED_FLOWER);
        }
        if self.rand.next_int(4) == 0 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(world, &mut self.rand, x, y, z, BLOCK_BROWN_MUSHROOM);
        }
        if self.rand.next_int(8) == 0 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(world, &mut self.rand, x, y, z, BLOCK_RED_MUSHROOM);
        }
        if stage == PopulationStage::Vegetation {
            return;
        }
        for _ in 0..50 {
            let x = origin_x + self.rand.next_int(16) + 8;
            let y_bound = self.rand.next_int(120) + 8;
            let y = self.rand.next_int(y_bound);
            let z = origin_z + self.rand.next_int(16) + 8;
            generate_liquid(world, &mut self.rand, x, y, z, BLOCK_WATER_MOVING);
        }
        for _ in 0..20 {
            let x = origin_x + self.rand.next_int(16) + 8;
            let inner = self.rand.next_int(112) + 8;
            let middle = self.rand.next_int(inner) + 8;
            let y = self.rand.next_int(middle);
            let z = origin_z + self.rand.next_int(16) + 8;
            generate_liquid(world, &mut self.rand, x, y, z, BLOCK_LAVA_MOVING);
        }
        if self.snow_covered {
            for x in (origin_x + 8)..(origin_x + 24) {
                for z in (origin_z + 8)..(origin_z + 24) {
                    let y = world.height_value(x, z);
                    if y > 0
                        && y < 128
                        && world.get(x, y, z) == BLOCK_AIR
                        && world.is_solid(x, y - 1, z)
                        && world.get(x, y - 1, z) != BLOCK_ICE
                    {
                        world.set(x, y, z, 78);
                    }
                }
            }
        }
    }

    fn next_population_position(
        &mut self,
        origin_x: i32,
        origin_z: i32,
        x_offset: i32,
        y_bound: i32,
        z_offset: i32,
    ) -> (i32, i32, i32) {
        (
            origin_x + self.rand.next_int(16) + x_offset,
            self.rand.next_int(y_bound),
            origin_z + self.rand.next_int(16) + z_offset,
        )
    }

    pub fn generate_chunk_surface(&mut self, chunk_x: i32, chunk_z: i32) -> ChunkSurface {
        let chunk = self.generate_chunk_blocks(chunk_x, chunk_z);
        surface_from_blocks(chunk_x, chunk_z, &chunk.blocks)
    }

    pub fn generate_terrain_surface(&mut self, chunk_x: i32, chunk_z: i32) -> ChunkSurface {
        let chunk = self.generate_terrain_chunk_blocks(chunk_x, chunk_z);
        surface_from_blocks(chunk_x, chunk_z, &chunk.blocks)
    }

    pub fn generate_populated_surface(&mut self, chunk_x: i32, chunk_z: i32) -> ChunkSurface {
        let chunk = self.generate_populated_chunk(chunk_x, chunk_z);
        surface_from_blocks(chunk_x, chunk_z, &chunk.blocks)
    }

    pub fn generate_populated_region(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> SurfaceRegion {
        let width_chunks = width_chunks.clamp(1, 64);
        let depth_chunks = depth_chunks.clamp(1, 64);
        let world = self.generate_populated_world(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            PopulationStage::Liquids,
        );
        let mut cells = Vec::with_capacity(
            width_chunks as usize * depth_chunks as usize * CHUNK_SIZE * CHUNK_SIZE,
        );
        for chunk_z in 0..depth_chunks {
            for chunk_x in 0..width_chunks {
                let chunk_x = min_chunk_x + chunk_x as i32;
                let chunk_z = min_chunk_z + chunk_z as i32;
                let blocks = world
                    .chunks
                    .get(&(chunk_x, chunk_z))
                    .expect("requested terrain chunk exists");
                cells.extend(surface_from_blocks(chunk_x, chunk_z, blocks).cells);
            }
        }
        SurfaceRegion {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            cells,
        }
    }

    /// Generate a populated map region and selected feature points in one
    /// shared world. This avoids regenerating the same terrain and population
    /// passes once for the surface and again for overlays.
    pub fn generate_populated_region_with_features(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        layers: &[FeatureLayer],
    ) -> (SurfaceRegion, FeatureRegion) {
        let width_chunks = width_chunks.clamp(1, 64);
        let depth_chunks = depth_chunks.clamp(1, 64);

        // A plain surface map does not need population at all. In particular,
        // do not run trees, ores, flowers, dungeons, or springs just to return
        // an empty overlay array. Snow is part of the populated surface pass,
        // so it remains an explicit reason to take the slower path.
        if layers.is_empty() && !self.snow_covered {
            return (
                self.generate_terrain_region(min_chunk_x, min_chunk_z, width_chunks, depth_chunks),
                FeatureRegion {
                    min_chunk_x,
                    min_chunk_z,
                    width_chunks,
                    depth_chunks,
                    points: Vec::new(),
                },
            );
        }

        let stage = PopulationStage::from_layers(layers).unwrap_or(PopulationStage::Liquids);
        let world = self.generate_populated_world(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            if self.snow_covered {
                PopulationStage::Liquids
            } else {
                stage
            },
        );
        let mut cells = Vec::with_capacity(
            width_chunks as usize * depth_chunks as usize * CHUNK_SIZE * CHUNK_SIZE,
        );
        let mut points = Vec::new();
        for chunk_z in 0..depth_chunks {
            for chunk_x in 0..width_chunks {
                let chunk_x = min_chunk_x + chunk_x as i32;
                let chunk_z = min_chunk_z + chunk_z as i32;
                let blocks = world
                    .chunks
                    .get(&(chunk_x, chunk_z))
                    .expect("requested terrain chunk exists");
                cells.extend(surface_from_blocks(chunk_x, chunk_z, blocks).cells);
                if !layers.is_empty() {
                    collect_feature_points(chunk_x, chunk_z, blocks, layers, &mut points);
                }
            }
        }
        (
            SurfaceRegion {
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                cells,
            },
            FeatureRegion {
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                points,
            },
        )
    }

    /// Query one chunk for selected population features.
    pub fn query_chunk_features(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        layers: &[FeatureLayer],
    ) -> FeatureRegion {
        self.query_features(chunk_x, chunk_z, 1, 1, layers)
    }

    /// Query any rectangular chunk range for selected population features.
    /// The returned points use absolute world block coordinates and include
    /// their generation height, so callers can inspect or render them without
    /// knowing the chunk layout.
    pub fn query_features(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        layers: &[FeatureLayer],
    ) -> FeatureRegion {
        let width_chunks = width_chunks.clamp(1, 64);
        let depth_chunks = depth_chunks.clamp(1, 64);
        let mut points = Vec::new();

        if !layers.is_empty() {
            let stage = PopulationStage::from_layers(layers).unwrap_or(PopulationStage::Liquids);
            let world = self.generate_populated_world(
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                if self.snow_covered {
                    PopulationStage::Liquids
                } else {
                    stage
                },
            );
            for chunk_z in 0..depth_chunks {
                for chunk_x in 0..width_chunks {
                    let chunk_x = min_chunk_x + chunk_x as i32;
                    let chunk_z = min_chunk_z + chunk_z as i32;
                    let blocks = world
                        .chunks
                        .get(&(chunk_x, chunk_z))
                        .expect("requested terrain chunk exists");
                    collect_feature_points(chunk_x, chunk_z, blocks, layers, &mut points);
                }
            }
        }

        FeatureRegion {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            points,
        }
    }

    pub fn generate_region(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> SurfaceRegion {
        let width_chunks = width_chunks.clamp(1, 64);
        let depth_chunks = depth_chunks.clamp(1, 64);
        let mut cells = Vec::with_capacity(
            width_chunks as usize * depth_chunks as usize * CHUNK_SIZE * CHUNK_SIZE,
        );

        for chunk_z in 0..depth_chunks {
            for chunk_x in 0..width_chunks {
                cells.extend(
                    self.generate_chunk_surface(
                        min_chunk_x + chunk_x as i32,
                        min_chunk_z + chunk_z as i32,
                    )
                    .cells,
                );
            }
        }

        SurfaceRegion {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            cells,
        }
    }

    pub fn generate_terrain_region(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> SurfaceRegion {
        let width_chunks = width_chunks.clamp(1, 64);
        let depth_chunks = depth_chunks.clamp(1, 64);
        let mut cells = Vec::with_capacity(
            width_chunks as usize * depth_chunks as usize * CHUNK_SIZE * CHUNK_SIZE,
        );

        for chunk_z in 0..depth_chunks {
            for chunk_x in 0..width_chunks {
                cells.extend(
                    self.generate_terrain_surface(
                        min_chunk_x + chunk_x as i32,
                        min_chunk_z + chunk_z as i32,
                    )
                    .cells,
                );
            }
        }

        SurfaceRegion {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            cells,
        }
    }
    fn generate_terrain(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        let x_size = 5;
        let y_size = 17;
        let z_size = 5;
        let noise =
            self.initialize_noise_field(chunk_x * 4, 0, chunk_z * 4, x_size, y_size, z_size);

        for x_segment in 0..4 {
            for z_segment in 0..4 {
                for y_segment in 0..16 {
                    let index = |x: usize, z: usize, y: usize| (x * z_size + z) * y_size + y;
                    let mut n000 = noise[index(x_segment, z_segment, y_segment)];
                    let mut n001 = noise[index(x_segment, z_segment + 1, y_segment)];
                    let mut n100 = noise[index(x_segment + 1, z_segment, y_segment)];
                    let mut n101 = noise[index(x_segment + 1, z_segment + 1, y_segment)];
                    let n000_delta =
                        (noise[index(x_segment, z_segment, y_segment + 1)] - n000) * 0.125;
                    let n001_delta =
                        (noise[index(x_segment, z_segment + 1, y_segment + 1)] - n001) * 0.125;
                    let n100_delta =
                        (noise[index(x_segment + 1, z_segment, y_segment + 1)] - n100) * 0.125;
                    let n101_delta =
                        (noise[index(x_segment + 1, z_segment + 1, y_segment + 1)] - n101) * 0.125;

                    for y_step in 0..8 {
                        let mut z00 = n000;
                        let mut z01 = n001;
                        let z00_delta = (n100 - n000) * 0.25;
                        let z01_delta = (n101 - n001) * 0.25;

                        for x_step in 0..4 {
                            let mut value = z00;
                            let value_delta = (z01 - z00) * 0.25;
                            for z_step in 0..4 {
                                let local_x = x_segment * 4 + x_step;
                                let local_y = y_segment * 8 + y_step;
                                let local_z = z_segment * 4 + z_step;
                                let mut block = BLOCK_AIR;
                                if local_y < 64 {
                                    block = if self.snow_covered && local_y >= 63 {
                                        BLOCK_ICE
                                    } else {
                                        BLOCK_WATER_STILL
                                    };
                                }
                                if value > 0.0 {
                                    block = BLOCK_STONE;
                                }
                                blocks[block_index(local_x, local_y, local_z)] = block;
                                value += value_delta;
                            }
                            z00 += z00_delta;
                            z01 += z01_delta;
                        }

                        n000 += n000_delta;
                        n001 += n001_delta;
                        n100 += n100_delta;
                        n101 += n101_delta;
                    }
                }
            }
        }
    }

    fn replace_surface_blocks(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        let sand_noise = self.noise_gen4.generate_noise_octaves(
            chunk_x as f64 * 16.0,
            chunk_z as f64 * 16.0,
            0.0,
            16,
            16,
            1,
            1.0 / 32.0,
            1.0 / 32.0,
            1.0,
        );
        let gravel_noise = self.noise_gen4.generate_noise_octaves(
            chunk_z as f64 * 16.0,
            109.0134,
            chunk_x as f64 * 16.0,
            16,
            1,
            16,
            1.0 / 32.0,
            1.0,
            1.0 / 32.0,
        );
        let stone_noise = self.noise_gen5.generate_noise_octaves(
            chunk_x as f64 * 16.0,
            chunk_z as f64 * 16.0,
            0.0,
            16,
            16,
            1,
            1.0 / 16.0,
            1.0 / 16.0,
            1.0 / 16.0,
        );

        for local_x in 0..16 {
            for local_z in 0..16 {
                let noise_index = local_x + local_z * 16;
                let sand = sand_noise[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let gravel = gravel_noise[noise_index] + self.rand.next_double() * 0.2 > 3.0;
                let depth =
                    (stone_noise[noise_index] / 3.0 + 3.0 + self.rand.next_double() * 0.25) as i32;
                let mut remaining = -1;
                let mut top_block = BLOCK_GRASS;
                let mut filler_block = BLOCK_DIRT;

                for y in (0..128).rev() {
                    let index = block_index(local_x, y, local_z);
                    if y as i32 <= self.rand.next_int(6) - 1 {
                        blocks[index] = BLOCK_BEDROCK;
                    } else {
                        let block = blocks[index];
                        if block == BLOCK_AIR {
                            remaining = -1;
                        } else if block == BLOCK_STONE && remaining == -1 {
                            if depth <= 0 {
                                top_block = BLOCK_AIR;
                                filler_block = BLOCK_STONE;
                            } else if (60..=65).contains(&y) {
                                top_block = BLOCK_GRASS;
                                filler_block = BLOCK_DIRT;
                                if gravel {
                                    top_block = BLOCK_AIR;
                                    filler_block = BLOCK_GRAVEL;
                                }
                                if sand {
                                    top_block = BLOCK_SAND;
                                    filler_block = BLOCK_SAND;
                                }
                            }

                            if y < 64 && top_block == BLOCK_AIR {
                                top_block = BLOCK_WATER_STILL;
                            }
                            remaining = depth;
                            blocks[index] = if y >= 63 { top_block } else { filler_block };
                        } else if block == BLOCK_STONE && remaining > 0 {
                            remaining -= 1;
                            blocks[index] = filler_block;
                        }
                    }
                }
            }
        }
    }

    fn carve_caves(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        const RANGE: i32 = 8;

        self.rand.set_seed(self.world_seed);
        let odd_x = self.rand.next_long() / 2 * 2 + 1;
        let odd_z = self.rand.next_long() / 2 * 2 + 1;

        for neighbor_x in (chunk_x - RANGE)..=(chunk_x + RANGE) {
            for neighbor_z in (chunk_z - RANGE)..=(chunk_z + RANGE) {
                self.rand.set_seed(
                    (neighbor_x as i64)
                        .wrapping_mul(odd_x)
                        .wrapping_add((neighbor_z as i64).wrapping_mul(odd_z))
                        ^ self.world_seed,
                );
                let first_bound = self.rand.next_int(40) + 1;
                let second_bound = self.rand.next_int(first_bound) + 1;
                let mut cave_count = self.rand.next_int(second_bound);
                if self.rand.next_int(15) != 0 {
                    cave_count = 0;
                }

                for _ in 0..cave_count {
                    let start_x = (neighbor_x * 16 + self.rand.next_int(16)) as f64;
                    let height_bound = self.rand.next_int(120) + 8;
                    let start_y = self.rand.next_int(height_bound) as f64;
                    let start_z = (neighbor_z * 16 + self.rand.next_int(16)) as f64;
                    let mut branches = 1;
                    if self.rand.next_int(4) == 0 {
                        let width = 1.0f32 + self.rand.next_float() * 6.0;
                        self.carve_tunnel(
                            chunk_x,
                            chunk_z,
                            blocks,
                            start_x,
                            start_y,
                            start_z,
                            width as f64,
                            0.0,
                            0.0,
                            -1,
                            -1,
                            0.5,
                        );
                        branches += self.rand.next_int(4);
                    }

                    for _ in 0..branches {
                        let yaw = self.rand.next_float() * std::f32::consts::PI * 2.0;
                        let pitch = (self.rand.next_float() - 0.5) * 2.0 / 8.0;
                        let width = self.rand.next_float() * 2.0 + self.rand.next_float();
                        self.carve_tunnel(
                            chunk_x,
                            chunk_z,
                            blocks,
                            start_x,
                            start_y,
                            start_z,
                            width as f64,
                            yaw,
                            pitch,
                            0,
                            0,
                            1.0,
                        );
                    }
                }
            }
        }
    }

    fn carve_tunnel(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        blocks: &mut [u8],
        mut x: f64,
        mut y: f64,
        mut z: f64,
        width: f64,
        mut yaw: f32,
        mut pitch: f32,
        mut start: i32,
        end: i32,
        scale: f64,
    ) {
        let center_x = chunk_x as f64 * 16.0 + 8.0;
        let center_z = chunk_z as f64 * 16.0 + 8.0;
        let mut yaw_delta = 0.0f32;
        let mut pitch_delta = 0.0f32;
        let tunnel_seed = self.rand.next_long();
        let mut random = JavaRandom::new(tunnel_seed);

        let mut length = end;
        if length <= 0 {
            length = 112 - random.next_int(28);
        }

        let mut is_room = false;
        if start == -1 {
            start = length / 2;
            is_room = true;
        }

        let split_point = random.next_int(length / 2) + length / 4;
        let mut step = start;
        let branch = random.next_int(6) == 0;

        while step < length {
            let radius = 1.5
                + (sin_table(step as f32 * std::f32::consts::PI / length as f32) * width as f32)
                    as f64;
            let vertical_radius = radius * scale;
            let yaw_cos = cos_table(pitch);
            let yaw_sin = sin_table(pitch);
            x += (cos_table(yaw) * yaw_cos) as f64;
            y += yaw_sin as f64;
            z += (sin_table(yaw) * yaw_cos) as f64;
            if branch {
                pitch *= 0.92;
            } else {
                pitch *= 0.7;
            }
            pitch += pitch_delta * 0.1;
            yaw += yaw_delta * 0.1;
            pitch_delta *= 0.9;
            yaw_delta *= 12.0 / 16.0;
            pitch_delta += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
            yaw_delta += (random.next_float() - random.next_float()) * random.next_float() * 4.0;

            if !is_room && step == split_point && width > 1.0 {
                let left_width = random.next_float() * 0.5 + 0.5;
                self.carve_tunnel(
                    chunk_x,
                    chunk_z,
                    blocks,
                    x,
                    y,
                    z,
                    left_width as f64,
                    yaw - std::f32::consts::PI / 2.0,
                    pitch / 3.0,
                    step,
                    length,
                    1.0,
                );
                let right_width = random.next_float() * 0.5 + 0.5;
                self.carve_tunnel(
                    chunk_x,
                    chunk_z,
                    blocks,
                    x,
                    y,
                    z,
                    right_width as f64,
                    yaw + std::f32::consts::PI / 2.0,
                    pitch / 3.0,
                    step,
                    length,
                    1.0,
                );
                return;
            }

            if is_room || random.next_int(4) != 0 {
                let delta_x = x - center_x;
                let delta_z = z - center_z;
                let remaining = (length - step) as f64;
                let distance_limit = (width as f32 + 2.0 + 16.0) as f64;
                if delta_x * delta_x + delta_z * delta_z - remaining * remaining
                    > distance_limit * distance_limit
                {
                    return;
                }

                if x >= center_x - 16.0 - radius * 2.0
                    && z >= center_z - 16.0 - radius * 2.0
                    && x <= center_x + 16.0 + radius * 2.0
                    && z <= center_z + 16.0 + radius * 2.0
                {
                    let mut min_x = floor_double(x - radius) - chunk_x * 16 - 1;
                    let mut max_x = floor_double(x + radius) - chunk_x * 16 + 1;
                    let mut min_y = floor_double(y - vertical_radius) - 1;
                    let mut max_y = floor_double(y + vertical_radius) + 1;
                    let mut min_z = floor_double(z - radius) - chunk_z * 16 - 1;
                    let mut max_z = floor_double(z + radius) - chunk_z * 16 + 1;
                    min_x = min_x.max(0);
                    max_x = max_x.min(16);
                    min_y = min_y.max(1);
                    max_y = max_y.min(120);
                    min_z = min_z.max(0);
                    max_z = max_z.min(16);

                    let mut intersects_water = false;
                    for local_x in min_x..max_x {
                        if intersects_water {
                            break;
                        }
                        for local_z in min_z..max_z {
                            if intersects_water {
                                break;
                            }
                            let mut local_y = max_y + 1;
                            while local_y >= min_y - 1 {
                                if (0..128).contains(&local_y) {
                                    let block = blocks[block_index(
                                        local_x as usize,
                                        local_y as usize,
                                        local_z as usize,
                                    )];
                                    if block == BLOCK_WATER_MOVING || block == BLOCK_WATER_STILL {
                                        intersects_water = true;
                                    }
                                    if local_y != min_y - 1
                                        && local_x != min_x
                                        && local_x != max_x - 1
                                        && local_z != min_z
                                        && local_z != max_z - 1
                                    {
                                        local_y = min_y;
                                    }
                                }
                                local_y -= 1;
                            }
                        }
                    }

                    if !intersects_water {
                        for local_x in min_x..max_x {
                            let normalized_x =
                                (local_x as f64 + chunk_x as f64 * 16.0 + 0.5 - x) / radius;
                            for local_z in min_z..max_z {
                                let normalized_z =
                                    (local_z as f64 + chunk_z as f64 * 16.0 + 0.5 - z) / radius;
                                let mut index =
                                    block_index(local_x as usize, max_y as usize, local_z as usize);
                                let mut exposed_grass = false;
                                for local_y in (min_y..max_y).rev() {
                                    let normalized_y = (local_y as f64 + 0.5 - y) / vertical_radius;
                                    if normalized_y > -0.7
                                        && normalized_x * normalized_x
                                            + normalized_y * normalized_y
                                            + normalized_z * normalized_z
                                            < 1.0
                                    {
                                        let block = blocks[index];
                                        if block == BLOCK_GRASS {
                                            exposed_grass = true;
                                        }
                                        if block == BLOCK_STONE
                                            || block == BLOCK_DIRT
                                            || block == BLOCK_GRASS
                                        {
                                            if local_y < 10 {
                                                blocks[index] = BLOCK_LAVA_MOVING;
                                            } else {
                                                blocks[index] = BLOCK_AIR;
                                                if exposed_grass && blocks[index - 1] == BLOCK_DIRT
                                                {
                                                    blocks[index - 1] = BLOCK_GRASS;
                                                }
                                            }
                                        }
                                    }
                                    index -= 1;
                                }
                            }
                        }
                    }

                    if is_room {
                        break;
                    }
                }
            }
            step += 1;
        }
    }

    fn initialize_noise_field(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
    ) -> Vec<f64> {
        let noise6 = self.noise_gen6.generate_noise_octaves(
            x as f64, y as f64, z as f64, x_size, 1, z_size, 1.0, 0.0, 1.0,
        );
        let noise7 = self.noise_gen7.generate_noise_octaves(
            x as f64, y as f64, z as f64, x_size, 1, z_size, 100.0, 0.0, 100.0,
        );
        let noise3 = self.noise_gen3.generate_noise_octaves(
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412 / 80.0,
            684.412 / 160.0,
            684.412 / 80.0,
        );
        let noise1 = self.noise_gen1.generate_noise_octaves(
            x as f64, y as f64, z as f64, x_size, y_size, z_size, 684.412, 684.412, 684.412,
        );
        let noise2 = self.noise_gen2.generate_noise_octaves(
            x as f64, y as f64, z as f64, x_size, y_size, z_size, 684.412, 684.412, 684.412,
        );

        let mut result = vec![0.0; x_size * y_size * z_size];
        let mut noise_index = 0;
        let mut field_index = 0;
        for _ in 0..x_size {
            for _ in 0..z_size {
                let mut scale = (noise6[noise_index] + 256.0) / 512.0;
                if scale > 1.0 {
                    scale = 1.0;
                }

                let mut variation = noise7[noise_index] / 8000.0;
                if variation < 0.0 {
                    variation = -variation;
                }
                variation = variation * 3.0 - 3.0;
                if variation < 0.0 {
                    variation /= 2.0;
                    if variation < -1.0 {
                        variation = -1.0;
                    }
                    variation /= 1.4;
                    variation /= 2.0;
                    scale = 0.0;
                } else {
                    if variation > 1.0 {
                        variation = 1.0;
                    }
                    variation /= 6.0;
                }

                scale += 0.5;
                variation = variation * y_size as f64 / 16.0;
                let center = y_size as f64 / 2.0 + variation * 4.0;
                noise_index += 1;

                for y_index in 0..y_size {
                    let mut offset = (y_index as f64 - center) * 12.0 / scale;
                    if offset < 0.0 {
                        offset *= 4.0;
                    }

                    let lower = noise1[field_index] / 512.0;
                    let upper = noise2[field_index] / 512.0;
                    let blend = (noise3[field_index] / 10.0 + 1.0) / 2.0;
                    let mut density = if blend < 0.0 {
                        lower
                    } else if blend > 1.0 {
                        upper
                    } else {
                        lower + (upper - lower) * blend
                    };
                    density -= offset;

                    if y_index > y_size - 4 {
                        let edge = (y_index - (y_size - 4)) as f64 / 3.0;
                        density = density * (1.0 - edge) + -10.0 * edge;
                    }
                    result[field_index] = density;
                    field_index += 1;
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_random_matches_known_value() {
        let mut random = JavaRandom::new(0);
        assert_eq!(random.next(32), -1_155_484_576);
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
    fn staged_population_matches_full_generation_for_requested_layers() {
        let cases = [
            (PopulationStage::Dungeons, FeatureLayer::Dungeons),
            (PopulationStage::Ores, FeatureLayer::Ores),
            (PopulationStage::Trees, FeatureLayer::Trees),
            (PopulationStage::Vegetation, FeatureLayer::Vegetation),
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
                    let staged_blocks = staged_world.chunks.get(&(chunk_x, chunk_z)).unwrap();
                    let full_blocks = full_world.chunks.get(&(chunk_x, chunk_z)).unwrap();
                    let mut staged_points = Vec::new();
                    let mut full_points = Vec::new();
                    collect_feature_points(
                        chunk_x,
                        chunk_z,
                        staged_blocks,
                        &[layer],
                        &mut staged_points,
                    );
                    collect_feature_points(
                        chunk_x,
                        chunk_z,
                        full_blocks,
                        &[layer],
                        &mut full_points,
                    );
                    assert_eq!(
                        staged_points, full_points,
                        "stage {stage:?}, layer {layer:?}"
                    );
                }
            }
        }
    }
}
