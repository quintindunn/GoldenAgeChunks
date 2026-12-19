//! Reusable world-generation primitives for the Minecraft seed map.
//!
//! The first implementation ports the terrain/noise path from the
//! `a1.0.4` source branch.  It deliberately exposes a library API instead
//! of making the web viewer the source of truth: future versions and tools can
//! query chunks directly without going through HTTP.

use std::collections::HashMap;
use std::sync::OnceLock;

const CHUNK_SIZE: usize = 16;
const WORLD_HEIGHT: usize = 128;
const BLOCKS_PER_CHUNK: usize = CHUNK_SIZE * CHUNK_SIZE * WORLD_HEIGHT;

const BLOCK_AIR: u8 = 0;
const BLOCK_STONE: u8 = 1;
const BLOCK_GRASS: u8 = 2;
const BLOCK_DIRT: u8 = 3;
const BLOCK_BEDROCK: u8 = 7;
const BLOCK_WATER_MOVING: u8 = 8;
const BLOCK_WATER_STILL: u8 = 9;
const BLOCK_LAVA_MOVING: u8 = 10;
const BLOCK_SAND: u8 = 12;
const BLOCK_GRAVEL: u8 = 13;
const BLOCK_ICE: u8 = 79;
const BLOCK_COAL_ORE: u8 = 16;
const BLOCK_IRON_ORE: u8 = 15;
const BLOCK_GOLD_ORE: u8 = 14;
const BLOCK_WOOD: u8 = 17;
const BLOCK_LEAVES: u8 = 18;
const BLOCK_YELLOW_FLOWER: u8 = 37;
const BLOCK_RED_FLOWER: u8 = 38;
const BLOCK_BROWN_MUSHROOM: u8 = 39;
const BLOCK_RED_MUSHROOM: u8 = 40;
const BLOCK_COBBLESTONE: u8 = 4;
const BLOCK_MOSSY_COBBLESTONE: u8 = 48;
const BLOCK_MOB_SPAWNER: u8 = 52;
const BLOCK_CHEST: u8 = 54;
const BLOCK_DIAMOND_ORE: u8 = 56;
const BLOCK_REDSTONE_ORE: u8 = 73;

/// A single top-down map cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceCell {
    pub world_x: i32,
    pub world_z: i32,
    pub height: u8,
    pub block_id: u8,
}

/// The generated surface of one 16×16 chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkSurface {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub cells: Vec<SurfaceCell>,
}

/// The complete block array for one chunk.
///
/// Blocks use the same layout as the original alpha Java client:
/// `(local_x << 11) | (local_z << 7) | y`, with 32,768 bytes per chunk.
/// Keeping this available makes the generator useful to validators and
/// future features that need more than the topmost block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkBlocks {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub blocks: Vec<u8>,
}

/// A population feature layer that can be queried independently of the
/// rendered surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeatureLayer {
    Ores,
    Trees,
    Vegetation,
    Dungeons,
    Liquids,
}

impl FeatureLayer {
    pub const ALL: [Self; 5] = [
        Self::Ores,
        Self::Trees,
        Self::Vegetation,
        Self::Dungeons,
        Self::Liquids,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ores => "ores",
            Self::Trees => "trees",
            Self::Vegetation => "vegetation",
            Self::Dungeons => "dungeons",
            Self::Liquids => "liquids",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ores" => Some(Self::Ores),
            "trees" => Some(Self::Trees),
            "vegetation" => Some(Self::Vegetation),
            "dungeons" => Some(Self::Dungeons),
            "liquids" => Some(Self::Liquids),
            _ => None,
        }
    }
}

/// One world-space result returned by a feature query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeaturePoint {
    pub layer: FeatureLayer,
    pub world_x: i32,
    pub world_y: u8,
    pub world_z: i32,
    pub block_id: u8,
}

/// Feature points found in a rectangular chunk range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureRegion {
    pub min_chunk_x: i32,
    pub min_chunk_z: i32,
    pub width_chunks: u32,
    pub depth_chunks: u32,
    pub points: Vec<FeaturePoint>,
}

impl FeatureRegion {
    pub fn width_blocks(&self) -> u32 {
        self.width_chunks * CHUNK_SIZE as u32
    }

    pub fn depth_blocks(&self) -> u32 {
        self.depth_chunks * CHUNK_SIZE as u32
    }

    pub fn to_json(&self) -> String {
        let mut output = String::with_capacity(self.points.len() * 55 + 100);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        output.push_str(",\"features\":[");

        for (index, point) in self.points.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"layer\":\"");
            output.push_str(point.layer.as_str());
            output.push_str("\",\"x\":");
            output.push_str(&point.world_x.to_string());
            output.push_str(",\"y\":");
            output.push_str(&point.world_y.to_string());
            output.push_str(",\"z\":");
            output.push_str(&point.world_z.to_string());
            output.push_str(",\"b\":");
            output.push_str(&point.block_id.to_string());
            output.push('}');
        }

        output.push_str("]}");
        output
    }
}

/// A rectangular chunk-range query result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceRegion {
    pub min_chunk_x: i32,
    pub min_chunk_z: i32,
    pub width_chunks: u32,
    pub depth_chunks: u32,
    pub cells: Vec<SurfaceCell>,
}

impl SurfaceRegion {
    pub fn width_blocks(&self) -> u32 {
        self.width_chunks * CHUNK_SIZE as u32
    }

    pub fn depth_blocks(&self) -> u32 {
        self.depth_chunks * CHUNK_SIZE as u32
    }

    /// Serialize the region for the small local viewer without adding a
    /// dependency to the generation library.
    pub fn to_json(&self) -> String {
        let mut output = String::with_capacity(self.cells.len() * 20 + 100);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        output.push_str(",\"cells\":[");

        for (index, cell) in self.cells.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"x\":");
            output.push_str(&cell.world_x.to_string());
            output.push_str(",\"z\":");
            output.push_str(&cell.world_z.to_string());
            output.push_str(",\"h\":");
            output.push_str(&cell.height.to_string());
            output.push_str(",\"b\":");
            output.push_str(&cell.block_id.to_string());
            output.push('}');
        }

        output.push_str("]}");
        output
    }

    pub fn to_json_with_features(&self, features: &FeatureRegion) -> String {
        let mut output = self.to_json();
        output.pop();
        output.push_str(",\"features\":[");
        for (index, point) in features.points.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"layer\":\"");
            output.push_str(point.layer.as_str());
            output.push_str("\",\"x\":");
            output.push_str(&point.world_x.to_string());
            output.push_str(",\"y\":");
            output.push_str(&point.world_y.to_string());
            output.push_str(",\"z\":");
            output.push_str(&point.world_z.to_string());
            output.push_str(",\"b\":");
            output.push_str(&point.block_id.to_string());
            output.push('}');
        }
        output.push_str("]}");
        output
    }
}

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
        let mut world = self.generate_populated_world(chunk_x, chunk_z, 1, 1);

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
                self.populate_one(x, z, &mut world);
            }
        }
        world
    }

    fn populate_one(&mut self, chunk_x: i32, chunk_z: i32, world: &mut PopulationWorld) {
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
        for _ in 0..20 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 128, 0);
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_DIRT, 32);
        }
        for _ in 0..10 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 128, 0);
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_GRAVEL, 32);
        }
        for _ in 0..20 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 128, 0);
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_COAL_ORE, 16);
        }
        for _ in 0..20 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 64, 0);
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_IRON_ORE, 8);
        }
        for _ in 0..2 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 32, 0);
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_GOLD_ORE, 8);
        }
        for _ in 0..8 {
            let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 16, 0);
            generate_minable(world, &mut self.rand, x, y, z, BLOCK_REDSTONE_ORE, 7);
        }
        let (x, y, z) = self.next_population_position(origin_x, origin_z, 0, 16, 0);
        generate_minable(world, &mut self.rand, x, y, z, BLOCK_DIAMOND_ORE, 7);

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
        let world =
            self.generate_populated_world(min_chunk_x, min_chunk_z, width_chunks, depth_chunks);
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

        let world =
            self.generate_populated_world(min_chunk_x, min_chunk_z, width_chunks, depth_chunks);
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
            let world =
                self.generate_populated_world(min_chunk_x, min_chunk_z, width_chunks, depth_chunks);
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

fn surface_from_blocks(chunk_x: i32, chunk_z: i32, blocks: &[u8]) -> ChunkSurface {
    let mut cells = Vec::with_capacity(CHUNK_SIZE * CHUNK_SIZE);
    for local_z in 0..CHUNK_SIZE {
        for local_x in 0..CHUNK_SIZE {
            let mut height = 0;
            let mut block_id = BLOCK_AIR;
            for y in (0..WORLD_HEIGHT).rev() {
                let block = blocks[block_index(local_x, y, local_z)];
                if block != BLOCK_AIR {
                    height = y as u8;
                    block_id = block;
                    break;
                }
            }
            cells.push(SurfaceCell {
                world_x: chunk_x * CHUNK_SIZE as i32 + local_x as i32,
                world_z: chunk_z * CHUNK_SIZE as i32 + local_z as i32,
                height,
                block_id,
            });
        }
    }
    ChunkSurface {
        chunk_x,
        chunk_z,
        cells,
    }
}

fn collect_feature_points(
    chunk_x: i32,
    chunk_z: i32,
    blocks: &[u8],
    layers: &[FeatureLayer],
    points: &mut Vec<FeaturePoint>,
) {
    let wants_ores = layers.contains(&FeatureLayer::Ores);
    let wants_trees = layers.contains(&FeatureLayer::Trees);
    let wants_vegetation = layers.contains(&FeatureLayer::Vegetation);
    let wants_dungeons = layers.contains(&FeatureLayer::Dungeons);
    let wants_liquids = layers.contains(&FeatureLayer::Liquids);

    for local_z in 0..CHUNK_SIZE {
        for local_x in 0..CHUNK_SIZE {
            for y in 0..WORLD_HEIGHT {
                let block_id = blocks[block_index(local_x, y, local_z)];
                let layer = if wants_ores && is_ore(block_id) {
                    Some(FeatureLayer::Ores)
                } else if wants_trees
                    && block_id == BLOCK_WOOD
                    && is_tree_trunk_base(blocks, local_x, y, local_z)
                {
                    Some(FeatureLayer::Trees)
                } else if wants_vegetation && is_vegetation(block_id) {
                    Some(FeatureLayer::Vegetation)
                } else if wants_dungeons && block_id == BLOCK_MOB_SPAWNER {
                    Some(FeatureLayer::Dungeons)
                } else if wants_liquids && is_spring_liquid(block_id) {
                    Some(FeatureLayer::Liquids)
                } else {
                    None
                };

                if let Some(layer) = layer {
                    points.push(FeaturePoint {
                        layer,
                        world_x: chunk_x * CHUNK_SIZE as i32 + local_x as i32,
                        world_y: y as u8,
                        world_z: chunk_z * CHUNK_SIZE as i32 + local_z as i32,
                        block_id,
                    });
                }
            }
        }
    }
}

fn is_ore(block_id: u8) -> bool {
    matches!(
        block_id,
        BLOCK_COAL_ORE | BLOCK_IRON_ORE | BLOCK_GOLD_ORE | BLOCK_REDSTONE_ORE | BLOCK_DIAMOND_ORE
    )
}

fn is_vegetation(block_id: u8) -> bool {
    matches!(
        block_id,
        BLOCK_YELLOW_FLOWER | BLOCK_RED_FLOWER | BLOCK_BROWN_MUSHROOM | BLOCK_RED_MUSHROOM
    )
}

fn is_spring_liquid(block_id: u8) -> bool {
    matches!(block_id, BLOCK_WATER_MOVING | BLOCK_LAVA_MOVING)
}

fn is_tree_trunk_base(blocks: &[u8], x: usize, y: usize, z: usize) -> bool {
    if y == 0 {
        return false;
    }
    let below = blocks[block_index(x, y - 1, z)];
    if matches!(below, BLOCK_WOOD | BLOCK_LEAVES) {
        return false;
    }
    y + 1 < WORLD_HEIGHT && matches!(blocks[block_index(x, y + 1, z)], BLOCK_WOOD | BLOCK_LEAVES)
}

fn block_index(x: usize, y: usize, z: usize) -> usize {
    (x << 11) | (z << 7) | y
}

fn chunk_seed(chunk_x: i32, chunk_z: i32) -> i64 {
    (chunk_x as i64)
        .wrapping_mul(341_873_128_712)
        .wrapping_add((chunk_z as i64).wrapping_mul(132_897_987_541))
}

#[derive(Default)]
struct PopulationWorld {
    chunks: HashMap<(i32, i32), Vec<u8>>,
}

impl PopulationWorld {
    fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        let chunk_x = x.div_euclid(16);
        let chunk_z = z.div_euclid(16);
        let blocks = match self.chunks.get(&(chunk_x, chunk_z)) {
            Some(blocks) => blocks,
            None => return 0,
        };
        block_index(
            x.rem_euclid(16) as usize,
            y as usize,
            z.rem_euclid(16) as usize,
        )
        .checked_sub(0)
        .map(|index| blocks[index])
        .unwrap_or(0)
    }

    fn set(&mut self, x: i32, y: i32, z: i32, block: u8) {
        if !(0..128).contains(&y) {
            return;
        }
        let chunk_x = x.div_euclid(16);
        let chunk_z = z.div_euclid(16);
        if let Some(blocks) = self.chunks.get_mut(&(chunk_x, chunk_z)) {
            let index = block_index(
                x.rem_euclid(16) as usize,
                y as usize,
                z.rem_euclid(16) as usize,
            );
            blocks[index] = block;
        }
    }

    fn height_value(&self, x: i32, z: i32) -> i32 {
        for y in (0..128).rev() {
            if self.get(x, y, z) != BLOCK_AIR {
                return y + 1;
            }
        }
        0
    }

    fn is_solid(&self, x: i32, y: i32, z: i32) -> bool {
        is_solid_block(self.get(x, y, z))
    }

    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        (y..128).all(|level| !is_opaque_block(self.get(x, level, z)))
    }
}

fn is_solid_block(block: u8) -> bool {
    !matches!(
        block,
        BLOCK_AIR
            | BLOCK_WATER_MOVING
            | BLOCK_WATER_STILL
            | BLOCK_LAVA_MOVING
            | 11
            | 31
            | BLOCK_YELLOW_FLOWER
            | BLOCK_RED_FLOWER
            | BLOCK_BROWN_MUSHROOM
            | BLOCK_RED_MUSHROOM
            | 50
            | 51
            | 55
            | 59
            | 63
            | 64
            | 68
            | 69
            | 75
            | 76
            | 77
            | 78
    )
}

fn is_opaque_block(block: u8) -> bool {
    is_solid_block(block)
        && !matches!(
            block,
            BLOCK_LEAVES | BLOCK_ICE | BLOCK_CHEST | BLOCK_MOB_SPAWNER
        )
}

fn generate_minable(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    block: u8,
    count: i32,
) {
    let angle = random.next_float() * std::f32::consts::PI;
    let sin = sin_table(angle);
    let cos = cos_table(angle);
    let x0 = (x + 8) as f32 + sin * count as f32 / 8.0;
    let x1 = (x + 8) as f32 - sin * count as f32 / 8.0;
    let z0 = (z + 8) as f32 + cos * count as f32 / 8.0;
    let z1 = (z + 8) as f32 - cos * count as f32 / 8.0;
    let y0 = (y + random.next_int(3) + 2) as f64;
    let y1 = (y + random.next_int(3) + 2) as f64;
    for step in 0..=count {
        let t = step as f64 / count as f64;
        let center_x = x0 as f64 + (x1 as f64 - x0 as f64) * t;
        let center_y = y0 + (y1 - y0) * t;
        let center_z = z0 as f64 + (z1 as f64 - z0 as f64) * t;
        let random_radius = random.next_double() * count as f64 / 16.0;
        let radius_x = (sin_table(step as f32 * std::f32::consts::PI / count as f32) + 1.0) as f64
            * random_radius
            + 1.0;
        let radius_y = radius_x;
        let min_x = (center_x - radius_x / 2.0) as i32;
        let max_x = (center_x + radius_x / 2.0) as i32;
        let min_y = (center_y - radius_y / 2.0) as i32;
        let max_y = (center_y + radius_y / 2.0) as i32;
        let min_z = (center_z - radius_x / 2.0) as i32;
        let max_z = (center_z + radius_x / 2.0) as i32;
        for block_x in min_x..=max_x {
            for block_y in min_y..=max_y {
                for block_z in min_z..=max_z {
                    let nx = (block_x as f64 + 0.5 - center_x) / (radius_x / 2.0);
                    let ny = (block_y as f64 + 0.5 - center_y) / (radius_y / 2.0);
                    let nz = (block_z as f64 + 0.5 - center_z) / (radius_x / 2.0);
                    if nx * nx + ny * ny + nz * nz < 1.0
                        && world.get(block_x, block_y, block_z) == BLOCK_STONE
                    {
                        world.set(block_x, block_y, block_z, block);
                    }
                }
            }
        }
    }
}

fn generate_liquid(
    world: &mut PopulationWorld,
    _random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    liquid: u8,
) {
    if world.get(x, y + 1, z) != BLOCK_STONE
        || world.get(x, y - 1, z) != BLOCK_STONE
        || (world.get(x, y, z) != BLOCK_AIR && world.get(x, y, z) != BLOCK_STONE)
    {
        return;
    }
    let stone_neighbors = [(x - 1, y, z), (x + 1, y, z), (x, y, z - 1), (x, y, z + 1)]
        .into_iter()
        .filter(|&(x, y, z)| world.get(x, y, z) == BLOCK_STONE)
        .count();
    let air_neighbors = [(x - 1, y, z), (x + 1, y, z), (x, y, z - 1), (x, y, z + 1)]
        .into_iter()
        .filter(|&(x, y, z)| world.get(x, y, z) == BLOCK_AIR)
        .count();
    if stone_neighbors == 3 && air_neighbors == 1 {
        world.set(x, y, z, liquid);
    }
}

fn generate_flower(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    flower: u8,
) {
    for _ in 0..64 {
        let px = x + random.next_int(8) - random.next_int(8);
        let py = y + random.next_int(4) - random.next_int(4);
        let pz = z + random.next_int(8) - random.next_int(8);
        let ground = world.get(px, py - 1, pz);
        let can_stay = if flower == BLOCK_BROWN_MUSHROOM || flower == BLOCK_RED_MUSHROOM {
            is_opaque_block(ground) && !world.can_see_sky(px, py, pz)
        } else {
            (ground == BLOCK_GRASS || ground == BLOCK_DIRT) && world.can_see_sky(px, py, pz)
        };
        if world.get(px, py, pz) == BLOCK_AIR && can_stay {
            world.set(px, py, pz, flower);
        }
    }
}

fn generate_tree(world: &mut PopulationWorld, random: &mut JavaRandom, x: i32, y: i32, z: i32) {
    let height = random.next_int(3) + 4;
    if y < 1 || y + height + 1 > 128 {
        return;
    }
    for level in y..=y + 1 + height {
        let radius = if level == y {
            0
        } else if level >= y + 1 + height - 2 {
            2
        } else {
            1
        };
        for px in (x - radius)..=(x + radius) {
            for pz in (z - radius)..=(z + radius) {
                if !world.get(px, level, pz).eq(&BLOCK_AIR)
                    && world.get(px, level, pz) != BLOCK_LEAVES
                {
                    return;
                }
            }
        }
    }
    let ground = world.get(x, y - 1, z);
    if ground != BLOCK_GRASS && ground != BLOCK_DIRT || y >= 127 - height {
        return;
    }
    world.set(x, y - 1, z, BLOCK_DIRT);
    for level in (y - 3 + height)..=y + height {
        let offset = level - (y + height);
        let radius = 1 - offset / 2;
        for px in (x - radius)..=(x + radius) {
            let dx = px - x;
            for pz in (z - radius)..=(z + radius) {
                let dz = pz - z;
                let edge = dx.abs() != radius || dz.abs() != radius;
                if (edge || (random.next_int(2) != 0 && offset != 0))
                    && !is_opaque_block(world.get(px, level, pz))
                {
                    world.set(px, level, pz, BLOCK_LEAVES);
                }
            }
        }
    }
    for level in 0..height {
        let block = world.get(x, y + level, z);
        if block == BLOCK_AIR || block == BLOCK_LEAVES {
            world.set(x, y + level, z, BLOCK_WOOD);
        }
    }
}

fn generate_dungeon(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
) -> bool {
    let radius_x = random.next_int(2) + 2;
    let radius_z = random.next_int(2) + 2;
    let mut openings = 0;
    for px in (x - radius_x - 1)..=(x + radius_x + 1) {
        for py in (y - 1)..=(y + 4) {
            for pz in (z - radius_z - 1)..=(z + radius_z + 1) {
                let block = world.get(px, py, pz);
                if py == y - 1 && !is_solid_block(block) || py == y + 4 && !is_solid_block(block) {
                    return false;
                }
                if (px == x - radius_x - 1
                    || px == x + radius_x + 1
                    || pz == z - radius_z - 1
                    || pz == z + radius_z + 1)
                    && py == y
                    && block == BLOCK_AIR
                    && world.get(px, py + 1, pz) == BLOCK_AIR
                {
                    openings += 1;
                }
            }
        }
    }
    if !(1..=5).contains(&openings) {
        return false;
    }
    for px in (x - radius_x - 1)..=(x + radius_x + 1) {
        for py in (y - 1..=y + 3).rev() {
            for pz in (z - radius_z - 1)..=(z + radius_z + 1) {
                let interior = px != x - radius_x - 1
                    && py != y - 1
                    && pz != z - radius_z - 1
                    && px != x + radius_x + 1
                    && py != y + 4
                    && pz != z + radius_z + 1;
                if interior {
                    world.set(px, py, pz, BLOCK_AIR);
                } else if py >= 0 && !world.is_solid(px, py - 1, pz) {
                    world.set(px, py, pz, BLOCK_AIR);
                } else if world.is_solid(px, py, pz) {
                    world.set(
                        px,
                        py,
                        pz,
                        if py == y - 1 && random.next_int(4) != 0 {
                            BLOCK_MOSSY_COBBLESTONE
                        } else {
                            BLOCK_COBBLESTONE
                        },
                    );
                }
            }
        }
    }
    for _ in 0..2 {
        'chest_attempts: for _ in 0..3 {
            let chest_x = x + random.next_int(radius_x * 2 + 1) - radius_x;
            let chest_z = z + random.next_int(radius_z * 2 + 1) - radius_z;
            if world.get(chest_x, y, chest_z) == BLOCK_AIR {
                let adjacent = [
                    world.is_solid(chest_x - 1, y, chest_z),
                    world.is_solid(chest_x + 1, y, chest_z),
                    world.is_solid(chest_x, y, chest_z - 1),
                    world.is_solid(chest_x, y, chest_z + 1),
                ]
                .into_iter()
                .filter(|solid| *solid)
                .count();
                if adjacent == 1 {
                    world.set(chest_x, y, chest_z, BLOCK_CHEST);
                    for _ in 0..8 {
                        let loot = random.next_int(11);
                        let has_item = match loot {
                            0 | 2 | 6 => true,
                            1 | 3 | 4 | 5 | 8 => {
                                if matches!(loot, 1 | 3 | 4 | 5 | 8) {
                                    if loot == 8 {
                                        random.next_int(2) == 0
                                    } else {
                                        random.next_int(4);
                                        true
                                    }
                                } else {
                                    true
                                }
                            }
                            7 => random.next_int(100) == 0,
                            _ => false,
                        };
                        if has_item {
                            if matches!(loot, 1 | 3 | 4 | 5 | 8) && loot == 8 {
                                random.next_int(4);
                            }
                            random.next_int(27);
                        }
                    }
                    break 'chest_attempts;
                }
            }
        }
    }
    world.set(x, y, z, BLOCK_MOB_SPAWNER);
    random.next_int(4);
    true
}

/// Parse a Minecraft-style seed field. Numeric values are preserved; text
/// seeds use Java's String.hashCode, matching the old client behavior.
pub fn parse_seed(input: &str) -> i64 {
    let trimmed = input.trim();
    if let Ok(seed) = trimmed.parse::<i64>() {
        return seed;
    }

    let mut hash: i32 = 0;
    for unit in trimmed.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(unit as i32);
    }
    hash as i64
}

fn color_for_block(block_id: u8) -> (u8, u8, u8) {
    match block_id {
        BLOCK_GRASS => (91, 163, 72),
        BLOCK_DIRT => (134, 96, 67),
        BLOCK_STONE => (122, 122, 122),
        BLOCK_BEDROCK => (48, 48, 48),
        BLOCK_WATER_MOVING | BLOCK_WATER_STILL => (61, 119, 202),
        BLOCK_ICE => (174, 214, 232),
        BLOCK_SAND => (218, 205, 133),
        BLOCK_GRAVEL => (145, 145, 145),
        BLOCK_COAL_ORE => (55, 55, 55),
        BLOCK_IRON_ORE => (190, 145, 115),
        BLOCK_GOLD_ORE => (224, 192, 64),
        BLOCK_REDSTONE_ORE => (164, 50, 50),
        BLOCK_DIAMOND_ORE => (70, 220, 220),
        BLOCK_COBBLESTONE | BLOCK_MOSSY_COBBLESTONE => (105, 105, 105),
        BLOCK_WOOD => (116, 82, 45),
        BLOCK_LEAVES => (53, 139, 58),
        BLOCK_YELLOW_FLOWER => (236, 211, 54),
        BLOCK_RED_FLOWER => (190, 50, 45),
        BLOCK_BROWN_MUSHROOM => (110, 74, 47),
        BLOCK_RED_MUSHROOM => (195, 55, 45),
        78 => (239, 239, 239),
        _ => (20, 20, 20),
    }
}

pub fn block_color(block_id: u8, height: u8, shaded: bool) -> (u8, u8, u8) {
    let (red, green, blue) = color_for_block(block_id);
    if !shaded {
        return (red, green, blue);
    }
    let shade = 0.72 + (height as f32 / 127.0) * 0.42;
    (
        ((red as f32 * shade).min(255.0)) as u8,
        ((green as f32 * shade).min(255.0)) as u8,
        ((blue as f32 * shade).min(255.0)) as u8,
    )
}

struct NoiseGeneratorOctaves {
    generators: Vec<NoiseGeneratorPerlin>,
}

impl NoiseGeneratorOctaves {
    fn new(rand: &mut JavaRandom, octaves: usize) -> Self {
        let mut generators = Vec::with_capacity(octaves);
        for _ in 0..octaves {
            generators.push(NoiseGeneratorPerlin::new(rand));
        }
        Self { generators }
    }

    fn generate_noise_octaves(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
    ) -> Vec<f64> {
        let mut result = vec![0.0; x_size * y_size * z_size];
        let mut amplitude = 1.0;
        for generator in &self.generators {
            generator.populate_noise_array(
                &mut result,
                x,
                y,
                z,
                x_size,
                y_size,
                z_size,
                x_scale * amplitude,
                y_scale * amplitude,
                z_scale * amplitude,
                amplitude,
            );
            amplitude /= 2.0;
        }
        result
    }

    fn generate_noise_2d(&mut self, x: f64, z: f64) -> f64 {
        let mut result = 0.0;
        let mut amplitude = 1.0;
        for generator in &self.generators {
            result += generator.generate_noise_2d(x * amplitude, z * amplitude) / amplitude;
            amplitude /= 2.0;
        }
        result
    }
}

struct NoiseGeneratorPerlin {
    permutations: [i32; 512],
    x_coord: f64,
    y_coord: f64,
    z_coord: f64,
}

impl NoiseGeneratorPerlin {
    fn new(rand: &mut JavaRandom) -> Self {
        let mut permutations = [0; 512];
        for (index, value) in permutations.iter_mut().take(256).enumerate() {
            *value = index as i32;
        }
        let x_coord = rand.next_double() * 256.0;
        let y_coord = rand.next_double() * 256.0;
        let z_coord = rand.next_double() * 256.0;
        for index in 0..256 {
            let swap_index = index + rand.next_int(256 - index as i32) as usize;
            permutations.swap(index, swap_index);
            permutations[index + 256] = permutations[index];
        }
        Self {
            permutations,
            x_coord,
            y_coord,
            z_coord,
        }
    }

    fn populate_noise_array(
        &self,
        result: &mut [f64],
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        amplitude: f64,
    ) {
        let inverse_amplitude = 1.0 / amplitude;
        let mut index = 0;
        let mut previous_y = -1;
        let mut x0 = 0.0;
        let mut x1 = 0.0;
        let mut x2 = 0.0;
        let mut x3 = 0.0;

        for x_index in 0..x_size {
            let x_coord = (x + x_index as f64) * x_scale + self.x_coord;
            let x_floor = x_coord.floor() as i32;
            let x_hash = x_floor & 255;
            let x_fraction = x_coord - x_floor as f64;
            let x_fade = fade(x_fraction);

            for z_index in 0..z_size {
                let z_coord = (z + z_index as f64) * z_scale + self.z_coord;
                let z_floor = z_coord.floor() as i32;
                let z_hash = z_floor & 255;
                let z_fraction = z_coord - z_floor as f64;
                let z_fade = fade(z_fraction);

                for y_index in 0..y_size {
                    let y_coord = (y + y_index as f64) * y_scale + self.y_coord;
                    let y_floor = y_coord.floor() as i32;
                    let y_hash = y_floor & 255;
                    let y_fraction = y_coord - y_floor as f64;
                    let y_fade = fade(y_fraction);

                    if y_index == 0 || y_hash != previous_y {
                        previous_y = y_hash;
                        let a = self.permutations[x_hash as usize] + y_hash;
                        let b = self.permutations[a as usize] + z_hash;
                        let c = self.permutations[a as usize + 1] + z_hash;
                        let d = self.permutations[(x_hash + 1) as usize] + y_hash;
                        let e = self.permutations[d as usize] + z_hash;
                        let f = self.permutations[d as usize + 1] + z_hash;
                        x0 = lerp(
                            x_fade,
                            grad(
                                self.permutations[b as usize],
                                x_fraction,
                                y_fraction,
                                z_fraction,
                            ),
                            grad(
                                self.permutations[e as usize],
                                x_fraction - 1.0,
                                y_fraction,
                                z_fraction,
                            ),
                        );
                        x1 = lerp(
                            x_fade,
                            grad(
                                self.permutations[c as usize],
                                x_fraction,
                                y_fraction - 1.0,
                                z_fraction,
                            ),
                            grad(
                                self.permutations[f as usize],
                                x_fraction - 1.0,
                                y_fraction - 1.0,
                                z_fraction,
                            ),
                        );
                        x2 = lerp(
                            x_fade,
                            grad(
                                self.permutations[b as usize + 1],
                                x_fraction,
                                y_fraction,
                                z_fraction - 1.0,
                            ),
                            grad(
                                self.permutations[e as usize + 1],
                                x_fraction - 1.0,
                                y_fraction,
                                z_fraction - 1.0,
                            ),
                        );
                        x3 = lerp(
                            x_fade,
                            grad(
                                self.permutations[c as usize + 1],
                                x_fraction,
                                y_fraction - 1.0,
                                z_fraction - 1.0,
                            ),
                            grad(
                                self.permutations[f as usize + 1],
                                x_fraction - 1.0,
                                y_fraction - 1.0,
                                z_fraction - 1.0,
                            ),
                        );
                    }

                    let y0 = lerp(y_fade, x0, x1);
                    let y1 = lerp(y_fade, x2, x3);
                    result[index] += lerp(z_fade, y0, y1) * inverse_amplitude;
                    index += 1;
                }
            }
        }
    }

    fn generate_noise_2d(&self, x: f64, z: f64) -> f64 {
        self.generate_noise(x, z, 0.0)
    }

    fn generate_noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let x_coord = x + self.x_coord;
        let y_coord = y + self.y_coord;
        let z_coord = z + self.z_coord;
        let x_floor = x_coord.floor() as i32;
        let y_floor = y_coord.floor() as i32;
        let z_floor = z_coord.floor() as i32;
        let x_hash = x_floor & 255;
        let y_hash = y_floor & 255;
        let z_hash = z_floor & 255;
        let x_fraction = x_coord - x_floor as f64;
        let y_fraction = y_coord - y_floor as f64;
        let z_fraction = z_coord - z_floor as f64;
        let x_fade = fade(x_fraction);
        let y_fade = fade(y_fraction);
        let z_fade = fade(z_fraction);
        let a = self.permutations[x_hash as usize] + y_hash;
        let b = self.permutations[a as usize] + z_hash;
        let c = self.permutations[a as usize + 1] + z_hash;
        let d = self.permutations[(x_hash + 1) as usize] + y_hash;
        let e = self.permutations[d as usize] + z_hash;
        let f = self.permutations[d as usize + 1] + z_hash;
        let lower = lerp(
            x_fade,
            grad(
                self.permutations[b as usize],
                x_fraction,
                y_fraction,
                z_fraction,
            ),
            grad(
                self.permutations[e as usize],
                x_fraction - 1.0,
                y_fraction,
                z_fraction,
            ),
        );
        let upper = lerp(
            x_fade,
            grad(
                self.permutations[c as usize],
                x_fraction,
                y_fraction - 1.0,
                z_fraction,
            ),
            grad(
                self.permutations[f as usize],
                x_fraction - 1.0,
                y_fraction - 1.0,
                z_fraction,
            ),
        );
        let lower_back = lerp(
            x_fade,
            grad(
                self.permutations[b as usize + 1],
                x_fraction,
                y_fraction,
                z_fraction - 1.0,
            ),
            grad(
                self.permutations[e as usize + 1],
                x_fraction - 1.0,
                y_fraction,
                z_fraction - 1.0,
            ),
        );
        let upper_back = lerp(
            x_fade,
            grad(
                self.permutations[c as usize + 1],
                x_fraction,
                y_fraction - 1.0,
                z_fraction - 1.0,
            ),
            grad(
                self.permutations[f as usize + 1],
                x_fraction - 1.0,
                y_fraction - 1.0,
                z_fraction - 1.0,
            ),
        );
        lerp(
            z_fade,
            lerp(y_fade, lower, upper),
            lerp(y_fade, lower_back, upper_back),
        )
    }
}

fn fade(value: f64) -> f64 {
    value * value * value * (value * (value * 6.0 - 15.0) + 10.0)
}

fn lerp(amount: f64, start: f64, end: f64) -> f64 {
    start + amount * (end - start)
}

fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
    let value = hash & 15;
    let first = if value < 8 { x } else { y };
    let second = if value < 4 {
        y
    } else if value != 12 && value != 14 {
        z
    } else {
        x
    };
    (if value & 1 == 0 { first } else { -first }) + if value & 2 == 0 { second } else { -second }
}

fn floor_double(value: f64) -> i32 {
    let truncated = value as i32;
    if value < truncated as f64 {
        truncated - 1
    } else {
        truncated
    }
}

fn sin_table(value: f32) -> f32 {
    trig_table_index(value, 0.0)
}

fn cos_table(value: f32) -> f32 {
    trig_table_index(value, 16_384.0)
}

fn trig_table_index(value: f32, offset: f32) -> f32 {
    static SIN_TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    let table = SIN_TABLE.get_or_init(|| {
        (0..65_536)
            .map(|index| (index as f64 * std::f64::consts::PI * 2.0 / 65_536.0).sin() as f32)
            .collect()
    });
    let index = (value * 10_430.378f32 + offset) as i32 & 0xffff;
    table[index as usize]
}

struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    fn new(seed: i64) -> Self {
        let mut random = Self { seed: 0 };
        random.set_seed(seed);
        random
    }

    fn set_seed(&mut self, seed: i64) {
        self.seed = ((seed as u64) ^ 0x5DEECE66D) & ((1u64 << 48) - 1);
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & ((1u64 << 48) - 1);
        (self.seed >> (48 - bits)) as i32
    }

    fn next_int(&mut self, bound: i32) -> i32 {
        assert!(bound > 0);
        if bound & (bound - 1) == 0 {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits - value + (bound - 1) >= 0 {
                return value;
            }
        }
    }

    fn next_double(&mut self) -> f64 {
        let high = self.next(26) as u64;
        let low = self.next(27) as u64;
        ((high << 27) + low) as f64 / (1u64 << 53) as f64
    }

    fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1u32 << 24) as f32
    }

    fn next_long(&mut self) -> i64 {
        ((self.next(32) as i64) << 32).wrapping_add(self.next(32) as i64)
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
}
