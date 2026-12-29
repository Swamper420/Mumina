use super::*;
use mumina_protocol::ChatPost;

fn fake_png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&[0u8; 32]);
    bytes
}

#[tokio::test]
async fn identity_mentions_receipts_and_custom_reaction_permissions() {
    let dir = std::env::temp_dir().join(format!("mumina-interactions-{}", std::process::id()));
    let open = || ServerStore::open(&dir, 1 << 20, 1 << 24).unwrap();
    let db = open();
    let user = [1; 32];
    let peer = |key| Mention {
        pubkey: [key; 32],
        nickname: "Mäki Lee".into(),
    };
    let post = ChatPost {
        client_id: mumina_crypto::new_message_id(),
        channel_id: 1,
        body: "hello (@MÄKI Lee)!".into(),
        attachment_ids: vec![],
        reply_to: None,
        mentions: vec![],
    };
    let (id, msg) = db
        .commit_post(user, "Sender".into(), post.clone(), vec![peer(2), peer(3)])
        .await
        .unwrap();
    assert!(msg.unwrap().mentions.is_empty());
    let edit = db
        .edit_with_roster(
            id,
            user,
            post.body.clone(),
            vec![peer(2), peer(3)],
            vec![peer(3)],
        )
        .await
        .unwrap();
    assert_eq!(edit.mentions, [peer(3)]);
    drop(db);
    let db = open();
    let receipt = db
        .commit_post(user, "Renamed".into(), post.clone(), vec![])
        .await
        .unwrap();
    assert_eq!(receipt, (id, None));
    let edit = db
        .edit_with_roster(id, user, post.body, vec![peer(2)], vec![])
        .await
        .unwrap();
    assert_eq!(edit.mentions, [peer(3)]);
    let edit = db
        .edit_message(id, user, "mail@Mäki Lee.org @Mäki Lee_2".into())
        .await
        .unwrap();
    assert!(edit.mentions.is_empty());

    // Edit history captures previous body.
    let history = db.edit_history(id).await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].body, "hello (@MÄKI Lee)!");

    // Unread counts for another user.
    let bob = [9; 32];
    let states = db.read_states(bob).await.unwrap();
    assert_eq!(states[0].unread_count, 1);
    let updated = db.mark_read(bob, 1, id).await.unwrap();
    assert_eq!(updated.unread_count, 0);

    let name = "cat".to_owned();
    assert!(
        db.set_emoji(user, false, name.clone(), 0, vec![vec![1]])
            .await
            .is_err()
    );
    db.set_emoji(user, false, name.clone(), 0, vec![fake_png()])
        .await
        .unwrap();
    // Animated emoji (> 5s rejected, <= 5s accepted).
    assert!(
        db.set_emoji(user, false, "long".into(), 200, vec![fake_png(); 30])
            .await
            .is_err()
    );
    db.set_emoji(user, false, "vid".into(), 100, vec![fake_png(); 50])
        .await
        .unwrap();
    assert!(
        db.set_emoji([2; 32], false, name.clone(), 0, vec![])
            .await
            .is_err()
    );
    // Premade unicode reactions are no longer allowed.
    assert!(db.react(1, id, user, "👍".into(), true).await.is_err());
    assert!(db.react(2, id, user, ":cat:".into(), true).await.is_err());
    for _ in 0..2 {
        let groups = db.react(1, id, user, ":cat:".into(), true).await.unwrap();
        assert_eq!(groups[0].users, [user]);
    }
    db.set_emoji([2; 32], true, name, 0, vec![]).await.unwrap();
    assert!(
        db.edit_message(id, user, "ok".into())
            .await
            .unwrap()
            .reactions
            .is_empty()
    );
    let history = db.edit_history(id).await.unwrap();
    assert_eq!(history.len(), 2);
    drop(db);
    fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn a_username_wins_over_an_equal_display_name() {
    let dir = std::env::temp_dir().join(format!("mumina-usernames-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let db = ServerStore::open(&dir, 1 << 20, 1 << 24).unwrap();
    db.add_test_account([2; 32], "bob", mumina_protocol::Role::Member)
        .await;
    let mention = |key: u8, name: &str| Mention {
        pubkey: [key; 32],
        nickname: name.into(),
    };
    let post = |body: &str, mentions| ChatPost {
        client_id: mumina_crypto::new_message_id(),
        channel_id: 1,
        body: body.into(),
        attachment_ids: vec![],
        reply_to: None,
        mentions,
    };
    for (body, picked, want) in [
        // Bob is offline, and somebody else calls themselves Bob.
        ("hi @bob", vec![], vec![mention(2, "bob")]),
        // Picked from the list, the other Bob is meant.
        ("hi @Bob", vec![mention(3, "Bob")], vec![mention(3, "Bob")]),
        // Whoever was picked is no longer called that: nobody else is pinged instead.
        ("hi @bob", vec![mention(4, "bob")], vec![]),
    ] {
        let sent = db
            .commit_post(
                [1; 32],
                "Ann".into(),
                post(body, picked),
                vec![mention(3, "Bob")],
            )
            .await
            .unwrap();
        assert_eq!(sent.1.unwrap().mentions, want, "{body}");
    }
    drop(db);
    let _ = fs::remove_dir_all(&dir);
}
