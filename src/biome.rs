//! Alpha 1.2 biome climate and 2-D simplex noise.

use crate::constants::{BLOCK_DIRT, BLOCK_GRASS, BLOCK_SAND};
use crate::noise::{JavaRandom, NoiseGeneratorOctaves2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BiomeKind {
    Rainforest,
    Swampland,
    SeasonalForest,
    Forest,
    Savanna,
    Shrubland,
    Taiga,
    Desert,
    Plains,
    IceDesert,
    Tundra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Biome {
    pub(crate) kind: BiomeKind,
    pub(crate) top_block: u8,
    pub(crate) filler_block: u8,
}

impl Biome {
    fn new(kind: BiomeKind) -> Self {
        let (top_block, filler_block) = match kind {
            BiomeKind::Desert | BiomeKind::IceDesert => (BLOCK_SAND, BLOCK_SAND),
            _ => (BLOCK_GRASS, BLOCK_DIRT),
        };
        Self {
            kind,
            top_block,
            filler_block,
        }
    }

    pub(crate) fn is_forest(self) -> bool {
        matches!(
            self.kind,
            BiomeKind::Forest | BiomeKind::Rainforest | BiomeKind::SeasonalForest
        )
    }

    pub(crate) fn is_rainforest(self) -> bool {
        self.kind == BiomeKind::Rainforest
    }

    pub(crate) fn is_taiga(self) -> bool {
        self.kind == BiomeKind::Taiga
    }

    pub(crate) fn is_desert(self) -> bool {
        self.kind == BiomeKind::Desert
    }

    pub(crate) fn is_tundra_or_plains(self) -> bool {
        matches!(self.kind, BiomeKind::Tundra | BiomeKind::Plains)
    }

    pub(crate) fn tree_count(self, noise_count: i32) -> i32 {
        match self.kind {
            BiomeKind::Forest | BiomeKind::Rainforest | BiomeKind::Taiga => noise_count + 5,
            BiomeKind::SeasonalForest => noise_count + 2,
            BiomeKind::Desert | BiomeKind::Tundra | BiomeKind::Plains => -20,
            _ => 0,
        }
    }
}

#[derive(Clone)]
pub(crate) struct BiomeManager {
    temperature_noise: NoiseGeneratorOctaves2,
    humidity_noise: NoiseGeneratorOctaves2,
    weird_noise: NoiseGeneratorOctaves2,
    pub(crate) temperature: Vec<f64>,
    pub(crate) humidity: Vec<f64>,
    pub(crate) biomes: Vec<Biome>,
}

impl BiomeManager {
    pub(crate) fn new(world_seed: i64) -> Self {
        Self {
            // Alpha 1.2 seeds each climate field from the world seed
            // independently. They do not consume one shared Random stream.
            temperature_noise: NoiseGeneratorOctaves2::new(
                &mut JavaRandom::new(world_seed.wrapping_mul(9871)),
                4,
            ),
            humidity_noise: NoiseGeneratorOctaves2::new(
                &mut JavaRandom::new(world_seed.wrapping_mul(39811)),
                4,
            ),
            weird_noise: NoiseGeneratorOctaves2::new(
                &mut JavaRandom::new(world_seed.wrapping_mul(543321)),
                2,
            ),
            temperature: Vec::new(),
            humidity: Vec::new(),
            biomes: Vec::new(),
        }
    }

    pub(crate) fn load_block_generator_data(
        &mut self,
        x: i32,
        z: i32,
        width: usize,
        depth: usize,
    ) -> &[Biome] {
        let size = width * depth;
        self.temperature = self.temperature_noise.generate_into(
            x as f64,
            z as f64,
            width,
            depth,
            f64::from(0.025_f32),
            f64::from(0.025_f32),
            f64::from(0.25_f32),
        );
        self.humidity = self.humidity_noise.generate_into(
            x as f64,
            z as f64,
            width,
            depth,
            f64::from(0.05_f32),
            f64::from(0.05_f32),
            1.0 / 3.0,
        );
        let weird = self.weird_noise.generate_into(
            x as f64,
            z as f64,
            width,
            depth,
            f64::from(0.25_f32),
            f64::from(0.25_f32),
            0.5882352941176471,
        );
        self.biomes.resize(size, Biome::new(BiomeKind::Plains));
        for index in 0..size {
            let weird_value = weird[index] * 1.1 + 0.5;
            let temperature = clamp(
                1.0 - (1.0 - ((self.temperature[index] * 0.15 + 0.7) * 0.99 + weird_value * 0.01))
                    .powi(2),
            );
            let humidity = clamp((self.humidity[index] * 0.15 + 0.5) * 0.998 + weird_value * 0.002);
            self.temperature[index] = temperature;
            self.humidity[index] = humidity;
            self.biomes[index] = biome_from_lookup(temperature, humidity);
        }
        &self.biomes
    }

    pub(crate) fn temperatures(&mut self, x: i32, z: i32, width: usize, depth: usize) -> Vec<f64> {
        let mut temperatures = self.temperature_noise.generate_into(
            x as f64,
            z as f64,
            width,
            depth,
            f64::from(0.025_f32),
            f64::from(0.025_f32),
            f64::from(0.25_f32),
        );
        let weird = self.weird_noise.generate_into(
            x as f64,
            z as f64,
            width,
            depth,
            f64::from(0.25_f32),
            f64::from(0.25_f32),
            0.5882352941176471,
        );
        for index in 0..temperatures.len() {
            let weird_value = weird[index] * 1.1 + 0.5;
            temperatures[index] = clamp(
                1.0 - (1.0 - ((temperatures[index] * 0.15 + 0.7) * 0.99 + weird_value * 0.01))
                    .powi(2),
            );
        }
        temperatures
    }
}

fn clamp(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

fn biome_from_lookup(temperature: f64, humidity: f64) -> Biome {
    let temperature_index = (temperature * 63.0) as usize;
    let humidity_index = (humidity * 63.0) as usize;
    let temperature = temperature_index as f32 / 63.0;
    let humidity = humidity_index as f32 / 63.0;
    let humidity_product = humidity * temperature;
    let kind = if temperature < 0.1 {
        BiomeKind::Tundra
    } else if humidity_product < 0.2 {
        if temperature < 0.5 {
            BiomeKind::Tundra
        } else if temperature < 0.95 {
            BiomeKind::Savanna
        } else {
            BiomeKind::Desert
        }
    } else if humidity_product > 0.5 && temperature < 0.7 {
        BiomeKind::Swampland
    } else if temperature < 0.5 {
        BiomeKind::Taiga
    } else if temperature < 0.97 {
        if humidity_product < 0.35 {
            BiomeKind::Shrubland
        } else {
            BiomeKind::Forest
        }
    } else if humidity_product < 0.45 {
        BiomeKind::Plains
    } else if humidity_product < 0.9 {
        BiomeKind::SeasonalForest
    } else {
        BiomeKind::Rainforest
    };
    Biome::new(kind)
}
