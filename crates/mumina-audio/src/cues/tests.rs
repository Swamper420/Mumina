use std::path::PathBuf;
use std::sync::Arc;

use super::bank::bundled;
use super::*;
use crate::opus_codec::StereoOpusEncoder;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-cues-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn put(&self, name: &str, clip: &SoundClip) {
        std::fs::write(self.0.join(name), clip.encode().unwrap()).unwrap();
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tone(hz: f32, seconds: f32, amp: f32) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (seconds * 48_000.0) as usize;
    (0..n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 / 48_000.0;
            amp * (std::f32::consts::TAU * hz * t).sin()
        })
        .collect()
}

fn clip(hz: f32, seconds: f32) -> SoundClip {
    SoundClip::from_mono(&tone(hz, seconds, 0.3)).unwrap()
}

fn packed(cue: SoundCue, take: Option<u8>, clip: &SoundClip) -> PackClip {
    PackClip {
        cue,
        take,
        ogg_opus: clip.encode().unwrap().into(),
    }
}

/// The pitch of a tone, from its zero crossings.
fn pitch(pcm: &[f32]) -> f32 {
    let left: Vec<f32> = pcm.iter().step_by(2).copied().collect();
    let mid = &left[left.len() / 4..left.len() * 3 / 4];
    let crossings = mid.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    #[allow(clippy::cast_precision_loss)]
    let hz = crossings as f32 * 48_000.0 / mid.len() as f32;
    hz
}

fn assert_pitch(sound: &CueSound, hz: f32) {
    let got = pitch(&sound.pcm);
    assert!((got - hz).abs() < hz * 0.05, "{got} Hz instead of {hz}");
}

#[test]
fn cues_keep_their_numbers_names_and_places() {
    for (i, cue) in SoundCue::ALL.into_iter().enumerate() {
        assert_eq!(cue as usize, i);
        assert_eq!(SoundCue::from_stem(cue.file_stem()), Some(cue));
        assert!(
            cue.file_stem()
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        );
    }
    assert_eq!(SoundCue::from_stem("../../etc/passwd"), None);
    let mut listed: Vec<usize> = SOUND_GROUPS
        .iter()
        .flat_map(|g| g.cues)
        .map(|&c| c as usize)
        .collect();
    listed.sort_unstable();
    let every: Vec<usize> = SoundCue::ALL
        .into_iter()
        .filter(|c| *c != SoundCue::SaveSettings)
        .map(|c| c as usize)
        .collect();
    assert_eq!(listed, every, "each cue is listed exactly once");
}

/// Stands in for the app's own sounds, louder than the bundled ones.
fn app_synth(_: SoundCue) -> Vec<f32> {
    let mut pcm = tone(440.0, 0.5, 0.9);
    pcm.push(0.0);
    pcm
}

#[test]
fn app_synthesised_cues_are_levelled_and_silent_without_a_synth() {
    let cue = SoundCue::ChickenVictory;
    assert!(SoundBank::new(None).sound(cue, false).pcm.is_empty());
    let bank = SoundBank::new(None).with_synth(app_synth);
    assert_eq!(bank.origin(cue), SoundOrigin::Bundled);
    let sound = bank.sound(cue, false);
    assert_pitch(&sound, 440.0);
    let peak = sound.pcm.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!((peak - 0.45).abs() < 1e-3, "peak {peak}");
}

#[test]
fn bundled_sounds_are_click_free_and_evenly_loud() {
    for cue in SoundCue::ALL {
        for (classic, minimum) in [(true, 7_680), (false, 7_200)] {
            for take in 0..cue.variant_count() {
                let pcm = bundled(cue, take, classic, Some(app_synth));
                assert_eq!(pcm.len() % 2, 0);
                let frames = pcm.len() / 2;
                assert!(
                    (minimum..=192_000).contains(&frames),
                    "{cue:?}[{take}] unexpected frame length {frames}"
                );
                assert!(pcm.iter().all(|s| s.is_finite()));
                let peak = pcm.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
                assert!(
                    peak > 0.15 && peak <= 0.70,
                    "{cue:?}[{take}] peak {peak} out of normalized range"
                );
                let energy: f32 = pcm.iter().map(|s| s * s).sum();
                assert!(energy > 0.5, "{cue:?}[{take}] is too quiet");
                let ends = [pcm[0], pcm[1], pcm[pcm.len() - 2], pcm[pcm.len() - 1]];
                assert!(
                    ends.iter().all(|s| s.abs() < 0.01),
                    "{cue:?}[{take}] clicks: {ends:?}"
                );
            }
        }
    }
}

#[test]
fn takes_differ_and_never_repeat_back_to_back() {
    let bank = SoundBank::new(None);
    let mut checked = 0;
    for cue in SoundCue::ALL.into_iter().filter(|c| c.variant_count() > 1) {
        checked += 1;
        let first = bundled(cue, 0, false, None);
        let second = bundled(cue, 1, false, None);
        let common = first.len().min(second.len());
        let diff: f32 = first
            .iter()
            .zip(&second)
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        #[allow(clippy::cast_precision_loss)]
        let rms = (diff / common as f32).sqrt();
        assert!(rms > 0.005, "{cue:?} takes are nearly identical");
        let mut last = bank.sound(cue, false);
        for _ in 0..12 {
            let next = bank.sound(cue, false);
            assert!((0.95..=1.05).contains(&next.gain));
            assert!(!Arc::ptr_eq(&next.pcm, &last.pcm), "{cue:?} repeated");
            last = next;
        }
    }
    assert!(checked >= 3, "expected cues with several takes");
}

#[test]
fn own_files_beat_the_pack_and_the_pack_beats_the_bundled_set() {
    let dir = Dir::new("precedence");
    let bank = SoundBank::new(Some(dir.0.clone()));
    let cue = SoundCue::ChatSend;
    let plain = bank.sound(cue, false);
    assert_eq!(bank.origin(cue), SoundOrigin::Bundled);
    assert!(bank.custom_clips(cue).unwrap().is_empty());

    bank.set_pack(vec![packed(cue, None, &clip(500.0, 0.4))]);
    assert_eq!(bank.origin(cue), SoundOrigin::Pack);
    assert_pitch(&bank.sound(cue, false), 500.0);
    assert_pitch(&bank.sound(cue, true), 500.0);

    // A new file is heard once the bank is told, without a restart.
    dir.put("chat_send.opus", &clip(900.0, 0.4));
    assert_pitch(&bank.sound(cue, false), 500.0);
    bank.reload(cue);
    assert_eq!(bank.origin(cue), SoundOrigin::Own);
    assert_pitch(&bank.sound(cue, false), 900.0);
    let file = std::fs::read(dir.0.join("chat_send.opus")).unwrap();
    assert_eq!(*bank.custom_clips(cue).unwrap()[0].ogg_opus, *file);

    std::fs::remove_file(dir.0.join("chat_send.opus")).unwrap();
    bank.reload(cue);
    assert_pitch(&bank.sound(cue, false), 500.0);
    bank.set_pack(Vec::new());
    assert_eq!(bank.origin(cue), SoundOrigin::Bundled);
    assert_eq!(bank.sound(cue, false).pcm, plain.pcm);
}

#[test]
fn a_single_take_can_be_replaced_and_broken_files_are_skipped() {
    let dir = Dir::new("takes");
    let bank = SoundBank::new(Some(dir.0.clone()));
    let cue = SoundCue::Fail;
    dir.put("fail_1.opus", &clip(700.0, 0.3));
    std::fs::write(dir.0.join("fail_0.wav"), b"RIFFnonsense").unwrap();
    std::fs::write(dir.0.join("fail.opus"), b"OggS").unwrap();
    let takes = bank.custom_clips(cue).unwrap();
    assert_eq!(takes.len(), 1);
    assert_eq!(takes[0].take, Some(1));
    // A file for the whole cue covers the other take.
    dir.put("fail.opus", &clip(300.0, 0.3));
    bank.reload(cue);
    let takes = bank.custom_clips(cue).unwrap();
    assert_eq!(
        takes.iter().map(|t| t.take).collect::<Vec<_>>(),
        [Some(0), Some(1)]
    );
    // One file for everything is one sound.
    std::fs::remove_file(dir.0.join("fail_1.opus")).unwrap();
    bank.reload(cue);
    let takes = bank.custom_clips(cue).unwrap();
    assert_eq!(takes.len(), 1);
    assert_eq!(takes[0].take, None);
}

#[test]
fn changing_a_sound_leaves_a_playing_one_alone() {
    let dir = Dir::new("hot");
    dir.put("ui_click.opus", &clip(400.0, 0.5));
    let bank = SoundBank::new(Some(dir.0.clone()));
    let mut mixer = CueMixer::new();
    let mut old = bank.sound(SoundCue::UiClick, false);
    old.gain = 1.0;
    let weak = Arc::downgrade(&old.pcm);
    let expected = Arc::clone(&old.pcm);
    mixer.play(old);
    let mut head = vec![0.0; 4_800];
    mixer.mix_into_stereo(&mut head, 1.0);

    dir.put("ui_click.opus", &clip(1_200.0, 0.2));
    bank.reload(SoundCue::UiClick);
    assert_pitch(&bank.sound(SoundCue::UiClick, false), 1_200.0);

    let mut tail = vec![0.0; expected.len() - head.len()];
    mixer.mix_into_stereo(&mut tail, 1.0);
    assert_eq!(head, expected[..head.len()]);
    assert_eq!(tail, expected[head.len()..]);
    assert!(!mixer.is_active());
    drop(expected);
    assert!(weak.upgrade().is_none(), "the old sound is released");
}

#[test]
fn recordings_are_trimmed_levelled_and_capped() {
    let mut take: Vec<f32> = tone(90.0, 1.0, 0.0008);
    take.extend(tone(440.0, 0.8, 0.05));
    take.extend(tone(90.0, 1.0, 0.0008));
    let clip = SoundClip::from_mono(&take).unwrap();
    assert!((0.8..1.0).contains(&clip.seconds()), "{}", clip.seconds());
    let peak = clip.pcm().iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!((0.55..=0.61).contains(&peak), "peak {peak}");
    assert!(!clip.truncated());
    assert_eq!(clip.peaks(40).len(), 40);
    assert!(clip.peaks(40).iter().all(|p| (0.0..=1.0).contains(p)));

    assert!(SoundClip::from_mono(&[]).is_none());
    assert!(SoundClip::from_mono(&vec![0.0; 48_000]).is_none());
    assert!(SoundClip::from_mono(&[f32::NAN; 4_800]).is_none());

    let long = SoundClip::from_mono(&tone(440.0, 12.0, 0.4)).unwrap();
    assert!(long.truncated());
    assert!((long.seconds() - 10.0).abs() < 0.01);
}

#[test]
fn an_encoded_sound_comes_back_the_same() {
    let clip = SoundClip::from_stereo(
        tone(440.0, 1.25, 0.4)
            .iter()
            .zip(tone(660.0, 1.25, 0.2))
            .flat_map(|(l, r)| [*l, r])
            .collect(),
    )
    .unwrap();
    let ogg = clip.encode().unwrap();
    assert!(ogg.len() < 40_000, "{} bytes", ogg.len());
    let back = SoundClip::from_encoded(&ogg).unwrap();
    assert_eq!(back.pcm().len(), clip.pcm().len());
    let error: f32 = back
        .pcm()
        .iter()
        .zip(clip.pcm().iter())
        .map(|(a, b)| (a - b) * (a - b))
        .sum();
    let signal: f32 = clip.pcm().iter().map(|s| s * s).sum();
    assert!(error < signal * 0.05, "error {error} of {signal}");
    // The longest sound still fits in a pack.
    #[allow(clippy::cast_precision_loss)]
    let noise: Vec<f32> = (0..480_000_u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 8) as f32 / 16_777_216.0 - 0.5)
        .collect();
    let long = SoundClip::from_mono(&noise).unwrap().encode().unwrap();
    assert!(long.len() <= MAX_SOUND_BYTES, "{} bytes", long.len());
    assert!(SoundClip::from_encoded(&long).is_ok());
}

#[test]
fn hostile_clips_are_refused_before_they_grow() {
    let good = clip(440.0, 1.0).encode().unwrap();
    assert!(SoundClip::from_encoded(&[]).is_err());
    assert!(SoundClip::from_encoded(b"RIFF....WAVE").is_err());
    assert!(SoundClip::from_encoded(&vec![0; MAX_SOUND_BYTES + 1]).is_err());
    for cut in [20, 60, 100, good.len() / 2] {
        let _ = SoundClip::from_encoded(&good[..cut]);
    }
    for at in (0..good.len()).step_by(7) {
        let mut bad = good.clone();
        bad[at] ^= 0x5a;
        let _ = SoundClip::from_encoded(&bad);
    }
    // A minute of silence squeezed into a few kilobytes.
    let mut encoder = StereoOpusEncoder::new(crate::OpusMusicConfig::default()).unwrap();
    let mut buf = [0; 4_000];
    let n = encoder.encode_frame(&[0.0; 1_920], &mut buf).unwrap();
    let packets = vec![buf[..n.min(3)].to_vec(); 60 * 50];
    let bomb = ogg::mux(&packets, 312, 60 * 48_000);
    assert!(bomb.len() < 30_000);
    let err = SoundClip::from_encoded(&bomb).unwrap_err().to_string();
    assert!(err.contains("too long"), "{err}");
    // Files are cut instead.
    assert!(SoundClip::decode_file(&bomb).unwrap().len() <= 15 * 96_000);
}

#[test]
fn wav_decoder_supports_16bit_mono_and_resamples_to_48k_stereo() {
    // A minimal 24 kHz 16-bit mono WAV (480 samples = 20 ms -> 960 stereo frames at 48 kHz).
    let samples: Vec<u8> = (0..480_u16)
        .flat_map(|i| {
            let s = (std::f32::consts::TAU * 440.0 * f32::from(i) / 24_000.0).sin();
            #[allow(clippy::cast_possible_truncation)]
            let v = (s * 16_000.0) as i16;
            v.to_le_bytes()
        })
        .collect();
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&996_u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&24_000_u32.to_le_bytes());
    wav.extend_from_slice(&48_000_u32.to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&960_u32.to_le_bytes());
    wav.extend(samples);

    let decoded = codec::decode_wav_stereo(&wav, 48_000).unwrap();
    assert!(!decoded.truncated);
    let frames = decoded.pcm.len() / 2;
    assert!((940..=980).contains(&frames), "{frames} frames");
    let peak = decoded.pcm.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
    assert!(peak > 0.3 && peak < 0.7, "unexpected peak {peak}");

    let cut = codec::decode_wav_stereo(&wav, 240).unwrap();
    assert!(cut.truncated && cut.pcm.len() <= 480);
}

#[test]
fn mixer_plays_polyphonically_and_replaces_the_oldest() {
    let mut mixer = CueMixer::new();
    assert!(!mixer.is_active());
    let mono: Arc<[f32]> = tone(440.0, 0.3, 0.1).into();
    mixer.play(CueSound::mono(Arc::from(Vec::new())));
    assert!(!mixer.is_active(), "empty clips are ignored");
    mixer.play(CueSound::mono(Arc::clone(&mono)));
    let mut buf = vec![0.0_f32; 960];
    mixer.mix_into_stereo(&mut buf, 1.0);
    assert!(buf.as_chunks::<2>().0.iter().all(|p| p[0] == p[1]));
    assert!(buf.iter().any(|s| *s != 0.0));
    let first = Arc::downgrade(&mono);
    drop(mono);
    // Twelve more push out the first one.
    let stereo: Arc<[f32]> = clip(300.0, 0.2).pcm();
    for _ in 0..12 {
        mixer.play(CueSound::stereo(Arc::clone(&stereo), 0.5));
    }
    assert!(first.upgrade().is_none());
    let mut frames = 0;
    while mixer.is_active() {
        buf.fill(0.0);
        mixer.mix_into_stereo(&mut buf, 1.0);
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        frames += 1;
        assert!(frames < 40, "sounds end");
    }
    assert_eq!(Arc::strong_count(&stereo), 1);
}
