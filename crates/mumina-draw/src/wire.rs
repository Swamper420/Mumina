//! The Draw & Guess wire types, on `StreamKind::DrawGame` and `StreamKind::DrawWordLists`.

mod canvas;
mod game;
mod room;
mod word_lists;

pub use canvas::*;
pub use game::*;
pub use room::*;
pub use word_lists::*;

#[cfg(test)]
mod tests {
    use mumina_protocol::{decode_cbor_payload, encode_cbor_frame};
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use super::*;

    #[test]
    fn draw_game_messages_round_trip() {
        let summary = DrawRoomSummary {
            room_id: 77,
            name: "Friday".to_string(),
            host_name: "Ann".to_string(),
            host_session_id: 1,
            player_count: 3,
            in_progress: true,
            round: 1,
            rounds: 3,
        };
        let state = DrawGameState {
            room_id: 77,
            room_name: "Friday".to_string(),
            host_session_id: 1,
            settings: DrawGameSettings::default(),
            players: vec![DrawPlayerInfo {
                session_id: 1,
                nickname: "Ann".to_string(),
                score: 120,
                guessed: true,
                words_submitted: 2,
            }],
            phase: DrawGamePhase::Drawing {
                drawer: 1,
                remaining_ms: 40_000,
                total_ms: 80_000,
                hint: "_a_".to_string(),
                word: None,
            },
            round: 1,
            turn_id: 4,
            my_words: vec![DrawCustomWord {
                text: "rocket".to_string(),
                used: false,
            }],
            custom_words_left: 5,
            saveable_words: vec!["rocket".to_string()],
        };
        let requests = [
            DrawGameRequest::Start,
            DrawGameRequest::Draw {
                ops: vec![
                    DrawOp::Paste {
                        transform: Default::default(),
                        x: 1,
                        y: 2,
                        width: 30,
                        height: 40,
                        to_x: 500,
                        to_y: 600,
                        transparent: true,
                        lasso: vec![1, 2, 31, 2, 16, 42],
                    },
                    DrawOp::Stroke {
                        color: 0xFF_0000,
                        points: vec![10, 20, 16, 30, 40, 16],
                    },
                    DrawOp::Extend {
                        points: vec![50, 60, 16],
                    },
                    DrawOp::Fill {
                        x: 3,
                        y: 4,
                        color: 0,
                    },
                    DrawOp::Undo,
                ],
            },
            DrawGameRequest::SubmitWords {
                words: vec!["rocket".to_string()],
            },
        ];
        let events = [
            DrawGameEvent::Rooms(vec![summary]),
            DrawGameEvent::State(state),
            DrawGameEvent::Error("That room has closed.".to_string()),
            DrawGameEvent::Chat(DrawChatEntry {
                kind: DrawChatKind::Correct,
                session_id: Some(3),
                nickname: "Bo".to_string(),
                text: "Bo guessed the word!".to_string(),
            }),
        ];
        fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(msg: &T) {
            let encoded = encode_cbor_frame(msg).expect("encode draw game msg");
            let decoded: T = decode_cbor_payload(&encoded[4..]).expect("decode draw game msg");
            assert_eq!(&decoded, msg);
        }
        let openings = [
            DrawRoomOpen::List,
            DrawRoomOpen::Watch,
            DrawRoomOpen::Create {
                name: "Friday".to_string(),
            },
            DrawRoomOpen::Join { room_id: 77 },
        ];
        openings.iter().for_each(round_trip);
        requests.iter().for_each(round_trip);
        events.iter().for_each(round_trip);
    }

    /// A server without the game refuses it without knowing these types.
    #[test]
    fn a_refusal_is_a_plain_error_map() {
        #[derive(Serialize)]
        enum Refusal {
            Error(String),
        }
        let encoded = encode_cbor_frame(&Refusal::Error("no".into())).expect("encode");
        let event: DrawGameEvent = decode_cbor_payload(&encoded[4..]).expect("a game event");
        assert_eq!(event, DrawGameEvent::Error("no".into()));
        let lists: DrawWordListResponse = decode_cbor_payload(&encoded[4..]).expect("a response");
        assert_eq!(lists, DrawWordListResponse::Error("no".into()));
    }
}
