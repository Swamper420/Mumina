use super::*;

const RED: [u8; 4] = [220, 30, 30, 255];
const GREEN: [u8; 4] = [30, 200, 30, 255];
const BLUE: [u8; 4] = [30, 30, 220, 255];
const WHITE: [u8; 4] = [240, 240, 240, 255];
const HALF_RED: [u8; 4] = [220, 30, 30, 128];

macro_rules! sample {
    ($name:literal) => {
        include_bytes!(concat!("../../tests/data/", $name, ".avif"))
    };
}

fn open_all(bytes: &[u8]) -> RgbaImage {
    let (picture, _) = open(bytes, Limits::default()).expect("open");
    picture.into_rgba8()
}

/// The colours in the middle of the four quarters: top left, top right, bottom left, bottom right.
#[track_caller]
fn assert_quarters(bytes: &[u8], size: (u32, u32), expected: [[u8; 4]; 4]) {
    let picture = open_all(bytes);
    assert_eq!(picture.dimensions(), size);
    let (w, h) = size;
    let at = [(1, 1), (3, 1), (1, 3), (3, 3)];
    for ((x, y), want) in at.into_iter().zip(expected) {
        let got = picture.get_pixel(x * w / 4, y * h / 4).0;
        let near = got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 4);
        assert!(near, "quarter {x},{y}: {got:?}, not {want:?}");
    }
}

#[test]
fn plain_and_ten_bit() {
    let quarters = [RED, GREEN, BLUE, WHITE];
    assert_quarters(sample!("plain"), (48, 32), quarters);
    assert_quarters(sample!("ten_bit"), (48, 32), quarters);
}

#[test]
fn gray() {
    let gray = |v| [v, v, v, 255];
    let quarters = [gray(87), gray(130), gray(52), gray(240)];
    assert_quarters(sample!("gray"), (48, 32), quarters);
}

#[test]
fn stands_upright() {
    assert_quarters(sample!("turned"), (32, 48), [GREEN, WHITE, RED, BLUE]);
    let both = [WHITE, GREEN, BLUE, RED];
    assert_quarters(sample!("turned_mirrored"), (32, 48), both);
    let flipped = [BLUE, WHITE, RED, GREEN];
    assert_quarters(sample!("upside_down"), (48, 32), flipped);
}

#[test]
fn keeps_transparency() {
    for bytes in [&sample!("see_through")[..], sample!("premultiplied")] {
        let picture = open_all(bytes);
        for (x, y, want) in [(12, 8, HALF_RED), (36, 8, GREEN)] {
            let got = picture.get_pixel(x, y).0;
            assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 4));
        }
        assert_eq!(picture.get_pixel(12, 24)[3], 0);
    }
}

#[test]
fn joins_tiles() {
    let quarters = [RED, GREEN, BLUE, WHITE];
    assert_quarters(sample!("tiles"), (128, 128), quarters);
    let picture = open_all(sample!("tiles_see_through"));
    let corners = [(32, 32), (96, 32), (32, 96), (96, 96)];
    let alphas = corners.map(|(x, y)| picture.get_pixel(x, y)[3]);
    assert_eq!(alphas, [128, 255, 0, 0]);
}

#[test]
fn animations_show_their_still_but_cannot_be_edited() {
    let moving = sample!("moving");
    assert!(is_avif(moving) && is_animated(moving) && !is_animated(sample!("plain")));
    assert!(!crate::can_edit("image/avif", moving));
    assert!(crate::can_edit("image/avif", sample!("plain")));
    assert_eq!(open_all(moving).dimensions(), (32, 32));
}

#[test]
fn opens_like_every_other_picture() {
    let picture = crate::open(sample!("turned"), Limits::default()).expect("open");
    assert_eq!(picture.pixels.dimensions(), (32, 48));
    assert!(!picture.lossless);
}

#[test]
fn limits_apply_to_what_the_picture_data_claims() {
    let mut limits = Limits::default();
    limits.max_image_width = Some(47);
    let too_wide = |bytes: &[u8]| matches!(open(bytes, limits.clone()), Err(ImageError::Limits(_)));
    assert!(too_wide(sample!("plain")));
    // The boxes say 1×1; the AV1 data inside still says 48×32.
    let mut lying = sample!("plain").to_vec();
    let at = lying.windows(4).position(|w| w == b"ispe").unwrap() + 8;
    lying[at..at + 8].copy_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1]);
    assert!(too_wide(&lying));

    let mut limits = Limits::default();
    limits.max_alloc = Some(48 * 32 * 7);
    assert!(open(sample!("plain"), limits).is_err());
}

#[test]
fn damaged_files_are_refused_without_a_panic() {
    for whole in [&sample!("tiles_see_through")[..], sample!("turned")] {
        for len in 0..whole.len() {
            assert!(open(&whole[..len], Limits::default()).is_err(), "{len}");
        }
        let mut limits = Limits::default();
        limits.max_alloc = Some(1 << 20);
        for at in 0..whole.len() {
            let mut damaged = whole.to_vec();
            damaged[at] ^= 0xff;
            let _ = open(&damaged, limits.clone());
        }
    }
}
