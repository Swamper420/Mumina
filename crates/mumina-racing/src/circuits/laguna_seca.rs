//! Laguna Seca. Round the lake from the Andretti Hairpin to Turn 5, up the Rahal Straight
//! to the top of a dry Californian hill, then down through the Corkscrew, a blind left and
//! right that drops as far as a five storey building.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// Sun-bleached grass: straw patches with ragged edges that thicken and thin over the hills.
fn hillside(x: f32, y: f32) -> Surface {
    let swell = (x * 0.021 + (y * 0.017).sin() * 1.7).sin() + (y * 0.029 - x * 0.008).cos();
    let patch = (x * 0.13 + (y * 0.09).sin() * 2.).sin() * (y * 0.17 + (x * 0.07).cos() * 2.).cos();
    let speck = ((x * 12.9898 + y * 78.233).sin() * 43758.547).rem_euclid(1.);
    // The irrigated ground around the lake stays green.
    let lake = ((x - 660.) / 190.).hypot((y - 240.) / 130.);
    let dry = swell * 0.32 + patch * 0.6 + speck * 0.75 - (1.25 - lake).max(0.) * 4.;
    if !(3.0..796.).contains(&y) {
        Grass
    } else if dry > 0.42 {
        Sand
    } else {
        Grass
    }
}

pub fn laguna_seca() -> Track {
    let mut k = Kit::new("Laguna Seca", 3, &survey::laguna_seca::DATA, Grass);
    k.ground(|x, y, _| hillside(x, y));

    // Perimeter roads and the tracks through the campgrounds on the hills.
    for road in [
        &[
            (0., 205.),
            (120., 250.),
            (197., 298.),
            (288., 362.),
            (284., 640.),
            (275., 700.),
        ][..],
        &[(288., 362.), (385., 225.), (474., 60.), (520., 0.)],
        &[
            (197., 298.),
            (290., 240.),
            (318., 190.),
            (215., 215.),
            (100., 160.),
            (62., 190.),
        ],
        &[(284., 640.), (200., 640.), (165., 580.), (205., 520.)],
        &[(200., 640.), (240., 790.)],
        &[
            (862., 0.),
            (900., 50.),
            (1080., 80.),
            (1180., 160.),
            (1235., 230.),
            (1245., 335.),
        ],
        &[
            (1245., 335.),
            (1190., 430.),
            (1130., 520.),
            (1150., 680.),
            (1290., 690.),
            (1499., 560.),
        ],
        &[(1245., 335.), (1040., 434.), (1070., 530.), (1130., 520.)],
        &[
            (450., 540.),
            (520., 465.),
            (640., 460.),
            (760., 445.),
            (815., 400.),
        ],
        &[
            (640., 460.),
            (632., 690.),
            (700., 705.),
            (708., 600.),
            (694., 460.),
        ],
        &[(865., 475.), (858., 640.), (800., 700.), (700., 705.)],
    ] {
        k.path(road, 5., Dirt);
    }

    // The paved paddock fills the middle of the infield behind the pits.
    k.path(&[(890., 180.), (835., 350.)], 58., Concrete);
    k.path(&[(928., 175.), (1105., 278.)], 50., Concrete);

    // Laguna Seca means dry lagoon. It has been full since the infield was built in 1988.
    k.blob((664., 218.), (90., 54.), 4., Water);
    k.blob((636., 206.), (36., 27.), -10., Grass);
    k.path(&[(640., 190.), (656., 150.)], 7., Grass);
    k.blob((700., 330.), (50., 17.), -8., Water);
    k.blob((744., 296.), (12., 30.), 8., Water);
    k.blob((820., 293.), (9., 17.), 0., Water);
    k.blob((1356., 208.), (44., 17.), -42., Water);

    // Mown verge between the kerbs and everything else.
    k.strip(60.0..3180., -10., -18., Grass);
    k.strip(3160.0..3120., 10., 18., Grass);

    // Deep gravel waits outside every corner, ringed by a mown edge.
    for (from, to, near, far) in [
        (460., 660., 13., 44.),     // Andretti Hairpin
        (770., 900., -13., -36.),   // Turn 3
        (1030., 1150., -13., -34.), // Turn 4
        (1430., 1590., 13., 42.),   // Turn 5
        (1840., 1960., 13., 38.),   // Turn 6
        (2250., 2450., 13., 36.),   // The Corkscrew, first left
        (2385., 2470., -13., -26.), // and the right below it
        (2520., 2690., 13., 42.),   // Rainey Curve
        (2790., 2920., -13., -36.), // Turn 10
        (3040., 3150., 13., 34.),   // Turn 11
    ] {
        let edge = far + 5_f32.copysign(far);
        k.strip(from - 8.0..to + 8., near, edge, Grass);
        k.strip(from..to, near, far, Sand);
    }

    k.gates(&[
        160., 320., 470., 555., 640., 760., 850., 1000., 1110., 1300., 1510., 1700., 1890., 2100.,
        2290., 2350., 2415., 2600., 2730., 2850., 2980., 3095.,
    ]);

    // Pits on the infield side, the main grandstand on the hill across from them.
    k.pits(3150.0..110., -1., 5);
    k.row(3165.0..140., 14.5, 3.8, Barrier);
    k.row(3165.0..140., 22.5, 12., Stand);
    k.row(3170.0..130., 34.5, 12., Stand);
    k.row(3165.0..90., -42., 13., House);
    // Seats over the infield, at the hairpin and on the hill at Turn 6.
    k.row(1140.0..1290., -31., 12., Stand);
    k.row(500.0..620., 57., 12., Stand);
    k.row(1460.0..1570., 55., 12., Stand);
    k.row(1850.0..1920., 51., 12., Stand);
    k.row(3050.0..3140., 45., 12., Stand);

    // Walls on the climb and the brow of the Rahal Straight.
    k.row(1660.0..1740., 14.5, 3.8, Barrier);
    k.row(2060.0..2130., -14.5, 3.8, Barrier);

    // The Corkscrew hillside is the best seat in American racing.
    k.fans(2235.0..2440., 43., 5.);
    k.fans(2240.0..2340., -17., 5.);
    k.fans(2470.0..2520., 18., 6.);
    k.fans(2530.0..2690., 49., 9.);
    k.fans(200.0..330., 18., 11.);
    k.fans(480.0..640., 47., 9.);
    k.fans(1440.0..1580., 47., 9.);
    k.fans(1850.0..1950., 43., 9.);
    k.fans(2800.0..2910., -41., 10.);
    k.fans(3050.0..3140., 38., 9.);

    // Paddock garages, the lake island, then campers on the hills.
    for i in 0..7 {
        let i = i as f32;
        k.prop(980. + 16. * i, 220. + 9.2 * i, House, 0);
    }
    // Each pair is one building, x then y.
    for &[x, y] in [
        833., 196., 848., 214., 866., 220., 884., 226., 918., 160., 932., 168., 900., 270., 880.,
        300., 862., 330., 625., 206., 643., 200., 563., 234., 848., 398., 950., 82., 968., 92.,
        796., 18., 812., 22., 1115., 82., 257., 572., 797., 685., 120., 190., 150., 200., 180.,
        236., 225., 200., 250., 236., 222., 340., 236., 372., 214., 400., 246., 412., 190., 560.,
        180., 610., 222., 664., 228., 720., 250., 690., 1156., 122., 1199., 558., 1440., 633.,
        1424., 646., 1090., 460., 1100., 490., 1080., 500.,
    ]
    .as_chunks::<2>()
    .0
    {
        k.prop(x, y, House, 0);
    }
    // Coast oaks stand alone or in loose groves in the folds of the hills.
    k.trees(176, 11., 23, |x, y, clearance| {
        let grove = (x * 0.023 + 2.).sin() + (y * 0.031 + x * 0.006).cos();
        clearance > 16. && grove > 0.55
    });
    k.finish()
}
