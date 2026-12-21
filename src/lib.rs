//! Reusable world-generation primitives for the Minecraft seed map.
//!
//! The first implementation ports the terrain/noise path from the
//! `a1.0.4` source branch.  It deliberately exposes a library API instead
//! of making the web viewer the source of truth: future versions and tools can
//! query chunks directly without going through HTTP.

mod big_tree;
mod biome;
mod caves;
mod constants;
mod features;
mod generator;
pub mod gpu_noise;
mod monoliths;
mod noise;
mod population;
mod render;
mod seed;
mod terrain;
mod terrain_a123;
mod types;
pub mod web_api;

pub use generator::A104TerrainGenerator;
pub use gpu_noise::{probe_noise_gpu, GpuNoiseReport};
pub use render::block_color;
pub use seed::parse_seed;
pub use types::*;

#[cfg(test)]
mod tests;
