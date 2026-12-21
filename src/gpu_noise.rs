//! Optional WebGPU f32 noise prototype.
//!
//! Terrain-only GPU noise backend and diagnostic comparison tools.
//!
//! The normal generator uses this backend only for visual terrain requests
//! when the web layer selects `TerrainBackend::Auto` or `Gpu`. Exact library
//! generation and all population/feature queries remain on the CPU path.

use crate::generator::A104TerrainGenerator;
use crate::noise::NoiseGeneratorOctaves;
use bytemuck::{Pod, Zeroable};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use wgpu::util::DeviceExt;

const SHADER: &str = r#"
struct Params {
    base_x: f32,
    base_y: f32,
    base_z: f32,
    x_scale: f32,
    y_scale: f32,
    z_scale: f32,
    x_size: u32,
    y_size: u32,
    z_size: u32,
    x_step: u32,
    z_step: u32,
    octave_count: u32,
    total: u32,
    horizontal: u32,
};

@group(0) @binding(0) var<storage, read> permutations: array<i32>;
@group(0) @binding(1) var<storage, read> offsets: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> output: array<f32>;
@group(0) @binding(3) var<uniform> params: Params;

fn perm(generator: u32, index: i32) -> i32 {
    let base = generator * 512u;
    return permutations[base + u32(index & 511)];
}

fn fade(value: f32) -> f32 {
    return value * value * value * (value * (value * 6.0 - 15.0) + 10.0);
}

fn lerp(amount: f32, start: f32, end: f32) -> f32 {
    return start + amount * (end - start);
}

fn grad(hash: i32, x: f32, y: f32, z: f32) -> f32 {
    let value = hash & 15;
    let first = select(y, x, value < 8);
    let second = select(
        select(z, x, value == 12 || value == 14),
        y,
        value < 4,
    );
    return select(-first, first, (value & 1) == 0)
        + select(-second, second, (value & 2) == 0);
}

fn perlin(
    generator: u32,
    x: f32,
    z: f32,
    y_hash: i32,
    y_fraction: f32,
    y_fade: f32,
) -> f32 {
    let x_floor = i32(floor(x));
    let z_floor = i32(floor(z));
    let x_hash = x_floor & 255;
    let z_hash = z_floor & 255;
    let x_fraction = x - f32(x_floor);
    let z_fraction = z - f32(z_floor);
    let x_fade = fade(x_fraction);
    let z_fade = fade(z_fraction);

    let a = perm(generator, x_hash) + y_hash;
    let b = perm(generator, a) + z_hash;
    let c = perm(generator, a + 1) + z_hash;
    let d = perm(generator, x_hash + 1) + y_hash;
    let e = perm(generator, d) + z_hash;
    let f = perm(generator, d + 1) + z_hash;

    let lower = lerp(
        x_fade,
        grad(perm(generator, b), x_fraction, y_fraction, z_fraction),
        grad(perm(generator, e), x_fraction - 1.0, y_fraction, z_fraction),
    );
    let upper = lerp(
        x_fade,
        grad(perm(generator, c), x_fraction, y_fraction - 1.0, z_fraction),
        grad(perm(generator, f), x_fraction - 1.0, y_fraction - 1.0, z_fraction),
    );
    let lower_back = lerp(
        x_fade,
        grad(perm(generator, b + 1), x_fraction, y_fraction, z_fraction - 1.0),
        grad(perm(generator, e + 1), x_fraction - 1.0, y_fraction, z_fraction - 1.0),
    );
    let upper_back = lerp(
        x_fade,
        grad(perm(generator, c + 1), x_fraction, y_fraction - 1.0, z_fraction - 1.0),
        grad(perm(generator, f + 1), x_fraction - 1.0, y_fraction - 1.0, z_fraction - 1.0),
    );
    return lerp(
        z_fade,
        lerp(y_fade, lower, upper),
        lerp(y_fade, lower_back, upper_back),
    );
}

fn perlin_horizontal(generator: u32, x: f32, z: f32) -> f32 {
    let x_floor = i32(floor(x));
    let z_floor = i32(floor(z));
    let x_hash = x_floor & 255;
    let z_hash = z_floor & 255;
    let x_fraction = x - f32(x_floor);
    let z_fraction = z - f32(z_floor);
    let x_fade = fade(x_fraction);
    let z_fade = fade(z_fraction);

    let a = perm(generator, x_hash);
    let b = perm(generator, a) + z_hash;
    let c = perm(generator, x_hash + 1);
    let d = perm(generator, c) + z_hash;
    let lower = lerp(
        x_fade,
        grad(perm(generator, b), x_fraction, 0.0, z_fraction),
        grad(perm(generator, d), x_fraction - 1.0, 0.0, z_fraction),
    );
    let upper = lerp(
        x_fade,
        grad(perm(generator, b + 1), x_fraction, 0.0, z_fraction - 1.0),
        grad(perm(generator, d + 1), x_fraction - 1.0, 0.0, z_fraction - 1.0),
    );
    return lerp(z_fade, lower, upper);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= params.total {
        return;
    }

    let per_x = params.y_size * params.z_size;
    let x_index = index / per_x;
    let remainder = index % per_x;
    let z_index = remainder / params.y_size;
    let y_index = remainder % params.y_size;

    var value = 0.0;
    var amplitude = 1.0;
        for (var octave = 0u; octave < params.octave_count; octave = octave + 1u) {
            let offset = offsets[octave];
            let sample_x = (params.base_x + f32(x_index * params.x_step))
                * params.x_scale * amplitude + offset.x;
        let sample_y = (params.base_y + f32(y_index)) * params.y_scale * amplitude + offset.y;
            let sample_z = (params.base_z + f32(z_index * params.z_step))
                * params.z_scale * amplitude + offset.z;
            if params.horizontal != 0u {
                value = value + perlin_horizontal(octave, sample_x, sample_z) / amplitude;
                amplitude = amplitude * 0.5;
                continue;
            }
        let y_floor = i32(floor(sample_y));
        let y_hash = y_floor & 255;
        let current_y_fraction = sample_y - f32(y_floor);
        let current_y_fade = fade(current_y_fraction);
        let previous_y = (params.base_y + f32(y_index - 1u))
            * params.y_scale * amplitude + offset.y;
        let previous_y_floor = i32(floor(previous_y));
        let previous_y_hash = previous_y_floor & 255;
        let gradient_y_fraction = select(
            current_y_fraction,
            previous_y - f32(previous_y_floor),
            y_index > 0u && y_hash == previous_y_hash,
        );
        value = value + perlin(
            octave,
            sample_x,
            sample_z,
            y_hash,
            gradient_y_fraction,
            current_y_fade,
        ) / amplitude;
        amplitude = amplitude * 0.5;
    }
    output[index] = value;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    base_x: f32,
    base_y: f32,
    base_z: f32,
    x_scale: f32,
    y_scale: f32,
    z_scale: f32,
    x_size: u32,
    y_size: u32,
    z_size: u32,
    x_step: u32,
    z_step: u32,
    octave_count: u32,
    total: u32,
    horizontal: u32,
}

pub(crate) struct GpuNoiseContext {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    adapter_name: String,
}

impl GpuNoiseContext {
    fn new(require_hardware: bool) -> Result<Self, String> {
        pollster::block_on(Self::new_async(require_hardware))
    }

    async fn new_async(require_hardware: bool) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|error| format!("GPU adapter unavailable: {error}"))?;
        let info = adapter.get_info();
        if require_hardware && matches!(info.device_type, wgpu::DeviceType::Cpu) {
            return Err(format!(
                "software GPU adapter is not eligible: {}",
                info.name
            ));
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("seedmap GPU noise backend"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                default_queue: wgpu::QueueDescriptor::default(),
                experimental_features: wgpu::ExperimentalFeatures::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|error| format!("GPU device unavailable: {error}"))?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("GPU Perlin f32 shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("GPU noise bind group layout"),
            entries: &[
                storage_entry(0, true),
                storage_entry(1, true),
                storage_entry(2, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GPU noise pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("GPU Perlin f32 pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group_layout,
            adapter_name: info.name,
        })
    }

    fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    fn generate_noise_field(
        &self,
        permutations: &[i32],
        offsets: &[[f32; 4]],
        params: Params,
    ) -> Result<Vec<f32>, String> {
        let total = params.total as usize;
        let permutation_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Perlin permutations"),
                    contents: bytemuck::cast_slice(permutations),
                    usage: wgpu::BufferUsages::STORAGE,
                });
        let offset_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Perlin offsets"),
                contents: bytemuck::cast_slice(offsets),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU noise output"),
            size: (total * std::mem::size_of::<f32>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU noise readback"),
            size: (total * std::mem::size_of::<f32>()) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let params_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("GPU noise parameters"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("GPU noise bind group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: permutation_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: offset_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: output_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("GPU noise command encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("GPU noise compute pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(params.total.div_ceil(64), 1, 1);
        }
        encoder.copy_buffer_to_buffer(
            &output_buffer,
            0,
            &readback_buffer,
            0,
            (total * std::mem::size_of::<f32>()) as u64,
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = readback_buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU readback polling failed: {error}"))?;
        receiver
            .recv()
            .map_err(|error| format!("GPU readback callback failed: {error}"))?
            .map_err(|error| format!("GPU readback failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU mapped range failed: {error}"))?;
        let output = bytemuck::cast_slice::<u8, f32>(&mapped).to_vec();
        drop(mapped);
        readback_buffer.unmap();
        Ok(output)
    }

    pub(crate) fn generate_octaves(
        &self,
        generator: &NoiseGeneratorOctaves,
        x: f64,
        y: f64,
        z: f64,
        x_size: usize,
        y_size: usize,
        z_size: usize,
        x_scale: f64,
        y_scale: f64,
        z_scale: f64,
        x_spacing: usize,
        z_spacing: usize,
        horizontal: bool,
    ) -> Result<Vec<f64>, String> {
        let (permutations, offsets) = generator.gpu_f32_parameters();
        let total = x_size * y_size * z_size;
        let output = self.generate_noise_field(
            &permutations,
            &offsets,
            Params {
                base_x: x as f32,
                base_y: y as f32,
                base_z: z as f32,
                x_scale: x_scale as f32,
                y_scale: y_scale as f32,
                z_scale: z_scale as f32,
                x_size: x_size as u32,
                y_size: y_size as u32,
                z_size: z_size as u32,
                x_step: x_spacing as u32,
                z_step: z_spacing as u32,
                octave_count: offsets.len() as u32,
                total: total as u32,
                horizontal: horizontal as u32,
            },
        )?;
        Ok(output.into_iter().map(f64::from).collect())
    }
}

static SHARED_GPU_NOISE_CONTEXT: OnceLock<Option<Arc<GpuNoiseContext>>> = OnceLock::new();

pub(crate) fn shared_gpu_noise_context() -> Option<Arc<GpuNoiseContext>> {
    SHARED_GPU_NOISE_CONTEXT
        .get_or_init(|| {
            let require_hardware = std::env::var_os("SEEDMAP_ALLOW_SOFTWARE_GPU").is_none();
            GpuNoiseContext::new(require_hardware).ok().map(Arc::new)
        })
        .clone()
}

#[derive(Debug, Clone)]
pub struct GpuNoiseReport {
    pub adapter_name: String,
    pub cpu_ms: f64,
    pub gpu_ms: f64,
    pub max_abs_error: f64,
    pub mean_abs_error: f64,
    pub sign_mismatches: usize,
    pub samples: usize,
    pub cpu_first: f64,
    pub gpu_first: f32,
    pub worst_index: usize,
    pub cpu_worst: f64,
    pub gpu_worst: f32,
    pub cpu_f32_max_abs_error: f64,
    pub cpu_f32_mean_abs_error: f64,
}

/// Run the first GPU terrain-noise comparison over a radius-32-sized field.
/// This is an opt-in diagnostic and does not affect normal generation.
pub async fn probe_noise_gpu(seed: i64) -> Result<GpuNoiseReport, String> {
    let base_x = -128;
    let base_z = -128;
    let x_size = 129usize;
    let y_size = 17usize;
    let z_size = 129usize;
    let total = x_size * y_size * z_size;

    let mut cpu_generator = A104TerrainGenerator::new(seed);
    let cpu_start = Instant::now();
    let mut cpu_output = Vec::new();
    cpu_generator.noise_gen1.generate_noise_octaves_into(
        base_x as f64,
        0.0,
        base_z as f64,
        x_size,
        y_size,
        z_size,
        684.412,
        684.412,
        684.412,
        &mut cpu_output,
    );
    let cpu_ms = cpu_start.elapsed().as_secs_f64() * 1000.0;

    let (permutations, offsets) = cpu_generator.noise_gen1.gpu_f32_parameters();
    let context = GpuNoiseContext::new(false)?;
    let gpu_start = Instant::now();
    let gpu_output = context.generate_noise_field(
        &permutations,
        &offsets,
        Params {
            base_x: base_x as f32,
            base_y: 0.0,
            base_z: base_z as f32,
            x_scale: 684.412,
            y_scale: 684.412,
            z_scale: 684.412,
            x_size: x_size as u32,
            y_size: y_size as u32,
            z_size: z_size as u32,
            x_step: 1,
            z_step: 1,
            octave_count: offsets.len() as u32,
            total: total as u32,
            horizontal: 0,
        },
    )?;
    let gpu_ms = gpu_start.elapsed().as_secs_f64() * 1000.0;

    let cpu_f32_output = cpu_f32_reference(
        &permutations,
        &offsets,
        &Params {
            base_x: base_x as f32,
            base_y: 0.0,
            base_z: base_z as f32,
            x_scale: 684.412,
            y_scale: 684.412,
            z_scale: 684.412,
            x_size: x_size as u32,
            y_size: y_size as u32,
            z_size: z_size as u32,
            x_step: 1,
            z_step: 1,
            octave_count: offsets.len() as u32,
            total: total as u32,
            horizontal: 0,
        },
    );
    let mut cpu_f32_max_abs_error: f64 = 0.0;
    let mut cpu_f32_sum_abs_error = 0.0;
    for (cpu_f32, gpu) in cpu_f32_output.iter().zip(&gpu_output) {
        let error = (*cpu_f32 - *gpu).abs() as f64;
        cpu_f32_max_abs_error = cpu_f32_max_abs_error.max(error);
        cpu_f32_sum_abs_error += error;
    }

    let mut max_abs_error: f64 = 0.0;
    let mut sum_abs_error = 0.0;
    let mut sign_mismatches = 0;
    let mut worst_index = 0;
    let mut worst_cpu = 0.0;
    let mut worst_gpu = 0.0;
    for (index, (cpu, gpu)) in cpu_output.iter().zip(&gpu_output).enumerate() {
        let error = (*cpu - *gpu as f64).abs();
        if error > max_abs_error {
            max_abs_error = error;
            worst_index = index;
            worst_cpu = *cpu;
            worst_gpu = *gpu;
        }
        sum_abs_error += error;
        if (*cpu > 0.0) != (*gpu > 0.0) {
            sign_mismatches += 1;
        }
    }

    Ok(GpuNoiseReport {
        adapter_name: context.adapter_name().to_string(),
        cpu_ms,
        gpu_ms,
        max_abs_error,
        mean_abs_error: sum_abs_error / total as f64,
        sign_mismatches,
        samples: total,
        cpu_first: cpu_output[0],
        gpu_first: gpu_output[0],
        worst_index,
        cpu_worst: worst_cpu,
        gpu_worst: worst_gpu,
        cpu_f32_max_abs_error,
        cpu_f32_mean_abs_error: cpu_f32_sum_abs_error / total as f64,
    })
}

fn cpu_f32_reference(permutations: &[i32], offsets: &[[f32; 4]], params: &Params) -> Vec<f32> {
    fn perm(permutations: &[i32], generator: usize, index: i32) -> i32 {
        permutations[generator * 512 + (index & 511) as usize]
    }

    fn fade(value: f32) -> f32 {
        value * value * value * (value * (value * 6.0 - 15.0) + 10.0)
    }

    fn lerp(amount: f32, start: f32, end: f32) -> f32 {
        start + amount * (end - start)
    }

    fn grad(hash: i32, x: f32, y: f32, z: f32) -> f32 {
        let value = hash & 15;
        let first = if value < 8 { x } else { y };
        let second = if value < 4 {
            y
        } else if value != 12 && value != 14 {
            z
        } else {
            x
        };
        (if value & 1 == 0 { first } else { -first })
            + if value & 2 == 0 { second } else { -second }
    }

    fn perlin(
        permutations: &[i32],
        generator: usize,
        x: f32,
        z: f32,
        y_hash: i32,
        y_fraction: f32,
        y_fade: f32,
    ) -> f32 {
        let x_floor = x.floor() as i32;
        let z_floor = z.floor() as i32;
        let x_hash = x_floor & 255;
        let z_hash = z_floor & 255;
        let x_fraction = x - x_floor as f32;
        let z_fraction = z - z_floor as f32;
        let x_fade = fade(x_fraction);
        let z_fade = fade(z_fraction);

        let a = perm(permutations, generator, x_hash) + y_hash;
        let b = perm(permutations, generator, a) + z_hash;
        let c = perm(permutations, generator, a + 1) + z_hash;
        let d = perm(permutations, generator, x_hash + 1) + y_hash;
        let e = perm(permutations, generator, d) + z_hash;
        let f = perm(permutations, generator, d + 1) + z_hash;

        let lower = lerp(
            x_fade,
            grad(
                perm(permutations, generator, b),
                x_fraction,
                y_fraction,
                z_fraction,
            ),
            grad(
                perm(permutations, generator, e),
                x_fraction - 1.0,
                y_fraction,
                z_fraction,
            ),
        );
        let upper = lerp(
            x_fade,
            grad(
                perm(permutations, generator, c),
                x_fraction,
                y_fraction - 1.0,
                z_fraction,
            ),
            grad(
                perm(permutations, generator, f),
                x_fraction - 1.0,
                y_fraction - 1.0,
                z_fraction,
            ),
        );
        let lower_back = lerp(
            x_fade,
            grad(
                perm(permutations, generator, b + 1),
                x_fraction,
                y_fraction,
                z_fraction - 1.0,
            ),
            grad(
                perm(permutations, generator, e + 1),
                x_fraction - 1.0,
                y_fraction,
                z_fraction - 1.0,
            ),
        );
        let upper_back = lerp(
            x_fade,
            grad(
                perm(permutations, generator, c + 1),
                x_fraction,
                y_fraction - 1.0,
                z_fraction - 1.0,
            ),
            grad(
                perm(permutations, generator, f + 1),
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

    let mut output = vec![0.0; params.total as usize];
    for index in 0..params.total {
        let per_x = params.y_size * params.z_size;
        let x_index = index / per_x;
        let remainder = index % per_x;
        let z_index = remainder / params.y_size;
        let y_index = remainder % params.y_size;
        let mut value = 0.0;
        let mut amplitude = 1.0;
        for octave in 0..params.octave_count as usize {
            let offset = offsets[octave];
            let sample_x = (params.base_x + x_index as f32 * params.x_step as f32)
                * params.x_scale
                * amplitude
                + offset[0];
            let sample_y =
                (params.base_y + y_index as f32) * params.y_scale * amplitude + offset[1];
            let sample_z = (params.base_z + z_index as f32 * params.z_step as f32)
                * params.z_scale
                * amplitude
                + offset[2];
            let y_floor = sample_y.floor() as i32;
            let y_hash = y_floor & 255;
            let current_y_fraction = sample_y - y_floor as f32;
            let current_y_fade = fade(current_y_fraction);
            let previous_y =
                (params.base_y + y_index.saturating_sub(1) as f32) * params.y_scale * amplitude
                    + offset[1];
            let previous_y_floor = previous_y.floor() as i32;
            let previous_y_hash = previous_y_floor & 255;
            let gradient_y_fraction = if y_index > 0 && y_hash == previous_y_hash {
                previous_y - previous_y_floor as f32
            } else {
                current_y_fraction
            };
            value += perlin(
                permutations,
                octave,
                sample_x,
                sample_z,
                y_hash,
                gradient_y_fraction,
                current_y_fade,
            ) / amplitude;
            amplitude *= 0.5;
        }
        output[index as usize] = value;
    }
    output
}

fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}
