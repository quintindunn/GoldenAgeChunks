//! Top-down block colors used by the local viewer.

use crate::constants::*;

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
        BLOCK_CLAY => (160, 168, 178),
        BLOCK_REED => (93, 174, 67),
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
