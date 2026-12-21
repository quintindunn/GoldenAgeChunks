//! a1.0.4 generation orchestration and public chunk/range APIs.

use crate::big_tree::BigTree;
use crate::biome::{Biome, BiomeManager};
use crate::constants::*;
use crate::features::{chunk_seed, collect_feature_points, surface_from_blocks};
use crate::gpu_noise::{shared_gpu_noise_context, GpuNoiseContext};
use crate::noise::{JavaRandom, NoiseBuffers, NoiseGeneratorOctaves};
use crate::population::{
    generate_cactus, generate_clay, generate_dungeon, generate_flower, generate_lake,
    generate_liquid, generate_minable, generate_pumpkin, generate_reeds, generate_tree, skip_clay,
    skip_minable, skip_reeds, PopulationStage, PopulationWorld,
};
use crate::types::*;
use std::sync::Arc;

/// The a1.0.4 terrain generator.
///
/// This is intentionally stateful because that mirrors the original Java
/// implementation's noise-generator ownership.  Each chunk resets the Java
/// random stream to the chunk-derived seed, making chunk and range queries
/// deterministic regardless of the order in which they are requested.
#[derive(Clone)]
pub struct A104TerrainGenerator {
    pub(crate) world_seed: i64,
    pub(crate) snow_covered: bool,
    pub(crate) version: MinecraftVersion,
    pub(crate) rand: JavaRandom,
    pub(crate) noise_gen1: NoiseGeneratorOctaves,
    pub(crate) noise_gen2: NoiseGeneratorOctaves,
    pub(crate) noise_gen3: NoiseGeneratorOctaves,
    pub(crate) noise_gen4: NoiseGeneratorOctaves,
    pub(crate) noise_gen5: NoiseGeneratorOctaves,
    pub(crate) noise_gen6: NoiseGeneratorOctaves,
    pub(crate) noise_gen7: NoiseGeneratorOctaves,
    pub(crate) mob_spawner_noise: NoiseGeneratorOctaves,
    pub(crate) biome_manager: BiomeManager,
    pub(crate) a123_biomes: Vec<Biome>,
    pub(crate) noise_buffers: NoiseBuffers,
    pub(crate) terrain_backend: TerrainBackend,
    pub(crate) gpu_noise: Option<Arc<GpuNoiseContext>>,
}

impl A104TerrainGenerator {
    pub fn new(world_seed: i64) -> Self {
        Self::with_version(world_seed, MinecraftVersion::A104, false)
    }

    /// Construct a generator with the world-level snow flag used by a1.0.4.
    /// New worlds choose this flag outside the chunk generator and save it in
    /// level.dat, so callers must supply it when reproducing an existing save.
    pub fn with_snow_covered(world_seed: i64, snow_covered: bool) -> Self {
        Self::with_version(world_seed, MinecraftVersion::A104, snow_covered)
    }

    /// Construct a generator for a supported version. Versions that share
    /// terrain reuse the same terrain/noise path and only vary population
    /// behavior where the reference source differs.
    pub fn with_version(world_seed: i64, version: MinecraftVersion, snow_covered: bool) -> Self {
        Self::with_version_and_backend(world_seed, version, snow_covered, TerrainBackend::Cpu)
    }

    /// Construct a generator with an explicit visual terrain backend.
    /// Population and exact feature queries remain CPU-authoritative.
    pub fn with_version_and_backend(
        world_seed: i64,
        version: MinecraftVersion,
        snow_covered: bool,
        requested_backend: TerrainBackend,
    ) -> Self {
        let mut rand = JavaRandom::new(world_seed);
        let gpu_noise = match requested_backend {
            TerrainBackend::Cpu => None,
            TerrainBackend::Auto | TerrainBackend::Gpu => shared_gpu_noise_context(),
        };
        let terrain_backend = if gpu_noise.is_some() {
            requested_backend
        } else {
            TerrainBackend::Cpu
        };
        Self {
            world_seed,
            snow_covered,
            version,
            rand: JavaRandom::new(world_seed),
            noise_gen1: NoiseGeneratorOctaves::new(&mut rand, 16),
            noise_gen2: NoiseGeneratorOctaves::new(&mut rand, 16),
            noise_gen3: NoiseGeneratorOctaves::new(&mut rand, 8),
            noise_gen4: NoiseGeneratorOctaves::new(&mut rand, 4),
            noise_gen5: NoiseGeneratorOctaves::new(&mut rand, 4),
            noise_gen6: NoiseGeneratorOctaves::new(&mut rand, 10),
            noise_gen7: NoiseGeneratorOctaves::new(&mut rand, 16),
            mob_spawner_noise: NoiseGeneratorOctaves::new(&mut rand, 8),
            biome_manager: BiomeManager::new(world_seed),
            a123_biomes: Vec::new(),
            noise_buffers: NoiseBuffers::default(),
            terrain_backend,
            gpu_noise,
        }
    }

    /// Returns the backend actually available for visual terrain generation.
    pub fn terrain_backend(&self) -> TerrainBackend {
        self.terrain_backend
    }

    pub fn world_seed(&self) -> i64 {
        self.world_seed
    }

    pub fn snow_covered(&self) -> bool {
        self.snow_covered
    }

    pub fn version(&self) -> MinecraftVersion {
        self.version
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
        self.generate_populated_chunk_with_options(chunk_x, chunk_z, GenerationOptions::default())
    }

    /// Generate one populated chunk with optional feature-specific work.
    ///
    /// This is primarily useful to callers that need the complete block array
    /// rather than an overlay query, such as differential validators. The
    /// default `generate_populated_chunk` path remains unchanged and keeps
    /// mushroom-light processing disabled.
    pub fn generate_populated_chunk_with_options(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        options: GenerationOptions,
    ) -> ChunkBlocks {
        let mut world = self.generate_populated_world_with_options(
            chunk_x,
            chunk_z,
            1,
            1,
            PopulationStage::Liquids,
            options,
        );

        ChunkBlocks {
            chunk_x,
            chunk_z,
            blocks: world
                .take_chunk(chunk_x, chunk_z)
                .expect("requested terrain chunk exists"),
        }
    }

    pub(crate) fn generate_populated_world(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        stage: PopulationStage,
    ) -> PopulationWorld {
        self.generate_populated_world_with_options(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            stage,
            GenerationOptions::default(),
        )
    }

    fn generate_populated_world_with_options(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        stage: PopulationStage,
        options: GenerationOptions,
    ) -> PopulationWorld {
        let mut world = PopulationWorld::new(
            min_chunk_x - 1,
            min_chunk_z - 1,
            width_chunks + 2,
            depth_chunks + 2,
        );
        let max_chunk_x = min_chunk_x + width_chunks as i32;
        let max_chunk_z = min_chunk_z + depth_chunks as i32;

        // Each target chunk can receive population edits from the chunk to
        // its west/north and from itself. Build one-cell terrain padding so
        // the whole requested rectangle can share one population world.
        let coordinates = ((min_chunk_x - 1)..=max_chunk_x)
            .flat_map(|x| ((min_chunk_z - 1)..=max_chunk_z).map(move |z| (x, z)))
            .collect::<Vec<_>>();
        for (x, z, blocks) in self.generate_chunks_parallel(coordinates, true, 8) {
            world.insert_chunk(x, z, blocks);
        }

        // Keep the same x/z order used by generate_populated_chunk. This is
        // observable when population edits overlap at chunk borders.
        for x in (min_chunk_x - 1)..max_chunk_x {
            for z in (min_chunk_z - 1)..max_chunk_z {
                self.populate_one(x, z, &mut world, stage, None, None, options);
            }
        }
        world
    }

    fn generate_chunks_parallel(
        &mut self,
        coordinates: Vec<(i32, i32)>,
        replace_surface: bool,
        tile_size: i32,
    ) -> Vec<(i32, i32, Vec<u8>)> {
        if coordinates.is_empty() {
            return Vec::new();
        }

        // Alpha 1.2's biome arrays and noise buffers are generator-local, so
        // chunks can safely use independent worker clones. Population still
        // runs afterward in the original deterministic order; only this
        // independent terrain stage is parallelized.
        if self.version.uses_a123_biomes() {
            let worker_count = std::thread::available_parallelism()
                .map(|count| count.get())
                .unwrap_or(1)
                .min(coordinates.len());
            if worker_count == 1 {
                let mut worker = self.clone_for_worker();
                return coordinates
                    .into_iter()
                    .map(|(x, z)| {
                        worker.rand.set_seed(chunk_seed(x, z));
                        let mut blocks = vec![BLOCK_AIR; BLOCKS_PER_CHUNK];
                        worker.generate_terrain(x, z, &mut blocks);
                        if replace_surface {
                            worker.rand.set_seed(chunk_seed(x, z));
                            worker.replace_surface_blocks(x, z, &mut blocks);
                        }
                        worker.carve_caves(x, z, &mut blocks);
                        (x, z, blocks)
                    })
                    .collect();
            }

            let mut worker_coordinates = (0..worker_count)
                .map(|_| Vec::new())
                .collect::<Vec<Vec<(i32, i32)>>>();
            for (index, coordinate) in coordinates.into_iter().enumerate() {
                worker_coordinates[index % worker_count].push(coordinate);
            }
            let (sender, receiver) = std::sync::mpsc::channel();
            return std::thread::scope(|scope| {
                for coordinates in worker_coordinates {
                    let sender = sender.clone();
                    let mut worker = self.clone_for_worker();
                    scope.spawn(move || {
                        for (x, z) in coordinates {
                            worker.rand.set_seed(chunk_seed(x, z));
                            let mut blocks = vec![BLOCK_AIR; BLOCKS_PER_CHUNK];
                            worker.generate_terrain(x, z, &mut blocks);
                            if replace_surface {
                                worker.rand.set_seed(chunk_seed(x, z));
                                worker.replace_surface_blocks(x, z, &mut blocks);
                            }
                            worker.carve_caves(x, z, &mut blocks);
                            sender.send((x, z, blocks)).expect("chunk receiver exists");
                        }
                    });
                }
                drop(sender);
                receiver.iter().collect()
            });
        }
        let min_chunk_x = coordinates.iter().map(|(x, _)| *x).min().unwrap();
        let max_chunk_x = coordinates.iter().map(|(x, _)| *x).max().unwrap();
        let min_chunk_z = coordinates.iter().map(|(_, z)| *z).min().unwrap();
        let max_chunk_z = coordinates.iter().map(|(_, z)| *z).max().unwrap();
        let mut tiles = Vec::new();
        for tile_x in (min_chunk_x..=max_chunk_x).step_by(tile_size as usize) {
            for tile_z in (min_chunk_z..=max_chunk_z).step_by(tile_size as usize) {
                tiles.push((
                    tile_x,
                    tile_z,
                    (max_chunk_x - tile_x + 1).min(tile_size) as u32,
                    (max_chunk_z - tile_z + 1).min(tile_size) as u32,
                ));
            }
        }
        let worker_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1)
            .min(tiles.len());
        if worker_count == 1 {
            let mut result = Vec::with_capacity(coordinates.len());
            for (tile_x, tile_z, width, depth) in tiles {
                for (x, z, mut blocks) in
                    self.generate_terrain_chunks_batched(tile_x, tile_z, width, depth)
                {
                    if replace_surface {
                        self.rand.set_seed(chunk_seed(x, z));
                        self.replace_surface_blocks(x, z, &mut blocks);
                    }
                    self.carve_caves(x, z, &mut blocks);
                    result.push((x, z, blocks));
                }
            }
            return result;
        }

        let mut worker_tiles = (0..worker_count)
            .map(|_| Vec::new())
            .collect::<Vec<Vec<(i32, i32, u32, u32)>>>();
        for (index, tile) in tiles.into_iter().enumerate() {
            worker_tiles[index % worker_count].push(tile);
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            for tiles in worker_tiles {
                let sender = sender.clone();
                let mut generator = self.clone_for_worker();
                scope.spawn(move || {
                    for (tile_x, tile_z, width, depth) in tiles {
                        for (x, z, mut blocks) in
                            generator.generate_terrain_chunks_batched(tile_x, tile_z, width, depth)
                        {
                            if replace_surface {
                                generator.rand.set_seed(chunk_seed(x, z));
                                generator.replace_surface_blocks(x, z, &mut blocks);
                            }
                            generator.carve_caves(x, z, &mut blocks);
                            sender.send((x, z, blocks)).expect("chunk receiver exists");
                        }
                    }
                });
            }
            drop(sender);
            receiver.iter().collect()
        })
    }

    fn clone_for_worker(&self) -> Self {
        Self {
            world_seed: self.world_seed,
            snow_covered: self.snow_covered,
            version: self.version,
            rand: self.rand.clone(),
            noise_gen1: self.noise_gen1.clone(),
            noise_gen2: self.noise_gen2.clone(),
            noise_gen3: self.noise_gen3.clone(),
            noise_gen4: self.noise_gen4.clone(),
            noise_gen5: self.noise_gen5.clone(),
            noise_gen6: self.noise_gen6.clone(),
            noise_gen7: self.noise_gen7.clone(),
            mob_spawner_noise: self.mob_spawner_noise.clone(),
            biome_manager: self.biome_manager.clone(),
            a123_biomes: self.a123_biomes.clone(),
            noise_buffers: NoiseBuffers::default(),
            terrain_backend: self.terrain_backend,
            gpu_noise: self.gpu_noise.clone(),
        }
    }

    pub(crate) fn clone_for_surface_worker(&self) -> Self {
        let mut worker = self.clone_for_worker();
        worker.noise_buffers = self.noise_buffers.clone();
        worker
    }

    fn populate_one(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        world: &mut PopulationWorld,
        stage: PopulationStage,
        mut dungeon_points: Option<&mut Vec<FeaturePoint>>,
        dungeon_bounds: Option<(i32, i32, i32, i32)>,
        options: GenerationOptions,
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
        if self.version == MinecraftVersion::A126 {
            if self.rand.next_int(4) == 0 {
                let x = origin_x + self.rand.next_int(16) + 8;
                let y = self.rand.next_int(128);
                let z = origin_z + self.rand.next_int(16) + 8;
                generate_lake(world, &mut self.rand, x, y, z, BLOCK_WATER_STILL);
            }
            if self.rand.next_int(8) == 0 {
                let x = origin_x + self.rand.next_int(16) + 8;
                let y_bound = self.rand.next_int(120) + 8;
                let y = self.rand.next_int(y_bound);
                let z = origin_z + self.rand.next_int(16) + 8;
                if y < 64 || self.rand.next_int(10) == 0 {
                    generate_lake(world, &mut self.rand, x, y, z, 11);
                }
            }
        }
        let a123_biome = self.version.uses_a123_biomes().then(|| {
            self.biome_manager
                .load_block_generator_data(origin_x + 16, origin_z + 16, 1, 1)[0]
        });
        for _ in 0..self.version.dungeon_attempts() {
            let x = origin_x + self.rand.next_int(16) + 8;
            let y = self.rand.next_int(128);
            let z = origin_z + self.rand.next_int(16) + 8;
            if generate_dungeon(world, &mut self.rand, x, y, z)
                && dungeon_bounds.is_some_and(|(min_x, min_z, max_x, max_z)| {
                    (min_x..max_x).contains(&x) && (min_z..max_z).contains(&z)
                })
            {
                if let Some(points) = dungeon_points.as_deref_mut() {
                    points.push(FeaturePoint {
                        layer: FeatureLayer::Dungeons,
                        world_x: x,
                        world_y: y as u8,
                        world_z: z,
                        block_id: BLOCK_MOB_SPAWNER,
                    });
                }
            }
        }
        if stage == PopulationStage::Dungeons {
            return;
        }

        if self.version.uses_a1011_population() {
            for _ in 0..10 {
                let x = origin_x + self.rand.next_int(16);
                let y = self.rand.next_int(128);
                let z = origin_z + self.rand.next_int(16);
                if stage >= PopulationStage::Clay {
                    generate_clay(world, &mut self.rand, x, y, z, 32);
                } else {
                    skip_clay(world, &mut self.rand, x, y, z);
                }
            }
        }
        if stage == PopulationStage::Clay {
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
        let noise_tree_count = ((noise / 8.0 + self.rand.next_double() * 4.0 + 4.0) / 3.0) as i32;
        let mut tree_count = noise_tree_count;
        if let Some(biome) = a123_biome {
            tree_count = biome.tree_count(noise_tree_count);
        } else if tree_count < 0 {
            tree_count = 0;
        }
        if self.rand.next_int(10) == 0 {
            tree_count += 1;
        }
        let use_big_tree = (self.version.uses_a106_population() || self.version.uses_a123_biomes())
            && self.rand.next_int(10) == 0;
        let rainforest_big_tree =
            a123_biome.is_some_and(|biome| biome.is_rainforest()) && self.rand.next_int(3) == 0;
        let mut big_tree = use_big_tree.then(BigTree::new);
        if rainforest_big_tree {
            big_tree = Some(BigTree::new());
        }
        for _ in 0..tree_count.max(0) {
            let x = origin_x + self.rand.next_int(16) + 8;
            let z = origin_z + self.rand.next_int(16) + 8;
            let y = world.height_value(x, z);
            if let Some(big_tree) = big_tree.as_mut() {
                big_tree.generate(world, &mut self.rand, x, y, z);
            } else {
                generate_tree(world, &mut self.rand, x, y, z);
            }
        }

        if stage == PopulationStage::Trees {
            return;
        }

        for _ in 0..2 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(
                world,
                &mut self.rand,
                x,
                y,
                z,
                BLOCK_YELLOW_FLOWER,
                options.process_mushroom_light,
            );
        }
        if self.rand.next_int(2) == 0 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(
                world,
                &mut self.rand,
                x,
                y,
                z,
                BLOCK_RED_FLOWER,
                options.process_mushroom_light,
            );
        }
        if self.rand.next_int(4) == 0 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(
                world,
                &mut self.rand,
                x,
                y,
                z,
                BLOCK_BROWN_MUSHROOM,
                options.process_mushroom_light,
            );
        }
        if self.rand.next_int(8) == 0 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 8, 128, 8);
            generate_flower(
                world,
                &mut self.rand,
                x,
                y,
                z,
                BLOCK_RED_MUSHROOM,
                options.process_mushroom_light,
            );
        }
        if stage == PopulationStage::Vegetation {
            return;
        }
        if self.version.uses_a1011_population() {
            for _ in 0..10 {
                let x = origin_x + self.rand.next_int(16) + 8;
                let y = self.rand.next_int(128);
                let z = origin_z + self.rand.next_int(16) + 8;
                if stage >= PopulationStage::Reeds {
                    generate_reeds(world, &mut self.rand, x, y, z);
                } else {
                    skip_reeds(world, &mut self.rand, x, y, z);
                }
            }
        }
        if stage == PopulationStage::Reeds {
            return;
        }
        if self.version.uses_a123_biomes() {
            if self.rand.next_int(32) == 0 {
                let x = origin_x + self.rand.next_int(16) + 8;
                let y = self.rand.next_int(128);
                let z = origin_z + self.rand.next_int(16) + 8;
                generate_pumpkin(world, &mut self.rand, x, y, z);
            }
            if stage == PopulationStage::Pumpkins {
                return;
            }
        } else if stage == PopulationStage::Pumpkins {
            return;
        }
        if self.version.uses_a123_biomes() {
            let cactus_count = a123_biome
                .filter(|biome| biome.is_desert())
                .map_or(0, |_| 10);
            for _ in 0..cactus_count {
                let x = origin_x + self.rand.next_int(16) + 8;
                let y = self.rand.next_int(128);
                let z = origin_z + self.rand.next_int(16) + 8;
                generate_cactus(world, &mut self.rand, x, y, z);
            }
        } else if self.version.uses_a106_population() {
            let x = origin_x + self.rand.next_int(16) + 8;
            let y = self.rand.next_int(128);
            let z = origin_z + self.rand.next_int(16) + 8;
            generate_cactus(world, &mut self.rand, x, y, z);
        }
        for _ in 0..50 {
            let x = origin_x + self.rand.next_int(16) + 8;
            let y_bound = self.rand.next_int(120) + 8;
            let y = self.rand.next_int(y_bound);
            let z = origin_z + self.rand.next_int(16) + 8;
            generate_liquid(
                world,
                &mut self.rand,
                x,
                y,
                z,
                if self.version.uses_a123_biomes() {
                    // Alpha 1.2's waterStill constant is block id 8.
                    BLOCK_WATER_MOVING
                } else {
                    BLOCK_WATER_MOVING
                },
            );
        }
        for _ in 0..20 {
            let x = origin_x + self.rand.next_int(16) + 8;
            let inner = self.rand.next_int(112) + 8;
            let middle = self.rand.next_int(inner) + 8;
            let y = self.rand.next_int(middle);
            let z = origin_z + self.rand.next_int(16) + 8;
            generate_liquid(
                world,
                &mut self.rand,
                x,
                y,
                z,
                if self.version.uses_a123_biomes() {
                    // Alpha 1.2's lavaStill constant is block id 10.
                    BLOCK_LAVA_MOVING
                } else {
                    BLOCK_LAVA_MOVING
                },
            );
        }
        if self.version.uses_a123_biomes() {
            let temperatures = self
                .biome_manager
                .temperatures(origin_x + 8, origin_z + 8, 16, 16);
            for x in (origin_x + 8)..(origin_x + 24) {
                for z in (origin_z + 8)..(origin_z + 24) {
                    let local_x = (x - origin_x - 8) as usize;
                    let local_z = (z - origin_z - 8) as usize;
                    let y = world.top_solid_or_liquid_height(x, z);
                    let temperature =
                        temperatures[local_x * 16 + local_z] - (y - 64) as f64 / 64.0 * 0.3;
                    if temperature < 0.5
                        && y > 0
                        && y < 128
                        && world.get(x, y, z) == BLOCK_AIR
                        && world.is_solid(x, y - 1, z)
                        && world.get(x, y - 1, z) != BLOCK_ICE
                    {
                        world.set(x, y, z, BLOCK_SNOW);
                    }
                }
            }
        } else if self.snow_covered {
            for x in (origin_x + 8)..(origin_x + 24) {
                for z in (origin_z + 8)..(origin_z + 24) {
                    let y = match self.version {
                        MinecraftVersion::A104 => world.height_value(x, z),
                        MinecraftVersion::A105
                        | MinecraftVersion::A106
                        | MinecraftVersion::A10601
                        | MinecraftVersion::A10603
                        | MinecraftVersion::A107
                        | MinecraftVersion::A10801
                        | MinecraftVersion::A109
                        | MinecraftVersion::A1010
                        | MinecraftVersion::A1011
                        | MinecraftVersion::A1012
                        | MinecraftVersion::A1013
                        | MinecraftVersion::A1015
                        | MinecraftVersion::A1017_02
                        | MinecraftVersion::A123
                        | MinecraftVersion::A126 => world.top_solid_or_liquid_height(x, z),
                    };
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
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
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
                    .chunk(chunk_x, chunk_z)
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
        self.generate_populated_region_with_features_with_options(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            layers,
            GenerationOptions::default(),
        )
    }

    /// Generate a populated map region and selected feature points with
    /// optional mushroom-light processing.
    pub fn generate_populated_region_with_features_with_options(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        layers: &[FeatureLayer],
        options: GenerationOptions,
    ) -> (SurfaceRegion, FeatureRegion) {
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);

        // A plain surface map does not need population at all. In particular,
        // do not run trees, ores, flowers, dungeons, or springs just to return
        // an empty overlay array. Snow is part of the populated surface pass,
        // so it remains an explicit reason to take the slower path.
        let monolith_points = if layers.contains(&FeatureLayer::Monoliths) {
            self.query_monolith_points(min_chunk_x, min_chunk_z, width_chunks, depth_chunks)
        } else {
            Vec::new()
        };
        let population_layers = layers
            .iter()
            .copied()
            .filter(|layer| *layer != FeatureLayer::Monoliths)
            .collect::<Vec<_>>();

        if population_layers.is_empty() && !self.snow_covered {
            return (
                self.generate_terrain_region(min_chunk_x, min_chunk_z, width_chunks, depth_chunks),
                FeatureRegion {
                    min_chunk_x,
                    min_chunk_z,
                    width_chunks,
                    depth_chunks,
                    points: monolith_points,
                },
            );
        }

        let stage =
            PopulationStage::from_layers(&population_layers).unwrap_or(PopulationStage::Liquids);
        let world = self.generate_populated_world_with_options(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            if self.snow_covered {
                PopulationStage::Liquids
            } else {
                stage
            },
            GenerationOptions {
                process_mushroom_light: options.process_mushroom_light
                    && layers.contains(&FeatureLayer::Vegetation),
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
                    .chunk(chunk_x, chunk_z)
                    .expect("requested terrain chunk exists");
                cells.extend(surface_from_blocks(chunk_x, chunk_z, blocks).cells);
                if !population_layers.is_empty() {
                    collect_feature_points(
                        chunk_x,
                        chunk_z,
                        blocks,
                        &population_layers,
                        &mut points,
                    );
                }
            }
        }
        points.extend(monolith_points);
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

    /// Query one chunk with optional mushroom-light work.
    pub fn query_chunk_features_with_options(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        layers: &[FeatureLayer],
        options: GenerationOptions,
    ) -> FeatureRegion {
        self.query_features_with_options(chunk_x, chunk_z, 1, 1, layers, options)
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
        self.query_features_with_options(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            layers,
            GenerationOptions::default(),
        )
    }

    /// Query any rectangular chunk range with optional mushroom-light work.
    pub fn query_features_with_options(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        layers: &[FeatureLayer],
        options: GenerationOptions,
    ) -> FeatureRegion {
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
        let mut points = Vec::new();

        if !layers.is_empty() {
            if layers.len() == 1 && layers[0] == FeatureLayer::Dungeons {
                points =
                    self.query_dungeon_points(min_chunk_x, min_chunk_z, width_chunks, depth_chunks);
                return FeatureRegion {
                    min_chunk_x,
                    min_chunk_z,
                    width_chunks,
                    depth_chunks,
                    points,
                };
            }
            let monolith_points = if layers.contains(&FeatureLayer::Monoliths) {
                self.query_monolith_points(min_chunk_x, min_chunk_z, width_chunks, depth_chunks)
            } else {
                Vec::new()
            };
            let population_layers = layers
                .iter()
                .copied()
                .filter(|layer| *layer != FeatureLayer::Monoliths)
                .collect::<Vec<_>>();
            if population_layers.is_empty() {
                return FeatureRegion {
                    min_chunk_x,
                    min_chunk_z,
                    width_chunks,
                    depth_chunks,
                    points: monolith_points,
                };
            }
            points.extend(monolith_points);
            let stage = PopulationStage::from_layers(&population_layers)
                .unwrap_or(PopulationStage::Liquids);
            let world = self.generate_populated_world_with_options(
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                if self.snow_covered {
                    PopulationStage::Liquids
                } else {
                    stage
                },
                GenerationOptions {
                    process_mushroom_light: options.process_mushroom_light
                        && layers.contains(&FeatureLayer::Vegetation),
                },
            );
            for chunk_z in 0..depth_chunks {
                for chunk_x in 0..width_chunks {
                    let chunk_x = min_chunk_x + chunk_x as i32;
                    let chunk_z = min_chunk_z + chunk_z as i32;
                    let blocks = world
                        .chunk(chunk_x, chunk_z)
                        .expect("requested terrain chunk exists");
                    collect_feature_points(
                        chunk_x,
                        chunk_z,
                        blocks,
                        &population_layers,
                        &mut points,
                    );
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

    fn query_dungeon_points(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> Vec<FeaturePoint> {
        let mut world = PopulationWorld::new(
            min_chunk_x - 1,
            min_chunk_z - 1,
            width_chunks + 2,
            depth_chunks + 2,
        );
        let max_chunk_x = min_chunk_x + width_chunks as i32;
        let max_chunk_z = min_chunk_z + depth_chunks as i32;
        let coordinates = ((min_chunk_x - 1)..=max_chunk_x)
            .flat_map(|x| ((min_chunk_z - 1)..=max_chunk_z).map(move |z| (x, z)))
            .collect::<Vec<_>>();
        for (x, z, blocks) in self.generate_chunks_parallel(coordinates, false, 16) {
            world.insert_chunk(x, z, blocks);
        }

        let mut points = Vec::new();
        for x in (min_chunk_x - 1)..max_chunk_x {
            for z in (min_chunk_z - 1)..max_chunk_z {
                self.populate_one(
                    x,
                    z,
                    &mut world,
                    if self.snow_covered {
                        PopulationStage::Liquids
                    } else {
                        PopulationStage::Dungeons
                    },
                    Some(&mut points),
                    Some((
                        min_chunk_x * CHUNK_SIZE as i32,
                        min_chunk_z * CHUNK_SIZE as i32,
                        max_chunk_x * CHUNK_SIZE as i32,
                        max_chunk_z * CHUNK_SIZE as i32,
                    )),
                    GenerationOptions::default(),
                );
            }
        }
        points
    }

    pub fn generate_region(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> SurfaceRegion {
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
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
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
        self.generate_terrain_surface_region(min_chunk_x, min_chunk_z, width_chunks, depth_chunks)
    }

    /// Generate a sampled top-down terrain view. The exact terrain API remains
    /// available above; this is intended for zoomed-out map rendering where a
    /// single cell can represent several world blocks.
    pub fn generate_terrain_view(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        sample_step: u32,
    ) -> SurfaceView {
        self.generate_terrain_surface_view(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            sample_step,
        )
    }

    /// Generate a sparse, exact overlay sample for a zoomed-out view. Each
    /// selected chunk is generated with the normal population pipeline, but
    /// only one chunk per stride is materialized. Exact range queries remain
    /// available through `query_features`.
    pub fn query_features_sampled(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        layers: &[FeatureLayer],
        chunk_stride: u32,
    ) -> FeatureRegion {
        self.query_features_sampled_with_options(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            layers,
            chunk_stride,
            GenerationOptions::default(),
        )
    }

    /// Query sampled overlays with optional mushroom-light work.
    pub fn query_features_sampled_with_options(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        layers: &[FeatureLayer],
        chunk_stride: u32,
        options: GenerationOptions,
    ) -> FeatureRegion {
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
        let chunk_stride = chunk_stride.clamp(1, 64) as i32;
        let mut points = Vec::new();
        if !layers.is_empty() {
            let exact_layers = layers
                .iter()
                .copied()
                .filter(|layer| layer.is_structure())
                .collect::<Vec<_>>();
            if !exact_layers.is_empty() {
                points.extend(
                    self.query_features_with_options(
                        min_chunk_x,
                        min_chunk_z,
                        width_chunks,
                        depth_chunks,
                        &exact_layers,
                        GenerationOptions::default(),
                    )
                    .points,
                );
            }
            let sampled_layers = layers
                .iter()
                .copied()
                .filter(|layer| !layer.is_structure())
                .collect::<Vec<_>>();
            if sampled_layers.is_empty() {
                return FeatureRegion {
                    min_chunk_x,
                    min_chunk_z,
                    width_chunks,
                    depth_chunks,
                    points,
                };
            }
            let stage =
                PopulationStage::from_layers(&sampled_layers).unwrap_or(PopulationStage::Liquids);
            let coordinates = (0..depth_chunks as i32)
                .step_by(chunk_stride as usize)
                .flat_map(|local_z| {
                    (0..width_chunks as i32)
                        .step_by(chunk_stride as usize)
                        .map(move |local_x| (min_chunk_x + local_x, min_chunk_z + local_z))
                })
                .collect::<Vec<_>>();
            let worker_count = std::thread::available_parallelism()
                .map(|count| count.get())
                .unwrap_or(1)
                .min(coordinates.len());
            let population_stage = if self.snow_covered {
                PopulationStage::Liquids
            } else {
                stage
            };
            let generation_options = GenerationOptions {
                process_mushroom_light: options.process_mushroom_light
                    && layers.contains(&FeatureLayer::Vegetation),
            };
            let mut sampled_points = (0..coordinates.len())
                .map(|_| Vec::<FeaturePoint>::new())
                .collect::<Vec<_>>();

            if worker_count == 1 {
                let mut worker = self.clone_for_worker();
                for (index, (chunk_x, chunk_z)) in coordinates.into_iter().enumerate() {
                    sampled_points[index] = worker.query_sampled_chunk_points(
                        chunk_x,
                        chunk_z,
                        population_stage,
                        &sampled_layers,
                        generation_options,
                    );
                }
            } else {
                let mut worker_coordinates = (0..worker_count)
                    .map(|_| Vec::new())
                    .collect::<Vec<Vec<(usize, i32, i32)>>>();
                for (index, (chunk_x, chunk_z)) in coordinates.into_iter().enumerate() {
                    worker_coordinates[index % worker_count].push((index, chunk_x, chunk_z));
                }
                let (sender, receiver) = std::sync::mpsc::channel();
                let worker_template = self.clone_for_worker();
                std::thread::scope(|scope| {
                    for coordinates in worker_coordinates {
                        let sender = sender.clone();
                        let mut worker = worker_template.clone();
                        let sampled_layers = &sampled_layers;
                        scope.spawn(move || {
                            for (index, chunk_x, chunk_z) in coordinates {
                                let points = worker.query_sampled_chunk_points(
                                    chunk_x,
                                    chunk_z,
                                    population_stage,
                                    sampled_layers,
                                    generation_options,
                                );
                                sender
                                    .send((index, points))
                                    .expect("feature receiver exists");
                            }
                        });
                    }
                    drop(sender);
                    for (index, chunk_points) in receiver {
                        sampled_points[index] = chunk_points;
                    }
                });
            }
            for chunk_points in sampled_points {
                points.extend(chunk_points);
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

    fn query_sampled_chunk_points(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        stage: PopulationStage,
        layers: &[FeatureLayer],
        options: GenerationOptions,
    ) -> Vec<FeaturePoint> {
        let mut world =
            self.generate_populated_world_with_options(chunk_x, chunk_z, 1, 1, stage, options);
        let blocks = world
            .take_chunk(chunk_x, chunk_z)
            .expect("sampled terrain chunk exists");
        let mut points = Vec::new();
        collect_feature_points(chunk_x, chunk_z, &blocks, layers, &mut points);
        points
    }
}
