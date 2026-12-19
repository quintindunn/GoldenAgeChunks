//! a1.0.4 terrain density, surface replacement, and noise-field generation.

use crate::constants::*;
use crate::features::block_index;
use crate::generator::A104TerrainGenerator;

impl A104TerrainGenerator {
    pub(crate) fn generate_terrain(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        let x_size = 5;
        let y_size = 17;
        let z_size = 5;
        self.initialize_noise_field(chunk_x * 4, 0, chunk_z * 4, x_size, y_size, z_size);
        self.fill_terrain_from_noise(blocks, 0, 0, z_size);
    }

    pub(crate) fn generate_terrain_chunks_batched(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> Vec<(i32, i32, Vec<u8>)> {
        let field_x_size = width_chunks as usize * 4 + 1;
        let field_z_size = depth_chunks as usize * 4 + 1;
        self.initialize_noise_field(
            min_chunk_x * 4,
            0,
            min_chunk_z * 4,
            field_x_size,
            17,
            field_z_size,
        );

        let mut chunks = Vec::with_capacity(width_chunks as usize * depth_chunks as usize);
        for chunk_x in min_chunk_x..(min_chunk_x + width_chunks as i32) {
            for chunk_z in min_chunk_z..(min_chunk_z + depth_chunks as i32) {
                let mut blocks = vec![BLOCK_AIR; BLOCKS_PER_CHUNK];
                self.fill_terrain_from_noise(
                    &mut blocks,
                    ((chunk_x - min_chunk_x) * 4) as usize,
                    ((chunk_z - min_chunk_z) * 4) as usize,
                    field_z_size,
                );
                chunks.push((chunk_x, chunk_z, blocks));
            }
        }
        chunks
    }

    fn fill_terrain_from_noise(
        &self,
        blocks: &mut [u8],
        field_x_offset: usize,
        field_z_offset: usize,
        field_z_size: usize,
    ) {
        let y_size = 17;
        let noise = &self.noise_buffers.terrain;

        for x_segment in 0..4 {
            for z_segment in 0..4 {
                for y_segment in 0..16 {
                    let index = |x: usize, z: usize, y: usize| (x * field_z_size + z) * y_size + y;
                    let x0 = field_x_offset + x_segment;
                    let x1 = x0 + 1;
                    let z0 = field_z_offset + z_segment;
                    let z1 = z0 + 1;
                    let mut n000 = noise[index(x0, z0, y_segment)];
                    let mut n001 = noise[index(x0, z1, y_segment)];
                    let mut n100 = noise[index(x1, z0, y_segment)];
                    let mut n101 = noise[index(x1, z1, y_segment)];
                    let n000_delta = (noise[index(x0, z0, y_segment + 1)] - n000) * 0.125;
                    let n001_delta = (noise[index(x0, z1, y_segment + 1)] - n001) * 0.125;
                    let n100_delta = (noise[index(x1, z0, y_segment + 1)] - n100) * 0.125;
                    let n101_delta = (noise[index(x1, z1, y_segment + 1)] - n101) * 0.125;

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

    pub(crate) fn replace_surface_blocks(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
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
        self.noise_gen4.generate_noise_octaves_into(
            chunk_z as f64 * 16.0,
            109.0134,
            chunk_x as f64 * 16.0,
            16,
            1,
            16,
            1.0 / 32.0,
            1.0,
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

        for local_x in 0..16 {
            for local_z in 0..16 {
                let noise_index = local_x + local_z * 16;
                let sand =
                    self.noise_buffers.sand[noise_index] + self.rand.next_double() * 0.2 > 0.0;
                let gravel =
                    self.noise_buffers.gravel[noise_index] + self.rand.next_double() * 0.2 > 3.0;
                let depth = (self.noise_buffers.stone[noise_index] / 3.0
                    + 3.0
                    + self.rand.next_double() * 0.25) as i32;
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

    pub(crate) fn initialize_noise_field(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
    ) {
        self.noise_gen6.generate_noise_octaves_into(
            x as f64,
            y as f64,
            z as f64,
            x_size,
            1,
            z_size,
            1.0,
            0.0,
            1.0,
            &mut self.noise_buffers.noise6,
        );
        self.noise_gen7.generate_noise_octaves_into(
            x as f64,
            y as f64,
            z as f64,
            x_size,
            1,
            z_size,
            100.0,
            0.0,
            100.0,
            &mut self.noise_buffers.noise7,
        );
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
            &mut self.noise_buffers.noise3,
        );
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
            &mut self.noise_buffers.noise1,
        );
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
            &mut self.noise_buffers.noise2,
        );

        self.noise_buffers
            .terrain
            .resize(x_size * y_size * z_size, 0.0);
        let mut noise_index = 0;
        let mut field_index = 0;
        for _ in 0..x_size {
            for _ in 0..z_size {
                let mut scale = (self.noise_buffers.noise6[noise_index] + 256.0) / 512.0;
                if scale > 1.0 {
                    scale = 1.0;
                }

                let mut variation = self.noise_buffers.noise7[noise_index] / 8000.0;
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

                    let lower = self.noise_buffers.noise1[field_index] / 512.0;
                    let upper = self.noise_buffers.noise2[field_index] / 512.0;
                    let blend = (self.noise_buffers.noise3[field_index] / 10.0 + 1.0) / 2.0;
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
                    self.noise_buffers.terrain[field_index] = density;
                    field_index += 1;
                }
            }
        }
    }
}
