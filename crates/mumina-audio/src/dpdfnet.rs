//! Client-side DPDFNet neural noise cancellation via ONNX Runtime (`ort`) + Vorbis STFT.
//!
//! Compatible with official `Ceva-IP/DPDFNet` ONNX checkpoints and `suyash-singh101/fast-dpdfnet`
//! drop-in `t1` optimized FP32/QInt8 models (`spec` + `state_in` -> `spec_e` + `state_out`).

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::{TensorRef, ValueType};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use crate::{AudioError, DPDFNET_HOP_SAMPLES, Denoiser, DenoiserStatus};

const DEFAULT_LATENCY_MS: f32 = 20.0;
const HOP_16K_SAMPLES: usize = 160;

// Symmetric 7-tap lowpass FIR (fc ~ 0.33 * Nyquist_48k, sum = 1.0) for exact 48 kHz -> 16 kHz decimation.
const DECIM_48K_TO_16K_TAPS: [f32; 7] = [
    -0.044_642_86,
    0.0,
    0.276_785_72,
    0.535_714_27,
    0.276_785_72,
    0.0,
    -0.044_642_86,
];

/// ONNX Runtime allows one environment per process, and `ort` frees it with its last owner. This one
/// stays, so that noise cancellation can be turned off and on again.
static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

/// Ensure the ONNX Runtime shared library is loaded once per process.
pub fn ensure_ort_initialized() -> Result<(), AudioError> {
    ort_environment().map(|_| ())
}

fn ort_environment() -> Result<&'static Environment, AudioError> {
    let res = ORT_ENV.get_or_init(|| {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(env_path) = std::env::var_os("ORT_DYLIB_PATH") {
            let p = PathBuf::from(env_path);
            if p.is_file() {
                candidates.push(p);
            }
        }
        // On Android `current_exe()` is the zygote's `app_process`; the APK's native-library
        // directory is on the linker search path instead, so the bare soname below resolves.
        #[cfg(not(target_os = "android"))]
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            #[cfg(target_os = "windows")]
            {
                candidates.push(dir.join("onnxruntime.dll"));
            }
            #[cfg(target_os = "linux")]
            {
                candidates.push(dir.join("libonnxruntime.so.1"));
                candidates.push(dir.join("libonnxruntime.so"));
                // The AppImage places bundled resources in `<exe>/../lib/Mumina/`.
                candidates.push(dir.join("../lib/Mumina/libonnxruntime.so.1"));
            }
            #[cfg(target_os = "macos")]
            {
                candidates.push(dir.join("libonnxruntime.dylib"));
            }
        }

        #[cfg(target_os = "linux")]
        {
            candidates.push(PathBuf::from("/usr/lib/libonnxruntime.so.1"));
            candidates.push(PathBuf::from("/usr/lib/libonnxruntime.so"));
            candidates.push(PathBuf::from("/usr/local/lib/libonnxruntime.so.1"));
            candidates.push(PathBuf::from(
                "/usr/lib/x86_64-linux-gnu/libonnxruntime.so.1",
            ));
            candidates.push(PathBuf::from(
                "/usr/lib/aarch64-linux-gnu/libonnxruntime.so.1",
            ));
            candidates.push(PathBuf::from("libonnxruntime.so.1"));
            candidates.push(PathBuf::from("libonnxruntime.so"));
        }
        #[cfg(target_os = "windows")]
        {
            candidates.push(PathBuf::from("onnxruntime.dll"));
        }
        #[cfg(target_os = "android")]
        {
            candidates.push(PathBuf::from("libonnxruntime.so"));
        }
        #[cfg(target_os = "macos")]
        {
            candidates.push(PathBuf::from("/opt/homebrew/lib/libonnxruntime.dylib"));
            candidates.push(PathBuf::from("/usr/local/lib/libonnxruntime.dylib"));
            candidates.push(PathBuf::from("libonnxruntime.dylib"));
        }

        let mut last_err = String::from("ONNX Runtime shared library not found");
        for path in candidates {
            if path.is_absolute() && !path.is_file() {
                continue;
            }
            let environment =
                ort::init_from(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|builder| {
                        builder
                            .with_name("mumina")
                            .with_telemetry(false)
                            .build()
                            .map_err(|e| e.to_string())
                    });
            match environment {
                Ok(environment) => return Ok(environment),
                Err(e) => last_err = format!("{} ({e})", path.display()),
            }
        }
        Err(last_err)
    });

    match res {
        Ok(environment) => Ok(environment),
        Err(e) => Err(AudioError::Denoiser(format!(
            "ONNX Runtime init failed: {e}"
        ))),
    }
}

/// Configuration for loading a `DpdfNetDenoiser` instance.
#[derive(Debug, Clone)]
pub struct DpdfNetConfig {
    pub model_id: String,
    pub model_path: PathBuf,
    pub attenuation_limit_db: f32,
    pub wet_mix_pct: u8,
    pub intra_threads: usize,
}

impl DpdfNetConfig {
    #[must_use]
    pub fn new(model_id: impl Into<String>, model_path: impl Into<PathBuf>) -> Self {
        Self {
            model_id: model_id.into(),
            model_path: model_path.into(),
            attenuation_limit_db: 100.0,
            wet_mix_pct: 100,
            intra_threads: 1,
        }
    }
}

/// Construct the exact Vorbis analysis/synthesis window used by DPDFNet (`n_fft` samples).
#[must_use]
pub fn make_vorbis_window(n_fft: usize) -> Vec<f32> {
    (0..n_fft)
        .map(|i| {
            let theta = std::f64::consts::PI * (i as f64 + 0.5) / (n_fft as f64);
            let s = theta.sin();
            (0.5 * std::f64::consts::PI * s * s).sin() as f32
        })
        .collect()
}

/// Stateful streaming Vorbis-windowed STFT/ISTFT processor (50% overlap, zero allocations in `step`).
pub struct VorbisStftProcessor {
    n_fft: usize,
    hop: usize,
    freq_bins: usize,
    vorbis_win: Vec<f32>,
    fft_fwd: Arc<dyn Fft<f32>>,
    fft_inv: Arc<dyn Fft<f32>>,
    fft_buf: Vec<Complex<f32>>,
    fft_scratch: Vec<Complex<f32>>,
    stft_tail: Vec<f32>,
    ola_tail: Vec<f32>,
    dry_hop: Vec<f32>,
    td_buf: Vec<f32>,
}

impl VorbisStftProcessor {
    #[must_use]
    pub fn new(n_fft: usize) -> Self {
        assert!(
            n_fft >= 4 && n_fft.is_multiple_of(2),
            "n_fft must be even and >= 4"
        );
        let hop = n_fft / 2;
        let freq_bins = hop + 1;
        let mut planner = FftPlanner::<f32>::new();
        let fft_fwd = planner.plan_fft_forward(n_fft);
        let fft_inv = planner.plan_fft_inverse(n_fft);
        let scratch_len = fft_fwd
            .get_inplace_scratch_len()
            .max(fft_inv.get_inplace_scratch_len());

        Self {
            n_fft,
            hop,
            freq_bins,
            vorbis_win: make_vorbis_window(n_fft),
            fft_fwd,
            fft_inv,
            fft_buf: vec![Complex::new(0.0, 0.0); n_fft],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            stft_tail: vec![0.0; hop],
            ola_tail: vec![0.0; hop],
            dry_hop: vec![0.0; hop],
            td_buf: vec![0.0; n_fft],
        }
    }

    #[must_use]
    pub const fn n_fft(&self) -> usize {
        self.n_fft
    }

    #[must_use]
    pub const fn hop(&self) -> usize {
        self.hop
    }

    #[must_use]
    pub const fn freq_bins(&self) -> usize {
        self.freq_bins
    }

    pub fn reset(&mut self) {
        self.stft_tail.fill(0.0);
        self.ola_tail.fill(0.0);
        self.dry_hop.fill(0.0);
    }

    /// Forward STFT on `[stft_tail, hop_in]`. Saves delay-aligned `stft_tail` in `dry_hop`
    /// and writes `freq_bins * 2` interleaved `(re, im)` floats into `spec_out`.
    pub fn analyze(&mut self, hop_in: &[f32], spec_out: &mut [f32]) {
        debug_assert_eq!(hop_in.len(), self.hop);
        debug_assert_eq!(spec_out.len(), self.freq_bins * 2);

        self.dry_hop.copy_from_slice(&self.stft_tail);
        for (i, (&tail_s, &in_s)) in self.stft_tail.iter().zip(hop_in.iter()).enumerate() {
            self.fft_buf[i] = Complex::new(tail_s * self.vorbis_win[i], 0.0);
            self.fft_buf[self.hop + i] = Complex::new(in_s * self.vorbis_win[self.hop + i], 0.0);
        }
        self.stft_tail.copy_from_slice(hop_in);

        self.fft_fwd
            .process_with_scratch(&mut self.fft_buf, &mut self.fft_scratch);

        for (k, c) in self.fft_buf.iter().take(self.freq_bins).enumerate() {
            spec_out[2 * k] = c.re;
            spec_out[2 * k + 1] = c.im;
        }
    }

    /// Inverse STFT + overlap-add from `freq_bins * 2` interleaved `(re, im)` floats into `hop_out`.
    pub fn synthesize(&mut self, spec_in: &[f32], hop_out: &mut [f32]) {
        debug_assert_eq!(spec_in.len(), self.freq_bins * 2);
        debug_assert_eq!(hop_out.len(), self.hop);

        self.fft_buf[0] = Complex::new(spec_in[0], 0.0);
        for k in 1..self.hop {
            let c = Complex::new(spec_in[2 * k], spec_in[2 * k + 1]);
            self.fft_buf[k] = c;
            self.fft_buf[self.n_fft - k] = c.conj();
        }
        self.fft_buf[self.hop] = Complex::new(spec_in[2 * self.hop], 0.0);

        self.fft_inv
            .process_with_scratch(&mut self.fft_buf, &mut self.fft_scratch);

        let inv_scale = 1.0 / (self.n_fft as f32);
        for i in 0..self.n_fft {
            self.td_buf[i] = self.fft_buf[i].re * inv_scale * self.vorbis_win[i];
        }

        for (i, dst) in hop_out.iter_mut().enumerate() {
            *dst = self.ola_tail[i] + self.td_buf[i];
        }
        self.ola_tail
            .copy_from_slice(&self.td_buf[self.hop..self.n_fft]);
    }

    #[must_use]
    pub fn delay_aligned_dry(&self) -> &[f32] {
        &self.dry_hop
    }
}

/// Exact 48 kHz <-> 16 kHz fixed-ratio resampler (always maps 480 <-> 160 samples).
struct Fixed3xRateAdapter {
    decim_hist: [f32; 6],
    decim_scratch: Vec<f32>,
    interp_hist: [f32; 3],
    dry_delay_48k: Vec<f32>,
}

impl Fixed3xRateAdapter {
    fn new() -> Self {
        Self {
            decim_hist: [0.0; 6],
            decim_scratch: vec![0.0; 6 + DPDFNET_HOP_SAMPLES],
            interp_hist: [0.0; 3],
            dry_delay_48k: vec![0.0; DPDFNET_HOP_SAMPLES],
        }
    }

    fn reset(&mut self) {
        self.decim_hist = [0.0; 6];
        self.interp_hist = [0.0; 3];
        self.dry_delay_48k.fill(0.0);
    }

    fn downsample_480_to_160(&mut self, in_48k: &[f32], out_16k: &mut [f32]) {
        self.decim_scratch[..6].copy_from_slice(&self.decim_hist);
        self.decim_scratch[6..].copy_from_slice(in_48k);
        self.decim_hist
            .copy_from_slice(&in_48k[DPDFNET_HOP_SAMPLES - 6..]);

        for (k, dst) in out_16k.iter_mut().enumerate().take(HOP_16K_SAMPLES) {
            let base = k * 3;
            let mut acc = 0.0_f32;
            for (t_idx, &tap) in DECIM_48K_TO_16K_TAPS.iter().enumerate() {
                acc += self.decim_scratch[base + t_idx] * tap;
            }
            *dst = acc;
        }
    }

    fn upsample_160_to_480(&mut self, in_16k: &[f32], out_48k: &mut [f32]) {
        for (i, &y3) in in_16k.iter().enumerate() {
            let y0 = self.interp_hist[0];
            let y1 = self.interp_hist[1];
            let y2 = self.interp_hist[2];

            out_48k[i * 3] = y1;
            out_48k[i * 3 + 1] = catmull_rom(y0, y1, y2, y3, 1.0 / 3.0);
            out_48k[i * 3 + 2] = catmull_rom(y0, y1, y2, y3, 2.0 / 3.0);

            self.interp_hist[0] = y1;
            self.interp_hist[1] = y2;
            self.interp_hist[2] = y3;
        }
    }
}

#[inline]
fn catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

/// Real-time streaming DPDFNet denoiser backed by ONNX Runtime.
pub struct DpdfNetDenoiser {
    model_id: String,
    session: Session,
    stft: VorbisStftProcessor,
    rate_adapter: Option<Fixed3xRateAdapter>,
    spec_in: Vec<f32>,
    state_buf: Vec<f32>,
    state_init: Vec<f32>,
    native_in: Vec<f32>,
    native_out: Vec<f32>,
    dry_48k: Vec<f32>,
    spec_input_first: bool,
    spec_output_idx: usize,
    state_output_idx: usize,
    attenuation_limit_db: f32,
    wet_mix_pct: u8,
    last_inference_ms: f32,
    avg_inference_ms: f32,
    has_timing: bool,
}

impl DpdfNetDenoiser {
    /// Load and validate a streaming DPDFNet ONNX model from disk.
    pub fn load(config: DpdfNetConfig) -> Result<Self, AudioError> {
        if !config.model_path.is_file() {
            return Err(AudioError::Denoiser(format!(
                "model file does not exist: {}",
                config.model_path.display()
            )));
        }
        let environment = ort_environment()?;

        let threads = config.intra_threads.max(1);
        let mut builder = Session::builder(environment)
            .map_err(|e| AudioError::Denoiser(format!("create ORT session builder: {e}")))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| AudioError::Denoiser(format!("set ORT opt level: {e}")))?
            .with_intra_threads(threads)
            .map_err(|e| AudioError::Denoiser(format!("set ORT intra threads: {e}")))?
            .with_inter_threads(1)
            .map_err(|e| AudioError::Denoiser(format!("set ORT inter threads: {e}")))?;
        if threads == 1 {
            // Avoid ORT spin-wait loops stealing CPU slices from real-time audio threads.
            builder = builder
                .with_config_entry("session.intra_op.allow_spinning", "0")
                .map_err(|e| AudioError::Denoiser(format!("set ORT spin config: {e}")))?;
        }
        let session = builder.commit_from_file(&config.model_path).map_err(|e| {
            AudioError::Denoiser(format!(
                "load ONNX model {}: {e}",
                config.model_path.display()
            ))
        })?;

        let inputs = session.inputs();
        if inputs.len() != 2 {
            return Err(AudioError::Denoiser(format!(
                "expected 2 ONNX inputs (spec, state_in), found {}",
                inputs.len()
            )));
        }

        let spec_in_idx = inputs
            .iter()
            .position(|i| i.name() == "spec")
            .or_else(|| {
                inputs.iter().position(
                    |i| matches!(i.dtype(), ValueType::Tensor { shape, .. } if shape.len() == 4),
                )
            })
            .ok_or_else(|| AudioError::Denoiser("could not identify 4D `spec` input".into()))?;
        let state_in_idx = if spec_in_idx == 0 { 1 } else { 0 };

        let freq_bins = match inputs[spec_in_idx].dtype() {
            ValueType::Tensor { shape, .. } if shape.len() == 4 => {
                let f = shape[2];
                if f <= 1 {
                    return Err(AudioError::Denoiser(format!(
                        "unexpected `spec` frequency bin dimension: {f}"
                    )));
                }
                f as usize
            }
            other => {
                return Err(AudioError::Denoiser(format!(
                    "unexpected `spec` input dtype: {other:?}"
                )));
            }
        };

        let n_fft = (freq_bins - 1) * 2;
        if n_fft != 960 && n_fft != 320 {
            return Err(AudioError::Denoiser(format!(
                "unsupported DPDFNet FFT size {n_fft} (expected 960 for 48 kHz or 320 for 16 kHz)"
            )));
        }

        let outputs = session.outputs();
        if outputs.len() != 2 {
            return Err(AudioError::Denoiser(format!(
                "expected 2 ONNX outputs (spec_e, state_out), found {}",
                outputs.len()
            )));
        }
        let spec_output_idx = outputs
            .iter()
            .position(|o| o.name() == "spec_e")
            .or_else(|| {
                outputs.iter().position(
                    |o| matches!(o.dtype(), ValueType::Tensor { shape, .. } if shape.len() == 4),
                )
            })
            .unwrap_or(0);
        let state_output_idx = if spec_output_idx == 0 { 1 } else { 0 };

        let shape_state_len = match inputs[state_in_idx].dtype() {
            ValueType::Tensor { shape, .. } if !shape.is_empty() && shape[0] > 0 => {
                Some(shape[0] as usize)
            }
            _ => None,
        };

        let meta = session.metadata().ok();
        let meta_state_len = meta
            .as_ref()
            .and_then(|m| m.custom("state_size"))
            .and_then(|s| s.trim().parse::<usize>().ok());

        let state_size = meta_state_len.or(shape_state_len).ok_or_else(|| {
            AudioError::Denoiser("could not determine DPDFNet `state_size`".into())
        })?;

        let mut state_init = vec![0.0_f32; state_size];
        if let Some(meta_ref) = meta.as_ref() {
            let mut offset = 0usize;
            for key in ["erb_norm_init", "spec_norm_init"] {
                if let Some(csv) = meta_ref.custom(key) {
                    let vals = parse_csv_f32(&csv)?;
                    if offset + vals.len() <= state_init.len() {
                        state_init[offset..offset + vals.len()].copy_from_slice(&vals);
                        offset += vals.len();
                    }
                }
            }
        }
        drop(meta);

        let stft = VorbisStftProcessor::new(n_fft);
        let hop = stft.hop();
        let rate_adapter = if n_fft == 320 {
            Some(Fixed3xRateAdapter::new())
        } else {
            None
        };

        Ok(Self {
            model_id: config.model_id,
            session,
            stft,
            rate_adapter,
            spec_in: vec![0.0_f32; freq_bins * 2],
            state_buf: state_init.clone(),
            state_init,
            native_in: vec![0.0_f32; hop],
            native_out: vec![0.0_f32; hop],
            dry_48k: vec![0.0_f32; DPDFNET_HOP_SAMPLES],
            spec_input_first: spec_in_idx == 0,
            spec_output_idx,
            state_output_idx,
            attenuation_limit_db: config.attenuation_limit_db.clamp(6.0, 100.0),
            wet_mix_pct: config.wet_mix_pct.min(100),
            last_inference_ms: 0.0,
            avg_inference_ms: 0.0,
            has_timing: false,
        })
    }

    #[must_use]
    pub fn last_inference_ms(&self) -> f32 {
        self.last_inference_ms
    }

    #[must_use]
    pub fn state_len(&self) -> usize {
        self.state_buf.len()
    }

    #[must_use]
    pub fn freq_bins(&self) -> usize {
        self.stft.freq_bins()
    }

    fn run_onnx_step(&mut self, hop_in: &[f32]) -> Result<(), AudioError> {
        self.stft.analyze(hop_in, &mut self.spec_in);

        let freq_bins = self.stft.freq_bins();
        let state_len = self.state_buf.len();

        let outputs = {
            let spec_val =
                TensorRef::from_array_view(([1usize, 1, freq_bins, 2], self.spec_in.as_slice()))
                    .map_err(|e| AudioError::Denoiser(format!("wrap spec tensor: {e}")))?;
            let state_val = TensorRef::from_array_view(([state_len], self.state_buf.as_slice()))
                .map_err(|e| AudioError::Denoiser(format!("wrap state tensor: {e}")))?;

            let inputs = if self.spec_input_first {
                ort::inputs![spec_val, state_val]
            } else {
                ort::inputs![state_val, spec_val]
            };

            self.session
                .run(inputs)
                .map_err(|e| AudioError::Denoiser(format!("ORT inference failed: {e}")))?
        };

        let (_, spec_e) = outputs[self.spec_output_idx]
            .try_extract_tensor::<f32>()
            .map_err(|e| AudioError::Denoiser(format!("extract spec_e: {e}")))?;
        if spec_e.len() != self.spec_in.len() {
            return Err(AudioError::Denoiser(format!(
                "unexpected spec_e length {} (expected {})",
                spec_e.len(),
                self.spec_in.len()
            )));
        }

        let (_, state_out) = outputs[self.state_output_idx]
            .try_extract_tensor::<f32>()
            .map_err(|e| AudioError::Denoiser(format!("extract state_out: {e}")))?;
        if state_out.len() != state_len {
            return Err(AudioError::Denoiser(format!(
                "unexpected state_out length {} (expected {})",
                state_out.len(),
                state_len
            )));
        }

        self.state_buf.copy_from_slice(state_out);
        self.stft.synthesize(spec_e, &mut self.native_out);
        Ok(())
    }

    fn apply_mix_and_sanitize(&self, frame: &mut [f32], dry: &[f32]) {
        let min_gain = if self.attenuation_limit_db >= 99.5 {
            0.0_f32
        } else {
            10.0_f32.powf(-self.attenuation_limit_db.clamp(6.0, 100.0) / 20.0)
        };
        let wet = f32::from(self.wet_mix_pct) / 100.0;

        for (out, &dry_s) in frame.iter_mut().zip(dry.iter()) {
            let clean = if out.is_finite() { *out } else { 0.0 };
            let limited = clean * (1.0 - min_gain) + dry_s * min_gain;
            let mixed = dry_s + wet * (limited - dry_s);
            *out = if mixed.is_finite() {
                mixed.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
    }
}

impl Denoiser for DpdfNetDenoiser {
    fn frame_samples(&self) -> usize {
        DPDFNET_HOP_SAMPLES
    }

    fn latency_ms(&self) -> f32 {
        DEFAULT_LATENCY_MS
    }

    fn process_frame(&mut self, frame: &mut [f32]) -> Result<(), AudioError> {
        if frame.len() != DPDFNET_HOP_SAMPLES {
            return Err(AudioError::InvalidFrameLength {
                got: frame.len(),
                expected: DPDFNET_HOP_SAMPLES,
            });
        }

        let started = Instant::now();
        if let Some(adapter) = self.rate_adapter.as_mut() {
            self.dry_48k.copy_from_slice(&adapter.dry_delay_48k);
            adapter.dry_delay_48k.copy_from_slice(frame);
            adapter.downsample_480_to_160(frame, &mut self.native_in);
            let input_16k = std::mem::take(&mut self.native_in);
            let res = self.run_onnx_step(&input_16k);
            self.native_in = input_16k;
            res?;
            self.rate_adapter
                .as_mut()
                .expect("checked")
                .upsample_160_to_480(&self.native_out, frame);
            self.apply_mix_and_sanitize(frame, &self.dry_48k);
        } else {
            self.run_onnx_step(frame)?;
            frame.copy_from_slice(&self.native_out);
            let dry = self.stft.delay_aligned_dry();
            self.apply_mix_and_sanitize(frame, dry);
        }

        let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
        self.last_inference_ms = elapsed_ms;
        if self.has_timing {
            self.avg_inference_ms = 0.9 * self.avg_inference_ms + 0.1 * elapsed_ms;
        } else {
            self.avg_inference_ms = elapsed_ms;
            self.has_timing = true;
        }

        Ok(())
    }

    fn reset(&mut self) {
        self.state_buf.copy_from_slice(&self.state_init);
        self.stft.reset();
        if let Some(adapter) = self.rate_adapter.as_mut() {
            adapter.reset();
        }
        self.last_inference_ms = 0.0;
        self.avg_inference_ms = 0.0;
        self.has_timing = false;
    }

    fn status(&self) -> DenoiserStatus {
        DenoiserStatus::DpdfNetActive {
            model: self.model_id.clone(),
        }
    }

    fn set_attenuation_limit_db(&mut self, limit_db: f32) {
        self.attenuation_limit_db = limit_db.clamp(6.0, 100.0);
    }

    fn set_wet_mix_pct(&mut self, wet_mix_pct: u8) {
        self.wet_mix_pct = wet_mix_pct.min(100);
    }

    fn avg_inference_ms(&self) -> f32 {
        self.avg_inference_ms
    }
}

fn parse_csv_f32(raw: &str) -> Result<Vec<f32>, AudioError> {
    raw.split(',')
        .map(|part| {
            part.trim()
                .parse::<f32>()
                .map_err(|e| AudioError::Denoiser(format!("invalid metadata float '{part}': {e}")))
        })
        .collect()
}
