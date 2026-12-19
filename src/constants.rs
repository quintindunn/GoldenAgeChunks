//! Block and world layout constants shared by the a1.0.4 generator.

pub(crate) const CHUNK_SIZE: usize = 16;
pub(crate) const WORLD_HEIGHT: usize = 128;
pub(crate) const BLOCKS_PER_CHUNK: usize = CHUNK_SIZE * CHUNK_SIZE * WORLD_HEIGHT;

pub(crate) const BLOCK_AIR: u8 = 0;
pub(crate) const BLOCK_STONE: u8 = 1;
pub(crate) const BLOCK_GRASS: u8 = 2;
pub(crate) const BLOCK_DIRT: u8 = 3;
pub(crate) const BLOCK_BEDROCK: u8 = 7;
pub(crate) const BLOCK_WATER_MOVING: u8 = 8;
pub(crate) const BLOCK_WATER_STILL: u8 = 9;
pub(crate) const BLOCK_LAVA_MOVING: u8 = 10;
pub(crate) const BLOCK_SAND: u8 = 12;
pub(crate) const BLOCK_GRAVEL: u8 = 13;
pub(crate) const BLOCK_ICE: u8 = 79;
pub(crate) const BLOCK_COAL_ORE: u8 = 16;
pub(crate) const BLOCK_IRON_ORE: u8 = 15;
pub(crate) const BLOCK_GOLD_ORE: u8 = 14;
pub(crate) const BLOCK_WOOD: u8 = 17;
pub(crate) const BLOCK_LEAVES: u8 = 18;
pub(crate) const BLOCK_YELLOW_FLOWER: u8 = 37;
pub(crate) const BLOCK_RED_FLOWER: u8 = 38;
pub(crate) const BLOCK_BROWN_MUSHROOM: u8 = 39;
pub(crate) const BLOCK_RED_MUSHROOM: u8 = 40;
pub(crate) const BLOCK_CACTUS: u8 = 81;
pub(crate) const BLOCK_PUMPKIN: u8 = 86;
pub(crate) const BLOCK_SNOW: u8 = 78;
pub(crate) const BLOCK_CLAY: u8 = 82;
pub(crate) const BLOCK_REED: u8 = 83;
pub(crate) const BLOCK_COBBLESTONE: u8 = 4;
pub(crate) const BLOCK_MOSSY_COBBLESTONE: u8 = 48;
pub(crate) const BLOCK_MOB_SPAWNER: u8 = 52;
pub(crate) const BLOCK_CHEST: u8 = 54;
pub(crate) const BLOCK_DIAMOND_ORE: u8 = 56;
pub(crate) const BLOCK_REDSTONE_ORE: u8 = 73;
