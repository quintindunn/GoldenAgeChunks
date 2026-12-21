//! Surface extraction and feature-overlay classification.

use crate::constants::*;
use crate::types::{ChunkSurface, FeatureLayer, FeaturePoint, SurfaceCell};

pub(crate) fn surface_from_blocks(chunk_x: i32, chunk_z: i32, blocks: &[u8]) -> ChunkSurface {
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

pub(crate) fn collect_feature_points(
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
    let wants_clay = layers.contains(&FeatureLayer::Clay);
    let wants_reeds = layers.contains(&FeatureLayer::Reeds);
    let wants_pumpkins = layers.contains(&FeatureLayer::Pumpkins);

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
                } else if wants_clay && block_id == BLOCK_CLAY {
                    Some(FeatureLayer::Clay)
                } else if wants_reeds && block_id == BLOCK_REED {
                    Some(FeatureLayer::Reeds)
                } else if wants_pumpkins && block_id == BLOCK_PUMPKIN {
                    Some(FeatureLayer::Pumpkins)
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

pub(crate) fn block_index(x: usize, y: usize, z: usize) -> usize {
    (x << 11) | (z << 7) | y
}

pub(crate) fn chunk_seed(chunk_x: i32, chunk_z: i32) -> i64 {
    (chunk_x as i64)
        .wrapping_mul(341_873_128_712)
        .wrapping_add((chunk_z as i64).wrapping_mul(132_897_987_541))
}
