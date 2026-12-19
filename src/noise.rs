//! Java-compatible random, trigonometry, and Perlin/octave noise primitives.

use std::sync::OnceLock;

#[derive(Clone)]
pub(crate) struct NoiseGeneratorOctaves {
    generators: Vec<NoiseGeneratorPerlin>,
}

#[derive(Clone, Default)]
pub(crate) struct NoiseBuffers {
    pub(crate) noise1: Vec<f64>,
    pub(crate) noise2: Vec<f64>,
    pub(crate) noise3: Vec<f64>,
    pub(crate) noise6: Vec<f64>,
    pub(crate) noise7: Vec<f64>,
    pub(crate) sand: Vec<f64>,
    pub(crate) gravel: Vec<f64>,
    pub(crate) stone: Vec<f64>,
    pub(crate) terrain: Vec<f64>,
}

impl NoiseGeneratorOctaves {
    pub(crate) fn new(rand: &mut JavaRandom, octaves: usize) -> Self {
        let mut generators = Vec::with_capacity(octaves);
        for _ in 0..octaves {
            generators.push(NoiseGeneratorPerlin::new(rand));
        }
        Self { generators }
    }

    pub(crate) fn generate_noise_octaves_into(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        result: &mut Vec<f64>,
    ) {
        self.generate_noise_octaves_into_spaced(
            x, y, z, x_size, y_size, z_size, x_scale, y_scale, z_scale, 1, 1, result,
        );
    }

    pub(crate) fn generate_noise_octaves_into_spaced(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        x_step: usize,
        z_step: usize,
        result: &mut Vec<f64>,
    ) {
        result.resize(x_size * y_size * z_size, 0.0);
        result.fill(0.0);
        let mut amplitude = 1.0;
        for generator in &self.generators {
            generator.populate_noise_array(
                result,
                x,
                y,
                z,
                x_size,
                y_size,
                z_size,
                x_scale * amplitude,
                y_scale * amplitude,
                z_scale * amplitude,
                amplitude,
                x_step,
                z_step,
            );
            amplitude /= 2.0;
        }
    }

    pub(crate) fn generate_noise_octaves_into_spaced_with_y_step(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        x_step: usize,
        y_step: usize,
        z_step: usize,
        result: &mut Vec<f64>,
    ) {
        result.resize(x_size * y_size * z_size, 0.0);
        result.fill(0.0);
        let mut amplitude = 1.0;
        for generator in &self.generators {
            generator.populate_noise_array_with_y_step(
                result,
                x,
                y,
                z,
                x_size,
                y_size,
                z_size,
                x_scale * amplitude,
                y_scale * amplitude,
                z_scale * amplitude,
                amplitude,
                x_step,
                y_step,
                z_step,
            );
            amplitude /= 2.0;
        }
    }

    pub(crate) fn generate_noise_2d(&self, x: f64, z: f64) -> f64 {
        let mut result = 0.0;
        let mut amplitude = 1.0;
        for generator in &self.generators {
            result += generator.generate_noise_2d(x * amplitude, z * amplitude) / amplitude;
            amplitude /= 2.0;
        }
        result
    }

    /// Sample a horizontal 2-D field at y=0. This is the coordinate order
    /// used by the alpha terrain generator's 2-D noise calls.
    pub(crate) fn generate_noise_horizontal_2d(&self, x: f64, z: f64) -> f64 {
        let mut result = 0.0;
        let mut amplitude = 1.0;
        for generator in &self.generators {
            result += generator.generate_noise(x * amplitude, 0.0, z * amplitude)
                / amplitude;
            amplitude /= 2.0;
        }
        result
    }
}

#[derive(Clone)]
pub(crate) struct NoiseGeneratorPerlin {
    permutations: [i32; 512],
    x_coord: f64,
    y_coord: f64,
    z_coord: f64,
}

impl NoiseGeneratorPerlin {
    pub(crate) fn new(rand: &mut JavaRandom) -> Self {
        let mut permutations = [0; 512];
        for (index, value) in permutations.iter_mut().take(256).enumerate() {
            *value = index as i32;
        }
        let x_coord = rand.next_double() * 256.0;
        let y_coord = rand.next_double() * 256.0;
        let z_coord = rand.next_double() * 256.0;
        for index in 0..256 {
            let swap_index = index + rand.next_int(256 - index as i32) as usize;
            permutations.swap(index, swap_index);
            permutations[index + 256] = permutations[index];
        }
        Self {
            permutations,
            x_coord,
            y_coord,
            z_coord,
        }
    }

    fn populate_noise_array(
        &self,
        result: &mut [f64],
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        amplitude: f64,
        x_step: usize,
        z_step: usize,
    ) {
        self.populate_noise_array_with_y_step(
            result, x, y, z, x_size, y_size, z_size, x_scale, y_scale, z_scale, amplitude,
            x_step, 1, z_step,
        );
    }

    fn populate_noise_array_with_y_step(
        &self,
        result: &mut [f64],
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        amplitude: f64,
        x_step: usize,
        y_step: usize,
        z_step: usize,
    ) {
        let inverse_amplitude = 1.0 / amplitude;
        let mut index = 0;
        let mut previous_y = -1;
        let mut x0 = 0.0;
        let mut x1 = 0.0;
        let mut x2 = 0.0;
        let mut x3 = 0.0;

        for x_index in 0..x_size {
            let x_coord = (x + x_index as f64 * x_step as f64) * x_scale + self.x_coord;
            let x_floor = x_coord.floor() as i32;
            let x_hash = x_floor & 255;
            let x_fraction = x_coord - x_floor as f64;
            let x_fade = fade(x_fraction);

            for z_index in 0..z_size {
                let z_coord = (z + z_index as f64 * z_step as f64) * z_scale + self.z_coord;
                let z_floor = z_coord.floor() as i32;
                let z_hash = z_floor & 255;
                let z_fraction = z_coord - z_floor as f64;
                let z_fade = fade(z_fraction);

                for y_index in 0..y_size {
                    let y_coord = (y + y_index as f64 * y_step as f64) * y_scale + self.y_coord;
                    let y_floor = y_coord.floor() as i32;
                    let y_hash = y_floor & 255;
                    let y_fraction = y_coord - y_floor as f64;
                    let y_fade = fade(y_fraction);

                    if y_index == 0 || y_hash != previous_y {
                        previous_y = y_hash;
                        let a = self.permutations[x_hash as usize] + y_hash;
                        let b = self.permutations[a as usize] + z_hash;
                        let c = self.permutations[a as usize + 1] + z_hash;
                        let d = self.permutations[(x_hash + 1) as usize] + y_hash;
                        let e = self.permutations[d as usize] + z_hash;
                        let f = self.permutations[d as usize + 1] + z_hash;
                        x0 = lerp(
                            x_fade,
                            grad(
                                self.permutations[b as usize],
                                x_fraction,
                                y_fraction,
                                z_fraction,
                            ),
                            grad(
                                self.permutations[e as usize],
                                x_fraction - 1.0,
                                y_fraction,
                                z_fraction,
                            ),
                        );
                        x1 = lerp(
                            x_fade,
                            grad(
                                self.permutations[c as usize],
                                x_fraction,
                                y_fraction - 1.0,
                                z_fraction,
                            ),
                            grad(
                                self.permutations[f as usize],
                                x_fraction - 1.0,
                                y_fraction - 1.0,
                                z_fraction,
                            ),
                        );
                        x2 = lerp(
                            x_fade,
                            grad(
                                self.permutations[b as usize + 1],
                                x_fraction,
                                y_fraction,
                                z_fraction - 1.0,
                            ),
                            grad(
                                self.permutations[e as usize + 1],
                                x_fraction - 1.0,
                                y_fraction,
                                z_fraction - 1.0,
                            ),
                        );
                        x3 = lerp(
                            x_fade,
                            grad(
                                self.permutations[c as usize + 1],
                                x_fraction,
                                y_fraction - 1.0,
                                z_fraction - 1.0,
                            ),
                            grad(
                                self.permutations[f as usize + 1],
                                x_fraction - 1.0,
                                y_fraction - 1.0,
                                z_fraction - 1.0,
                            ),
                        );
                    }

                    let y0 = lerp(y_fade, x0, x1);
                    let y1 = lerp(y_fade, x2, x3);
                    result[index] += lerp(z_fade, y0, y1) * inverse_amplitude;
                    index += 1;
                }
            }
        }
    }

    pub(crate) fn generate_noise_2d(&self, x: f64, z: f64) -> f64 {
        self.generate_noise(x, z, 0.0)
    }

    fn generate_noise(&self, x: f64, y: f64, z: f64) -> f64 {
        let x_coord = x + self.x_coord;
        let y_coord = y + self.y_coord;
        let z_coord = z + self.z_coord;
        let x_floor = x_coord.floor() as i32;
        let y_floor = y_coord.floor() as i32;
        let z_floor = z_coord.floor() as i32;
        let x_hash = x_floor & 255;
        let y_hash = y_floor & 255;
        let z_hash = z_floor & 255;
        let x_fraction = x_coord - x_floor as f64;
        let y_fraction = y_coord - y_floor as f64;
        let z_fraction = z_coord - z_floor as f64;
        let x_fade = fade(x_fraction);
        let y_fade = fade(y_fraction);
        let z_fade = fade(z_fraction);
        let a = self.permutations[x_hash as usize] + y_hash;
        let b = self.permutations[a as usize] + z_hash;
        let c = self.permutations[a as usize + 1] + z_hash;
        let d = self.permutations[(x_hash + 1) as usize] + y_hash;
        let e = self.permutations[d as usize] + z_hash;
        let f = self.permutations[d as usize + 1] + z_hash;
        let lower = lerp(
            x_fade,
            grad(
                self.permutations[b as usize],
                x_fraction,
                y_fraction,
                z_fraction,
            ),
            grad(
                self.permutations[e as usize],
                x_fraction - 1.0,
                y_fraction,
                z_fraction,
            ),
        );
        let upper = lerp(
            x_fade,
            grad(
                self.permutations[c as usize],
                x_fraction,
                y_fraction - 1.0,
                z_fraction,
            ),
            grad(
                self.permutations[f as usize],
                x_fraction - 1.0,
                y_fraction - 1.0,
                z_fraction,
            ),
        );
        let lower_back = lerp(
            x_fade,
            grad(
                self.permutations[b as usize + 1],
                x_fraction,
                y_fraction,
                z_fraction - 1.0,
            ),
            grad(
                self.permutations[e as usize + 1],
                x_fraction - 1.0,
                y_fraction,
                z_fraction - 1.0,
            ),
        );
        let upper_back = lerp(
            x_fade,
            grad(
                self.permutations[c as usize + 1],
                x_fraction,
                y_fraction - 1.0,
                z_fraction - 1.0,
            ),
            grad(
                self.permutations[f as usize + 1],
                x_fraction - 1.0,
                y_fraction - 1.0,
                z_fraction - 1.0,
            ),
        );
        lerp(
            z_fade,
            lerp(y_fade, lower, upper),
            lerp(y_fade, lower_back, upper_back),
        )
    }
}

fn fade(value: f64) -> f64 {
    value * value * value * (value * (value * 6.0 - 15.0) + 10.0)
}

fn lerp(amount: f64, start: f64, end: f64) -> f64 {
    start + amount * (end - start)
}

fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
    let value = hash & 15;
    let first = if value < 8 { x } else { y };
    let second = if value < 4 {
        y
    } else if value != 12 && value != 14 {
        z
    } else {
        x
    };
    (if value & 1 == 0 { first } else { -first }) + if value & 2 == 0 { second } else { -second }
}

pub(crate) fn floor_double(value: f64) -> i32 {
    let truncated = value as i32;
    if value < truncated as f64 {
        truncated - 1
    } else {
        truncated
    }
}

pub(crate) fn sin_table(value: f32) -> f32 {
    trig_table_index(value, 0.0)
}

pub(crate) fn cos_table(value: f32) -> f32 {
    trig_table_index(value, 16_384.0)
}

pub(crate) fn trig_table_index(value: f32, offset: f32) -> f32 {
    static SIN_TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    let table = SIN_TABLE.get_or_init(|| {
        (0..65_536)
            .map(|index| (index as f64 * std::f64::consts::PI * 2.0 / 65_536.0).sin() as f32)
            .collect()
    });
    let index = (value * 10_430.378f32 + offset) as i32 & 0xffff;
    table[index as usize]
}

#[derive(Clone)]
pub(crate) struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    pub(crate) fn new(seed: i64) -> Self {
        let mut random = Self { seed: 0 };
        random.set_seed(seed);
        random
    }

    pub(crate) fn set_seed(&mut self, seed: i64) {
        self.seed = ((seed as u64) ^ 0x5DEECE66D) & ((1u64 << 48) - 1);
    }

    pub(crate) fn next(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(0x5DEECE66D).wrapping_add(0xB)) & ((1u64 << 48) - 1);
        (self.seed >> (48 - bits)) as i32
    }

    pub(crate) fn next_int(&mut self, bound: i32) -> i32 {
        assert!(bound > 0);
        if bound & (bound - 1) == 0 {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits - value + (bound - 1) >= 0 {
                return value;
            }
        }
    }

    pub(crate) fn next_double(&mut self) -> f64 {
        let high = self.next(26) as u64;
        let low = self.next(27) as u64;
        ((high << 27) + low) as f64 / (1u64 << 53) as f64
    }

    pub(crate) fn next_float(&mut self) -> f32 {
        self.next(24) as f32 / (1u32 << 24) as f32
    }

    pub(crate) fn next_long(&mut self) -> i64 {
        ((self.next(32) as i64) << 32).wrapping_add(self.next(32) as i64)
    }
}
