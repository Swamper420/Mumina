use super::*;
#[tokio::test]
async fn stereo_bot_voice_preserves_left_right_separation_end_to_end() {
    let server = TestServer::start("stereo-srv").await;
    let (human, human_dir) = connect_human(&server, "stereo-human", "Listener").await;

    let bot_dir = temp_dir("stereo-bot");
    let mut cfg = BotConfig::new_music("", "StereoBot", bot_dir.clone());
    cfg.invite_uri = Some(server.bot_invite().await);

    let bot = Bot::connect(cfg).await.expect("bot connect");
    bot.join_channel(Some(1)).await.expect("bot join");

    // Write a 0.6s stereo WAV with 440 Hz strictly on the left channel and silence on the right.
    let wav_path = bot_dir.join("left_only.wav");
    std::fs::write(&wav_path, stereo_tone_wav(440.0, 0.0, 0.6)).expect("write wav");
    bot.start_track(1, wav_path);

    let frame_samples = OpusFrameDuration::Ms20.samples();
    let mut mixer = VoiceMixer::new(frame_samples, JitterBufferConfig::default(), true);
    let mut stereo_packets = 0usize;

    tokio::time::timeout(Duration::from_secs(4), async {
        while stereo_packets < 15 {
            let dgram = human
                .recv_voice_datagram()
                .await
                .expect("voice datagram from bot");
            assert_eq!(dgram.sender_id, bot.session_id());
            let (primary, _) =
                mumina_protocol::decode_red_payload(dgram.flags, dgram.opus_payload.clone())
                    .expect("red decode");
            assert_eq!(
                opus_packet_channels(&primary),
                Some(2),
                "music bot must transmit true 2-channel stereo Opus packets"
            );
            mixer
                .push_packet(
                    dgram.sender_id,
                    JitterPacket {
                        generation: dgram.generation,
                        seq: dgram.seq,
                        timestamp: dgram.timestamp,
                        flags: dgram.flags,
                        payload: dgram.opus_payload,
                    },
                )
                .expect("push packet");
            stereo_packets += 1;
        }
    })
    .await
    .expect("receive stereo packets from bot");

    let mut out = vec![0.0_f32; frame_samples * 2];
    let mut left_energy = 0.0_f32;
    let mut right_energy = 0.0_f32;
    for tick in 0..stereo_packets {
        mixer.mix_frame_stereo(&mut out).expect("mix stereo");
        if tick >= 3 {
            for lr in out.as_chunks::<2>().0 {
                left_energy += lr[0] * lr[0];
                right_energy += lr[1] * lr[1];
            }
        }
    }
    assert!(
        left_energy > 40.0 && left_energy > right_energy * 50.0,
        "expected strong L/R stereo separation over QUIC SFU, left={left_energy}, right={right_energy}"
    );

    bot.disconnect().await;
    human.disconnect().await;
    server.stop().await;
    let _ = std::fs::remove_dir_all(&bot_dir);
    let _ = std::fs::remove_dir_all(&human_dir);
}

#[test]
fn audio_track_stream_decodes_real_stereo_mp3_and_opus_when_ffmpeg_exists() {
    use mumina_bot::audio_file::AudioTrackStream;
    use std::process::Command;

    if mumina_video::media_playback_status().is_err() {
        return;
    }
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        return;
    }

    let dir = temp_dir("ffmpeg-stereo");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let wav_path = dir.join("src.wav");
    std::fs::write(&wav_path, stereo_tone_wav(440.0, 0.0, 0.5)).expect("write wav");

    for (name, args) in [
        ("track.mp3", vec!["-c:a", "libmp3lame", "-b:a", "192k"]),
        ("track.webm", vec!["-c:a", "libopus", "-b:a", "128k"]),
    ] {
        let out_path = dir.join(name);
        let status = Command::new("ffmpeg")
            .arg("-y")
            .arg("-loglevel")
            .arg("error")
            .arg("-i")
            .arg(&wav_path)
            .args(&args)
            .arg(&out_path)
            .status()
            .expect("run ffmpeg");
        if !status.success() {
            // Skip codec if this host's ffmpeg binary wasn't built with that encoder.
            continue;
        }

        let mut stream = AudioTrackStream::open(&out_path)
            .unwrap_or_else(|e| panic!("AudioTrackStream failed to open {name}: {e}"));
        let mut pcm = Vec::new();
        while stream.next_chunk(&mut pcm).expect("decode chunk") {}
        assert!(
            pcm.len() > 20_000,
            "{name}: expected ~0.5s stereo PCM, got {}",
            pcm.len()
        );
        let left_e: f32 = pcm.as_chunks::<2>().0.iter().map(|lr| lr[0] * lr[0]).sum();
        let right_e: f32 = pcm.as_chunks::<2>().0.iter().map(|lr| lr[1] * lr[1]).sum();
        assert!(
            left_e > 500.0 && left_e > right_e * 50.0,
            "{name}: expected stereo L/R separation, left={left_e}, right={right_e}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
