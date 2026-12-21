use seedmap::{A104TerrainGenerator, TerrainBackend};
use std::time::Instant;

fn main() {
    let mut generator = A104TerrainGenerator::with_version_and_backend(
        0,
        seedmap::MinecraftVersion::A104,
        false,
        TerrainBackend::Gpu,
    );
    println!(
        "Selected terrain backend: {:?}",
        generator.terrain_backend()
    );
    let start = Instant::now();
    let view = generator.generate_terrain_view(-32, -32, 64, 64, 16);
    let gpu_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut cpu_generator = A104TerrainGenerator::new(0);
    let start = Instant::now();
    let cpu_view = cpu_generator.generate_terrain_view(-32, -32, 64, 64, 16);
    let cpu_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mismatches = view
        .cells
        .iter()
        .zip(&cpu_view.cells)
        .filter(|(gpu, cpu)| gpu.height != cpu.height || gpu.block_id != cpu.block_id)
        .count();
    let max_height_error = view
        .cells
        .iter()
        .zip(&cpu_view.cells)
        .map(|(gpu, cpu)| (gpu.height as i32 - cpu.height as i32).unsigned_abs())
        .max()
        .unwrap_or(0);
    println!(
        "Generated {} surface cells in {:.3} ms (CPU: {:.3} ms)",
        view.cells.len(),
        gpu_ms,
        cpu_ms,
    );
    println!("CPU/GPU surface mismatches: {mismatches}, max height error: {max_height_error}");
}
