//! a1.0.4 terrain density, surface replacement, and noise-field generation.

use crate::constants::*;
use crate::features::block_index;
use crate::generator::A104TerrainGenerator;
use crate::types::{SurfaceCell, SurfaceRegion, SurfaceView};

impl A104TerrainGenerator {
    pub(crate) fn generate_terrain(&mut self, chunk_x: i32, chunk_z: i32, blocks: &mut [u8]) {
        if self.version.uses_a123_biomes() {
            self.generate_terrain_a123(chunk_x, chunk_z, blocks);
            return;
        }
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

    pub(crate) fn generate_terrain_surface_region(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> SurfaceRegion {
        if self.version.uses_a123_biomes() {
            return SurfaceRegion {
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                cells: self.generate_a123_surface_region_cells(
                    min_chunk_x,
                    min_chunk_z,
                    width_chunks,
                    depth_chunks,
                ),
            };
        }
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

        let width_blocks = width_chunks as usize * CHUNK_SIZE;
        let depth_blocks = depth_chunks as usize * CHUNK_SIZE;
        let mut cells = vec![
            SurfaceCell {
                world_x: 0,
                world_z: 0,
                height: 0,
                block_id: BLOCK_AIR,
            };
            width_blocks * depth_blocks
        ];
        let masks =
            self.generate_surface_masks(field_x_size, field_z_size, width_blocks, depth_blocks);

        for chunk_x in min_chunk_x..(min_chunk_x + width_chunks as i32) {
            for chunk_z in min_chunk_z..(min_chunk_z + depth_chunks as i32) {
                self.generate_surface_noise_fields(chunk_x, chunk_z);
                self.rand
                    .set_seed(crate::features::chunk_seed(chunk_x, chunk_z));
                let chunk_index = (chunk_z - min_chunk_z) as usize * width_chunks as usize
                    + (chunk_x - min_chunk_x) as usize;
                for local_x in 0..CHUNK_SIZE {
                    for local_z in 0..CHUNK_SIZE {
                        let region_x = (chunk_x - min_chunk_x) as usize * CHUNK_SIZE + local_x;
                        let region_z = (chunk_z - min_chunk_z) as usize * CHUNK_SIZE + local_z;
                        let mask = masks[region_z * width_blocks + region_x];
                        let cell =
                            self.surface_cell_from_column(chunk_x, chunk_z, local_x, local_z, mask);
                        cells[chunk_index * CHUNK_SIZE * CHUNK_SIZE
                            + local_z * CHUNK_SIZE
                            + local_x] = cell;
                    }
                }
            }
        }

        SurfaceRegion {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            cells,
        }
    }

    pub(crate) fn generate_terrain_surface_view(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        sample_step: u32,
    ) -> SurfaceView {
        if self.version.uses_a123_biomes() {
            return self.generate_a123_surface_view(
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                sample_step,
            );
        }
        let width_chunks = width_chunks.clamp(1, 512);
        let depth_chunks = depth_chunks.clamp(1, 512);
        let sample_step = sample_step.clamp(1, 16);
        let field_spacing = (sample_step / 4).max(1) as usize;
        let width_blocks = width_chunks as usize * CHUNK_SIZE;
        let depth_blocks = depth_chunks as usize * CHUNK_SIZE;
        let field_x_size = width_blocks.div_ceil(4 * field_spacing) + 1;
        let field_z_size = depth_blocks.div_ceil(4 * field_spacing) + 1;
        self.initialize_noise_field_spaced(
            min_chunk_x * 4,
            0,
            min_chunk_z * 4,
            field_x_size,
            17,
            field_z_size,
            field_spacing,
            field_spacing,
        );

        let sample_width = width_blocks.div_ceil(sample_step as usize);
        let sample_depth = depth_blocks.div_ceil(sample_step as usize);
        if sample_step == 16 {
            return self.generate_terrain_surface_view_lod16(
                min_chunk_x,
                min_chunk_z,
                width_chunks,
                depth_chunks,
                sample_width,
                field_x_size,
                field_z_size,
                field_spacing,
            );
        }

        let mut cells = vec![
            SurfaceCell {
                world_x: 0,
                world_z: 0,
                height: 0,
                block_id: BLOCK_AIR,
            };
            sample_width * sample_depth
        ];

        // Surface replacement consumes a random stream for every column. We
        // still advance that stream for skipped columns, but only calculate
        // and retain the sampled columns. The read-only terrain field is
        // cloned into workers so this remains exact at sample_step=1 while
        // using all available cores for the web-view path.
        let coordinates = (min_chunk_x..(min_chunk_x + width_chunks as i32))
            .flat_map(|chunk_x| {
                (min_chunk_z..(min_chunk_z + depth_chunks as i32))
                    .map(move |chunk_z| (chunk_x, chunk_z))
            })
            .collect::<Vec<_>>();
        let worker_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1)
            .min(coordinates.len());
        if worker_count == 1 {
            let mut worker = self.clone_for_surface_worker();
            for (chunk_x, chunk_z) in coordinates {
                for (index, cell) in worker.generate_surface_view_chunk(
                    min_chunk_x,
                    min_chunk_z,
                    chunk_x,
                    chunk_z,
                    sample_step,
                    sample_width,
                    field_x_size,
                    field_z_size,
                    field_spacing,
                ) {
                    cells[index] = cell;
                }
            }
        } else {
            let mut worker_coordinates = (0..worker_count)
                .map(|_| Vec::new())
                .collect::<Vec<Vec<(i32, i32)>>>();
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
                        for (chunk_x, chunk_z) in coordinates {
                            for result in worker.generate_surface_view_chunk(
                                min_chunk_x,
                                min_chunk_z,
                                chunk_x,
                                chunk_z,
                                sample_step,
                                sample_width,
                                field_x_size,
                                field_z_size,
                                field_spacing,
                            ) {
                                sender.send(result).expect("surface receiver exists");
                            }
                        }
                    });
                }
                drop(sender);
                for (index, cell) in receiver {
                    cells[index] = cell;
                }
            });
        }

        SurfaceView {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            sample_step,
            cells,
        }
    }

    fn generate_terrain_surface_view_lod16(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
        sample_width: usize,
        field_x_size: usize,
        field_z_size: usize,
        field_spacing: usize,
    ) -> SurfaceView {
        let (sand, gravel, stone) =
            self.generate_surface_noise_grid(min_chunk_x, min_chunk_z, width_chunks, depth_chunks);
        let mut cells = vec![
            SurfaceCell {
                world_x: 0,
                world_z: 0,
                height: 0,
                block_id: BLOCK_AIR,
            };
            sample_width * sample_width
        ];

        let coordinates = (0..width_chunks as i32)
            .flat_map(|local_chunk_x| {
                (0..depth_chunks as i32).map(move |local_chunk_z| (local_chunk_x, local_chunk_z))
            })
            .collect::<Vec<_>>();
        let worker_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1)
            .min(coordinates.len());
        if worker_count == 1 {
            for (local_chunk_x, local_chunk_z) in coordinates {
                let (index, cell) = self.generate_surface_view_lod16_chunk(
                    min_chunk_x,
                    min_chunk_z,
                    local_chunk_x,
                    local_chunk_z,
                    sample_width,
                    field_x_size,
                    field_z_size,
                    field_spacing,
                    &sand,
                    &gravel,
                    &stone,
                );
                cells[index] = cell;
            }
        } else {
            let mut worker_coordinates = (0..worker_count)
                .map(|_| Vec::new())
                .collect::<Vec<Vec<(i32, i32)>>>();
            for (index, coordinate) in coordinates.into_iter().enumerate() {
                worker_coordinates[index % worker_count].push(coordinate);
            }
            let (sender, receiver) = std::sync::mpsc::channel();
            let worker_template = self.clone_for_surface_worker();
            std::thread::scope(|scope| {
                for coordinates in worker_coordinates {
                    let sender = sender.clone();
                    let mut worker = worker_template.clone();
                    let sand = sand.clone();
                    let gravel = gravel.clone();
                    let stone = stone.clone();
                    scope.spawn(move || {
                        for (local_chunk_x, local_chunk_z) in coordinates {
                            let result = worker.generate_surface_view_lod16_chunk(
                                min_chunk_x,
                                min_chunk_z,
                                local_chunk_x,
                                local_chunk_z,
                                sample_width,
                                field_x_size,
                                field_z_size,
                                field_spacing,
                                &sand,
                                &gravel,
                                &stone,
                            );
                            sender.send(result).expect("surface receiver exists");
                        }
                    });
                }
                drop(sender);
                for (index, cell) in receiver {
                    cells[index] = cell;
                }
            });
        }

        SurfaceView {
            min_chunk_x,
            min_chunk_z,
            width_chunks,
            depth_chunks,
            sample_step: 16,
            cells,
        }
    }

    fn generate_surface_view_lod16_chunk(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        local_chunk_x: i32,
        local_chunk_z: i32,
        sample_width: usize,
        field_x_size: usize,
        field_z_size: usize,
        field_spacing: usize,
        sand: &[f64],
        gravel: &[f64],
        stone: &[f64],
    ) -> (usize, SurfaceCell) {
        let chunk_x = min_chunk_x + local_chunk_x;
        let chunk_z = min_chunk_z + local_chunk_z;
        self.rand
            .set_seed(crate::features::chunk_seed(chunk_x, chunk_z));
        for local_x in 0..CHUNK_SIZE {
            for local_z in 0..CHUNK_SIZE {
                if local_x == 0 && local_z == 0 {
                    let world_x = local_chunk_x as usize * CHUNK_SIZE;
                    let world_z = local_chunk_z as usize * CHUNK_SIZE;
                    let mask = self.surface_mask_at_column(
                        field_x_size,
                        field_z_size,
                        field_spacing,
                        world_x,
                        world_z,
                    );
                    let noise_index =
                        local_chunk_z as usize * sample_width + local_chunk_x as usize;
                    return (
                        noise_index,
                        self.surface_cell_from_noise(
                            chunk_x,
                            chunk_z,
                            0,
                            0,
                            mask,
                            sand[noise_index],
                            gravel[noise_index],
                            stone[noise_index],
                        ),
                    );
                }
                self.skip_surface_column();
            }
        }
        unreachable!("a chunk always contains the sampled column")
    }

    fn generate_surface_noise_grid(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        width_chunks: u32,
        depth_chunks: u32,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let width = width_chunks as usize;
        let depth = depth_chunks as usize;
        let mut sand = Vec::new();
        self.noise_gen4
            .generate_noise_octaves_into_spaced_with_y_step(
                min_chunk_x as f64 * 16.0,
                min_chunk_z as f64 * 16.0,
                0.0,
                width,
                depth,
                1,
                1.0 / 32.0,
                1.0 / 32.0,
                1.0,
                16,
                16,
                1,
                &mut sand,
            );

        let mut gravel = Vec::new();
        self.noise_gen4
            .generate_noise_octaves_into_spaced_with_y_step(
                min_chunk_z as f64 * 16.0,
                109.0134,
                min_chunk_x as f64 * 16.0,
                depth,
                1,
                width,
                1.0 / 32.0,
                1.0,
                1.0 / 32.0,
                16,
                1,
                16,
                &mut gravel,
            );

        let mut stone = Vec::new();
        self.noise_gen5
            .generate_noise_octaves_into_spaced_with_y_step(
                min_chunk_x as f64 * 16.0,
                min_chunk_z as f64 * 16.0,
                0.0,
                width,
                depth,
                1,
                1.0 / 16.0,
                1.0 / 16.0,
                1.0 / 16.0,
                16,
                16,
                1,
                &mut stone,
            );

        (sand, gravel, stone)
    }

    fn generate_surface_view_chunk(
        &mut self,
        min_chunk_x: i32,
        min_chunk_z: i32,
        chunk_x: i32,
        chunk_z: i32,
        sample_step: u32,
        sample_width: usize,
        field_x_size: usize,
        field_z_size: usize,
        field_spacing: usize,
    ) -> Vec<(usize, SurfaceCell)> {
        if sample_step == 1 {
            self.generate_surface_noise_fields(chunk_x, chunk_z);
        }
        self.rand
            .set_seed(crate::features::chunk_seed(chunk_x, chunk_z));
        let mut cells = Vec::with_capacity(CHUNK_SIZE * CHUNK_SIZE);
        for local_x in 0..CHUNK_SIZE {
            for local_z in 0..CHUNK_SIZE {
                let world_x = (chunk_x - min_chunk_x) as usize * CHUNK_SIZE + local_x;
                let world_z = (chunk_z - min_chunk_z) as usize * CHUNK_SIZE + local_z;
                if world_x % sample_step as usize == 0 && world_z % sample_step as usize == 0 {
                    let mask = self.surface_mask_at_column(
                        field_x_size,
                        field_z_size,
                        field_spacing,
                        world_x,
                        world_z,
                    );
                    let cell = if sample_step == 1 {
                        self.surface_cell_from_column(chunk_x, chunk_z, local_x, local_z, mask)
                    } else {
                        let (sand, gravel, stone) = self
                            .generate_surface_noise_at_column(chunk_x, chunk_z, local_x, local_z);
                        self.surface_cell_from_noise(
                            chunk_x, chunk_z, local_x, local_z, mask, sand, gravel, stone,
                        )
                    };
                    cells.push((
                        (world_z / sample_step as usize) * sample_width
                            + world_x / sample_step as usize,
                        cell,
                    ));
                } else {
                    self.skip_surface_column();
                }
            }
        }
        cells
    }

    /// Generate only the three surface-noise values needed by one displayed
    /// column. The full surface replacement path still uses 16×16 fields, but
    /// a zoomed-out view must not pay for columns it will never return.
    fn generate_surface_noise_at_column(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        local_x: usize,
        local_z: usize,
    ) -> (f64, f64, f64) {
        let mut sand = Vec::new();
        self.noise_gen4.generate_noise_octaves_into(
            chunk_x as f64 * 16.0,
            chunk_z as f64 * 16.0,
            0.0,
            local_z + 1,
            local_x + 1,
            1,
            1.0 / 32.0,
            1.0 / 32.0,
            1.0,
            &mut sand,
        );

        let mut gravel = Vec::new();
        self.noise_gen4.generate_noise_octaves_into(
            chunk_z as f64 * 16.0,
            109.0134,
            chunk_x as f64 * 16.0,
            local_z + 1,
            1,
            local_x + 1,
            1.0 / 32.0,
            1.0,
            1.0 / 32.0,
            &mut gravel,
        );

        let mut stone = Vec::new();
        self.noise_gen5.generate_noise_octaves_into(
            chunk_x as f64 * 16.0,
            chunk_z as f64 * 16.0,
            0.0,
            local_z + 1,
            local_x + 1,
            1,
            1.0 / 16.0,
            1.0 / 16.0,
            1.0 / 16.0,
            &mut stone,
        );

        let target = local_z * (local_x + 1) + local_x;
        (sand[target], gravel[target], stone[target])
    }

    fn generate_surface_masks(
        &self,
        field_x_size: usize,
        field_z_size: usize,
        width_blocks: usize,
        depth_blocks: usize,
    ) -> Vec<u128> {
        let y_size = 17;
        let mut masks = vec![0u128; width_blocks * depth_blocks];
        let noise = &self.noise_buffers.terrain;
        let index = |x: usize, z: usize, y: usize| (x * field_z_size + z) * y_size + y;

        for x_segment in 0..field_x_size - 1 {
            for z_segment in 0..field_z_size - 1 {
                for y_segment in 0..16 {
                    let mut n000 = noise[index(x_segment, z_segment, y_segment)];
                    let mut n001 = noise[index(x_segment, z_segment + 1, y_segment)];
                    let mut n100 = noise[index(x_segment + 1, z_segment, y_segment)];
                    let mut n101 = noise[index(x_segment + 1, z_segment + 1, y_segment)];
                    let n000_delta =
                        (noise[index(x_segment, z_segment, y_segment + 1)] - n000) * 0.125;
                    let n001_delta =
                        (noise[index(x_segment, z_segment + 1, y_segment + 1)] - n001) * 0.125;
                    let n100_delta =
                        (noise[index(x_segment + 1, z_segment, y_segment + 1)] - n100) * 0.125;
                    let n101_delta =
                        (noise[index(x_segment + 1, z_segment + 1, y_segment + 1)] - n101) * 0.125;

                    for y_step in 0..8 {
                        let mut z00 = n000;
                        let mut z01 = n001;
                        let z00_delta = (n100 - n000) * 0.25;
                        let z01_delta = (n101 - n001) * 0.25;

                        for x_step in 0..4 {
                            let mut value = z00;
                            let value_delta = (z01 - z00) * 0.25;
                            for z_step in 0..4 {
                                if value > 0.0 {
                                    let local_x = x_segment * 4 + x_step;
                                    let local_z = z_segment * 4 + z_step;
                                    let column = local_z * width_blocks + local_x;
                                    masks[column] |= 1u128 << (y_segment * 8 + y_step);
                                }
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
        masks
    }

    fn surface_mask_at_column(
        &self,
        _field_x_size: usize,
        field_z_size: usize,
        field_spacing: usize,
        local_x: usize,
        local_z: usize,
    ) -> u128 {
        let y_size = 17;
        let noise = &self.noise_buffers.terrain;
        let index = |x: usize, z: usize, y: usize| (x * field_z_size + z) * y_size + y;
        let grid_step = 4 * field_spacing;
        let x_segment = local_x / grid_step;
        let z_segment = local_z / grid_step;
        let x_fraction = (local_x % grid_step) as f64 / grid_step as f64;
        let z_fraction = (local_z % grid_step) as f64 / grid_step as f64;
        let mut mask = 0u128;

        for y_segment in 0..16 {
            let n000 = noise[index(x_segment, z_segment, y_segment)];
            let n001 = noise[index(x_segment, z_segment + 1, y_segment)];
            let n100 = noise[index(x_segment + 1, z_segment, y_segment)];
            let n101 = noise[index(x_segment + 1, z_segment + 1, y_segment)];
            let lower = (n000 + (n100 - n000) * x_fraction)
                + ((n001 + (n101 - n001) * x_fraction) - (n000 + (n100 - n000) * x_fraction))
                    * z_fraction;
            let n000_top = noise[index(x_segment, z_segment, y_segment + 1)];
            let n001_top = noise[index(x_segment, z_segment + 1, y_segment + 1)];
            let n100_top = noise[index(x_segment + 1, z_segment, y_segment + 1)];
            let n101_top = noise[index(x_segment + 1, z_segment + 1, y_segment + 1)];
            let upper = (n000_top + (n100_top - n000_top) * x_fraction)
                + ((n001_top + (n101_top - n001_top) * x_fraction)
                    - (n000_top + (n100_top - n000_top) * x_fraction))
                    * z_fraction;
            for y_step in 0..8 {
                let value = lower + (upper - lower) * (y_step as f64 / 8.0);
                if value > 0.0 {
                    mask |= 1u128 << (y_segment * 8 + y_step);
                }
            }
        }
        mask
    }

    fn skip_surface_column(&mut self) {
        self.rand.next_double();
        self.rand.next_double();
        self.rand.next_double();
        for _ in 0..WORLD_HEIGHT {
            self.rand.next_int(6);
        }
    }

    fn generate_surface_noise_fields(&mut self, chunk_x: i32, chunk_z: i32) {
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
    }

    fn surface_cell_from_column(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        local_x: usize,
        local_z: usize,
        mask: u128,
    ) -> SurfaceCell {
        let noise_index = local_x + local_z * 16;
        self.surface_cell_from_noise(
            chunk_x,
            chunk_z,
            local_x,
            local_z,
            mask,
            self.noise_buffers.sand[noise_index],
            self.noise_buffers.gravel[noise_index],
            self.noise_buffers.stone[noise_index],
        )
    }

    fn surface_cell_from_noise(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        local_x: usize,
        local_z: usize,
        mask: u128,
        sand_noise: f64,
        gravel_noise: f64,
        stone_noise: f64,
    ) -> SurfaceCell {
        let sand = sand_noise + self.rand.next_double() * 0.2 > 0.0;
        let gravel = gravel_noise + self.rand.next_double() * 0.2 > 3.0;
        let depth = (stone_noise / 3.0 + 3.0 + self.rand.next_double() * 0.25) as i32;
        let mut remaining = -1;
        let mut top_block = BLOCK_GRASS;
        let mut filler_block = BLOCK_DIRT;
        let mut surface = None;

        for y in (0..WORLD_HEIGHT).rev() {
            let raw_block = if y as i32 <= self.rand.next_int(6) - 1 {
                BLOCK_BEDROCK
            } else {
                let mut block = if y < 64 {
                    if self.snow_covered && y >= 63 {
                        BLOCK_ICE
                    } else {
                        BLOCK_WATER_STILL
                    }
                } else {
                    BLOCK_AIR
                };
                if mask & (1u128 << y) != 0 {
                    block = BLOCK_STONE;
                }
                block
            };

            let mut block = raw_block;
            if raw_block == BLOCK_AIR {
                remaining = -1;
            } else if raw_block == BLOCK_STONE && remaining == -1 {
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
                block = if y >= 63 { top_block } else { filler_block };
            } else if raw_block == BLOCK_STONE && remaining > 0 {
                remaining -= 1;
                block = filler_block;
            }

            if block != BLOCK_AIR && surface.is_none() {
                surface = Some(SurfaceCell {
                    world_x: chunk_x * CHUNK_SIZE as i32 + local_x as i32,
                    world_z: chunk_z * CHUNK_SIZE as i32 + local_z as i32,
                    height: y as u8,
                    block_id: block,
                });
            }
        }

        surface.unwrap_or(SurfaceCell {
            world_x: chunk_x * CHUNK_SIZE as i32 + local_x as i32,
            world_z: chunk_z * CHUNK_SIZE as i32 + local_z as i32,
            height: 0,
            block_id: BLOCK_AIR,
        })
    }

    pub(crate) fn fill_terrain_from_noise(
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
                                    let alpha_ice = self.version.uses_a123_biomes()
                                        && local_y >= 63
                                        && self.biome_manager.temperature[local_x * 16 + local_z]
                                            < 0.5;
                                    block = if alpha_ice || (self.snow_covered && local_y >= 63) {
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
        if self.version.uses_a123_biomes() {
            self.replace_surface_blocks_a123(chunk_x, chunk_z, blocks);
            return;
        }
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
        self.initialize_noise_field_spaced_cpu(x, y, z, x_size, y_size, z_size, 1, 1);
    }

    pub(crate) fn initialize_noise_field_spaced(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_spacing: usize,
        z_spacing: usize,
    ) {
        if let Some(gpu) = self.gpu_noise.clone() {
            match self.initialize_noise_field_gpu(
                &gpu, x, y, z, x_size, y_size, z_size, x_spacing, z_spacing,
            ) {
                Ok(()) => return,
                Err(error) => eprintln!("GPU terrain fallback to CPU: {error}"),
            }
        }
        self.initialize_noise_field_spaced_cpu(
            x, y, z, x_size, y_size, z_size, x_spacing, z_spacing,
        );
    }

    fn initialize_noise_field_spaced_cpu(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_spacing: usize,
        z_spacing: usize,
    ) {
        let noise6_generator = self.noise_gen6.clone();
        let noise7_generator = self.noise_gen7.clone();
        let noise3_generator = self.noise_gen3.clone();
        let noise1_generator = self.noise_gen1.clone();
        let noise2_generator = self.noise_gen2.clone();
        let (noise6, noise7, noise3, noise1, noise2) = std::thread::scope(|scope| {
            let noise6 = scope.spawn(move || {
                let mut generator = noise6_generator;
                let mut output = Vec::new();
                generator.generate_noise_octaves_into_spaced(
                    x as f64,
                    y as f64,
                    z as f64,
                    x_size,
                    1,
                    z_size,
                    1.0,
                    0.0,
                    1.0,
                    x_spacing,
                    z_spacing,
                    &mut output,
                );
                output
            });
            let noise7 = scope.spawn(move || {
                let mut generator = noise7_generator;
                let mut output = Vec::new();
                generator.generate_noise_octaves_into_spaced(
                    x as f64,
                    y as f64,
                    z as f64,
                    x_size,
                    1,
                    z_size,
                    100.0,
                    0.0,
                    100.0,
                    x_spacing,
                    z_spacing,
                    &mut output,
                );
                output
            });
            let noise3 = scope.spawn(move || {
                let mut generator = noise3_generator;
                let mut output = Vec::new();
                generator.generate_noise_octaves_into_spaced(
                    x as f64,
                    y as f64,
                    z as f64,
                    x_size,
                    y_size,
                    z_size,
                    684.412 / 80.0,
                    684.412 / 160.0,
                    684.412 / 80.0,
                    x_spacing,
                    z_spacing,
                    &mut output,
                );
                output
            });
            let noise1 = scope.spawn(move || {
                let mut generator = noise1_generator;
                let mut output = Vec::new();
                generator.generate_noise_octaves_into_spaced(
                    x as f64,
                    y as f64,
                    z as f64,
                    x_size,
                    y_size,
                    z_size,
                    684.412,
                    684.412,
                    684.412,
                    x_spacing,
                    z_spacing,
                    &mut output,
                );
                output
            });
            let noise2 = scope.spawn(move || {
                let mut generator = noise2_generator;
                let mut output = Vec::new();
                generator.generate_noise_octaves_into_spaced(
                    x as f64,
                    y as f64,
                    z as f64,
                    x_size,
                    y_size,
                    z_size,
                    684.412,
                    684.412,
                    684.412,
                    x_spacing,
                    z_spacing,
                    &mut output,
                );
                output
            });
            (
                noise6.join().expect("noise6 worker completed"),
                noise7.join().expect("noise7 worker completed"),
                noise3.join().expect("noise3 worker completed"),
                noise1.join().expect("noise1 worker completed"),
                noise2.join().expect("noise2 worker completed"),
            )
        });
        self.noise_buffers.noise6 = noise6;
        self.noise_buffers.noise7 = noise7;
        self.noise_buffers.noise3 = noise3;
        self.noise_buffers.noise1 = noise1;
        self.noise_buffers.noise2 = noise2;
        self.rebuild_terrain_density(x_size, y_size, z_size);
    }

    fn initialize_noise_field_gpu(
        &mut self,
        gpu: &crate::gpu_noise::GpuNoiseContext,
        x: i32,
        y: i32,
        z: i32,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_spacing: usize,
        z_spacing: usize,
    ) -> Result<(), String> {
        let noise6 = gpu.generate_octaves(
            &self.noise_gen6,
            x as f64,
            y as f64,
            z as f64,
            x_size,
            1,
            z_size,
            1.0,
            0.0,
            1.0,
            x_spacing,
            z_spacing,
            false,
        )?;
        let noise7 = gpu.generate_octaves(
            &self.noise_gen7,
            x as f64,
            y as f64,
            z as f64,
            x_size,
            1,
            z_size,
            100.0,
            0.0,
            100.0,
            x_spacing,
            z_spacing,
            false,
        )?;
        let noise3 = gpu.generate_octaves(
            &self.noise_gen3,
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412 / 80.0,
            684.412 / 160.0,
            684.412 / 80.0,
            x_spacing,
            z_spacing,
            false,
        )?;
        let noise1 = gpu.generate_octaves(
            &self.noise_gen1,
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412,
            684.412,
            684.412,
            x_spacing,
            z_spacing,
            false,
        )?;
        let noise2 = gpu.generate_octaves(
            &self.noise_gen2,
            x as f64,
            y as f64,
            z as f64,
            x_size,
            y_size,
            z_size,
            684.412,
            684.412,
            684.412,
            x_spacing,
            z_spacing,
            false,
        )?;
        self.noise_buffers.noise6 = noise6;
        self.noise_buffers.noise7 = noise7;
        self.noise_buffers.noise3 = noise3;
        self.noise_buffers.noise1 = noise1;
        self.noise_buffers.noise2 = noise2;
        self.rebuild_terrain_density(x_size, y_size, z_size);
        Ok(())
    }

    fn rebuild_terrain_density(&mut self, x_size: usize, y_size: usize, z_size: usize) {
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
