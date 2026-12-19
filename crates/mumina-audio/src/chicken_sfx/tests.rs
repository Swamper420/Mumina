use super::ChickenSfx;

fn peak(pcm: &[f32]) -> f32 {
    pcm.iter().fold(0.0f32, |m, x| m.max(x.abs()))
}

#[test]
fn every_chicken_sfx_is_finite_bounded_and_click_free() {
    for sfx in ChickenSfx::ALL {
        for variant in 0..3 {
            let pcm = sfx.synthesize(variant);
            let secs = pcm.len() as f32 / 48_000.0;
            assert!(secs >= 0.03, "{sfx:?}/{variant} too short: {secs}s");
            assert!(
                secs <= sfx.max_secs(),
                "{sfx:?}/{variant} too long: {secs}s"
            );
            assert!(pcm.iter().all(|x| x.is_finite()), "{sfx:?} has NaN/inf");
            let p = peak(&pcm);
            assert!(p <= 1.0, "{sfx:?} clips: {p}");
            assert!(p > 0.05, "{sfx:?} is nearly silent: {p}");
            assert!(pcm[0].abs() < 1e-3, "{sfx:?} starts with a click");
            assert!(pcm[pcm.len() - 1].abs() < 1e-3, "{sfx:?} ends with a click");
        }
    }
}

#[test]
fn chicken_sfx_are_deterministic_per_variant() {
    for sfx in ChickenSfx::ALL {
        assert_eq!(sfx.synthesize(7), sfx.synthesize(7), "{sfx:?}");
        assert_ne!(
            sfx.synthesize(0),
            sfx.synthesize(1),
            "{sfx:?} variants match"
        );
    }
}

#[test]
fn chicken_sfx_are_all_distinct() {
    let rendered: Vec<_> = ChickenSfx::ALL.iter().map(|s| s.synthesize(0)).collect();
    for (i, a) in rendered.iter().enumerate() {
        for (j, b) in rendered.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "{:?} == {:?}", ChickenSfx::ALL[i], ChickenSfx::ALL[j]);
        }
    }
}

#[test]
fn all_lists_every_chicken_sfx_once() {
    for (i, sfx) in ChickenSfx::ALL.iter().enumerate() {
        assert_eq!(
            *sfx as usize, i,
            "ALL is out of declaration order at {sfx:?}"
        );
    }
    assert_eq!(ChickenSfx::ALL.len(), ChickenSfx::EggPop as usize + 1);
}

/// Renders every sound to `$MUMINA_SFX_WAV_DIR/<name>.wav` for listening tests.
#[test]
fn render_chicken_sfx_wavs_when_asked() {
    let Some(dir) = std::env::var_os("MUMINA_SFX_WAV_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for sfx in ChickenSfx::ALL {
        let pcm = sfx.synthesize(0);
        let mut wav = Vec::with_capacity(44 + pcm.len() * 2);
        let data_len = (pcm.len() * 2) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&96_000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        for x in pcm {
            wav.extend_from_slice(&((x * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(dir.join(format!("{sfx:?}.wav")), wav).unwrap();
    }
}
