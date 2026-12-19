//! a1.0.6's occasional large-tree generator.

use crate::constants::{BLOCK_AIR, BLOCK_GRASS, BLOCK_LEAVES, BLOCK_WOOD};
use crate::noise::JavaRandom;
use crate::population::PopulationWorld;

const OTHER_COORD_PAIRS: [usize; 6] = [2, 0, 0, 1, 2, 1];

pub(crate) struct BigTree {
    random: JavaRandom,
    base: [i32; 3],
    height_limit: i32,
    height: i32,
    height_attenuation: f64,
    branch_slope: f64,
    scale_width: f64,
    leaf_density: f64,
    height_limit_limit: i32,
    leaf_distance_limit: i32,
    leaf_nodes: Vec<[i32; 4]>,
}

impl BigTree {
    pub(crate) fn new() -> Self {
        Self {
            random: JavaRandom::new(0),
            base: [0; 3],
            height_limit: 0,
            height: 0,
            height_attenuation: 0.618,
            branch_slope: 0.381,
            scale_width: 1.0,
            leaf_density: 1.0,
            height_limit_limit: 12,
            // a1.0.6 calls setScale(1.0, 1.0, 1.0) before every generate;
            // that changes the default leaf distance from 4 to 5.
            leaf_distance_limit: 5,
            leaf_nodes: Vec::new(),
        }
    }

    pub(crate) fn generate(
        &mut self,
        world: &mut PopulationWorld,
        random: &mut JavaRandom,
        x: i32,
        y: i32,
        z: i32,
    ) {
        self.random.set_seed(random.next_long());
        self.base = [x, y, z];
        if self.height_limit == 0 {
            self.height_limit = 5 + self.random.next_int(self.height_limit_limit);
        }
        if !self.valid_tree_location(world) {
            return;
        }
        self.generate_leaf_node_list(world);
        self.generate_leaves(world);
        self.generate_trunk(world);
        self.generate_leaf_node_bases(world);
    }

    fn generate_leaf_node_list(&mut self, world: &PopulationWorld) {
        self.height = (self.height_limit as f64 * self.height_attenuation) as i32;
        if self.height >= self.height_limit {
            self.height = self.height_limit - 1;
        }

        let mut branch_count =
            (1.382 + (self.leaf_density * self.height_limit as f64 / 13.0).powi(2)) as i32;
        branch_count = branch_count.max(1);
        let mut nodes = vec![[0; 4]; branch_count as usize * self.height_limit as usize];
        let mut layer_y = self.base[1] + self.height_limit - self.leaf_distance_limit;
        let top_y = self.base[1] + self.height;
        let mut layer = layer_y - self.base[1];
        nodes[0] = [self.base[0], layer_y, self.base[2], top_y];
        layer_y -= 1;
        let mut node_count = 1usize;

        while layer >= 0 {
            let size = self.layer_size(layer);
            if size < 0.0 {
                layer_y -= 1;
                layer -= 1;
                continue;
            }

            for _ in 0..branch_count {
                let radius =
                    self.scale_width * size as f64 * (self.random.next_float() as f64 + 0.328);
                let angle = self.random.next_float() as f64 * 2.0 * 3.14159;
                let node_x = (radius * angle.sin() + self.base[0] as f64 + 0.5) as i32;
                let node_z = (radius * angle.cos() + self.base[2] as f64 + 0.5) as i32;
                let node = [node_x, layer_y, node_z];
                let node_top = [node_x, layer_y + self.leaf_distance_limit, node_z];
                if self.check_block_line(world, node, node_top) != -1 {
                    continue;
                }

                let distance = (((self.base[0] - node_x).abs().pow(2)
                    + (self.base[2] - node_z).abs().pow(2)) as f64)
                    .sqrt();
                let branch_drop = distance * self.branch_slope;
                let branch_y = if node[1] as f64 - branch_drop > top_y as f64 {
                    top_y
                } else {
                    (node[1] as f64 - branch_drop) as i32
                };
                let branch_start = [self.base[0], branch_y, self.base[2]];
                if self.check_block_line(world, branch_start, node) == -1 {
                    if node_count < nodes.len() {
                        nodes[node_count] = [node_x, layer_y, node_z, branch_y];
                        node_count += 1;
                    }
                }
            }
            layer_y -= 1;
            layer -= 1;
        }

        nodes.truncate(node_count);
        self.leaf_nodes = nodes;
    }

    fn gen_tree_layer(&self, world: &mut PopulationWorld, x: i32, y: i32, z: i32, size: f32) {
        let radius = (size as f64 + 0.618) as i32;
        let axis = 1usize;
        let first = OTHER_COORD_PAIRS[axis];
        let second = OTHER_COORD_PAIRS[axis + 3];
        for offset_a in -radius..=radius {
            for offset_b in -radius..=radius {
                let distance = (((offset_a.abs() as f64 + 0.5).powi(2)
                    + (offset_b.abs() as f64 + 0.5).powi(2))
                    as f64)
                    .sqrt();
                if distance > size as f64 {
                    continue;
                }
                let mut position = [0; 3];
                position[axis] = y;
                position[first] = x + offset_a;
                position[second] = z + offset_b;
                let block = world.get(position[0], position[1], position[2]);
                if block == BLOCK_AIR || block == BLOCK_LEAVES {
                    world.set(position[0], position[1], position[2], BLOCK_LEAVES);
                }
            }
        }
    }

    fn layer_size(&self, layer: i32) -> f32 {
        if (layer as f64) < self.height_limit as f64 * 0.3 {
            return -1.618;
        }
        let half = self.height_limit as f32 / 2.0;
        let offset = half - layer as f32;
        let size = if offset == 0.0 {
            half
        } else if offset.abs() >= half {
            0.0
        } else {
            ((half as f64).powi(2) - (offset.abs() as f64).powi(2)).sqrt() as f32
        };
        size * 0.5
    }

    fn leaf_size(&self, layer: i32) -> f32 {
        if !(0..self.leaf_distance_limit).contains(&layer) {
            -1.0
        } else if layer != 0 && layer != self.leaf_distance_limit - 1 {
            3.0
        } else {
            2.0
        }
    }

    fn generate_leaves(&self, world: &mut PopulationWorld) {
        for node in &self.leaf_nodes {
            for layer in 0..self.leaf_distance_limit {
                let size = self.leaf_size(layer);
                self.gen_tree_layer(world, node[0], node[1] + layer, node[2], size);
            }
        }
    }

    fn place_block_line(
        &self,
        world: &mut PopulationWorld,
        start: [i32; 3],
        end: [i32; 3],
        block: u8,
    ) {
        let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
        let mut dominant = 0usize;
        for axis in 0..3 {
            if delta[axis].abs() > delta[dominant].abs() {
                dominant = axis;
            }
        }
        if delta[dominant] == 0 {
            return;
        }
        let first = OTHER_COORD_PAIRS[dominant];
        let second = OTHER_COORD_PAIRS[dominant + 3];
        let direction = if delta[dominant] > 0 { 1 } else { -1 };
        let first_step = delta[first] as f64 / delta[dominant] as f64;
        let second_step = delta[second] as f64 / delta[dominant] as f64;
        let end_step = delta[dominant] + direction;
        let mut step = 0;
        while step != end_step {
            let mut position = [0; 3];
            position[dominant] = (start[dominant] + step) as f64 as i32;
            position[first] = (start[first] as f64 + step as f64 * first_step + 0.5).floor() as i32;
            position[second] =
                (start[second] as f64 + step as f64 * second_step + 0.5).floor() as i32;
            world.set(position[0], position[1], position[2], block);
            step += direction;
        }
    }

    fn generate_trunk(&self, world: &mut PopulationWorld) {
        self.place_block_line(
            world,
            self.base,
            [self.base[0], self.base[1] + self.height, self.base[2]],
            BLOCK_WOOD,
        );
    }

    fn generate_leaf_node_bases(&self, world: &mut PopulationWorld) {
        for node in &self.leaf_nodes {
            let distance = node[3] - self.base[1];
            if distance as f64 >= self.height_limit as f64 * 0.2 {
                self.place_block_line(
                    world,
                    [self.base[0], node[3], self.base[2]],
                    [node[0], node[1], node[2]],
                    BLOCK_WOOD,
                );
            }
        }
    }

    fn check_block_line(&self, world: &PopulationWorld, start: [i32; 3], end: [i32; 3]) -> i32 {
        let delta = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
        let mut dominant = 0usize;
        for axis in 0..3 {
            if delta[axis].abs() > delta[dominant].abs() {
                dominant = axis;
            }
        }
        if delta[dominant] == 0 {
            return -1;
        }
        let first = OTHER_COORD_PAIRS[dominant];
        let second = OTHER_COORD_PAIRS[dominant + 3];
        let direction = if delta[dominant] > 0 { 1 } else { -1 };
        let first_step = delta[first] as f64 / delta[dominant] as f64;
        let second_step = delta[second] as f64 / delta[dominant] as f64;
        let end_step = delta[dominant] + direction;
        let mut step = 0;
        while step != end_step {
            let mut position = [0; 3];
            position[dominant] = start[dominant] + step;
            position[first] = (start[first] as f64 + step as f64 * first_step) as i32;
            position[second] = (start[second] as f64 + step as f64 * second_step) as i32;
            let block = world.get(position[0], position[1], position[2]);
            if block != BLOCK_AIR && block != BLOCK_LEAVES {
                return step.abs();
            }
            step += direction;
        }
        -1
    }

    fn valid_tree_location(&mut self, world: &PopulationWorld) -> bool {
        let ground = world.get(self.base[0], self.base[1] - 1, self.base[2]);
        if ground != BLOCK_GRASS && ground != crate::constants::BLOCK_DIRT {
            return false;
        }
        let obstruction = self.check_block_line(
            world,
            self.base,
            [
                self.base[0],
                self.base[1] + self.height_limit - 1,
                self.base[2],
            ],
        );
        if obstruction == -1 {
            true
        } else if obstruction < 6 {
            false
        } else {
            self.height_limit = obstruction;
            true
        }
    }
}
