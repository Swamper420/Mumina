//! Kemora, the Finnish club circuit at Veteli in Ostrobothnia. Flat out through the pines to
//! the far end and back round the gravel pits, then a knot of long, slow bends in front of a
//! small paddock that has hardly changed since the eighties.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{
    kit::{Kit, curve},
    survey,
};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

pub fn kemora() -> Track {
    let mut k = Kit::new("Kemora", 2, &survey::kemora::DATA, Grass);

    // Dry heath: sand shows through the moss between the pines.
    k.ground(|x, y, now| {
        let heath = (x * 0.061 + (y * 0.043).sin() * 1.6).sin() + (y * 0.077 + x * 0.021).cos();
        let speck = ((x * 12.9898 + y * 78.233).sin() * 43758.547).rem_euclid(1.);
        if heath + speck * 1.6 > 2.5 { Dirt } else { now }
    });

    // The gravel pits that filled with water, inside the far loop and beside it.
    for (ground, edge) in [(Sand, 1.16), (Water, 1.)] {
        for (at, size, turn) in [
            ((262., 160.), (46., 40.), 10.),
            ((284., 240.), (30., 62.), -18.),
            ((334., 350.), (38., 50.), -30.),
            ((478., 146.), (54., 13.), 54.),
            ((556., 240.), (54., 15.), 50.),
        ] {
            k.blob(at, (size.0 * edge, size.1 * edge), turn, ground);
        }
    }
    k.blob((190., 290.), (18., 42.), -16., Sand);

    // Forest roads, and the gravel yard around the race office.
    for lane in [
        &[
            (485., 118.),
            (604., 250.),
            (640., 276.),
            (670., 276.),
            (710., 242.),
            (764., 192.),
            (800., 162.),
            (940., 180.),
            (1090., 214.),
            (1210., 236.),
            (1499., 292.),
        ][..],
        &[
            (780., 436.),
            (800., 400.),
            (846., 262.),
            (880., 216.),
            (940., 180.),
        ],
        &[(990., 0.), (1050., 82.), (1095., 134.), (1100., 212.)],
        &[(815., 735.), (900., 768.), (985., 799.)],
        &[(1140., 799.), (1240., 764.), (1415., 684.), (1499., 664.)],
    ] {
        k.path(lane, 5., Dirt);
    }
    k.path(&[(1420., 660.), (1470., 600.), (1478., 480.)], 24., Gravel);
    k.path(&[(1230., 236.), (1330., 252.), (1470., 290.)], 26., Gravel);

    // The link that makes the short circuit, and the rallycross loop in the infield.
    k.path(
        &curve(&[
            (930., 500.),
            (896., 536.),
            (836., 572.),
            (800., 604.),
            (786., 641.),
            (800., 672.),
            (840., 690.),
        ]),
        14.,
        Asphalt,
    );
    k.path(
        &curve(&[
            (1180., 480.),
            (1214., 446.),
            (1299., 386.),
            (1331., 396.),
            (1362., 380.),
            (1386., 392.),
            (1376., 430.),
            (1340., 496.),
            (1310., 540.),
        ]),
        9.,
        Gravel,
    );
    // The kart track behind the pits.
    k.path(
        &curve(&[
            (1240., 660.),
            (1210., 690.),
            (1184., 720.),
            (1180., 744.),
            (1213., 737.),
            (1246., 706.),
            (1285., 700.),
            (1295., 660.),
            (1312., 648.),
            (1332., 680.),
            (1375., 672.),
            (1387., 654.),
            (1362., 624.),
            (1352., 600.),
            (1366., 570.),
            (1392., 540.),
        ]),
        7.,
        Asphalt,
    );

    // Loose sand outside the bends. Nobody has paved the run-off here.
    k.strip(230.0..360., -11., -27., Sand);
    k.strip(1160.0..1330., -11., -30., Sand);
    k.strip(1470.0..1720., -11., -28., Sand);
    k.strip(1890.0..2010., -11., -30., Sand);
    k.strip(2520.0..2760., 11., 30., Sand);
    k.strip(2830.0..3080., -11., -30., Sand);
    k.strip(3340.0..3530., 11., 30., Sand);
    k.strip(3870.0..4120., -11., -32., Sand);

    k.gates(&[
        150., 290., 500., 800., 1100., 1240., 1420., 1590., 1780., 1940., 2130., 2400., 2580.,
        2690., 2850., 2990., 3180., 3340., 3440., 3650., 3860., 3990., 4100.,
    ]);

    // Four garages in a tin shed outside the start straight.
    k.pits(4270.0..80., -1., 4);
    k.row(4280.0..90., -42., 10., House);
    k.row(4290.0..30., 17., 12., Stand);
    // The long covered stand on the back straight, and planks on the banks elsewhere.
    k.row(490.0..740., -22., 11.5, Stand);
    k.row(500.0..730., -34., 11.5, House);
    k.row(3400.0..3480., 41., 12., Stand);
    k.row(3960.0..4030., -42., 12., Stand);
    k.row(2850.0..2920., -42., 12., Stand);

    // Tyre walls at the pit wall end, the pond and the stand.
    k.row(480.0..750., -14., 3.8, Barrier);
    k.row(1950.0..2010., 14., 3.8, Barrier);
    k.row(3690.0..3740., 14., 3.8, Barrier);

    k.fans(470.0..740., -17., 6.);
    k.fans(210.0..350., -31., 6.);
    k.fans(1180.0..1300., -34., 9.);
    k.fans(1530.0..1640., -32., 10.);
    k.fans(2560.0..2740., 34., 7.);
    k.fans(2880.0..3040., -34., 7.);
    k.fans(3110.0..3240., 14., 9.);
    k.fans(3360.0..3500., 34., 6.);
    k.fans(3560.0..3700., -14., 9.);
    k.fans(3900.0..4090., -36., 6.);

    // The race office, the canteen, the sauna and a few summer cabins.
    for (x, y) in [
        (1268., 480.),
        (1300., 470.),
        (1484., 450.),
        (1486., 520.),
        (1440., 690.),
        (1460., 676.),
        (1300., 262.),
        (1330., 268.),
        (1360., 274.),
        (1410., 262.),
        (1440., 268.),
        (1120., 60.),
        (1136., 80.),
        (700., 160.),
        (730., 176.),
        (880., 24.),
        (40., 560.),
        (60., 580.),
        (420., 640.),
        (440., 660.),
    ] {
        k.prop(x, y, House, 0);
    }
    // Pines, close to the road and thick everywhere the paddock isn't.
    let open = |x: f32, y: f32| {
        let paddock = x > 1090. && y > 235. && y < 720.;
        let knot = x > 960. && x < 1420. && y > 330. && y < 640.;
        paddock || knot
    };
    k.trees(400, 6.5, 71, |x, y, clearance| {
        clearance < 30. && !(open(x, y) && (x * 0.05).sin() + (y * 0.06).cos() < 0.9)
    });
    k.trees(480, 6.5, 13, |x, y, _| {
        let stand = (x * 0.027 + 0.8).sin() + (y * 0.035 + x * 0.008).cos();
        !open(x, y) && stand > -0.1
    });
    k.finish()
}
