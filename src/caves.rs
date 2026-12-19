//! a1.0.4 cave carving.

use crate::constants::*;
use crate::features::block_index;
use crate::generator::A104TerrainGenerator;
use crate::noise::{cos_table, floor_double, sin_table, JavaRandom};

impl A104TerrainGenerator {
    pub(crate) fn carve_caves(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        const RANGE: i32 = 8;

        self.rand.set_seed(self.world_seed);
        let odd_x = self.rand.next_long() / 2 * 2 + 1;
        let odd_z = self.rand.next_long() / 2 * 2 + 1;

        for neighbor_x in (chunk_x - RANGE)..=(chunk_x + RANGE) {
            for neighbor_z in (chunk_z - RANGE)..=(chunk_z + RANGE) {
                self.rand.set_seed(
                    (neighbor_x as i64)
                        .wrapping_mul(odd_x)
                        .wrapping_add((neighbor_z as i64).wrapping_mul(odd_z))
                        ^ self.world_seed,
                );
                let first_bound = self.rand.next_int(40) + 1;
                let second_bound = self.rand.next_int(first_bound) + 1;
                let mut cave_count = self.rand.next_int(second_bound);
                if self.rand.next_int(15) != 0 {
                    cave_count = 0;
                }

                for _ in 0..cave_count {
                    let start_x = (neighbor_x * 16 + self.rand.next_int(16)) as f64;
                    let height_bound = self.rand.next_int(120) + 8;
                    let start_y = self.rand.next_int(height_bound) as f64;
                    let start_z = (neighbor_z * 16 + self.rand.next_int(16)) as f64;
                    let mut branches = 1;
                    if self.rand.next_int(4) == 0 {
                        let width = 1.0f32 + self.rand.next_float() * 6.0;
                        self.carve_tunnel(
                            chunk_x,
                            chunk_z,
                            blocks,
                            start_x,
                            start_y,
                            start_z,
                            width as f64,
                            0.0,
                            0.0,
                            -1,
                            -1,
                            0.5,
                        );
                        branches += self.rand.next_int(4);
                    }

                    for _ in 0..branches {
                        let yaw = self.rand.next_float() * std::f32::consts::PI * 2.0;
                        let pitch = (self.rand.next_float() - 0.5) * 2.0 / 8.0;
                        let width = self.rand.next_float() * 2.0 + self.rand.next_float();
                        self.carve_tunnel(
                            chunk_x,
                            chunk_z,
                            blocks,
                            start_x,
                            start_y,
                            start_z,
                            width as f64,
                            yaw,
                            pitch,
                            0,
                            0,
                            1.0,
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn carve_tunnel(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        blocks: &mut [u8],
        mut x: f64,
        mut y: f64,
        mut z: f64,
        width: f64,
        mut yaw: f32,
        mut pitch: f32,
        mut start: i32,
        end: i32,
        scale: f64,
    ) {
        let center_x = chunk_x as f64 * 16.0 + 8.0;
        let center_z = chunk_z as f64 * 16.0 + 8.0;
        let mut yaw_delta = 0.0f32;
        let mut pitch_delta = 0.0f32;
        let tunnel_seed = self.rand.next_long();
        let mut random = JavaRandom::new(tunnel_seed);

        let mut length = end;
        if length <= 0 {
            length = 112 - random.next_int(28);
        }

        let mut is_room = false;
        if start == -1 {
            start = length / 2;
            is_room = true;
        }

        let split_point = random.next_int(length / 2) + length / 4;
        let mut step = start;
        let branch = random.next_int(6) == 0;

        while step < length {
            let radius = 1.5
                + (sin_table(step as f32 * std::f32::consts::PI / length as f32) * width as f32)
                    as f64;
            let vertical_radius = radius * scale;
            let yaw_cos = cos_table(pitch);
            let yaw_sin = sin_table(pitch);
            x += (cos_table(yaw) * yaw_cos) as f64;
            y += yaw_sin as f64;
            z += (sin_table(yaw) * yaw_cos) as f64;
            if branch {
                pitch *= 0.92;
            } else {
                pitch *= 0.7;
            }
            pitch += pitch_delta * 0.1;
            yaw += yaw_delta * 0.1;
            pitch_delta *= 0.9;
            yaw_delta *= 12.0 / 16.0;
            pitch_delta += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
            yaw_delta += (random.next_float() - random.next_float()) * random.next_float() * 4.0;

            if !is_room && step == split_point && width > 1.0 {
                let left_width = random.next_float() * 0.5 + 0.5;
                self.carve_tunnel(
                    chunk_x,
                    chunk_z,
                    blocks,
                    x,
                    y,
                    z,
                    left_width as f64,
                    yaw - std::f32::consts::PI / 2.0,
                    pitch / 3.0,
                    step,
                    length,
                    1.0,
                );
                let right_width = random.next_float() * 0.5 + 0.5;
                self.carve_tunnel(
                    chunk_x,
                    chunk_z,
                    blocks,
                    x,
                    y,
                    z,
                    right_width as f64,
                    yaw + std::f32::consts::PI / 2.0,
                    pitch / 3.0,
                    step,
                    length,
                    1.0,
                );
                return;
            }

            if is_room || random.next_int(4) != 0 {
                let delta_x = x - center_x;
                let delta_z = z - center_z;
                let remaining = (length - step) as f64;
                let distance_limit = (width as f32 + 2.0 + 16.0) as f64;
                if delta_x * delta_x + delta_z * delta_z - remaining * remaining
                    > distance_limit * distance_limit
                {
                    return;
                }

                if x >= center_x - 16.0 - radius * 2.0
                    && z >= center_z - 16.0 - radius * 2.0
                    && x <= center_x + 16.0 + radius * 2.0
                    && z <= center_z + 16.0 + radius * 2.0
                {
                    let mut min_x = floor_double(x - radius) - chunk_x * 16 - 1;
                    let mut max_x = floor_double(x + radius) - chunk_x * 16 + 1;
                    let mut min_y = floor_double(y - vertical_radius) - 1;
                    let mut max_y = floor_double(y + vertical_radius) + 1;
                    let mut min_z = floor_double(z - radius) - chunk_z * 16 - 1;
                    let mut max_z = floor_double(z + radius) - chunk_z * 16 + 1;
                    min_x = min_x.max(0);
                    max_x = max_x.min(16);
                    min_y = min_y.max(1);
                    max_y = max_y.min(120);
                    min_z = min_z.max(0);
                    max_z = max_z.min(16);

                    let mut intersects_water = false;
                    for local_x in min_x..max_x {
                        if intersects_water {
                            break;
                        }
                        for local_z in min_z..max_z {
                            if intersects_water {
                                break;
                            }
                            let mut local_y = max_y + 1;
                            while local_y >= min_y - 1 {
                                if (0..128).contains(&local_y) {
                                    let block = blocks[block_index(
                                        local_x as usize,
                                        local_y as usize,
                                        local_z as usize,
                                    )];
                                    if block == BLOCK_WATER_MOVING || block == BLOCK_WATER_STILL {
                                        intersects_water = true;
                                    }
                                    if local_y != min_y - 1
                                        && local_x != min_x
                                        && local_x != max_x - 1
                                        && local_z != min_z
                                        && local_z != max_z - 1
                                    {
                                        local_y = min_y;
                                    }
                                }
                                local_y -= 1;
                            }
                        }
                    }

                    if !intersects_water {
                        for local_x in min_x..max_x {
                            let normalized_x =
                                (local_x as f64 + chunk_x as f64 * 16.0 + 0.5 - x) / radius;
                            for local_z in min_z..max_z {
                                let normalized_z =
                                    (local_z as f64 + chunk_z as f64 * 16.0 + 0.5 - z) / radius;
                                let mut index =
                                    block_index(local_x as usize, max_y as usize, local_z as usize);
                                let mut exposed_grass = false;
                                for local_y in (min_y..max_y).rev() {
                                    let normalized_y = (local_y as f64 + 0.5 - y) / vertical_radius;
                                    if normalized_y > -0.7
                                        && normalized_x * normalized_x
                                            + normalized_y * normalized_y
                                            + normalized_z * normalized_z
                                            < 1.0
                                    {
                                        let block = blocks[index];
                                        if block == BLOCK_GRASS {
                                            exposed_grass = true;
                                        }
                                        if block == BLOCK_STONE
                                            || block == BLOCK_DIRT
                                            || block == BLOCK_GRASS
                                        {
                                            if local_y < 10 {
                                                blocks[index] = if self.version
                                                    == crate::types::MinecraftVersion::A123
                                                {
                                                    // In alpha 1.2 the historical names are
                                                    // reversed: lavaStill has block id 10.
                                                    BLOCK_LAVA_MOVING
                                                } else {
                                                    BLOCK_LAVA_MOVING
                                                };
                                            } else {
                                                blocks[index] = BLOCK_AIR;
                                                if exposed_grass && blocks[index - 1] == BLOCK_DIRT
                                                {
                                                    blocks[index - 1] = BLOCK_GRASS;
                                                }
                                            }
                                        }
                                    }
                                    index -= 1;
                                }
                            }
                        }
                    }

                    if is_room {
                        break;
                    }
                }
            }
            step += 1;
        }
    }
}
