//! Alpha 1.2.3 biome-aware terrain and surface replacement.

use crate::constants::*;
use crate::features::block_index;
use crate::generator::A104TerrainGenerator;
use crate::types::{SurfaceCell, SurfaceView};

impl A104TerrainGenerator {
    pub(crate) fn generate_a123_surface_region_cells(
        &self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> Vec<SurfaceCell> {
        let chunk_count = width_chunks as usize * depth_chunks as usize;
        let coordinates = (0..depth_chunks as i32)
            .flat_map(|local_z| {
                (0..width_chunks as i32).map(move |local_x| {
                    (
                        local_z as usize * width_chunks as usize + local_x as usize,
                        min_chunk_x + local_x,
                        min_chunk_z + local_z,
                    )
                })
            })
            .collect::<Vec<_>>();
        let worker_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1)
            .min(chunk_count);
        let mut chunk_cells = (0..chunk_count)
            .map(|_| Vec::<SurfaceCell>::new())
            .collect::<Vec<_>>();

        if worker_count == 1 {
            let mut worker = self.clone_for_surface_worker();
            for (index, chunk_x, chunk_z) in coordinates {
                chunk_cells[index] = worker.generate_terrain_surface(chunk_x, chunk_z).cells;
            }
        } else {
            let mut worker_coordinates = (0..worker_count)
                .map(|_| Vec::new())
                .collect::<Vec<Vec<(usize, i32, i32)>>>();
            for (index, coordinate) in coordinates.into_iter().enumerate() {
                worker_coordinates[index % worker_count].push(coordinate);
            }
            let (sender, receiver) = std::sync::mpsc::channel();
            let worker_template = self.clone_for_surface_worker();
            std::thread::scope(|scope| {
                for coordinates in worker_coordinates {
                    let sender = sender.clone();
                    let mut worker = worker_template.clone();
                    scope.spawn(move || {
                        for (index, chunk_x, chunk_z) in coordinates {
                            let cells = worker.generate_terrain_surface(chunk_x, chunk_z).cells;
                            sender
                                .send((index, cells))
                                .expect("surface receiver exists");
                        }
                    });
                }
                drop(sender);
                for (index, cells) in receiver {
                    chunk_cells[index] = cells;
                }
            });
        }

        let mut cells = Vec::with_capacity(chunk_count * CHUNK_SIZE * CHUNK_SIZE);
        for chunk in chunk_cells {
            cells.extend(chunk);
        }
        cells
    }

    pub(crate) fn generate_terrain_a123(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        self.a123_biomes = self
            .biome_manager
            .load_block_generator_data(chunk_x * 16, chunk_z * 16, 16, 16)
            .to_vec();
        let temperature = self.biome_manager.temperature.clone();
        let humidity = self.biome_manager.humidity.clone();
        self.initialize_noise_field_a123(chunk_x * 4, 0, chunk_z * 4, &temperature, &humidity);
        // a1.2 derives snow during population from biome temperatures; the
        // terrain pass always fills sea level with water regardless of the
        // legacy a1.0 snow-covered world flag.
        let snow_covered = self.snow_covered;
        self.snow_covered = false;
        self.fill_terrain_from_noise(blocks, 0, 0, 5);
        self.snow_covered = snow_covered;
    }

    pub(crate) fn replace_surface_blocks_a123(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        blocks: &mut [u8],
    ) {
        self.noise_gen4.generate_noise_octaves_into(
            chunk_x as f64 * 16.0,
            chunk_z as f64 * 16.0,
            0.0,
            16,
            16,
            1,
            1.0 / 32.0,
            1.0 / 32.0,
            1.0,
            &mut self.noise_buffers.sand,
        );
        self.noise_gen4.generate_noise_octaves_into_single_layer(
            chunk_z as f64 * 16.0,
            109.0134,
            chunk_x as f64 * 16.0,
            16,
            16,
            1.0 / 32.0,
            1.0 / 32.0,
            &mut self.noise_buffers.gravel,
        );
        self.noise_gen5.generate_noise_octaves_into(
            chunk_x as f64 * 16.0,
            chunk_z as f64 * 16.0,
            0.0,
            16,
            16,
            1,
            1.0 / 16.0,
            1.0 / 16.0,
            1.0 / 16.0,
            &mut self.noise_buffers.stone,
        );

        for local_x in 0..CHUNK_SIZE {
            for local_z in 0..CHUNK_SIZE {
                // WorldChunkManager fills its array in x-major order. The
                // surface-noise buffers are historically z-major, so these
                // two indices are intentionally different.
                let noise_index = local_x + local_z * CHUNK_SIZE;
                let biome = self.a123_biomes[local_x * CHUNK_SIZE + local_z];
                let sand =
                    self.noise_buffers.sand[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let gravel =
                    self.noise_buffers.gravel[noise_index] + self.rand.next_double() * 0.2 > 3.0;
                let depth = (self.noise_buffers.stone[noise_index] / 3.0
                    + 3.0
                    + self.rand.next_double() * 0.25) as i32;
                let mut remaining = -1;
                let mut top_block = biome.top_block;
                let mut filler_block = biome.filler_block;

                for y in (0..WORLD_HEIGHT).rev() {
                    let index = block_index(local_x, y, local_z);
                    if y as i32 <= self.rand.next_int(5) {
                        blocks[index] = BLOCK_BEDROCK;
                        continue;
                    }
                    let block = blocks[index];
                    if block == BLOCK_AIR {
                        remaining = -1;
                    } else if block == BLOCK_STONE && remaining == -1 {
                        if depth <= 0 {
                            top_block = BLOCK_AIR;
                            filler_block = BLOCK_STONE;
                        } else if (60..=65).contains(&y) {
                            top_block = biome.top_block;
                            filler_block = biome.filler_block;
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

    fn initialize_noise_field_a123(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        temperature: &[f64],
        humidity: &[f64],
    ) {
        let x_size = 5;
        let y_size = 17;
        let z_size = 5;
        let mut noise6 = Vec::new();
        self.noise_gen6.generate_noise_octaves_into_single_layer(
            x as f64,
            10.0,
            z as f64,
            x_size,
            z_size,
            1.121,
            1.121,
            &mut noise6,
        );
        let mut noise7 = Vec::new();
        self.noise_gen7.generate_noise_octaves_into_single_layer(
            x as f64,
            10.0,
            z as f64,
            x_size,
            z_size,
            200.0,
            200.0,
            &mut noise7,
        );
        let mut noise3 = Vec::new();
        self.noise_gen3.generate_noise_octaves_into(
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412 / 80.0,
            684.412 / 160.0,
            684.412 / 80.0,
            &mut noise3,
        );
        let mut noise1 = Vec::new();
        self.noise_gen1.generate_noise_octaves_into(
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412,
            684.412,
            684.412,
            &mut noise1,
        );
        let mut noise2 = Vec::new();
        self.noise_gen2.generate_noise_octaves_into(
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412,
            684.412,
            684.412,
            &mut noise2,
        );

        self.noise_buffers
            .terrain
            .resize(x_size * z_size * y_size, 0.0);
        let mut noise_index = 0;
        let mut field_index = 0;
        for x_index in 0..x_size {
            for z_index in 0..z_size {
                let climate_x = x_index * (16 / x_size) + (16 / x_size) / 2;
                let climate_z = z_index * (16 / z_size) + (16 / z_size) / 2;
                let temperature_value = temperature[climate_x * 16 + climate_z];
                let humidity_value = humidity[climate_x * 16 + climate_z] * temperature_value;
                let mut scale = 1.0 - humidity_value;
                scale *= scale;
                scale *= scale;
                scale = 1.0 - scale;
                let mut density_bias = (noise6[noise_index] + 256.0) / 512.0;
                density_bias *= scale;
                if density_bias > 1.0 {
                    density_bias = 1.0;
                }

                let mut density_variation = noise7[noise_index] / 8000.0;
                if density_variation < 0.0 {
                    density_variation = -density_variation * 0.3;
                }
                density_variation = density_variation * 3.0 - 2.0;
                if density_variation < 0.0 {
                    density_variation /= 2.0;
                    if density_variation < -1.0 {
                        density_variation = -1.0;
                    }
                    density_variation /= 1.4;
                    density_variation /= 2.0;
                    density_bias = 0.0;
                } else {
                    if density_variation > 1.0 {
                        density_variation = 1.0;
                    }
                    density_variation /= 8.0;
                }
                if density_bias < 0.0 {
                    density_bias = 0.0;
                }
                density_bias += 0.5;
                density_variation = density_variation * y_size as f64 / 16.0;
                let density_center = y_size as f64 / 2.0 + density_variation * 4.0;
                noise_index += 1;

                for y_index in 0..y_size {
                    let mut vertical = (y_index as f64 - density_center) * 12.0 / density_bias;
                    if vertical < 0.0 {
                        vertical *= 4.0;
                    }
                    let first = noise1[field_index] / 512.0;
                    let second = noise2[field_index] / 512.0;
                    let selector = (noise3[field_index] / 10.0 + 1.0) / 2.0;
                    let mut density = if selector < 0.0 {
                        first
                    } else if selector > 1.0 {
                        second
                    } else {
                        first + (second - first) * selector
                    };
                    density -= vertical;
                    if y_index > y_size - 4 {
                        let fade = (y_index - (y_size - 4)) as f64 / 3.0;
                        density = density * (1.0 - fade) + -10.0 * fade;
                    }
                    self.noise_buffers.terrain[field_index] = density;
                    field_index += 1;
                }
            }
        }
    }

    pub(crate) fn generate_a123_surface_view(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        sample_step: u32,
    ) -> SurfaceView {
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
        let sample_step = sample_step.clamp(1, 16) as usize;
        let width_blocks = width_chunks as usize * CHUNK_SIZE;
        let depth_blocks = depth_chunks as usize * CHUNK_SIZE;
        let sample_width = width_blocks.div_ceil(sample_step);
        let sample_depth = depth_blocks.div_ceil(sample_step);
        let mut cells = Vec::with_capacity(sample_width * sample_depth);
        let region = self.generate_a123_surface_region_cells(
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
        );
        for world_z in (0..depth_blocks).step_by(sample_step) {
            for world_x in (0..width_blocks).step_by(sample_step) {
                let chunk_cell_index = (world_z / CHUNK_SIZE * width_chunks as usize
                    + world_x / CHUNK_SIZE)
                    * CHUNK_SIZE
                    * CHUNK_SIZE
                    + (world_z % CHUNK_SIZE) * CHUNK_SIZE
                    + world_x % CHUNK_SIZE;
                let mut cell = region[chunk_cell_index];
                cell.world_x = min_chunk_x * CHUNK_SIZE as i32 + world_x as i32;
                cell.world_z = min_chunk_z * CHUNK_SIZE as i32 + world_z as i32;
                cells.push(cell);
            }
        }
        SurfaceView {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            sample_step: sample_step as u32,
            cells,
        }
    }
}
