use super::*;
use bytes::Bytes;

#[test]
fn voice_datagram_round_trip() {
    let original = VoiceDatagram {
        generation: 7,
        version: PROTOCOL_VERSION,
        flags: VoiceFlags::END_OF_STREAM.union(VoiceFlags::DTX),
        channel_id: 3,
        sender_id: 42,
        seq: 123_456,
        timestamp: 960 * 100,
        opus_payload: Bytes::from_static(&[0xde, 0xad, 0xbe, 0xef]),
    };

    let encoded = original.encode();
    assert_eq!(encoded.len(), VOICE_DATAGRAM_HEADER_LEN + 4);

    let decoded = VoiceDatagram::decode(encoded).expect("valid datagram");
    assert_eq!(decoded, original);
    assert!(decoded.flags.contains(VoiceFlags::END_OF_STREAM));
    assert!(decoded.flags.contains(VoiceFlags::DTX));
}

#[test]
fn voice_datagram_rejects_short_and_wrong_version() {
    assert!(matches!(
        VoiceDatagram::decode(Bytes::from_static(&[1, 0, 0])),
        Err(ProtocolError::DatagramTooShort(3))
    ));

    let mut bad_ver = vec![99u8; VOICE_DATAGRAM_HEADER_LEN + 2];
    bad_ver[0] = 99;
    assert!(matches!(
        VoiceDatagram::decode(Bytes::from(bad_ver)),
        Err(ProtocolError::UnsupportedVersion(99))
    ));
}

#[test]
fn stream_kind_round_trip() {
    for kind in [
        StreamKind::Control,
        StreamKind::Chat,
        StreamKind::Files,
        StreamKind::MediaThumbnail,
        StreamKind::MediaUploadChunked,
        StreamKind::MediaDownloadChunked,
        StreamKind::DrawWordLists,
        StreamKind::BotPanel,
        StreamKind::VideoTrack,
    ] {
        assert_eq!(StreamKind::try_from(kind.as_u8()).unwrap(), kind);
    }
    assert!(StreamKind::try_from(0xff).is_err());
}

#[test]
fn control_message_cbor_round_trip() {
    let msg = ControlMessage::ServerHello {
        protocol_version: PROTOCOL_VERSION,
        server_name: "Mumina Private".to_string(),
        nonce: [7u8; 32],
        max_upload_bytes: 25 * 1024 * 1024,
    };
    let frame = encode_cbor_frame(&msg).expect("encode");
    let len = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
    assert_eq!(len, frame.len() - 4);
    let decoded: ControlMessage = decode_cbor_payload(&frame[4..]).expect("decode");
    assert_eq!(decoded, msg);
}

#[test]
fn chat_and_media_frames_cbor_round_trip() {
    let dto = ChatMessageDto {
        mentions: vec![],
        reactions: vec![],
        reply: None,
        pinned: false,
        id: 42,
        channel_id: 1,
        sender_pubkey: [5u8; 32],
        sender_nickname: "Alice".to_string(),
        created_at_unix_ms: 1_700_000_000_000,
        edited_at_unix_ms: Some(1_700_000_010_000),
        deleted_at_unix_ms: None,
        body: "hello encrypted world".to_string(),
        attachments: vec![AttachmentMetaDto {
            details: Default::default(),
            media_id: "0123456789abcdef0123456789abcdef".to_string(),
            filename: "screenshot.png".to_string(),
            mime_type: "image/png".to_string(),
            byte_len: 12_345,
        }],
    };

    let frames = [
        ChatFrame::Committed {
            request_id: 4,
            message_id: 42,
        },
        ChatFrame::SendMessage {
            request_id: 4,
            post: ChatPost {
                client_id: [1; 16],
                mentions: vec![],
                reply_to: Some(12),
                channel_id: 1,
                body: "hi".to_string(),
                attachment_ids: vec![],
            },
        },
        ChatFrame::FetchEmojis {
            names: vec!["wave".to_string()],
        },
        ChatFrame::Social(SocialEvent::EmojiCatalog(vec![EmojiSummary {
            name: "wave".to_string(),
            owner: [2u8; 32],
            hash: [9u8; 8],
        }])),
        ChatFrame::EditMessage {
            mentions: vec![],
            message_id: 42,
            body: "edited".to_string(),
        },
        ChatFrame::DeleteMessage { message_id: 42 },
        ChatFrame::FetchHistory {
            request_id: 99,
            channel_id: 1,
            query: HistoryQuery::Before(Some(50)),
            limit: 30,
        },
        ChatFrame::MessageBroadcast(dto.clone()),
        ChatFrame::MessageUpdated(dto.clone()),
        ChatFrame::MessageDeleted {
            channel_id: 1,
            message_id: 42,
            deleted_at_unix_ms: 1_700_000_020_000,
        },
        ChatFrame::HistoryPage {
            request_id: 99,
            channel_id: 1,
            messages: vec![dto.clone()],
            has_more: true,
        },
        ChatFrame::Error {
            request_id: Some(99),
            message: "nope".to_string(),
        },
    ];

    for frame in frames {
        let encoded = encode_cbor_frame(&frame).expect("encode chat frame");
        let decoded: ChatFrame = decode_cbor_payload(&encoded[4..]).expect("decode chat frame");
        assert_eq!(decoded, frame);
    }

    let dl_req = MediaDownloadRequest {
        media_id: "0123456789abcdef0123456789abcdef".to_string(),
    };
    let enc_dl_req = encode_cbor_frame(&dl_req).expect("encode dl_req");
    let dec_dl_req: MediaDownloadRequest =
        decode_cbor_payload(&enc_dl_req[4..]).expect("decode dl_req");
    assert_eq!(dec_dl_req, dl_req);
}

#[test]
fn channel_crud_control_messages_round_trip() {
    let msgs = [
        ControlMessage::CreateChannel {
            name: "Gaming".to_string(),
            description: "Late night games".to_string(),
        },
        ControlMessage::UpdateChannel {
            channel_id: 3,
            name: "Gaming 2".to_string(),
            description: "Updated".to_string(),
        },
        ControlMessage::DeleteChannel { channel_id: 3 },
        ControlMessage::ReorderChannels {
            channel_ids: vec![2, 1, 3],
        },
        ControlMessage::ChannelCreated(ChannelInfo {
            id: 3,
            name: "Gaming".to_string(),
            description: "Late night games".to_string(),
            is_default: false,
            position: 2,
        }),
        ControlMessage::ChannelUpdated(ChannelInfo {
            id: 3,
            name: "Gaming 2".to_string(),
            description: "Updated".to_string(),
            is_default: false,
            position: 2,
        }),
        ControlMessage::ChannelsReordered {
            channels: vec![ChannelInfo {
                id: 1,
                name: "Lobby".to_string(),
                description: String::new(),
                is_default: true,
                position: 0,
            }],
        },
        ControlMessage::ServerMutePeer {
            session_id: 2,
            muted: true,
        },
        ControlMessage::MovePeer {
            session_id: 2,
            channel_id: Some(1),
        },
        ControlMessage::KickPeer {
            session_id: 2,
            reason: Some("AFK".to_string()),
        },
        ControlMessage::Kicked {
            reason: "AFK".to_string(),
        },
        ControlMessage::ChannelDeleted { channel_id: 3 },
        ControlMessage::ControlError {
            message: "permission denied".to_string(),
        },
    ];

    for msg in msgs {
        let encoded = encode_cbor_frame(&msg).expect("encode control msg");
        let decoded: ControlMessage =
            decode_cbor_payload(&encoded[4..]).expect("decode control msg");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn video_frames_round_trip_and_retired_codecs_are_refused() {
    let frame = VideoFrame {
        version: PROTOCOL_VERSION,
        codec: VideoCodec::H264,
        flags: VideoFlags::KEYFRAME,
        channel_id: 2,
        sender_id: 9,
        generation: 0xDEAD_BEEF,
        format_rev: 3,
        seq: 42,
        width: 3840,
        height: 2160,
        // Past what 32 bits of microseconds could hold.
        timestamp_us: 7_200_000_123,
        payload: Bytes::from_static(&[0, 0, 0, 1, 0x65, 0x88]),
    };
    let encoded = frame.encode().expect("encode video frame");
    assert_eq!(encoded.len(), frame.wire_len());
    assert_eq!(encoded.len(), VIDEO_FRAME_HEADER_LEN + frame.payload.len());
    // Readers frame on a payload length at the end of the header.
    assert_eq!(
        encoded[VIDEO_FRAME_HEADER_LEN - 4..VIDEO_FRAME_HEADER_LEN],
        6u32.to_be_bytes()
    );
    assert_eq!(VideoFrame::decode(encoded.clone()).expect("decode"), frame);

    let audio = VideoFrame {
        codec: VideoCodec::Opus,
        flags: VideoFlags::NONE,
        width: 2,
        height: 0,
        payload: Bytes::from_static(&[0xfc, 0xff, 0xfe]),
        ..frame
    };
    let decoded = VideoFrame::decode(audio.encode().expect("encode opus")).expect("decode");
    assert_eq!(decoded, audio);
    assert!(decoded.codec.is_audio() && !VideoCodec::H264.is_audio());

    // 1 and 2 were JPEG and JPEG tiles.
    for retired in [0u8, 1, 2, 5] {
        let mut raw = encoded.to_vec();
        raw[1] = retired;
        assert!(matches!(
            VideoFrame::decode(raw.into()),
            Err(ProtocolError::UnknownVideoCodec(tag)) if tag == retired
        ));
    }
    assert_eq!(VideoCodec::try_from(3).expect("codec 3"), VideoCodec::H264);
    assert_eq!(VideoCodec::try_from(4).expect("codec 4"), VideoCodec::Opus);
}

#[test]
fn a_video_frame_may_have_four_mebibytes_and_not_one_more() {
    let frame = |len: usize| VideoFrame {
        version: PROTOCOL_VERSION,
        codec: VideoCodec::H264,
        flags: VideoFlags::KEYFRAME,
        channel_id: 1,
        sender_id: 1,
        generation: 1,
        format_rev: 0,
        seq: 0,
        width: 16,
        height: 16,
        timestamp_us: 0,
        payload: Bytes::from(vec![0u8; len]),
    };
    let largest = frame(MAX_VIDEO_FRAME_BYTES).encode().expect("largest");
    assert!(VideoFrame::decode(largest.clone()).is_ok());
    assert!(frame(MAX_VIDEO_FRAME_BYTES + 1).encode().is_err());
    let mut header: [u8; VIDEO_FRAME_HEADER_LEN] = largest[..VIDEO_FRAME_HEADER_LEN]
        .try_into()
        .expect("header");
    let len = (MAX_VIDEO_FRAME_BYTES as u32 + 1).to_be_bytes();
    header[VIDEO_FRAME_HEADER_LEN - 4..].copy_from_slice(&len);
    assert!(VideoFrameHeader::decode(&header).is_err());
}

#[test]
fn bot_and_watch_party_control_messages_round_trip() {
    let party = WatchPartyState {
        entry_id: 1,
        viewers: vec![],
        channel_id: 2,
        host_session_id: 4,
        host_nickname: "PartyBot".to_string(),
        media: AttachmentMetaDto {
            details: Default::default(),
            media_id: "0123456789abcdef0123456789abcdef".to_string(),
            filename: "movie.mp4".to_string(),
            mime_type: "video/mp4".to_string(),
            byte_len: 4096,
        },
        duration_ms: Some(90_000),
        playing: true,
        position_ms: 1_234,
        revision: 7,
        changed_by: 5,
        queue: vec![WatchPartyQueueItem {
            entry_id: 2,
            media: AttachmentMetaDto {
                details: Default::default(),
                media_id: "fedcba9876543210fedcba9876543210".to_string(),
                filename: "next.webm".to_string(),
                mime_type: "video/webm".to_string(),
                byte_len: 512,
            },
            added_by: 5,
            added_by_nickname: "Guest".to_string(),
        }],
    };
    let peer = PeerInfo {
        session_id: 4,
        account_id: [1u8; 32],
        username: "partybot".to_string(),
        display_name: "PartyBot".to_string(),
        device_label: "Server".to_string(),
        channel_id: Some(2),
        self_muted: false,
        self_deafened: false,
        server_muted: false,
        is_admin: false,
        screen_sharing: false,
        is_bot: true,
        is_superuser: false,
    };
    let msgs = [
        ControlMessage::ClientAuth {
            device_pubkey: [1u8; 32],
            signature: vec![9; 64],
            credential: AuthCredential::RedeemInvite {
                token: "ab".repeat(32),
                username: "partybot".to_string(),
                display_name: "PartyBot".to_string(),
                device_label: "Server".to_string(),
            },
        },
        ControlMessage::AuthErr {
            reason: "that username is taken".to_string(),
            code: AuthErrorCode::UsernameTaken,
        },
        ControlMessage::Account(AccountRequest::CreateInvite {
            kind: InviteKind::RecoverAccount {
                account_id: [7; 32],
            },
            max_uses: 1,
            expires_in_secs: Some(3600),
        }),
        ControlMessage::AccountEvent(AccountEvent::Devices(vec![DeviceInfo {
            pubkey: [1; 32],
            label: "Server".to_string(),
            created_at_ms: 1,
            last_seen_ms: 2,
            online: true,
            current: true,
        }])),
        ControlMessage::AuthOk {
            session_id: 4,
            account_id: [1; 32],
            username: "partybot".to_string(),
            display_name: "PartyBot".to_string(),
            role: Role::Bot,
            channels: Vec::new(),
            peers: vec![peer.clone()],
            active_screen_shares: Vec::new(),
            active_watch_parties: vec![party.clone()],
            capabilities: ServerCapabilities::default(),
            voice_token: [0x5A; 16],
        },
        ControlMessage::PeerJoined(peer),
        ControlMessage::StartWatchParty {
            media_id: party.media.media_id.clone(),
            duration_ms: Some(90_000),
        },
        ControlMessage::WatchPartyControl {
            entry_id: 1,
            action: WatchPartyAction::Seek { position_ms: 5_000 },
        },
        ControlMessage::WatchPartyControl {
            entry_id: 1,
            action: WatchPartyAction::Pause,
        },
        ControlMessage::StopWatchParty { entry_id: 1 },
        ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Add {
            media_id: party.media.media_id.clone(),
        }),
        ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Remove { entry_id: 2 }),
        ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Advance { entry_id: 1 }),
        ControlMessage::WatchPartyUpdated(party),
        ControlMessage::WatchPartyEnded { channel_id: 2 },
    ];
    for msg in msgs {
        let encoded = encode_cbor_frame(&msg).expect("encode bot/party msg");
        let decoded: ControlMessage =
            decode_cbor_payload(&encoded[4..]).expect("decode bot/party msg");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn screen_share_control_messages_round_trip() {
    let info = ScreenShareInfo {
        session_id: 7,
        channel_id: 2,
        codec: VideoCodec::H264,
        generation: 11,
        format_rev: 1,
        width: 1280,
        height: 720,
        fps: 15,
        source_name: "Monitor 1".to_string(),
        watcher_count: 3,
        encoder_name: "h264_vaapi".to_string(),
        bitrate_kbps: 8000,
        has_audio: true,
        codec_profile: Some("avc1.640028".to_string()),
    };
    let msgs = [
        ControlMessage::StartScreenShare {
            generation: 11,
            format_rev: 1,
            width: 1280,
            height: 720,
            fps: 15,
            codec: VideoCodec::H264,
            source_name: "Monitor 1".to_string(),
            encoder_name: "h264_nvenc".to_string(),
            bitrate_kbps: 12_000,
            has_audio: true,
            codec_profile: Some("avc1.640028".to_string()),
        },
        ControlMessage::CapabilitiesUpdated(ServerCapabilities {
            max_upload_bytes: Some(5 << 30),
            racing: true,
            draw: false,
            chickens: true,
            member_invites: true,
            web_url: Some("https://chat.example.org:7443".to_string()),
            open_channels: false,
            max_screen_share_bitrate_kbps: Some(20_000),
            server_admin: true,
            notice: Some(crate::ServerNotice {
                text: "The server is about to restart.".to_string(),
                restart_in_secs: Some(60),
            }),
        }),
        ControlMessage::StopScreenShare,
        ControlMessage::StopPeerScreenShare { session_id: 7 },
        ControlMessage::WatchScreenShare {
            presenter_session_id: 7,
            watch: true,
        },
        ControlMessage::WatchScreenShare {
            presenter_session_id: 7,
            watch: false,
        },
        ControlMessage::RequestScreenShareKeyframe {
            presenter_session_id: 7,
        },
        ControlMessage::ResyncScreenShare {
            presenter_session_id: 7,
        },
        ControlMessage::VideoUplinkReport {
            generation: 11,
            queue_delay_ms: 120,
            delivered_bytes: 250_000,
            sample_ms: 250,
        },
        ControlMessage::ScreenShareStarted(info.clone()),
        ControlMessage::ScreenShareUpdated(info),
        ControlMessage::ScreenShareStopped {
            session_id: 7,
            channel_id: 2,
        },
        ControlMessage::RequestVideoKeyframe,
        ControlMessage::RequestVoiceToken,
        ControlMessage::VoiceToken { token: [0x3C; 16] },
        ControlMessage::VoiceQualityReport {
            loss_pct_x10: 25,
            late_per_min: 4,
        },
        ControlMessage::ChannelVoiceAdvice {
            max_loss_pct_x10: 25,
            recommended_red_depth: 2,
        },
    ];
    for msg in msgs {
        let encoded = encode_cbor_frame(&msg).expect("encode screen share msg");
        let decoded: ControlMessage =
            decode_cbor_payload(&encoded[4..]).expect("decode screen share msg");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn voice_red_payload_and_in_place_sender_stamp_round_trip() {
    assert_eq!(StreamKind::try_from(0x12).unwrap(), StreamKind::VoiceBind);

    let primary = Bytes::from_static(b"primary-opus");
    let red = [
        RedEntry {
            seq_offset: 1,
            flags: VoiceFlags::NONE,
            payload: Bytes::from_static(b"prev-1"),
        },
        RedEntry {
            seq_offset: 2,
            flags: VoiceFlags::DTX,
            payload: Bytes::from_static(b"prev-2"),
        },
    ];
    let packed = encode_red_payload(&primary, &red);
    let dgram = VoiceDatagram {
        version: PROTOCOL_VERSION,
        flags: VoiceFlags::HAS_RED,
        channel_id: 9,
        sender_id: 0,
        generation: 3,
        seq: 42,
        timestamp: 40_320,
        opus_payload: packed,
    };
    let mut wire = dgram.encode().to_vec();
    assert_eq!(VoiceDatagram::peek_channel(&wire).unwrap(), 9);
    VoiceDatagram::stamp_sender_id(&mut wire, 77);

    let decoded = VoiceDatagram::decode(Bytes::from(wire)).unwrap();
    assert_eq!(decoded.sender_id, 77);
    let (out_primary, out_red) = decode_red_payload(decoded.flags, decoded.opus_payload).unwrap();
    assert_eq!(out_primary, primary);
    assert_eq!(out_red, red);

    // Non-RED payload passes through with empty redundancy list.
    let (plain, no_red) = decode_red_payload(VoiceFlags::NONE, primary.clone()).unwrap();
    assert_eq!(plain, primary);
    assert!(no_red.is_empty());
}
