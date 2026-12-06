//! Benchmark DPDFNet single-stream CPU inference latency and Real-Time Factor (RTF).
//!
//! Usage:
//!   cargo run --release -p mumina-audio --example bench_dpdfnet -- /path/to/dpdfnet2_48khz_hr.onnx

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use mumina_audio::{DPDFNET_HOP_SAMPLES, Denoiser, DpdfNetConfig, DpdfNetDenoiser};

fn main() -> ExitCode {
    let model_path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/mumina-dpdfnet/dpdfnet2_48khz_hr.onnx"));

    if !model_path.is_file() {
        eprintln!("Model file not found: {}", model_path.display());
        return ExitCode::from(2);
    }

    let model_id = model_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dpdfnet2_48khz_hr")
        .to_string();

    let mut denoiser = match DpdfNetDenoiser::load(DpdfNetConfig::new(model_id, &model_path)) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("Failed to load DpdfNetDenoiser: {err}");
            return ExitCode::from(1);
        }
    };

    // Synthetic speech + stationary noise at 48 kHz
    let mut seed: u32 = 0xDEAD_BEEF;
    let mut next_sample = |idx: usize| -> f32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let u = ((seed >> 8) as f32) / ((1u32 << 24) as f32);
        let noise = (u * 2.0 - 1.0) * 0.03;
        let t = idx as f32 / 48_000.0;
        let speech = 0.25 * (std::f32::consts::TAU * 180.0 * t).sin();
        (speech + noise).clamp(-0.99, 0.99)
    };

    let warmup_frames = 20usize;
    let bench_frames = 500usize; // 5.0 seconds of 48 kHz audio (10 ms hops)
    let mut frame = vec![0.0_f32; DPDFNET_HOP_SAMPLES];

    for f in 0..warmup_frames {
        for (i, s) in frame.iter_mut().enumerate() {
            *s = next_sample(f * DPDFNET_HOP_SAMPLES + i);
        }
        if let Err(err) = denoiser.process_frame(&mut frame) {
            eprintln!("Warmup error: {err}");
            return ExitCode::from(1);
        }
    }

    let mut times_ms = Vec::with_capacity(bench_frames);
    for f in 0..bench_frames {
        for (i, s) in frame.iter_mut().enumerate() {
            *s = next_sample((warmup_frames + f) * DPDFNET_HOP_SAMPLES + i);
        }
        let t0 = Instant::now();
        if let Err(err) = denoiser.process_frame(&mut frame) {
            eprintln!("Inference error at frame {f}: {err}");
            return ExitCode::from(1);
        }
        times_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        if !frame.iter().all(|s| s.is_finite()) {
            eprintln!("Non-finite output at frame {f}");
            return ExitCode::from(1);
        }
    }

    let mean_ms = times_ms.iter().sum::<f64>() / bench_frames as f64;
    times_ms.sort_by(|a, b| a.total_cmp(b));
    let median_ms = times_ms[bench_frames / 2];
    let p95_ms = times_ms[((bench_frames as f64 * 0.95).ceil() as usize).min(bench_frames) - 1];
    let rtf = mean_ms / 10.0;

    println!(
        "DPDFNet benchmark ({}, state_len={}, freq_bins={}):",
        model_path.display(),
        denoiser.state_len(),
        denoiser.freq_bins()
    );
    println!("  frames  : {bench_frames} x 10 ms (5.0 s @ 48 kHz)");
    println!("  mean    : {mean_ms:.3} ms / hop");
    println!("  median  : {median_ms:.3} ms / hop");
    println!("  p95     : {p95_ms:.3} ms / hop");
    println!("  RTF     : {rtf:.4} (target < 0.4000)");

    if rtf >= 0.4 {
        eprintln!("FAIL: RTF {rtf:.4} >= 0.4000 budget");
        return ExitCode::from(1);
    }
    println!("PASS: RTF {rtf:.4} < 0.4000");
    ExitCode::SUCCESS
}
