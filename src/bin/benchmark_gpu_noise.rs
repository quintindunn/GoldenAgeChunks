use seedmap::probe_noise_gpu;

fn main() {
    match pollster::block_on(probe_noise_gpu(0)) {
        Ok(report) => {
            println!("GPU adapter: {}", report.adapter_name);
            println!("CPU noise field: {:.3} ms", report.cpu_ms);
            println!("GPU dispatch + readback: {:.3} ms", report.gpu_ms);
            println!("Maximum absolute error: {:.6e}", report.max_abs_error);
            println!("Mean absolute error: {:.6e}", report.mean_abs_error);
            println!(
                "First sample CPU/GPU: {:.6e} / {:.6e}",
                report.cpu_first, report.gpu_first
            );
            println!(
                "Worst sample index {} CPU/GPU: {:.6e} / {:.6e}",
                report.worst_index, report.cpu_worst, report.gpu_worst
            );
            println!(
                "Scalar f32 reference vs GPU max/mean: {:.6e} / {:.6e}",
                report.cpu_f32_max_abs_error, report.cpu_f32_mean_abs_error
            );
            println!(
                "Solid/air sign mismatches: {} / {}",
                report.sign_mismatches, report.samples
            );
        }
        Err(error) => {
            eprintln!("GPU noise prototype unavailable: {error}");
            std::process::exit(2);
        }
    }
}
