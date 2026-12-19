//! Fast monolith detection from the original alpha terrain noise fields.

use crate::constants::CHUNK_SIZE;
use crate::generator::A104TerrainGenerator;
use crate::types::FeaturePoint;

const SAMPLE_BLOCK_SIZE: i32 = 4;
const HILL_NOISE_THRESHOLD: f64 = -512.0;
const DEPTH_NOISE_THRESHOLD: f64 = 8000.0;

impl A104TerrainGenerator {
    /// Return whether the terrain-noise sample containing this block is a
    /// monolith candidate. Alpha's noise generator operates on one sample per
    /// four world blocks, so this intentionally does not generate a block
    /// array or run population.
    pub fn is_monolith_at(&self, world_x: i32, world_z: i32) -> bool {
        let sample_x = world_x / SAMPLE_BLOCK_SIZE;
        let sample_z = world_z / SAMPLE_BLOCK_SIZE;
        let depth_noise = self
            .noise_gen7
            .generate_noise_horizontal_2d(sample_x as f64, sample_z as f64);
        if depth_noise.abs() < DEPTH_NOISE_THRESHOLD {
            return false;
        }

        self.noise_gen6
            .generate_noise_horizontal_2d(sample_x as f64, sample_z as f64)
            < HILL_NOISE_THRESHOLD
    }

    pub(crate) fn query_monolith_points(
        &self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> Vec<FeaturePoint> {
        let min_world_x = min_chunk_x * CHUNK_SIZE as i32;
        let min_world_z = min_chunk_z * CHUNK_SIZE as i32;
        let max_world_x = (min_chunk_x + width_chunks as i32) * CHUNK_SIZE as i32;
        let max_world_z = (min_chunk_z + depth_chunks as i32) * CHUNK_SIZE as i32;
        let min_sample_x = min_world_x / SAMPLE_BLOCK_SIZE;
        let min_sample_z = min_world_z / SAMPLE_BLOCK_SIZE;
        let max_sample_x = (max_world_x - 1) / SAMPLE_BLOCK_SIZE;
        let max_sample_z = (max_world_z - 1) / SAMPLE_BLOCK_SIZE;
        let mut points = Vec::new();

        for sample_z in min_sample_z..=max_sample_z {
            for sample_x in min_sample_x..=max_sample_x {
                let world_x = sample_x * SAMPLE_BLOCK_SIZE;
                let world_z = sample_z * SAMPLE_BLOCK_SIZE;
                if self.is_monolith_at(world_x, world_z) {
                    points.push(FeaturePoint {
                        layer: crate::types::FeatureLayer::Monoliths,
                        world_x,
                        world_y: 0,
                        world_z,
                        block_id: 0,
                    });
                }
            }
        }

        points
    }
}
