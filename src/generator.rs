//! a1.0.4 generation orchestration and public chunk/range APIs.

use crate::constants::*;
use crate::features::{chunk_seed, collect_feature_points, surface_from_blocks};
use crate::noise::{JavaRandom, NoiseBuffers, NoiseGeneratorOctaves};
use crate::population::{
    generate_dungeon, generate_flower, generate_liquid, generate_minable, generate_tree,
    skip_minable, PopulationStage, PopulationWorld,
};
use crate::types::*;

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
    pub(crate) rand: JavaRandom,
    pub(crate) noise_gen1: NoiseGeneratorOctaves,
    pub(crate) noise_gen2: NoiseGeneratorOctaves,
    pub(crate) noise_gen3: NoiseGeneratorOctaves,
    pub(crate) noise_gen4: NoiseGeneratorOctaves,
    pub(crate) noise_gen5: NoiseGeneratorOctaves,
    pub(crate) noise_gen6: NoiseGeneratorOctaves,
    pub(crate) noise_gen7: NoiseGeneratorOctaves,
    pub(crate) mob_spawner_noise: NoiseGeneratorOctaves,
    pub(crate) noise_buffers: NoiseBuffers,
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
            noise_buffers: NoiseBuffers::default(),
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
        for (x, z, blocks) in self.generate_chunks_parallel(coordinates) {
            world.insert_chunk(x, z, blocks);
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

    fn generate_chunks_parallel(
        &mut self,
        coordinates: Vec<(i32, i32)>,
    ) -> Vec<(i32, i32, Vec<u8>)> {
        let min_chunk_x = coordinates.iter().map(|(x, _)| *x).min().unwrap();
        let max_chunk_x = coordinates.iter().map(|(x, _)| *x).max().unwrap();
        let min_chunk_z = coordinates.iter().map(|(_, z)| *z).min().unwrap();
        let max_chunk_z = coordinates.iter().map(|(_, z)| *z).max().unwrap();
        const TILE_SIZE: i32 = 4;
        let mut tiles = Vec::new();
        for tile_x in (min_chunk_x..=max_chunk_x).step_by(TILE_SIZE as usize) {
            for tile_z in (min_chunk_z..=max_chunk_z).step_by(TILE_SIZE as usize) {
                tiles.push((
                    tile_x,
                    tile_z,
                    (max_chunk_x - tile_x + 1).min(TILE_SIZE) as u32,
                    (max_chunk_z - tile_z + 1).min(TILE_SIZE) as u32,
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
                    self.rand.set_seed(chunk_seed(x, z));
                    self.replace_surface_blocks(x, z, &mut blocks);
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
                            generator.rand.set_seed(chunk_seed(x, z));
                            generator.replace_surface_blocks(x, z, &mut blocks);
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
            rand: self.rand.clone(),
            noise_gen1: self.noise_gen1.clone(),
            noise_gen2: self.noise_gen2.clone(),
            noise_gen3: self.noise_gen3.clone(),
            noise_gen4: self.noise_gen4.clone(),
            noise_gen5: self.noise_gen5.clone(),
            noise_gen6: self.noise_gen6.clone(),
            noise_gen7: self.noise_gen7.clone(),
            mob_spawner_noise: self.mob_spawner_noise.clone(),
            noise_buffers: NoiseBuffers::default(),
        }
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
                    .chunk(chunk_x, chunk_z)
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
                        .chunk(chunk_x, chunk_z)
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
        let mut chunks = self.generate_terrain_chunks_batched(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
        );
        for (chunk_x, chunk_z, blocks) in &mut chunks {
            self.rand.set_seed(chunk_seed(*chunk_x, *chunk_z));
            self.replace_surface_blocks(*chunk_x, *chunk_z, blocks);
        }

        for chunk_z in 0..depth_chunks as usize {
            for chunk_x in 0..width_chunks as usize {
                let index = chunk_x * depth_chunks as usize + chunk_z;
                let (world_x, world_z, blocks) = &chunks[index];
                cells.extend(surface_from_blocks(*world_x, *world_z, blocks).cells);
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
}
