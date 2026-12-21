//! Suzuka. The only figure of eight in Grand Prix racing: down through the S Curves and
//! Dunlop, under the bridge to the hairpin and Spoon, then back over it to 130R and the
//! Casio Triangle. The amusement park and its Ferris wheel stand beside the last corner.
use super::{centerline, kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};
use std::f32::consts::TAU;

pub fn suzuka() -> Track {
    let mut k = Kit::new("Suzuka", 2, &survey::suzuka::DATA, Grass);

    // Ponds between the wooded hills.
    k.blob((186., 698.), (44., 13.), 4., Water);
    k.blob((560., 470.), (40., 20.), -25., Water);
    k.blob((606., 446.), (22., 14.), 20., Water);
    k.blob((1210., 282.), (48., 22.), -18., Water);
    k.blob((960., 480.), (30., 16.), 30., Water);
    // Access roads through the hills and the tunnel road to the paddock.
    k.path(
        &[
            (20., 560.),
            (150., 540.),
            (300., 480.),
            (420., 400.),
            (640., 330.),
        ],
        5.,
        Dirt,
    );
    k.path(
        &[
            (420., 400.),
            (450., 250.),
            (610., 130.),
            (900., 90.),
            (1060., 30.),
        ],
        5.,
        Dirt,
    );
    k.path(
        &[(1120., 520.), (1230., 430.), (1390., 380.), (1490., 300.)],
        5.,
        Dirt,
    );

    // Gravel traps behind a grass verge, with tarmac where the modern circuit has it.
    k.strip(270.0..480., -13., -34., Sand); // Turns 1 and 2
    k.strip(580.0..680., 13., 34., Sand); // S Curves
    k.strip(670.0..770., -13., -34., Sand);
    k.strip(770.0..880., 13., 36., Sand);
    k.strip(880.0..1020., -13., -38., Sand);
    k.strip(1040.0..1180., 13., 34., Sand); // Gyakubank and Dunlop
    k.strip(1190.0..1340., 13., 22., Sand);
    k.strip(1420.0..1500., -13., -36., Sand); // Degner 1
    k.strip(1520.0..1600., -13., -38., Sand); // Degner 2
    k.strip(1790.0..1850., -13., -26., Sand);
    k.strip(1855.0..1960., 13., 38., Sand); // Hairpin
    k.strip(2060.0..2170., -13., -24., Sand);
    k.strip(2470.0..2590., 13., 40., Sand); // Spoon
    k.strip(2590.0..2710., 13., 36., Sand);
    k.strip(3320.0..3460., 10., 17., Concrete); // 130R
    k.strip(3330.0..3470., 17., 34., Sand);
    k.strip(3570.0..3650., -10., -20., Concrete); // Casio Triangle
    k.strip(3560.0..3660., -20., -40., Sand);
    k.strip(3640.0..3700., 13., 30., Sand);
    k.strip(3710.0..3830., -13., -24., Sand); // Final corner

    // The crossover. The legs meet at 56 degrees, so the decks are turned between the two:
    // cars below miss the ramp feet and cars above stay on the deck across the full road.
    for (x, y) in [(848, 298), (855, 306), (863, 313)] {
        k.track.objects.push(Object {
            at: Point { x, y },
            kind: Bridge,
            turns: 9,
        });
    }
    k.gates(&[
        290., 390., 480., 610., 710., 810., 930., 1100., 1290., 1400., 1490., 1570., 1760., 1890.,
        2010., 2200., 2420., 2590., 2760., 3010., 3400., 3560., 3650., 3780.,
    ]);
    k.pits(3890.0..70., 1., 5);
    k.row(3900.0..60., 44., 13., House);

    // The funfair outside the last corner: a Ferris wheel lying on its plaza, cabins around
    // the rim, with booths, a car park and the kart track next to it.
    let (wx, wy) = (900., 690.);
    k.blob((wx, wy), (46., 46.), 0., Concrete);
    k.blob((wx, wy), (31., 31.), 0., Snow);
    let rim = |i: usize, r: f32| {
        let a = i as f32 * TAU / 12.;
        (wx + r * a.cos(), wy + r * a.sin())
    };
    for i in 0..6 {
        k.path(&[rim(i, 27.), rim(i + 6, 27.)], 1., Gravel);
    }
    for i in 0..12 {
        k.path(&[rim(i, 27.), rim(i + 1, 27.)], 3., Dirt);
    }
    for i in 0..12 {
        let (x, y) = rim(i, 27.);
        k.prop(x, y, House, 0);
    }
    k.prop(wx, wy, House, 0);
    k.path(
        &[(850., 700.), (830., 760.), (900., 772.), (985., 768.)],
        8.,
        Concrete,
    );
    for i in 0..6 {
        k.prop(850. + i as f32 * 20., 783., House, 0);
        k.prop(850. + i as f32 * 20., 760., Spectator, i as u8);
        k.prop(845. + i as f32 * 9., 750., Spectator, 3 * i as u8);
    }
    k.blob((1200., 740.), (50., 24.), 0., Concrete);
    k.path(&[(1230., 742.), (1330., 752.), (1498., 738.)], 7., Concrete);
    let karts = [
        (1000., 655.),
        (1070., 648.),
        (1130., 662.),
        (1128., 692.),
        (1078., 690.),
        (1052., 712.),
        (1092., 734.),
        (1080., 762.),
        (1020., 764.),
        (980., 740.),
        (996., 700.),
    ];
    let lap: Vec<_> = (0..=karts.len() * 8)
        .map(|i| centerline(&karts, i / 8, (i % 8) as f32 / 8.))
        .collect();
    k.path(&lap, 7., Asphalt);

    // Grandstands: the main straight, Turns 1 and 2, the S Curves, Degner, the hairpin,
    // Spoon, 130R and the last corner.
    k.row(3870.0..130., -20., 12., Stand);
    k.row(3990.0..50., -32., 12., Stand);
    k.row(480.0..590., -20., 12., Stand);
    k.row(655.0..770., -44., 12., Stand);
    k.row(900.0..1010., -46., 12., Stand);
    k.row(1535.0..1590., -46., 12., Stand);
    k.row(1850.0..1960., 47., 12., Stand);
    k.row(2440.0..2530., 48., 12., Stand);
    k.row(2790.0..2850., 20., 12., Stand);
    k.row(3560.0..3650., -47., 12., Stand);
    k.row(3690.0..3800., -32., 12., Stand);

    // Walls where two legs run side by side, and at the bridge approaches.
    for i in 0..34 {
        // Only 7 m of grass here, so the wall stands closer to the road than `row` allows.
        let (x, y) = k.beside(2164. + i as f32 * 4., -13.6);
        if k.clearance(x, y) > 2.4 {
            k.track.objects.push(Object {
                at: Point {
                    x: x.round() as u16,
                    y: y.round() as u16,
                },
                kind: Barrier,
                turns: k.facing(2164. + i as f32 * 4.),
            });
        }
    }
    k.row(1256.0..1330., 23., 3.8, Barrier);
    k.row(3225.0..3262., 14.3, 3.8, Barrier);
    k.row(3225.0..3262., -14.3, 3.8, Barrier);

    // Fans on the grass banks.
    k.fans(290.0..370., -37., 9.);
    k.fans(490.0..580., -14., 8.);
    k.fans(590.0..670., 37., 9.);
    k.fans(670.0..760., -37., 6.);
    k.fans(780.0..870., 39., 9.);
    k.fans(890.0..1010., -41., 7.);
    k.fans(1430.0..1490., -39., 8.);
    k.fans(1530.0..1590., -41., 7.);
    k.fans(1860.0..1950., 41., 7.);
    k.fans(2470.0..2590., 43., 8.);
    k.fans(3345.0..3440., -16., 8.);
    k.fans(3570.0..3650., -43., 5.);
    k.fans(3700.0..3810., -27., 8.);

    // Hamlets on the edge of the forest.
    for (x, y) in [
        (120., 556.),
        (136., 528.),
        (104., 532.),
        (470., 238.),
        (486., 254.),
        (590., 112.),
        (1240., 412.),
        (1256., 436.),
        (1222., 446.),
        (1380., 398.),
        (1400., 362.),
    ] {
        k.prop(x, y, House, 0);
    }
    // Wooded hills above the S Curves and out to Spoon. The infield and the park stay open.
    k.trees(228, 7.5, 23, |x, y, clearance| {
        let paddock = (200. ..720.).contains(&x) && y > 660.;
        let park = (790. ..1240.).contains(&x) && y > 610.;
        let grove = (x * 0.017 + 0.6).sin() + (y * 0.024 + 1.).cos();
        !paddock && !park && (clearance < 22. || grove > 0.45)
    });
    k.finish()
}
