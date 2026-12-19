//! Fast, deliberately approximate terrain tiles for distant map views.
//!
//! The exact terrain path remains the source of truth for close views and
//! every structure query. This path only answers the visual question needed
//! by a distant overview: is this sampled area water, land, a monolith, or a
//! Far Lands column? It avoids 3D density interpolation, surface replacement,
//! caves, and population entirely.

use crate::constants::{BLOCK_GRASS, BLOCK_ICE, BLOCK_SAND, BLOCK_WATER_STILL};
use crate::generator::A104TerrainGenerator;
use crate::types::{SurfaceCell, SurfaceView};

/// Virtual map-only colors. They are not block IDs in a generated chunk; they
/// let the overview preserve special terrain categories without changing the
/// exact block-generation API.
pub(crate) const OVERVIEW_MONOLITH: u8 = 250;
pub(crate) const OVERVIEW_FAR_LANDS: u8 = 251;

const FAR_LANDS_BOUNDARY: i64 = 12_550_824;

impl A104TerrainGenerator {
    /// Render a coarse terrain tile for distant views.
    ///
    /// One output cell represents `sample_step` world blocks. The model uses
    /// the same low-frequency hill/depth noise families as the old terrain
    /// generator, but does not claim block-level accuracy. The expensive depth
    /// field is evaluated only for hill-noise candidates that could be
    /// monoliths, following the early-rejection strategy used by the
    /// monolith-renderer reference implementation.
    pub fn generate_terrain_overview(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        sample_step: u32,
    ) -> SurfaceView {
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
        let sample_step = sample_step.clamp(8, 64);
        let width_blocks = width_chunks as usize * 16;
        let depth_blocks = depth_chunks as usize * 16;
        let sample_width = width_blocks.div_ceil(sample_step as usize);
        let sample_depth = depth_blocks.div_ceil(sample_step as usize);
        let min_world_x = min_chunk_x as i64 * 16;
        let min_world_z = min_chunk_z as i64 * 16;

        let mut cells = Vec::with_capacity(sample_width * sample_depth);
        for sample_z in 0..sample_depth {
            for sample_x in 0..sample_width {
                let world_x = min_world_x + sample_x as i64 * sample_step as i64;
                let world_z = min_world_z + sample_z as i64 * sample_step as i64;
                cells.push(self.overview_cell(world_x, world_z));
            }
        }

        SurfaceView {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            sample_step,
            approximate: true,
            cells,
        }
    }

    fn overview_cell(&mut self, world_x: i64, world_z: i64) -> SurfaceCell {
        if world_x.unsigned_abs() >= FAR_LANDS_BOUNDARY as u64
            || world_z.unsigned_abs() >= FAR_LANDS_BOUNDARY as u64
        {
            return SurfaceCell {
                world_x: world_x as i32,
                world_z: world_z as i32,
                height: 80,
                block_id: OVERVIEW_FAR_LANDS,
            };
        }

        // Exact terrain samples these noise families at a coarse four-block
        // lattice. Keeping that coordinate space makes broad land/water shapes
        // recognizable without building the 17×17×17 3D density field.
        let noise_x = world_x as f64 / 4.0;
        let noise_z = world_z as f64 / 4.0;
        let hill = self.noise_gen6.generate_noise_2d(noise_x, noise_z);
        let hill_ratio = ((hill + 512.0) / 1024.0).clamp(0.0, 1.0);
        let mut height = (48.0 + hill_ratio * 32.0).round() as i32;

        // Most pixels are rejected after the cheap hill test. Only candidates
        // pay for the 16-octave depth field.
        let mut monolith = false;
        if hill < -512.0 {
            let depth = self
                .noise_gen7
                .generate_noise_2d(noise_x * 100.0, noise_z * 100.0);
            monolith = depth.abs() >= 8_000.0;
            if monolith {
                height = 80;
            }
        }

        let block_id = if monolith {
            OVERVIEW_MONOLITH
        } else if height < 64 {
            if self.snow_covered {
                BLOCK_ICE
            } else {
                BLOCK_WATER_STILL
            }
        } else if height <= 66 {
            BLOCK_SAND
        } else {
            BLOCK_GRASS
        };

        SurfaceCell {
            world_x: world_x as i32,
            world_z: world_z as i32,
            height: height.clamp(1, 127) as u8,
            block_id,
        }
    }
}
