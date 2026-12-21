//! Early-alpha population primitives: ores, trees, vegetation, liquids,
//! dungeons, clay, reeds, and pumpkins.

use crate::constants::*;
use crate::features::block_index;
use crate::noise::{cos_table, sin_table, JavaRandom};

/// The last population stage required by a query. Each stage includes all
/// earlier stages because those passes can affect block state or RNG state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PopulationStage {
    Dungeons,
    Clay,
    Ores,
    Trees,
    Vegetation,
    Reeds,
    Pumpkins,
    Liquids,
}

impl PopulationStage {
    pub(crate) fn from_layers(layers: &[crate::types::FeatureLayer]) -> Option<Self> {
        let mut stage: Option<Self> = None;
        for layer in layers {
            let requested = match layer {
                crate::types::FeatureLayer::Monoliths => continue,
                crate::types::FeatureLayer::Dungeons => Self::Dungeons,
                crate::types::FeatureLayer::Clay => Self::Clay,
                crate::types::FeatureLayer::Ores => Self::Ores,
                crate::types::FeatureLayer::Trees => Self::Trees,
                crate::types::FeatureLayer::Vegetation => Self::Vegetation,
                crate::types::FeatureLayer::Reeds => Self::Reeds,
                crate::types::FeatureLayer::Pumpkins => Self::Pumpkins,
                crate::types::FeatureLayer::Liquids => Self::Liquids,
            };
            stage = Some(stage.map_or(requested, |current| current.max(requested)));
        }
        stage
    }
}

pub(crate) struct PopulationWorld {
    min_chunk_x: i32,
    min_chunk_z: i32,
    width_chunks: i32,
    depth_chunks: i32,
    chunks: Vec<Vec<u8>>,
}

impl PopulationWorld {
    pub(crate) fn new(
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> Self {
        Self {
            min_chunk_x,
            min_chunk_z,
            width_chunks: width_chunks as i32,
            depth_chunks: depth_chunks as i32,
            chunks: vec![Vec::new(); width_chunks as usize * depth_chunks as usize],
        }
    }

    fn chunk_index(&self, chunk_x: i32, chunk_z: i32) -> Option<usize> {
        let local_x = chunk_x - self.min_chunk_x;
        let local_z = chunk_z - self.min_chunk_z;
        if local_x < 0
            || local_x >= self.width_chunks
            || local_z < 0
            || local_z >= self.depth_chunks
        {
            return None;
        }
        Some((local_z * self.width_chunks + local_x) as usize)
    }

    pub(crate) fn insert_chunk(&mut self, chunk_x: i32, chunk_z: i32, blocks: Vec<u8>) {
        if let Some(index) = self.chunk_index(chunk_x, chunk_z) {
            self.chunks[index] = blocks;
        }
    }

    pub(crate) fn chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&[u8]> {
        self.chunk_index(chunk_x, chunk_z)
            .and_then(|index| self.chunks[index].get(..))
    }

    pub(crate) fn take_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> Option<Vec<u8>> {
        self.chunk_index(chunk_x, chunk_z).and_then(|index| {
            (!self.chunks[index].is_empty()).then(|| std::mem::take(&mut self.chunks[index]))
        })
    }

    pub(crate) fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if !(0..128).contains(&y) {
            return 0;
        }
        let chunk_x = x >> 4;
        let chunk_z = z >> 4;
        let blocks = match self.chunk(chunk_x, chunk_z) {
            Some(blocks) => blocks,
            None => return 0,
        };
        blocks[block_index((x & 15) as usize, y as usize, (z & 15) as usize)]
    }

    pub(crate) fn set(&mut self, x: i32, y: i32, z: i32, block: u8) {
        if !(0..128).contains(&y) {
            return;
        }
        let chunk_x = x >> 4;
        let chunk_z = z >> 4;
        if let Some(index) = self.chunk_index(chunk_x, chunk_z) {
            let blocks = &mut self.chunks[index];
            let block_index = block_index((x & 15) as usize, y as usize, (z & 15) as usize);
            blocks[block_index] = block;
        }
    }

    pub(crate) fn replace_if_stone(&mut self, x: i32, y: i32, z: i32, block: u8) -> bool {
        self.replace_if_block(x, y, z, BLOCK_STONE, block)
    }

    pub(crate) fn replace_if_block(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        expected: u8,
        replacement: u8,
    ) -> bool {
        if !(0..128).contains(&y) {
            return false;
        }
        let chunk_x = x >> 4;
        let chunk_z = z >> 4;
        let Some(chunk_index) = self.chunk_index(chunk_x, chunk_z) else {
            return false;
        };
        let blocks = &mut self.chunks[chunk_index];
        let index = block_index((x & 15) as usize, y as usize, (z & 15) as usize);
        if blocks[index] == expected {
            blocks[index] = replacement;
            true
        } else {
            false
        }
    }

    pub(crate) fn height_value(&self, x: i32, z: i32) -> i32 {
        for y in (0..128).rev() {
            if self.get(x, y, z) != BLOCK_AIR {
                return y + 1;
            }
        }
        0
    }

    pub(crate) fn top_solid_or_liquid_height(&self, x: i32, z: i32) -> i32 {
        for y in (0..128).rev() {
            let block = self.get(x, y, z);
            if is_solid_block(block)
                || matches!(
                    block,
                    BLOCK_WATER_MOVING | BLOCK_WATER_STILL | BLOCK_LAVA_MOVING
                )
            {
                return y + 1;
            }
        }
        -1
    }

    pub(crate) fn is_solid(&self, x: i32, y: i32, z: i32) -> bool {
        is_solid_block(self.get(x, y, z))
    }

    pub(crate) fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        (y..128).all(|level| {
            let block = self.get(x, level, z);
            !is_opaque_block(block)
        })
    }

    /// Return the legacy saved sky-light value used by WorldGenLakes. This
    /// is intentionally different from `can_see_sky`: alpha's light map gives
    /// leaves opacity one, so a dense canopy can reduce a column to zero even
    /// though leaves are not opaque for tree placement.
    pub(crate) fn saved_sky_light_value(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            return 0;
        }
        if y >= 128 {
            return 15;
        }
        let mut height = 127;
        while height >= 0 && light_opacity(self.get(x, height, z)) == 0 {
            height -= 1;
        }
        let height = height + 1;
        if y >= height {
            return 15;
        }
        0
    }

    /// Return the initial skylight value used by alpha's mushroom placement.
    /// This is intentionally calculated per candidate because it is only
    /// enabled for an explicit mushroom-light query.
    pub(crate) fn mushroom_light_value(&self, x: i32, y: i32, z: i32) -> u8 {
        if y < 0 {
            return 0;
        }
        if y >= 128 {
            return 15;
        }

        // Alpha's `ChunkProviderLoadOrGenerate` initializes a block-light
        // column from y=31 before population. Mushroom placement queries the
        // combined block-light/skylight value, so this legacy column must be
        // included even when the location is inside an otherwise unlit cave.
        // This is intentionally separate from the normal sky scan: the old
        // engine's initial block-light pass is not physically accurate, but it
        // is part of the generation result we reproduce.
        let mut legacy_block_light = 0u8;
        if y >= 31 {
            legacy_block_light = 15;
            for level in 31..=y {
                let opacity = light_opacity(self.get(x, level, z)).max(1);
                legacy_block_light = legacy_block_light.saturating_sub(opacity);
                legacy_block_light =
                    legacy_block_light.max(block_light_value(self.get(x, level, z)));
            }
        }

        let mut sky_light = 15u8;
        for level in (y + 1)..128 {
            sky_light = sky_light.saturating_sub(light_opacity(self.get(x, level, z)));
            if sky_light == 0 {
                break;
            }
        }
        sky_light.max(legacy_block_light)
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
            | BLOCK_CACTUS
            | BLOCK_REED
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

fn light_opacity(block: u8) -> u8 {
    match block {
        BLOCK_AIR | 6 | 31 | 32 | BLOCK_YELLOW_FLOWER | BLOCK_RED_FLOWER | BLOCK_BROWN_MUSHROOM
        | BLOCK_RED_MUSHROOM | 50 | 51 | 55 | 59 | 63 | 64 | 68 | 69 | 75 | 76 | 77 | 78
        | BLOCK_REED => 0,
        BLOCK_LEAVES => 1,
        BLOCK_WATER_MOVING | BLOCK_WATER_STILL | BLOCK_ICE => 3,
        _ => 15,
    }
}

fn block_light_value(block: u8) -> u8 {
    match block {
        BLOCK_LAVA_MOVING | 11 | 89 | 91 => 15,
        50 => 15,
        51 => 15,
        62 => 14,
        74 => 10,
        76 => 7,
        BLOCK_BROWN_MUSHROOM => 2,
        _ => 0,
    }
}

pub(crate) fn generate_minable(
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
                    if nx * nx + ny * ny + nz * nz < 1.0 {
                        world.replace_if_stone(block_x, block_y, block_z, block);
                    }
                }
            }
        }
    }
}

pub(crate) fn generate_clay(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    count: i32,
) {
    if !is_water(world.get(x, y, z)) {
        return;
    }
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
                    if nx * nx + ny * ny + nz * nz < 1.0 {
                        world.replace_if_block(block_x, block_y, block_z, BLOCK_SAND, BLOCK_CLAY);
                    }
                }
            }
        }
    }
}

pub(crate) fn skip_clay(world: &PopulationWorld, random: &mut JavaRandom, x: i32, y: i32, z: i32) {
    if is_water(world.get(x, y, z)) {
        random.next_float();
        random.next_int(3);
        random.next_int(3);
        for _ in 0..=32 {
            random.next_double();
        }
    }
}

/// Advance the exact RNG sequence used by a minable vein without touching a
/// world. This is used when a query needs a later population stage but does
/// not need ore/dirt/gravel blocks materialized.
pub(crate) fn skip_minable(random: &mut JavaRandom, count: i32) {
    random.next_float();
    random.next_int(3);
    random.next_int(3);
    for _ in 0..=count {
        random.next_double();
    }
}

pub(crate) fn generate_reeds(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
) {
    for _ in 0..20 {
        let px = x + random.next_int(4) - random.next_int(4);
        let pz = z + random.next_int(4) - random.next_int(4);
        if !can_attempt_reed(world, px, y, pz) {
            continue;
        }
        let height_bound = random.next_int(3) + 1;
        let height = 2 + random.next_int(height_bound);
        for offset in 0..height {
            let block_y = y + offset;
            if can_reed_stay(world, px, block_y, pz) {
                world.set(px, block_y, pz, BLOCK_REED);
            }
        }
    }
}

pub(crate) fn skip_reeds(world: &PopulationWorld, random: &mut JavaRandom, x: i32, y: i32, z: i32) {
    for _ in 0..20 {
        let px = x + random.next_int(4) - random.next_int(4);
        let pz = z + random.next_int(4) - random.next_int(4);
        if can_attempt_reed(world, px, y, pz) {
            random.next_int(3);
            let height_bound = random.next_int(3) + 1;
            random.next_int(height_bound);
        }
    }
}

fn can_attempt_reed(world: &PopulationWorld, x: i32, y: i32, z: i32) -> bool {
    world.get(x, y, z) == BLOCK_AIR
        && [
            world.get(x - 1, y - 1, z),
            world.get(x + 1, y - 1, z),
            world.get(x, y - 1, z - 1),
            world.get(x, y - 1, z + 1),
        ]
        .into_iter()
        .any(is_water)
}

fn can_reed_stay(world: &PopulationWorld, x: i32, y: i32, z: i32) -> bool {
    let below = world.get(x, y - 1, z);
    below == BLOCK_REED
        || ((below == BLOCK_GRASS || below == BLOCK_DIRT)
            && [
                world.get(x - 1, y - 1, z),
                world.get(x + 1, y - 1, z),
                world.get(x, y - 1, z - 1),
                world.get(x, y - 1, z + 1),
            ]
            .into_iter()
            .any(is_water))
}

fn is_water(block: u8) -> bool {
    matches!(block, BLOCK_WATER_MOVING | BLOCK_WATER_STILL)
}

fn is_liquid(block: u8) -> bool {
    matches!(
        block,
        BLOCK_WATER_MOVING | BLOCK_WATER_STILL | BLOCK_LAVA_MOVING | 11
    )
}

fn is_lake_solid(block: u8) -> bool {
    !matches!(
        block,
        BLOCK_AIR
            | BLOCK_WATER_MOVING
            | BLOCK_WATER_STILL
            | BLOCK_LAVA_MOVING
            | 11
            | 6
            | 31
            | 32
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
            | BLOCK_SNOW
            | BLOCK_REED
    )
}

/// Reproduce alpha 1.2.6's ellipsoid lake generator.
pub(crate) fn generate_lake(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    liquid: u8,
) -> bool {
    let origin_x = x - 8;
    let origin_z = z - 8;
    let mut lake_y = y;
    while lake_y > 0 && world.get(origin_x, lake_y, origin_z) == BLOCK_AIR {
        lake_y -= 1;
    }
    lake_y -= 4;

    let mut mask = [false; 16 * 16 * 8];
    let ellipsoid_count = random.next_int(4) + 4;
    for _ in 0..ellipsoid_count {
        let size_x = random.next_double() * 6.0 + 3.0;
        let size_y = random.next_double() * 4.0 + 2.0;
        let size_z = random.next_double() * 6.0 + 3.0;
        let center_x = random.next_double() * (16.0 - size_x - 2.0) + 1.0 + size_x / 2.0;
        let center_y = random.next_double() * (8.0 - size_y - 4.0) + 2.0 + size_y / 2.0;
        let center_z = random.next_double() * (16.0 - size_z - 2.0) + 1.0 + size_z / 2.0;
        for local_x in 1..15 {
            for local_z in 1..15 {
                for local_y in 1..7 {
                    let dx = (local_x as f64 - center_x) / (size_x / 2.0);
                    let dy = (local_y as f64 - center_y) / (size_y / 2.0);
                    let dz = (local_z as f64 - center_z) / (size_z / 2.0);
                    if dx * dx + dy * dy + dz * dz < 1.0 {
                        mask[(local_x * 16 + local_z) * 8 + local_y] = true;
                    }
                }
            }
        }
    }

    for local_x in 0..16 {
        for local_z in 0..16 {
            for local_y in 0..8 {
                let index = (local_x * 16 + local_z) * 8 + local_y;
                let edge = !mask[index]
                    && ((local_x < 15 && mask[((local_x + 1) * 16 + local_z) * 8 + local_y])
                        || (local_x > 0 && mask[((local_x - 1) * 16 + local_z) * 8 + local_y])
                        || (local_z < 15 && mask[(local_x * 16 + local_z + 1) * 8 + local_y])
                        || (local_z > 0 && mask[(local_x * 16 + local_z - 1) * 8 + local_y])
                        || (local_y < 7 && mask[(local_x * 16 + local_z) * 8 + local_y + 1])
                        || (local_y > 0 && mask[(local_x * 16 + local_z) * 8 + local_y - 1]));
                if !edge {
                    continue;
                }
                let block = world.get(
                    origin_x + local_x as i32,
                    lake_y + local_y as i32,
                    origin_z + local_z as i32,
                );
                if local_y >= 4 && is_liquid(block) {
                    return false;
                }
                if local_y < 4 && !is_lake_solid(block) && block != liquid {
                    return false;
                }
            }
        }
    }

    for local_x in 0..16 {
        for local_z in 0..16 {
            for local_y in 0..8 {
                if mask[(local_x * 16 + local_z) * 8 + local_y] {
                    world.set(
                        origin_x + local_x as i32,
                        lake_y + local_y as i32,
                        origin_z + local_z as i32,
                        if local_y >= 4 { BLOCK_AIR } else { liquid },
                    );
                }
            }
        }
    }

    // WorldGenLakes uses setBlockWithNotify. In this alpha runtime, placing a
    // neighboring block notifies stationary fluids and turns them into their
    // flowing counterparts before the next population feature runs. Preserve
    // that observable block state without simulating the later fluid ticks.
    let flowing_liquid = liquid.saturating_sub(1);
    for local_x in 0..16 {
        for local_z in 0..16 {
            for local_y in 0..4 {
                if mask[(local_x * 16 + local_z) * 8 + local_y] {
                    world.set(
                        origin_x + local_x as i32,
                        lake_y + local_y as i32,
                        origin_z + local_z as i32,
                        flowing_liquid,
                    );
                }
            }
        }
    }

    for local_x in 0..16 {
        for local_z in 0..16 {
            for local_y in 4..8 {
                if mask[(local_x * 16 + local_z) * 8 + local_y]
                    && world.get(
                        origin_x + local_x as i32,
                        lake_y + local_y as i32 - 1,
                        origin_z + local_z as i32,
                    ) == BLOCK_DIRT
                    && world.saved_sky_light_value(
                        origin_x + local_x as i32,
                        lake_y + local_y as i32,
                        origin_z + local_z as i32,
                    ) > 0
                {
                    world.set(
                        origin_x + local_x as i32,
                        lake_y + local_y as i32 - 1,
                        origin_z + local_z as i32,
                        BLOCK_GRASS,
                    );
                }
            }
        }
    }
    true
}

pub(crate) fn generate_liquid(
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

pub(crate) fn generate_flower(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
    flower: u8,
    process_mushroom_light: bool,
) {
    for _ in 0..64 {
        let px = x + random.next_int(8) - random.next_int(8);
        let py = y + random.next_int(4) - random.next_int(4);
        let pz = z + random.next_int(8) - random.next_int(8);
        let ground = world.get(px, py - 1, pz);
        let can_stay = if flower == BLOCK_BROWN_MUSHROOM || flower == BLOCK_RED_MUSHROOM {
            is_opaque_block(ground)
                && if process_mushroom_light {
                    world.mushroom_light_value(px, py, pz) <= 13
                } else {
                    !world.can_see_sky(px, py, pz)
                }
        } else {
            (ground == BLOCK_GRASS || ground == BLOCK_DIRT) && world.can_see_sky(px, py, pz)
        };
        if world.get(px, py, pz) == BLOCK_AIR && can_stay {
            world.set(px, py, pz, flower);
        }
    }
}

pub(crate) fn generate_cactus(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
) {
    for _ in 0..10 {
        let px = x + random.next_int(8) - random.next_int(8);
        let py = y + random.next_int(4) - random.next_int(4);
        let pz = z + random.next_int(8) - random.next_int(8);
        if world.get(px, py, pz) != BLOCK_AIR {
            continue;
        }
        let height_bound = random.next_int(3) + 1;
        let height = 1 + random.next_int(height_bound);
        for offset in 0..height {
            let block_y = py + offset;
            let horizontal_clear = [
                (px - 1, block_y, pz),
                (px + 1, block_y, pz),
                (px, block_y, pz - 1),
                (px, block_y, pz + 1),
            ]
            .into_iter()
            .all(|(nx, ny, nz)| !world.is_solid(nx, ny, nz));
            let below = world.get(px, block_y - 1, pz);
            if horizontal_clear && (below == BLOCK_CACTUS || below == BLOCK_SAND) {
                world.set(px, block_y, pz, BLOCK_CACTUS);
            }
        }
    }
}

pub(crate) fn generate_pumpkin(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
) {
    for _ in 0..64 {
        let px = x + random.next_int(8) - random.next_int(8);
        let py = y + random.next_int(4) - random.next_int(4);
        let pz = z + random.next_int(8) - random.next_int(8);
        if world.get(px, py, pz) == BLOCK_AIR
            && world.get(px, py - 1, pz) == BLOCK_GRASS
            && !world.is_solid(px, py, pz)
        {
            world.set(px, py, pz, BLOCK_PUMPKIN);
            // The original WorldGenPumpkin stores a random block metadata
            // value even though the map only needs the block ID. Consume it
            // so subsequent placement attempts keep the Java RNG sequence.
            let _metadata = random.next_int(4);
        }
    }
}

pub(crate) fn generate_tree(
    world: &mut PopulationWorld,
    random: &mut JavaRandom,
    x: i32,
    y: i32,
    z: i32,
) {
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

pub(crate) fn generate_dungeon(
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
                            9 => {
                                if random.next_int(10) == 0 {
                                    random.next_int(2);
                                    true
                                } else {
                                    false
                                }
                            }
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
