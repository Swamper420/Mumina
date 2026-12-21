//! Mount Panorama, Bathurst. A public road up and over a mountain: flat out up Mountain
//! Straight, blind between concrete walls across the top, down the Esses and the Dipper,
//! then flat out again down Conrod Straight past the vineyards to the Chase.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// The mountain's name stands in white letters on the hillside, five rows of bits each.
const M: [u8; 5] = [17, 27, 21, 17, 17];
const O: [u8; 5] = [14, 17, 17, 17, 14];
const U: [u8; 5] = [17, 17, 17, 17, 14];
const N: [u8; 5] = [17, 25, 21, 19, 17];
const T: [u8; 5] = [31, 4, 4, 4, 4];
const P: [u8; 5] = [30, 17, 30, 16, 16];
const A: [u8; 5] = [14, 17, 31, 17, 17];
const R: [u8; 5] = [30, 17, 30, 18, 17];

fn sign(k: &mut Kit, x: f32, y: f32, letters: &[[u8; 5]]) {
    for (i, letter) in letters.iter().enumerate() {
        for (row, bits) in letter.iter().enumerate() {
            for column in (0..5).filter(|c| bits >> (4 - c) & 1 == 1) {
                let u = x + (i * 6 + column) as f32 * 2.;
                k.dab(u, y + row as f32 * 4., Snow);
                k.dab(u, y + row as f32 * 4. + 2., Snow);
            }
        }
    }
}

/// Rows of vines and orchard trees below the mountain, as (x, y, width, height).
const VINES: [(f32, f32, f32, f32); 4] = [
    (724., 410., 130., 138.),
    (720., 562., 150., 140.),
    (446., 564., 156., 138.),
    (926., 446., 52., 80.),
];

/// Paddocks left to dry off for hay.
const HAY: [(f32, f32, f32, f32); 2] = [(1302., 236., 92., 104.), (880., 296., 130., 72.)];

fn within(fields: &[(f32, f32, f32, f32)], margin: f32, x: f32, y: f32) -> bool {
    fields.iter().any(|(u, v, w, h)| {
        (-margin..w + margin).contains(&(x - u)) && (-margin..h + margin).contains(&(y - v))
    })
}

/// How thick the gum trees stand: above 0.7 is bush, below 0 is open hillside.
fn bush(x: f32, y: f32) -> f32 {
    (x * 0.031 + (y * 0.023).sin() * 1.6).sin() + (y * 0.038 + x * 0.011).cos()
}

pub fn bathurst() -> Track {
    let mut k = Kit::new(
        "Mount Panorama, Bathurst",
        3,
        &survey::bathurst::DATA,
        Grass,
    );
    k.ground(|x, y, now| {
        let speck = ((x * 12.9898 + y * 78.233).sin() * 43758.547).rem_euclid(1.);
        if within(&VINES, 0., x, y) {
            if x.rem_euclid(8.) < 3. { Dirt } else { now }
        } else if within(&HAY, 0., x, y) && speck < 0.55 {
            Sand
        } else if x < 640. && bush(x, y) + speck * 0.9 - (y - 660.).max(0.) * 0.03 > 2.05 {
            Dirt // leaf litter and bare earth under the gums
        } else {
            now
        }
    });
    sign(&mut k, 268., 300., &[M, O, U, N, T]);
    sign(&mut k, 250., 326., &[P, A, N, O, R, A, M, A]);

    // Farm dams.
    k.blob((510., 455.), (15., 13.), 0., Water);
    k.blob((903., 641.), (8., 8.), 0., Water);
    k.blob((966., 653.), (8., 9.), 0., Water);
    k.blob((1151., 100.), (8., 7.), 0., Water);

    // Farm lanes, and the tracks through the campgrounds on the mountain.
    for road in [
        &[(1403., 372.), (1403., 0.)][..],
        &[
            (585., 402.),
            (585., 555.),
            (882., 555.),
            (884., 674.),
            (1028., 678.),
        ],
        &[(320., 412.), (400., 495.), (548., 495.), (548., 402.)],
        &[
            (770., 210.),
            (850., 235.),
            (1040., 200.),
            (1260., 235.),
            (1300., 260.),
        ],
        &[
            (180., 60.),
            (90., 90.),
            (20., 110.),
            (130., 180.),
            (160., 260.),
            (120., 330.),
        ],
        &[(20., 110.), (20., 260.), (150., 250.)],
        &[
            (210., 40.),
            (300., 12.),
            (420., 6.),
            (530., 30.),
            (560., 100.),
            (600., 130.),
        ],
        &[(420., 6.), (640., 10.), (650., 70.), (610., 110.)],
        &[(868., 730.), (868., 799.)],
        &[(1080., 412.), (1080., 650.), (1340., 650.)],
        &[(1130., 412.), (1130., 650.)],
        &[(1080., 545.), (1340., 545.)],
    ] {
        k.path(road, 5., Dirt);
    }
    // The paddock behind the pits, the hotel forecourt and the racing museum.
    k.path(&[(1352., 440.), (1352., 640.)], 52., Concrete);
    k.path(&[(1180., 756.), (1290., 756.)], 26., Concrete);
    k.path(&[(1370., 758.), (1415., 758.)], 34., Concrete);

    // Across the top there is no verge at all, just road, concrete edge and wall.
    k.strip(985.0..2360., 8., 12., Concrete);
    k.strip(985.0..2360., -8., -12., Concrete);

    // Gravel on the flat, where there is room for it.
    k.strip(95.0..200., 12., 26., Sand); // Hell Corner
    k.strip(820.0..930., -12., -32., Sand); // Griffins Bend
    k.strip(1690.0..1840., 12., 26., Sand); // McPhillamy Park
    k.strip(2265.0..2360., 12., 24., Sand); // Forrest's Elbow
    k.strip(3130.0..3250., -12., -26., Sand); // The Chase, first kink
    k.strip(3225.0..3370., 12., 44., Sand); // the braking zone below it
    k.strip(3350.0..3470., -12., -28., Sand); // and the way out
    k.strip(3625.0..3745., 12., 34., Sand); // Murray's Corner

    k.gates(&[
        145., 400., 700., 855., 980., 1120., 1210., 1330., 1450., 1590., 1740., 1880., 1980.,
        2060., 2180., 2300., 2420., 2700., 3000., 3130., 3230., 3300., 3390., 3670.,
    ]);

    // Pits on the infield side, grandstands over the road behind the main straight.
    k.pits(3750.0..70., -1., 5);
    k.row(3745.0..75., -40., 13., House);
    k.row(3745.0..95., 13.4, 3.8, Barrier);
    k.row(3745.0..95., 21.5, 12., Stand);
    k.row(3750.0..70., 33.5, 12., Stand);
    // Hell Corner, Griffins Bend, the Chase and Murray's.
    k.row(150.0..230., 33., 12., Stand);
    k.row(165.0..220., -24., 12., Stand);
    k.row(3315.0..3355., 51., 12., Stand);
    k.row(3390.0..3470., -36., 12., Stand);
    k.row(3662.0..3735., 42., 12., Stand);

    // The walls.
    k.row(1040.0..1170., 13.2, 3.8, Barrier); // The Cutting
    k.row(1090.0..1130., -13.2, 3.8, Barrier);
    k.row(1240.0..1290., -13.2, 3.8, Barrier); // Reid Park
    k.row(1880.0..1990., 13.2, 3.8, Barrier); // Skyline
    k.row(1990.0..2160., 13.2, 3.8, Barrier); // The Esses and the Dipper
    k.row(1985.0..2110., -13.2, 3.8, Barrier);

    // Crowds on the mountain and around the fast corners at its foot.
    k.fans(1050.0..1160., 19., 11.);
    k.fans(1240.0..1400., 18., 16.);
    k.fans(1420.0..1660., 18., 11.);
    k.fans(1690.0..1840., 31., 9.);
    k.fans(1860.0..1960., 19., 11.);
    k.fans(2270.0..2350., 29., 10.);
    k.fans(100.0..200., 28.5, 10.);
    k.fans(830.0..920., -37., 12.);
    k.fans(3230.0..3360., 45.5, 11.);
    k.fans(3630.0..3730., 36.5, 10.);

    // Campers, farms, the hotel at the Chase and the museum at Murray's.
    for y in [430., 474., 570., 614.] {
        k.prop(1096., y, House, 0);
        k.prop(1146., y, House, 0);
    }
    for x in [
        1180., 1194., 1208., 1222., 1236., 1250., 1376., 1390., 1404.,
    ] {
        k.prop(x, 750., House, 0);
    }
    // Each pair is one building, x then y.
    for &[x, y] in [
        36., 128., 76., 118., 96., 112., 40., 160., 84., 172., 36., 206., 86., 214., 110., 218.,
        40., 236., 104., 276., 112., 296., 92., 262., 330., 24., 350., 20., 440., 22., 484., 30.,
        506., 38., 575., 26., 596., 24., 618., 28., 580., 48., 602., 46., 624., 50., 586., 72.,
        610., 78., 730., 436., 550., 250., 770., 282., 906., 274., 880., 245., 964., 420., 878.,
        520., 806., 632., 406., 578., 360., 592., 318., 670., 700., 686., 600., 674., 180., 690.,
        850., 760., 888., 764., 850., 780., 888., 784., 270., 772., 1018., 232., 1062., 278.,
        1142., 144., 1260., 306., 1020., 440., 1440., 250., 1460., 262., 1440., 280., 1462., 292.,
    ]
    .as_chunks::<2>()
    .0
    {
        k.prop(x, y, House, 0);
    }
    // Gum trees cover the mountain and thin out over the farmland below.
    k.trees(192, 8., 41, |x, y, clearance| {
        let tidy = (1050. ..1500.).contains(&x) && y > 385.;
        let letters = (240. ..356.).contains(&x) && (290. ..346.).contains(&y);
        let open = tidy || letters || within(&VINES, 6., x, y) || within(&HAY, 4., x, y);
        let thick = if x < 640. { 0.55 } else { 1.35 };
        !open && clearance > 7. && (bush(x, y) > thick || (x < 480. && clearance < 24.))
    });
    k.finish()
}
