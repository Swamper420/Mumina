//! Le Mans, the Circuit de la Sarthe. Past the packed grandstands and under the Dunlop
//! Bridge, through the Esses to Tertre Rouge, then the endless Mulsanne straight between
//! the pines. Indianapolis, Arnage and the Porsche Curves lead back to the Ford chicanes.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// Everything below is listed as x, y pairs. The Roules Crotte stream crosses the lap at
/// the Porsche Curves and again at the first Mulsanne chicane.
const STREAMS: &[&[f32]] = &[
    &[
        1011., 0., 1021., 47., 1001., 65., 992., 91., 972., 95., 950., 142., 946., 158.,
    ],
    &[
        945., 198., 941., 230., 938., 330., 944., 453., 930., 482., 955., 540., 918., 617., 917.,
        648.,
    ],
    &[908., 698., 900., 738., 886., 772., 868., 800.],
    &[900., 738., 806., 706., 756., 712., 640., 742., 604., 800.],
];
/// Public roads and the lanes between the campsites.
const ROADS: &[&[f32]] = &[
    &[872., 262., 860., 330., 836., 520., 826., 626.],
    &[806., 694., 796., 740., 806., 800.],
    &[0., 428., 24., 436., 80., 500., 214., 598., 420., 800.],
    &[470., 0., 480., 38.],
    &[1040., 420., 1046., 560., 1024., 660.],
    &[836., 520., 890., 544., 906., 600.],
    &[1493., 120., 1470., 330., 1495., 440., 1495., 800.],
];
/// The runway and taxiways of the airport beside the start straight.
const RUNWAY: &[&[f32]] = &[&[1170., 45., 1361., 267.]];
const TAXIWAYS: &[&[f32]] = &[
    &[1318., 150., 1436., 288., 1400., 312., 1361., 267.],
    &[1235., 120., 1260., 90., 1322., 154.],
    &[1331., 232., 1358., 198.],
];
/// The Bugatti circuit through the infield. It does not join the lap here.
const BUGATTI: &[&[f32]] = &[
    &[
        1420., 571., 1413., 562., 1405., 538., 1396., 491., 1388., 482., 1376., 485., 1369., 500.,
    ],
    &[
        1369., 500., 1370., 519., 1396., 601., 1394., 610., 1386., 612., 1377., 606., 1349., 530.,
    ],
    &[
        1349., 530., 1315., 448., 1307., 440., 1293., 441., 1284., 436., 1236., 386., 1234., 374.,
    ],
];
/// Karting des 24 Heures, Alain Prost and Maison Blanche, the small circuits by the lap.
const KARTING: &[&[f32]] = &[
    &[
        960., 240., 984., 262., 992., 278., 956., 286., 950., 262., 960., 240.,
    ],
    &[
        1067., 284., 1043., 274., 1030., 279., 1072., 296., 1064., 311., 1046., 298., 1012., 292.,
    ],
    &[
        1012., 292., 1014., 301., 1072., 325., 1088., 306., 1086., 292., 1067., 284.,
    ],
    &[
        1054., 203., 1142., 245., 1166., 258., 1150., 262., 1128., 250., 1064., 226., 1048., 212.,
        1054., 203.,
    ],
];
/// Lakes and ponds: x, y, half width, half height.
const LAKES: &[f32] = &[
    413., 467., 11., 11., 440., 472., 10., 17., 467., 500., 13., 11., 461., 530., 12., 7., 450.,
    560., 8., 11., 481., 566., 7., 8., 576., 722., 22., 7., 742., 485., 9., 25., 776., 500., 22.,
    8., 994., 310., 22., 7., 1294., 580., 9., 26., 1296., 624., 7., 9.,
];
/// Arnage, Mulsanne, the houses and restaurants along the straight, paddock, and airport.
const HOUSES: &[f32] = &[
    452., 14., 456., 34., 498., 14., 502., 34., 522., 24., 542., 36., 562., 20., 584., 40., 606.,
    26., 340., 40., 358., 60., 376., 36., 30., 480., 50., 510., 24., 524., 78., 540., 60., 566.,
    104., 562., 90., 592., 128., 590., 122., 620., 160., 610., 1040., 730., 1056., 733., 1072.,
    736., 1108., 744., 1124., 747., 1140., 750., 1172., 757., 1188., 760., 1090., 764., 1156.,
    776., 1026., 752., 780., 754., 824., 742., 838., 762., 1262., 62., 1272., 74., 1284., 84.,
    1296., 94., 1308., 104., 1280., 394., 1294., 400., 1308., 406., 1322., 412., 1100., 296.,
    1346., 488., 1300., 466.,
];

pub fn le_mans() -> Track {
    let mut k = Kit::new("Le Mans", 3, &survey::le_mans::DATA, Grass);

    for (lines, width, ground) in [
        (STREAMS, 5., Water),
        (ROADS, 5., Concrete),
        (RUNWAY, 15., Concrete),
        (TAXIWAYS, 6., Concrete),
        (BUGATTI, 9., Asphalt),
        (KARTING, 5., Asphalt),
    ] {
        for line in lines {
            let points: Vec<_> = line.as_chunks().0.iter().map(|&[x, y]| (x, y)).collect();
            k.path(&points, width, ground);
        }
    }
    for &[x, y, w, h] in LAKES.as_chunks().0 {
        k.blob((x, y), (w, h), 0., Water);
    }
    k.blob((1290., 108.), (30., 8.), 48., Concrete); // Airport apron
    k.blob((1300., 392.), (38., 15.), 30., Concrete); // Paddock
    k.blob((1110., 756.), (24., 5.), 11., Concrete); // Restaurant car park

    // The sand oval of the Hunaudières horse track.
    let oval: Vec<_> = (0..=32)
        .map(|i| (i as f32 / 16. * std::f32::consts::PI).sin_cos())
        .map(|(sin, cos)| (1098. + 34. * cos - 12. * sin, 540. + 66. * sin + 6. * cos))
        .collect();
    k.path(&oval, 7., Sand);
    // The big wheel of the funfair, inside the Bugatti circuit.
    let rim = |i: usize| {
        let (sin, cos) = (i as f32 / 12. * std::f32::consts::PI).sin_cos();
        (1350. + 19. * cos, 446. + 19. * sin)
    };
    k.path(&(0..=24).map(rim).collect::<Vec<_>>(), 3., Concrete);
    for i in [0, 4, 8] {
        k.path(&[rim(i), rim(i + 12)], 1., Concrete);
    }
    k.blob((1350., 446.), (4., 4.), 0., Concrete);
    // The football stadium and the Antarès arena beside Tertre Rouge.
    k.blob((1368., 690.), (30., 22.), 0., Concrete);
    k.blob((1368., 690.), (17., 9.), 0., Grass);
    k.blob((1262., 700.), (19., 19.), 0., Concrete);
    k.blob((1262., 700.), (13., 13.), 0., Gravel);
    // Bunkers of the golf course inside Mulsanne corner.
    for (x, y) in [
        (150., 392.),
        (176., 420.),
        (188., 366.),
        (212., 398.),
        (228., 446.),
        (232., 340.),
    ] {
        k.blob((x, y), (6., 4.), 30., Sand);
    }
    // White dashes along the runway.
    for i in 1..18 {
        let f = i as f32 / 18.;
        let (x, y) = (1170. + 191. * f, 45. + 222. * f);
        k.path(&[(x, y), (x + 3., y + 3.5)], 1., Snow);
    }
    // Campsites: white and tan tents pitched in loose rows.
    for (x, y, columns, rows) in [
        (1186., 416., 7, 9),
        (1048., 436., 6, 4),
        (750., 186., 13, 8),
        (872., 300., 7, 9),
        (962., 460., 8, 13),
        (1222., 506., 7, 8),
    ] {
        for i in 0..columns * rows {
            let (column, row) = (i % columns, i / columns);
            let pick = (column * 7 + row * 11 + column * row * 3) % 8;
            if pick == 0 {
                continue;
            }
            let u = x + column as f32 * 9. + (pick % 3) as f32 * 2.;
            let v = y + row as f32 * 9. + (pick % 2) as f32 * 2.;
            let tent = [Snow, Sand, Snow, Concrete][pick % 4];
            for (a, b) in [(0., 0.), (2., 0.), (0., 2.), (2., 2.)] {
                k.dab(u + a, v + b, tent);
            }
        }
    }

    // Run-off: gravel at the classic corners, tarmac at the chicanes.
    k.strip(88.0..184., -12., -30., Sand); // Dunlop curve
    k.strip(190.0..232., 12., 24., Sand); // Dunlop chicane
    k.strip(340.0..388., 12., 26., Sand); // Esses
    k.strip(392.0..446., -12., -26., Sand);
    k.strip(455.0..540., -12., -30., Sand); // Tertre Rouge
    k.strip(1010.0..1100., -10., -22., Concrete); // First Mulsanne chicane
    k.strip(1020.0..1076., -22., -34., Sand);
    k.strip(1508.0..1604., 10., 22., Concrete); // Second Mulsanne chicane
    k.strip(1520.0..1584., 22., 34., Sand);
    k.strip(1925.0..2022., -12., -38., Sand); // Mulsanne corner
    k.strip(1900.0..1956., -10., -24., Concrete);
    k.strip(2482.0..2536., 12., 34., Sand); // Indianapolis
    k.strip(2550.0..2604., -10., -26., Concrete); // Arnage
    k.strip(2890.0..2966., -12., -34., Sand); // Porsche Curves
    k.strip(2962.0..3044., 12., 30., Sand);
    k.strip(3066.0..3130., -12., -32., Sand);
    k.strip(3136.0..3186., 12., 24., Sand); // Corvette
    k.strip(3330.0..3376., 10., 22., Concrete); // Ford chicanes
    k.strip(3366.0..3416., -12., -22., Sand);

    k.gates(&[
        140., 215., 300., 372., 410., 495., 800., 1030., 1062., 1110., 1350., 1545., 1580., 1800.,
        1955., 2200., 2445., 2505., 2572., 2915., 3000., 3090., 3155., 3345.,
    ]);

    // Pits on the inside, the long wall of grandstands across from them.
    k.pits(3404.0..102., 1., 5);
    k.row(3412.0..84., -21., 11.5, Stand);
    k.row(3440.0..76., -33., 11.5, Stand);
    k.row(3440.0..70., 42., 11.5, Stand);
    k.row(100.0..190., -38., 12.5, Stand);
    k.row(222.0..322., -21., 11.5, Stand);
    k.row(400.0..440., -34., 11.5, Stand);
    k.row(470.0..520., -38., 12.5, Stand);
    k.row(1985.0..2030., -44., 11.5, Stand);
    k.row(2560.0..2600., -34., 13., Stand);
    k.row(3330.0..3365., -20., 11.5, Stand);
    for x in [1356., 1368., 1380.] {
        k.prop(x, 673., Stand, 0);
        k.prop(x, 706., Stand, 12);
    }
    // The towers of the Dunlop Bridge.
    for side in [-15.5, 15.5] {
        let at = k.beside(238., side);
        k.blob(at, (6., 6.), 0., Concrete);
        k.prop(at.0, at.1, House, 0);
    }

    // Concrete walls and guard rail.
    k.row(250.0..330., 13.5, 3.8, Barrier); // Down from the bridge
    k.row(1005.0..1030., 13.5, 3.8, Barrier); // Stream at the first chicane
    k.row(2606.0..2640., -13.5, 3.8, Barrier); // Arnage exit
    k.row(3050.0..3066., 13.5, 3.8, Barrier); // Stream in the Porsche Curves
    k.row(2968.0..3044., 33., 3.8, Barrier); // Porsche Curves
    k.row(3196.0..3270., -13.5, 3.8, Barrier); // Maison Blanche

    // Fans fill the banks, and camp around Arnage and Mulsanne for the night.
    k.fans(92.0..184., -32., 4.);
    k.fans(254.0..320., 17., 5.);
    k.fans(344.0..384., 29., 4.);
    k.fans(396.0..444., -28.5, 4.);
    k.fans(460.0..530., -33., 5.);
    k.fans(1940.0..2010., -40.5, 4.);
    k.fans(2490.0..2530., 37., 4.);
    k.fans(2555.0..2604., -28.5, 4.);
    k.fans(2900.0..2960., -37., 5.);
    k.fans(3070.0..3125., -35., 6.);
    for i in 0..14 {
        let turn = i as f32 * 0.45;
        k.prop(
            1350. + 24. * turn.cos(),
            446. + 24. * turn.sin(),
            Spectator,
            i,
        );
    }

    for &[x, y] in HOUSES.as_chunks().0 {
        k.prop(x, y, House, 0);
    }

    // Pines line the Mulsanne and the road to Indianapolis, with woods on both sides.
    k.trees(190, 6.5, 24, |x, y, clearance| {
        let s_side = y > 520. + (x - 200.) * 0.2 || x < 480. && y > 110.;
        s_side && x < 1000. && clearance < 15.
    });
    k.trees(202, 6., 77, |x, y, clearance| {
        let wood = (150. ..700.).contains(&x) && (100. ..460.).contains(&y);
        let stand = (x * 0.05).sin() + (y * 0.06 + x * 0.01).cos();
        (wood || clearance < 26. && (520. ..820.).contains(&x)) && stand > 0.8
    });
    k.finish()
}
