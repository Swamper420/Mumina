//! Nürburgring Nordschleife, the Green Hell. A narrow road through the Eifel forest with
//! seventy corners and hardly any run-off: down the Fuchsröhre to Breidscheid, up the long
//! climb to the concrete Karussell and over the jumps at Pflanzgarten, all of it around
//! the village and castle ruin of Nürburg.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// Streams, roads and lanes as x, y pairs. The brooks of Quiddelbach, the Fuchsröhre and
/// Herschbroich meet in the Adenau valley and leave through the town.
const BROOKS: &[&[f32]] = &[
    &[
        412., 560., 420., 505., 424., 400., 470., 374., 545., 352., 598., 306., 660., 312.,
    ],
    &[660., 312., 716., 304., 752., 250., 766., 206., 776., 150.],
    &[
        410., 262., 500., 218., 572., 244., 660., 228., 752., 236., 766., 206.,
    ],
    &[
        1080., 552., 1030., 548., 950., 532., 892., 496., 866., 440., 850., 372.,
    ],
    &[850., 372., 800., 316., 766., 240.],
    &[770., 104., 758., 60., 746., 0.],
    &[1316., 424., 1342., 520., 1370., 700., 1350., 800.],
];
/// The B258 beside the Döttinger Höhe and the B257 from Adenau past Quiddelbach.
const ROADS: &[&[f32]] = &[
    &[
        520., 750., 640., 766., 880., 766., 975., 772., 1060., 745., 1150., 708., 1210., 664.,
    ],
    &[1210., 664., 1296., 650., 1352., 580., 1500., 512.],
    &[768., 0., 786., 60., 784., 100.],
    &[
        790., 152., 782., 206., 726., 290., 590., 292., 520., 362., 436., 390., 438., 446.,
    ],
    &[438., 446., 342., 462., 312., 562., 276., 574., 258., 562.],
    &[204., 552., 170., 562., 96., 600., 0., 470.],
];
const LANES: &[&[f32]] = &[
    &[770., 262., 770., 480., 726., 540., 752., 640., 720., 690.],
    &[770., 420., 836., 408., 880., 480.],
    &[160., 90., 260., 84., 340., 26., 470., 2.],
    &[410., 700., 470., 676., 540., 668., 630., 696.],
    &[470., 676., 478., 650., 486., 632.],
];
/// The modern Grand Prix circuit loops away behind T13 without joining the road.
const GRAND_PRIX: &[&[f32]] = &[
    &[
        360., 759., 263., 784., 232., 784., 252., 760., 222., 745., 217., 753., 228., 766.,
    ],
    &[228., 766., 204., 800.],
    &[
        184., 800., 202., 770., 188., 745., 196., 733., 257., 717., 322., 740.,
    ],
];
/// Adenau, Breidscheid, Herschbroich, Quiddelbach, Nürburg, Wimbach and Meuspath.
const HOUSES: &[f32] = &[
    732., 14., 716., 28., 738., 40., 722., 52., 742., 64., 728., 78., 796., 14., 806., 30., 796.,
    44., 812., 58., 802., 74., 748., 88., 758., 168., 752., 186., 748., 206., 800., 166., 806.,
    184., 798., 202., 786., 224., 838., 352., 836., 392., 862., 368., 850., 424., 878., 408., 890.,
    446., 902., 480., 866., 484., 404., 416., 392., 436., 384., 422., 372., 442., 356., 446., 398.,
    472., 376., 474., 322., 470., 410., 486., 354., 482., 448., 668., 464., 662., 486., 660., 504.,
    658., 522., 658., 488., 682., 508., 678., 528., 680., 546., 682., 452., 692., 200., 76., 222.,
    96., 240., 74., 264., 100., 280., 66., 310., 62., 850., 782., 868., 782., 886., 784., 690.,
    782., 672., 786., 286., 750., 304., 745.,
];

pub fn nordschleife() -> Track {
    let mut k = Kit::new(
        "Nürburgring Nordschleife",
        3,
        &survey::nordschleife::DATA,
        Grass,
    );

    for (lines, width, ground) in [
        (BROOKS, 4., Water),
        (ROADS, 5., Concrete),
        (LANES, 4., Dirt),
        (GRAND_PRIX, 8., Asphalt),
    ] {
        for line in lines {
            let points: Vec<_> = line.as_chunks().0.iter().map(|&[x, y]| (x, y)).collect();
            k.path(&points, width, ground);
        }
    }
    k.blob((498., 578.), (13., 7.), 20., Water); // Burgweiher
    k.blob((436., 13.), (22., 9.), 5., Water);
    k.blob((846., 98.), (12., 6.), 20., Water);

    // The Grand Prix paddock.
    k.blob((302., 752.), (44., 9.), -14., Concrete);
    // The castle ruin of Nürburg: curtain wall, courtyard and keep on the hilltop.
    k.blob((505., 624.), (20., 15.), 0., Gravel);
    k.blob((505., 624.), (16., 11.), 0., Dirt);
    for (x, y) in [
        (488., 616.),
        (521., 615.),
        (490., 634.),
        (520., 634.),
        (506., 621.),
    ] {
        k.blob((x, y), (4., 4.), 0., Concrete);
    }

    // What little run-off there is.
    k.strip(236.0..282., -11., -20., Sand); // Hohenrain
    k.strip(438.0..480., -11., -20., Sand); // Hatzenbach
    k.strip(884.0..940., -11., -28., Sand); // Aremberg
    k.strip(1112.0..1136., 11., 19., Sand); // Adenauer Forst
    k.strip(1136.0..1176., -11., -22., Sand);
    k.strip(1312.0..1362., -11., -19., Sand); // Kallenhard
    k.strip(1716.0..1758., -11., -21., Sand); // Bergwerk
    k.strip(2136.0..2176., -11., -19., Sand); // Klostertal
    k.strip(2596.0..2640., -11., -21., Sand); // Brünnchen
    k.strip(2738.0..2776., -11., -21., Sand); // Pflanzgarten
    k.strip(2985.0..3040., 11., 24., Sand); // Kleines Karussell
    k.strip(3076.0..3140., -11., -26., Sand); // Galgenkopf

    k.gates(&[
        262., 325., 455., 560., 680., 860., 908., 1062., 1142., 1262., 1332., 1420., 1482., 1575.,
        1730., 2045., 2158., 2230., 2390., 2508., 2608., 2755., 3005., 3100.,
    ]);

    // Pits on the Döttinger Höhe, between the straight and the B258.
    k.pits(3312.0..66., -1., 4);
    k.row(3322.0..64., 17., 11.5, Stand);
    k.row(3330.0..50., 28., 26., House);
    // T13 and the stands of the Grand Prix circuit behind it.
    k.row(296.0..330., 19., 11.5, Stand);
    for i in 0..8 {
        let f = i as f32 * 11.5;
        k.prop(350. - f * 0.97, 775. + f * 0.24, Stand, 11);
    }
    // Forest corners with a stand or two in a clearing.
    k.row(450.0..480., -26., 11.5, Stand);
    k.row(1126.0..1170., -28., 11.5, Stand);
    k.row(2590.0..2640., -34., 9., Stand);
    k.row(2800.0..2840., -18., 11.5, Stand);
    k.row(2920.0..2950., 18., 11.5, Stand);
    k.row(3086.0..3116., -32., 11.5, Stand);

    // Steel barriers right at the edge of the road.
    k.row(846.0..880., 12.3, 3.8, Barrier); // Schwedenkreuz
    k.row(1000.0..1050., -12.3, 3.8, Barrier); // Fuchsröhre
    k.row(1470.0..1500., 12.3, 3.8, Barrier); // Wehrseifen
    k.row(1548.0..1586., 12.3, 3.8, Barrier); // Breidscheid bridge
    k.row(1548.0..1586., -12.3, 3.8, Barrier);
    k.row(1880.0..1920., -12.3, 3.8, Barrier); // Kesselchen
    k.row(2526.0..2560., 12.3, 3.8, Barrier); // Eschbach
    k.row(3040.0..3070., -12.3, 3.8, Barrier); // Galgenkopf

    // The banks where everybody stands, above all Brünnchen.
    k.fans(440.0..480., -21.5, 5.);
    k.fans(1100.0..1180., -24., 5.);
    k.fans(1546.0..1590., 15., 5.);
    k.fans(2190.0..2270., 13., 4.);
    k.fans(2480.0..2540., -12., 6.);
    k.fans(2566.0..2660., -23., 3.);
    k.fans(2580.0..2650., -28., 3.);
    k.fans(2730.0..2790., -23., 5.);
    k.fans(2950.0..3030., 27., 5.5);
    k.fans(640.0..690., -13., 6.);

    for &[x, y] in HOUSES.as_chunks().0 {
        k.prop(x, y, House, 0);
    }

    // The Karussell: only the inside of the hairpin is concrete.
    let slab: Vec<_> = (0..56)
        .flat_map(|i| [-7.5, -6.5, -5.5, -4.5, -3.5, -2.5].map(|side| (2200. + i as f32, side)))
        .map(|(s, side)| k.beside(s, side))
        .collect();

    // Forest crowds the road except on the open heights, then thickens in clumps behind.
    let open = |x: f32, y: f32| {
        [
            (268., 385., 45., 90.),
            (790., 725., 300., 40.),
            (1290., 610., 34., 50.),
            (945., 685., 34., 40.),
            (280., 755., 90., 50.),
        ]
        .iter()
        .any(|(u, v, a, b)| ((x - u) / a).hypot((y - v) / b) < 1.)
    };
    for i in 0..16 {
        let (sin, cos) = (i as f32 * 0.21 + 3.05).sin_cos();
        let out = if i % 2 == 0 { 1. } else { 1.3 };
        k.prop(505. + 30. * out * cos, 622. + 25. * out * sin, Tree, 0);
    }
    k.trees(270, 6., 27, |x, y, clearance| {
        let thicket = (x * 0.11).sin() + (y * 0.13).cos() > -0.5;
        !open(x, y) && (clearance < 9. || thicket && clearance < 17.)
    });
    k.trees(35, 5.5, 58, |x, y, _| {
        let stand = (x * 0.052 + 2.).sin() + (y * 0.061 + x * 0.013).cos();
        !open(x, y) && stand > 1.5
    });
    let mut track = k.finish();
    let (pitch, columns) = (track.layout.pitch(), track.layout.columns());
    for (x, y) in slab {
        let i = y as usize / pitch * columns + x as usize / pitch;
        track.terrain[i] = (track.terrain[i] & 0xf0) | Concrete as u8;
    }
    track
}
