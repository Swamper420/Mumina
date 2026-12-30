//! Real encoders make the files, with hidden data put in the way cameras do.
use super::*;
use image::{ImageDecoder, ImageFormat, ImageReader, RgbImage};
use std::io::Cursor;

const SECRET: &[u8] = b"SECRET-60.1699N";

fn picture(format: ImageFormat) -> Vec<u8> {
    let img = RgbImage::from_fn(48, 32, |x, y| image::Rgb([x as u8 * 5, y as u8 * 7, 90]));
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, format).unwrap();
    out.into_inner()
}

/// Exif with an orientation and a secret, in either byte order.
fn exif(orientation: u16, little: bool) -> Vec<u8> {
    let s = |v: u16| {
        if little {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    let l = |v: u32| {
        if little {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    let mut out = if little { b"II*\0" } else { b"MM\0*" }.to_vec();
    out.extend(l(8));
    out.extend(s(2));
    for (tag, kind, count, value) in [
        (0x010eu16, 2u16, SECRET.len() as u32, l(38)),
        (0x0112, 3, 1, {
            let v = s(orientation);
            [v[0], v[1], 0, 0]
        }),
    ] {
        out.extend(s(tag));
        out.extend(s(kind));
        out.extend(l(count));
        out.extend(value);
    }
    out.extend(l(0));
    out.extend(SECRET);
    out
}

fn has_secret(bytes: &[u8]) -> bool {
    bytes.windows(SECRET.len()).any(|w| w == SECRET)
}

fn decoded(bytes: &[u8]) -> (Vec<u8>, image::metadata::Orientation) {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .unwrap();
    let mut decoder = reader.into_decoder().unwrap();
    let orientation = decoder.orientation().unwrap();
    let img = image::DynamicImage::from_decoder(decoder).unwrap();
    (img.into_rgba8().into_raw(), orientation)
}

fn check(plain: &[u8], dirty: &[u8], orientation: u8) {
    assert!(has_secret(dirty));
    let clean = clean_picture(dirty).unwrap().expect("something to remove");
    assert!(!has_secret(&clean));
    let (pixels, turned) = decoded(&clean);
    assert_eq!(pixels, decoded(plain).0, "the picture changed");
    assert_eq!(turned.to_exif(), orientation);
    assert_eq!(clean_picture(&clean), Ok(None), "nothing left to remove");
}

fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0xff, marker];
    out.extend((body.len() as u16 + 2).to_be_bytes());
    out.extend(body);
    out
}

#[test]
fn jpeg() {
    let plain = picture(ImageFormat::Jpeg);
    for (orientation, little) in [(6, true), (3, false), (1, true)] {
        let mut hidden = segment(
            0xe1,
            &[b"Exif\0\0", &exif(orientation, little)[..]].concat(),
        );
        hidden.extend(segment(
            0xe1,
            &[b"http://ns.adobe.com/xap/1.0/\0", SECRET].concat(),
        ));
        hidden.extend(segment(0xed, &[b"Photoshop 3.0\0", SECRET].concat()));
        hidden.extend(segment(0xfe, SECRET));
        let mut dirty = plain.clone();
        dirty.splice(2..2, hidden);
        dirty.extend(b"\0\0\0\x18ftypmp42"); // a motion photo's video
        dirty.extend(SECRET);
        check(&plain, &dirty, orientation as u8);
    }
    // Colour profiles stay.
    let icc = segment(0xe2, b"ICC_PROFILE\0\x01\x01profile");
    let mut with_icc = plain.clone();
    with_icc.splice(2..2, icc);
    assert_eq!(clean_picture(&with_icc), Ok(None));
}

#[test]
fn png() {
    let plain = picture(ImageFormat::Png);
    let chunk = |kind: &[u8], data: &[u8]| {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend(kind);
        out.extend(data);
        let mut crc = flate_crc(&out[4..]).to_be_bytes().to_vec();
        out.append(&mut crc);
        out
    };
    let mut hidden = chunk(b"eXIf", &exif(8, false));
    hidden.extend(chunk(b"tEXt", &[b"Comment\0", SECRET].concat()));
    let mut dirty = plain.clone();
    dirty.splice(33..33, hidden); // after IHDR
    dirty.extend(SECRET);
    check(&plain, &dirty, 8);
}

/// Independent of the one under test.
fn flate_crc(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                crc >> 1 ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn webp() {
    let plain = picture(ImageFormat::WebP);
    let chunk = |kind: &[u8], data: &[u8]| {
        let mut out = kind.to_vec();
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out.extend(vec![0; data.len() % 2]);
        out
    };
    let mut body = chunk(b"VP8X", &[0x0c, 0, 0, 0, 47, 0, 0, 31, 0, 0]);
    body.extend(&plain[12..]);
    body.extend(chunk(b"EXIF", &exif(6, true)));
    body.extend(chunk(b"XMP ", SECRET));
    let mut dirty = b"RIFF".to_vec();
    dirty.extend((body.len() as u32 + 4).to_le_bytes());
    dirty.extend(b"WEBP");
    dirty.extend(body);
    check(&plain, &dirty, 6);
}

fn mp4_box(kind: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = (body.len() as u32 + 8).to_be_bytes().to_vec();
    out.extend(kind);
    out.extend(body);
    out
}

#[test]
fn mp4_location_and_telemetry() {
    let ftyp = mp4_box(b"ftyp", &[b"mp42", &[0; 4]]);
    let film = |telemetry_at: u32| {
        let place = mp4_box(b"udta", &[&mp4_box(b"\xa9xyz", &[SECRET])]);
        let handler = |kind: &[u8]| mp4_box(b"hdlr", &[&[0; 8], kind, &[0; 12]]);
        let table = mp4_box(
            b"stbl",
            &[
                &mp4_box(
                    b"stsc",
                    &[
                        &[0, 0, 0, 0, 0, 0, 0, 1],
                        &[0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1],
                    ],
                ),
                &mp4_box(
                    b"stsz",
                    &[&[0; 8], &[0, 0, 0, 2], &[0, 0, 0, 8], &[0, 0, 0, 7]],
                ),
                &mp4_box(
                    b"stco",
                    &[&[0, 0, 0, 0, 0, 0, 0, 1], &telemetry_at.to_be_bytes()],
                ),
            ],
        );
        let gps = mp4_box(
            b"trak",
            &[&mp4_box(
                b"mdia",
                &[&handler(b"meta"), &mp4_box(b"minf", &[&table])],
            )],
        );
        let video = mp4_box(b"trak", &[&mp4_box(b"mdia", &[&handler(b"vide")]), &place]);
        mp4_box(
            b"moov",
            &[
                &video,
                &gps,
                &place,
                &mp4_box(b"meta", &[b"com.apple.quicktime.location.ISO6709", SECRET]),
            ],
        )
    };
    let telemetry_at = ftyp.len() + film(0).len() + 8 + 4;
    let mut file = ftyp.clone();
    file.extend(film(telemetry_at as u32));
    file.extend(mp4_box(b"mdat", &[b"keep", SECRET, b"this"]));

    let mut io = Cursor::new(file.clone());
    let patches = hidden_ranges(&mut io).unwrap();
    apply_patches(&mut io, &patches).unwrap();
    let clean = io.into_inner();
    assert_eq!(clean.len(), file.len());
    assert!(!has_secret(&clean));
    let end = &clean[clean.len() - 4 - SECRET.len() - 4..];
    assert!(end.starts_with(b"keep") && end.ends_with(b"this"));
    assert!(
        clean.windows(4).any(|w| w == b"vide"),
        "the video track stays"
    );
    // A film with a title and no place is left alone.
    let mut titled = ftyp;
    titled.extend(mp4_box(
        b"moov",
        &[&mp4_box(b"udta", &[b"\0\0\0\x0c\xa9namFilm"])],
    ));
    assert_eq!(clean_picture(&titled), Ok(None));
}

#[test]
fn heic_items() {
    let files = |exif_at: u32| {
        let entry =
            |id: u8, kind: &[u8]| mp4_box(b"infe", &[&[2, 0, 0, 0, 0, id, 0, 0], kind, b"\0"]);
        let items = mp4_box(
            b"iinf",
            &[&[0, 0, 0, 0, 0, 2], &entry(1, b"hvc1"), &entry(2, b"Exif")],
        );
        let place = |id: u8, at: u32, len: u32| {
            [
                &[0, id, 0, 0, 0, 1][..],
                &at.to_be_bytes(),
                &len.to_be_bytes(),
            ]
            .concat()
        };
        let places = mp4_box(
            b"iloc",
            &[
                &[0, 0, 0, 0, 0x44, 0, 0, 2],
                &place(1, exif_at - 4, 4),
                &place(2, exif_at, SECRET.len() as u32),
            ],
        );
        mp4_box(b"meta", &[&[0; 4], &items, &places])
    };
    let ftyp = mp4_box(b"ftyp", &[b"heic", &[0; 4], b"mif1"]);
    let at = ftyp.len() + files(4).len() + 8 + 4;
    let mut file = ftyp;
    file.extend(files(at as u32));
    file.extend(mp4_box(b"mdat", &[b"img!", SECRET]));
    let clean = clean_picture(&file).unwrap().expect("Exif to remove");
    assert!(!has_secret(&clean));
    assert!(clean.windows(4).any(|w| w == b"img!"));
    // The index is as it was.
    assert_eq!(clean[..at], file[..at]);
    assert_eq!(clean_picture(&clean), Ok(None));
}

#[test]
fn damaged_files_are_reported_and_never_panic() {
    assert_eq!(clean_picture(b"GIF89a"), Ok(None));
    assert_eq!(clean_picture(b""), Ok(None));
    for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
        let good = picture(format);
        for cut in 0..good.len() {
            let _ = clean_picture(&good[..cut]);
        }
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] = 0xff;
            let _ = clean_picture(&bad);
        }
    }
    assert!(clean_picture(&picture(ImageFormat::Png)[..60]).is_err());
}
