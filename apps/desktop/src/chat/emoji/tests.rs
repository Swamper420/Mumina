use std::collections::BTreeMap;

use mumina_protocol::{EMOJI_SIDE, PublicKeyBytes, Reaction};
use slint::{Image, Model, ModelRc};

use super::Catalog;
use super::decode::scale_rgba;
use super::picker::{sync_emoji_model, tick_emoji_model};
use crate::EmojiItem;

#[test]
fn wide_images_have_transparent_margins_at_64x64() {
    let img = image::RgbaImage::from_pixel(120, 60, image::Rgba([255, 0, 0, 255]));
    let rgba = scale_rgba(image::DynamicImage::ImageRgba8(img));
    assert_eq!(rgba.width(), EMOJI_SIDE);
    assert_eq!(rgba.height(), EMOJI_SIDE);
    let data = rgba.into_raw();
    assert_eq!(data.len(), (EMOJI_SIDE * EMOJI_SIDE * 4) as usize);
    assert_eq!(data[3], 0);
    assert_eq!(data[(32 * EMOJI_SIDE * 4 + 3) as usize], 255);
}

#[test]
fn sync_and_tick_preserve_vec_model_identity() {
    let mut current: ModelRc<EmojiItem> = ModelRc::default();
    let mut set_calls = 0;
    let first_rows = vec![
        EmojiItem {
            key: ":party:".into(),
            picture: Image::default(),
            count: 0,
            mine: true,
            ..Default::default()
        },
        EmojiItem {
            key: ":smile:".into(),
            picture: Image::default(),
            count: 1,
            mine: false,
            ..Default::default()
        },
    ];
    sync_emoji_model(
        current.clone(),
        |m| {
            set_calls += 1;
            current = m;
        },
        first_rows,
    );
    assert_eq!(set_calls, 1);
    let initial = current.clone();

    // Subsequent sync updates the existing VecModel in place instead of replacing it.
    sync_emoji_model(
        current.clone(),
        |m| {
            set_calls += 1;
            current = m;
        },
        vec![EmojiItem {
            key: ":party:".into(),
            picture: Image::default(),
            count: 2,
            mine: true,
            ..Default::default()
        }],
    );
    assert_eq!(set_calls, 1);
    assert_eq!(current, initial);
    assert_eq!(current.row_count(), 1);
    assert_eq!(current.row_data(0).unwrap().count, 2);

    // Ticking animated frames updates picture in place without replacing the model.
    let buf = crate::pixels::rgba_from_bytes(&[255, 0, 0, 255], 1, 1).unwrap();
    let frame = Image::from_rgba8(buf);
    let mut anim_frames = BTreeMap::new();
    anim_frames.insert(":party:".to_string(), frame.clone());
    tick_emoji_model(&current, &anim_frames);
    assert_eq!(current, initial);
    assert_eq!(current.row_data(0).unwrap().picture, frame);
}

#[test]
fn reactions_say_who_used_them() {
    let (me, kalle, gone, stranger) = ([1; 32], [2; 32], [3; 32], [4; 32]);
    let mut catalog = Catalog {
        own: Some(me),
        ..Catalog::default()
    };
    catalog.online.insert(kalle, "Kalle".into());
    let reaction = |users: &[PublicKeyBytes], names: &[&str]| Reaction {
        emoji: ":wave:".into(),
        users: users.to_vec(),
        names: names.iter().map(ToString::to_string).collect(),
    };
    // The current nickname wins over the stored one; offline people keep the stored one.
    let all = reaction(&[kalle, me, gone], &["Old name", "Me", "Tappi"]);
    assert_eq!(
        catalog.who(&all),
        "Kalle, Tappi and you reacted with :wave:"
    );
    assert_eq!(
        catalog.who(&reaction(&[me], &["Me"])),
        "You reacted with :wave:"
    );
    // An older server sends no names.
    assert_eq!(
        catalog.who(&reaction(&[kalle, gone, stranger], &[])),
        "Kalle and 2 others reacted with :wave:"
    );
    assert_eq!(
        catalog.who(&reaction(&[stranger], &[""])),
        "Someone reacted with :wave:"
    );
}
