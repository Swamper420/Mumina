//! Typed `ClientSettings` <-> Slint `SettingsData` mapping. Combo boxes are indices into the
//! fixed option lists below (or the live device / model lists).

use mumina_client_core::{
    AudioDeviceInfo, AudioDeviceInventory, ClientSettings, CodecPreference, DenoiserBackend,
    DeviceChoice, EncoderPreference, LinuxHotkeyMode, OpusFrameDurationMs, VoiceActivationMode,
    VoiceRedundancyMode,
};

use crate::SettingsData;

/// Screen-share resolution presets (width, height, label).
pub const RESOLUTIONS: [(u16, u16, &str); 6] = [
    (854, 480, "480p (854x480)"),
    (1280, 720, "720p (1280x720)"),
    (1600, 900, "900p (1600x900)"),
    (1920, 1080, "1080p (1920x1080)"),
    (2560, 1440, "1440p (2560x1440)"),
    (3840, 2160, "4K (3840x2160)"),
];

/// Selectable DPDFNet models (id, label).
#[cfg(target_os = "android")]
pub const DPDFNET_MODELS: [(&str, &str); 3] = [
    (
        "dpdfnet_baseline",
        "DPDFNet baseline (16 kHz, default, lightest)",
    ),
    ("dpdfnet2_48khz_hr", "DPDFNet-2 48 kHz HR (heavier)"),
    (
        "dpdfnet8_48khz_hr",
        "DPDFNet-8 48 kHz HR (strongest, heaviest)",
    ),
];

/// Selectable DPDFNet models (id, label).
#[cfg(not(target_os = "android"))]
pub const DPDFNET_MODELS: [(&str, &str); 3] = [
    ("dpdfnet2_48khz_hr", "DPDFNet-2 48 kHz HR (default, fast)"),
    (
        "dpdfnet8_48khz_hr",
        "DPDFNet-8 48 kHz HR (stronger, slower)",
    ),
    ("dpdfnet_baseline", "DPDFNet baseline (16 kHz, lightest)"),
];

pub const LOG_LEVELS: [&str; 5] = ["error", "warn", "info", "debug", "trace"];

/// Device combo entries: "System Default" followed by every device.
pub fn device_labels(devices: &[AudioDeviceInfo]) -> Vec<String> {
    let mut v = vec!["System Default".to_string()];
    v.extend(devices.iter().map(|d| {
        if d.is_default {
            format!("{} (default)", d.label)
        } else {
            d.label.clone()
        }
    }));
    v
}

/// Position in the combo box: 0 is "System Default".
fn device_index(devices: &[AudioDeviceInfo], choice: Option<&DeviceChoice>) -> i32 {
    choice
        .and_then(|choice| {
            let by_id = devices.iter().position(|d| d.id == choice.id);
            by_id.or_else(|| devices.iter().position(|d| d.name == choice.name))
        })
        .and_then(|i| i32::try_from(i + 1).ok())
        .unwrap_or(0)
}

fn device_choice(devices: &[AudioDeviceInfo], index: i32) -> Option<DeviceChoice> {
    let i = usize::try_from(index).ok()?.checked_sub(1)?;
    devices.get(i).map(AudioDeviceInfo::choice)
}

/// `devices` with the chosen ones, even if they aren't connected now. Without them the list would
/// claim that the system default is chosen.
pub fn with_chosen(
    mut devices: AudioDeviceInventory,
    settings: &ClientSettings,
) -> AudioDeviceInventory {
    // Android chooses by itself and lists nothing.
    if cfg!(target_os = "android") {
        return devices;
    }
    for (list, choice) in [
        (&mut devices.inputs, &settings.input_device),
        (&mut devices.outputs, &settings.output_device),
    ] {
        if let Some(choice) = choice
            && device_index(list, Some(choice)) == 0
        {
            list.push(AudioDeviceInfo {
                id: choice.id.clone(),
                label: format!("{} (not connected)", choice.name),
                name: choice.name.clone(),
                is_default: false,
            });
        }
    }
    devices
}

pub fn remap_devices(
    data: &mut SettingsData,
    old: &AudioDeviceInventory,
    new: &AudioDeviceInventory,
) {
    data.input_device = device_index(
        &new.inputs,
        device_choice(&old.inputs, data.input_device).as_ref(),
    );
    data.output_device = device_index(
        &new.outputs,
        device_choice(&old.outputs, data.output_device).as_ref(),
    );
}

fn resolution_index(w: u16, h: u16) -> i32 {
    RESOLUTIONS
        .iter()
        .position(|(rw, rh, _)| *rw == w && *rh == h)
        .or_else(|| {
            // Unknown size: the closest preset by height.
            RESOLUTIONS
                .iter()
                .enumerate()
                .min_by_key(|(_, (_, rh, _))| rh.abs_diff(h))
                .map(|(i, _)| i)
        })
        .and_then(|i| i32::try_from(i).ok())
        .unwrap_or(3)
}

fn clamp_u16(v: f32) -> u16 {
    // Saturating float -> int casts are exactly what a UI number box needs.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = v.round().clamp(0.0, f32::from(u16::MAX)) as u16;
    out
}

fn clamp_u8(v: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = v.round().clamp(0.0, 255.0) as u8;
    out
}

fn clamp_u32(v: f32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = v.round().max(0.0) as u32;
    out
}

#[allow(clippy::cast_precision_loss)] // UI values are small.
fn f(v: u32) -> f32 {
    v as f32
}

pub fn to_data(s: &ClientSettings, devices: &AudioDeviceInventory) -> SettingsData {
    SettingsData {
        nickname: s.nickname.clone().into(),
        device_label: s.device_label.clone().into(),
        advanced_mode: s.advanced_mode,
        input_device: device_index(&devices.inputs, s.input_device.as_ref()),
        output_device: device_index(&devices.outputs, s.output_device.as_ref()),
        input_volume: f32::from(s.input_volume_pct),
        output_volume: f32::from(s.output_volume_pct),
        voice_normalization: s.voice_normalization_enabled,
        voice_mode: i32::from(s.voice_mode == VoiceActivationMode::VoiceActivity),
        ptt_hotkey: s.ptt_hotkey.clone().into(),
        vad_sensitivity: s.vad_sensitivity_db,
        noise_suppression: s.noise_suppression_enabled,
        echo_cancellation: s.echo_cancellation,
        auto_install_models: s.auto_install_models,
        auto_check_updates: s.auto_check_updates,
        desktop_notifications: s.desktop_notifications,
        sound_cues: s.sound_cues,
        classic_sounds: s.classic_sounds,
        sample_rate: i32::from(s.preferred_sample_rate_hz == 44_100),
        audio_buffer_ms: f32::from(s.audio_buffer_ms),
        wasapi_exclusive: s.wasapi_exclusive_mode,
        high_pass_hz: f32::from(s.high_pass_filter_hz),
        soft_limiter: s.soft_limiter_enabled,
        norm_target: s.voice_normalization_target_dbfs,
        norm_max_boost: s.voice_normalization_max_boost_db,
        denoiser_backend: i32::from(s.denoiser_backend == DenoiserBackend::Bypass),
        dpdfnet_model: DPDFNET_MODELS
            .iter()
            .position(|(id, _)| *id == s.dpdfnet_model)
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(0),
        attenuation_limit: s.dpdfnet_attenuation_limit_db,
        wet_mix: f32::from(s.dpdfnet_wet_mix_pct),
        vad_open: s.vad_open_threshold_db,
        vad_close: s.vad_close_threshold_db,
        vad_hold: f(s.vad_hold_ms),
        vad_release: f(s.vad_release_ms),
        ptt_release_delay: f(s.ptt_release_delay_ms),
        linux_hotkey_mode: match s.linux_hotkey_mode {
            LinuxHotkeyMode::Auto => 0,
            LinuxHotkeyMode::WaylandPortal => 1,
            LinuxHotkeyMode::X11 => 2,
            LinuxHotkeyMode::Evdev => 3,
        },
        opus_frame: match s.opus_frame_duration {
            OpusFrameDurationMs::Ms10 => 0,
            OpusFrameDurationMs::Ms20 => 1,
            OpusFrameDurationMs::Ms40 => 2,
        },
        opus_bitrate: f32::from(s.opus_bitrate_kbps),
        opus_vbr: s.opus_vbr,
        opus_fec: s.opus_inband_fec,
        opus_loss: f32::from(s.opus_expected_packet_loss_pct),
        opus_dtx: s.opus_dtx,
        voice_redundancy: i32::from(s.voice_redundancy.as_u8()),
        jitter_min: f32::from(s.jitter_min_ms),
        jitter_max: f32::from(s.jitter_max_ms),
        keepalive: f32::from(s.quic_keepalive_secs),
        max_datagram: f32::from(s.max_datagram_bytes),
        reconnect_backoff: f32::from(s.reconnect_max_backoff_secs),
        telemetry_overlay: s.show_telemetry_overlay,
        upload_speed_limit: f(s.upload_speed_limit_kib_s),
        download_speed_limit: f(s.download_speed_limit_kib_s),
        share_resolution: resolution_index(s.screen_share_max_width, s.screen_share_max_height),
        share_fps: f32::from(s.screen_share_fps),
        share_jpeg_quality: f32::from(s.screen_share_jpeg_quality),
        share_tile_delta: s.screen_share_tile_delta,
        share_codec: i32::from(s.screen_share_codec == CodecPreference::Jpeg),
        share_encoder: match s.screen_share_encoder {
            EncoderPreference::Auto => 0,
            EncoderPreference::HardwareOnly => 1,
            EncoderPreference::SoftwareOnly => 2,
        },
        share_forced_encoder: s.screen_share_forced_encoder.clone().into(),
        share_bitrate: f(s.screen_share_bitrate_kbps),
        share_abr: s.screen_share_adaptive_bitrate,
        share_keyframe: f32::from(s.screen_share_keyframe_interval_secs),
        share_low_latency: s.screen_share_low_latency,
        share_audio: s.screen_share_audio,
        hw_decode: s.video_hardware_decode,
        log_level: LOG_LEVELS
            .iter()
            .position(|l| l.eq_ignore_ascii_case(&s.log_level))
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(2),
    }
}

/// Apply the edited draft onto `base` (fields the dialog does not show are kept).
pub fn from_data(
    d: &SettingsData,
    base: &ClientSettings,
    devices: &AudioDeviceInventory,
) -> ClientSettings {
    let mut s = base.clone();
    s.nickname = d.nickname.trim().to_string();
    s.device_label = d.device_label.trim().to_string();
    s.advanced_mode = d.advanced_mode;
    s.input_device = device_choice(&devices.inputs, d.input_device);
    s.output_device = device_choice(&devices.outputs, d.output_device);
    s.input_volume_pct = clamp_u16(d.input_volume);
    s.output_volume_pct = clamp_u16(d.output_volume);
    s.voice_normalization_enabled = d.voice_normalization;
    s.voice_mode = if d.voice_mode == 1 {
        VoiceActivationMode::VoiceActivity
    } else {
        VoiceActivationMode::PushToTalk
    };
    s.ptt_hotkey = d.ptt_hotkey.to_string();
    s.vad_sensitivity_db = d.vad_sensitivity;
    s.noise_suppression_enabled = d.noise_suppression;
    s.echo_cancellation = d.echo_cancellation;
    s.auto_install_models = d.auto_install_models;
    s.auto_check_updates = d.auto_check_updates;
    s.desktop_notifications = d.desktop_notifications;
    s.sound_cues = d.sound_cues;
    s.classic_sounds = d.classic_sounds;
    s.preferred_sample_rate_hz = if d.sample_rate == 1 { 44_100 } else { 48_000 };
    s.audio_buffer_ms = clamp_u16(d.audio_buffer_ms);
    s.wasapi_exclusive_mode = d.wasapi_exclusive;
    s.high_pass_filter_hz = clamp_u16(d.high_pass_hz);
    s.soft_limiter_enabled = d.soft_limiter;
    s.voice_normalization_target_dbfs = d.norm_target;
    s.voice_normalization_max_boost_db = d.norm_max_boost;
    s.denoiser_backend = if d.denoiser_backend == 1 {
        DenoiserBackend::Bypass
    } else {
        DenoiserBackend::DpdfNet
    };
    if let Some((id, _)) = usize::try_from(d.dpdfnet_model)
        .ok()
        .and_then(|i| DPDFNET_MODELS.get(i))
    {
        s.dpdfnet_model = (*id).to_string();
    }
    s.dpdfnet_attenuation_limit_db = d.attenuation_limit;
    s.dpdfnet_wet_mix_pct = clamp_u8(d.wet_mix);
    s.vad_open_threshold_db = d.vad_open;
    s.vad_close_threshold_db = d.vad_close;
    s.vad_hold_ms = clamp_u32(d.vad_hold);
    s.vad_release_ms = clamp_u32(d.vad_release);
    s.ptt_release_delay_ms = clamp_u32(d.ptt_release_delay);
    s.linux_hotkey_mode = match d.linux_hotkey_mode {
        1 => LinuxHotkeyMode::WaylandPortal,
        2 => LinuxHotkeyMode::X11,
        3 => LinuxHotkeyMode::Evdev,
        _ => LinuxHotkeyMode::Auto,
    };
    s.opus_frame_duration = match d.opus_frame {
        0 => OpusFrameDurationMs::Ms10,
        2 => OpusFrameDurationMs::Ms40,
        _ => OpusFrameDurationMs::Ms20,
    };
    s.opus_bitrate_kbps = clamp_u16(d.opus_bitrate);
    s.opus_vbr = d.opus_vbr;
    s.opus_inband_fec = d.opus_fec;
    s.opus_expected_packet_loss_pct = clamp_u8(d.opus_loss);
    s.opus_dtx = d.opus_dtx;
    s.voice_redundancy =
        VoiceRedundancyMode::from_u8(u8::try_from(d.voice_redundancy).unwrap_or(0));
    s.jitter_min_ms = clamp_u16(d.jitter_min);
    s.jitter_max_ms = clamp_u16(d.jitter_max);
    s.quic_keepalive_secs = clamp_u16(d.keepalive);
    s.max_datagram_bytes = clamp_u16(d.max_datagram);
    s.reconnect_max_backoff_secs = clamp_u16(d.reconnect_backoff);
    s.show_telemetry_overlay = d.telemetry_overlay;
    s.upload_speed_limit_kib_s = clamp_u32(d.upload_speed_limit);
    s.download_speed_limit_kib_s = clamp_u32(d.download_speed_limit);
    if let Some((w, h, _)) = usize::try_from(d.share_resolution)
        .ok()
        .and_then(|i| RESOLUTIONS.get(i))
        && resolution_index(base.screen_share_max_width, base.screen_share_max_height)
            != d.share_resolution
    {
        s.screen_share_max_width = *w;
        s.screen_share_max_height = *h;
    }
    s.screen_share_fps = clamp_u8(d.share_fps);
    s.screen_share_jpeg_quality = clamp_u8(d.share_jpeg_quality);
    s.screen_share_tile_delta = d.share_tile_delta;
    s.screen_share_codec = if d.share_codec == 1 {
        CodecPreference::Jpeg
    } else {
        CodecPreference::H264
    };
    s.screen_share_encoder = match d.share_encoder {
        1 => EncoderPreference::HardwareOnly,
        2 => EncoderPreference::SoftwareOnly,
        _ => EncoderPreference::Auto,
    };
    s.screen_share_forced_encoder = d.share_forced_encoder.trim().to_string();
    s.screen_share_bitrate_kbps = clamp_u32(d.share_bitrate);
    s.screen_share_adaptive_bitrate = d.share_abr;
    s.screen_share_keyframe_interval_secs = clamp_u16(d.share_keyframe);
    s.screen_share_low_latency = d.share_low_latency;
    s.screen_share_audio = d.share_audio;
    s.video_hardware_decode = d.hw_decode;
    if let Some(level) = usize::try_from(d.log_level)
        .ok()
        .and_then(|i| LOG_LEVELS.get(i))
    {
        s.log_level = (*level).to_string();
    }
    s
}

/// Only commit actual edits. In particular, a device missing from the
/// inventory displays as default and must survive unrelated edits.
pub fn apply_edits(
    current: &mut ClientSettings,
    before: &SettingsData,
    after: &SettingsData,
    devices: &AudioDeviceInventory,
) {
    let old = from_data(before, current, devices);
    let new = from_data(after, current, devices);
    macro_rules! copy_changes {
        ($($field:ident),* $(,)?) => {
            $(if old.$field != new.$field { current.$field = new.$field; })*
        };
    }
    copy_changes!(
        nickname,
        device_label,
        advanced_mode,
        input_device,
        output_device,
        input_volume_pct,
        output_volume_pct,
        voice_normalization_enabled,
        voice_mode,
        ptt_hotkey,
        vad_sensitivity_db,
        noise_suppression_enabled,
        echo_cancellation,
        auto_install_models,
        auto_check_updates,
        desktop_notifications,
        sound_cues,
        classic_sounds,
        preferred_sample_rate_hz,
        audio_buffer_ms,
        wasapi_exclusive_mode,
        high_pass_filter_hz,
        soft_limiter_enabled,
        voice_normalization_target_dbfs,
        voice_normalization_max_boost_db,
        denoiser_backend,
        dpdfnet_model,
        dpdfnet_attenuation_limit_db,
        dpdfnet_wet_mix_pct,
        vad_open_threshold_db,
        vad_close_threshold_db,
        vad_hold_ms,
        vad_release_ms,
        ptt_release_delay_ms,
        linux_hotkey_mode,
        opus_frame_duration,
        opus_bitrate_kbps,
        opus_vbr,
        opus_inband_fec,
        opus_expected_packet_loss_pct,
        opus_dtx,
        voice_redundancy,
        jitter_min_ms,
        jitter_max_ms,
        quic_keepalive_secs,
        max_datagram_bytes,
        reconnect_max_backoff_secs,
        show_telemetry_overlay,
        upload_speed_limit_kib_s,
        download_speed_limit_kib_s,
        screen_share_max_width,
        screen_share_max_height,
        screen_share_fps,
        screen_share_jpeg_quality,
        screen_share_tile_delta,
        screen_share_codec,
        screen_share_encoder,
        screen_share_forced_encoder,
        screen_share_bitrate_kbps,
        screen_share_adaptive_bitrate,
        screen_share_keyframe_interval_secs,
        screen_share_low_latency,
        screen_share_audio,
        video_hardware_decode,
        log_level
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_settings() {
        let base = ClientSettings::default();
        let devices = AudioDeviceInventory::default();
        let data = to_data(&base, &devices);
        let back = from_data(&data, &base, &devices);
        assert_eq!(
            serde_json::to_value(&back).unwrap(),
            serde_json::to_value(&base).unwrap()
        );
    }

    #[test]
    fn filter_edit_preserves_concurrent_changes_and_unavailable_devices() {
        let devices = AudioDeviceInventory::default();
        let mut current = ClientSettings {
            input_device: Some(DeviceChoice::legacy("unplugged")),
            ..ClientSettings::default()
        };
        let before = to_data(&current, &devices);
        let mut after = before.clone();
        after.denoiser_backend = 1;
        current.output_volume_pct = 37;
        current.upload_speed_limit_kib_s = 123;
        current.bookmarks.clear();
        let mut expected = current.clone();
        expected.denoiser_backend = DenoiserBackend::Bypass;
        apply_edits(&mut current, &before, &after, &devices);
        assert_eq!(current, expected);
    }

    #[test]
    fn an_unplugged_choice_is_shown_and_can_be_replaced() {
        let device = |id: &str, name: &str| AudioDeviceInfo {
            id: id.into(),
            label: name.into(),
            name: name.into(),
            is_default: false,
        };
        let settings = ClientSettings {
            input_device: Some(device("b", "Headset").choice()),
            ..ClientSettings::default()
        };
        let connected = AudioDeviceInventory {
            inputs: vec![device("a", "Webcam")],
            outputs: Vec::new(),
        };
        let shown = with_chosen(connected.clone(), &settings);
        assert_eq!(
            device_labels(&shown.inputs),
            ["System Default", "Webcam", "Headset (not connected)"]
        );
        let before = to_data(&settings, &shown);
        assert_eq!(before.input_device, 2);
        for (index, expected) in [(0, None), (1, Some(connected.inputs[0].choice()))] {
            let mut after = before.clone();
            after.input_device = index;
            let mut edited = settings.clone();
            apply_edits(&mut edited, &before, &after, &shown);
            assert_eq!(edited.input_device, expected);
        }
        // Plugged in again, it is the same choice in another place of the list.
        let mut data = before;
        let back = AudioDeviceInventory {
            inputs: vec![device("b", "Headset"), device("a", "Webcam")],
            outputs: Vec::new(),
        };
        remap_devices(&mut data, &shown, &with_chosen(back, &settings));
        assert_eq!(data.input_device, 1);
    }

    #[test]
    fn edits_apply() {
        let base = ClientSettings::default();
        let devices = AudioDeviceInventory::default();
        let mut data = to_data(&base, &devices);
        data.classic_sounds = true;
        data.voice_mode = i32::from(base.voice_mode == VoiceActivationMode::PushToTalk);
        data.share_resolution = 1;
        data.log_level = 4;
        data.opus_bitrate = 96.4;
        let s = from_data(&data, &base, &devices);
        assert!(s.classic_sounds);
        let mut reopened = to_data(&s, &devices);
        assert!(reopened.classic_sounds);
        reopened.classic_sounds = false;
        let restored = from_data(&reopened, &s, &devices);
        assert!(!restored.classic_sounds);
        assert!(restored.sound_cues);
        assert_ne!(s.voice_mode, base.voice_mode);
        assert_eq!(
            (s.screen_share_max_width, s.screen_share_max_height),
            (1280, 720)
        );
        assert_eq!(s.log_level, "trace");
        assert_eq!(s.opus_bitrate_kbps, 96);
    }
}
