//! Shanghai International Circuit. The snail: two right-handers that tighten for ever and a
//! left that lets go, drawn after the character "shang". Then the infield sweeps, the long
//! banked right onto a straight of over a kilometre, and the hairpin at the end of it.
//! Built on a drained marsh, with water on every side.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{
    kit::{Kit, curve},
    survey,
};
use mumina_protocol::racing::{Prop::*, Surface::*, *};
use std::f32::consts::TAU;

/// Car parks: rows of bays between tarmac lanes.
fn bays(k: &mut Kit, outline: &[(f32, f32)], turn: f32) {
    let (sin, cos) = turn.to_radians().sin_cos();
    k.field(outline, |x, y| {
        let row = (x * cos + y * sin).rem_euclid(14.);
        if row < 5. {
            Asphalt
        } else if row < 6.5 {
            Gravel
        } else {
            Concrete
        }
    });
}

pub fn shanghai() -> Track {
    let mut k = Kit::new("Shanghai", 2, &survey::shanghai::DATA, Grass);

    // Moats and canals around the site, and the ponds inside it.
    k.path(
        &curve(&[
            (560., -30.),
            (548., 30.),
            (522., 120.),
            (511., 200.),
            (500., 300.),
            (450., 400.),
            (416., 490.),
            (410., 550.),
            (390., 590.),
            (320., 600.),
            (240., 610.),
            (140., 645.),
            (90., 700.),
            (62., 760.),
            (52., 830.),
        ]),
        9.,
        Water,
    );
    k.path(
        &curve(&[
            (1070., 580.),
            (1080., 540.),
            (1106., 488.),
            (1152., 450.),
            (1212., 438.),
            (1274., 450.),
            (1326., 480.),
            (1364., 526.),
            (1380., 585.),
            (1374., 650.),
            (1352., 706.),
            (1320., 752.),
            (1276., 790.),
            (1230., 820.),
        ]),
        9.,
        Water,
    );
    for lake in [
        &[(564., 94.), (590., 0.), (556., 0.), (527., 56.)][..],
        &[(506., 302.), (533., 204.), (489., 216.), (488., 297.)],
        &[(491., 339.), (478., 335.), (433., 401.), (467., 438.)],
        &[
            (421., 600.),
            (436., 547.),
            (400., 556.),
            (400., 592.),
            (406., 602.),
        ],
        &[(240., 627.), (243., 606.), (133., 632.), (160., 653.)],
        &[(143., 661.), (115., 643.), (69., 728.), (72., 799.)],
        &[(713., 799.), (623., 799.), (670., 780.)],
        &[(911., 787.), (821., 791.), (866., 765.)],
        &[
            (911., 276.),
            (890., 317.),
            (893., 368.),
            (878., 351.),
            (875., 315.),
            (888., 289.),
        ],
        &[
            (963., 572.),
            (1053., 577.),
            (1063., 588.),
            (1052., 597.),
            (927., 597.),
        ],
        &[(1333., 325.), (1323., 327.), (1338., 445.), (1360., 474.)],
        &[
            (1221., 384.),
            (1236., 350.),
            (1200., 340.),
            (1177., 359.),
            (1195., 385.),
        ],
    ] {
        k.field(lake, |_, _| Water);
    }
    k.blob((1206., 42.), (56., 19.), 8., Water);
    k.blob((1320., 80.), (44., 14.), 28., Water);
    k.blob((1204., 44.), (15., 8.), 0., Grass);

    // The team village stands on stilts in its own lake behind the paddock.
    k.field(
        &[
            (706., 250.),
            (750., 300.),
            (762., 380.),
            (744., 460.),
            (716., 496.),
            (648., 486.),
        ],
        |_, _| Water,
    );
    k.path(&[(716., 262.), (722., 380.), (682., 484.)], 7., Concrete);
    k.path(&[(690., 316.), (752., 330.)], 5., Concrete);
    k.path(&[(676., 380.), (756., 392.)], 5., Concrete);
    k.path(&[(664., 440.), (742., 446.)], 5., Concrete);

    // The metro station in its round plaza, and the car parks around the gates.
    for (radius, width) in [(168., 11.), (90., 40.)] {
        let ring: Vec<_> = (0..=48)
            .map(|i| (i as f32 * TAU / 48.).sin_cos())
            .map(|(sin, cos)| (305. + radius * cos, 266. + radius * sin))
            .collect();
        k.path(&ring, width, Concrete);
    }
    for i in 0..4 {
        let (sin, cos) = (0.25 + i as f32 * TAU / 4.).sin_cos();
        k.path(
            &[
                (305. + 60. * cos, 266. + 60. * sin),
                (305. + 166. * cos, 266. + 166. * sin),
            ],
            9.,
            Concrete,
        );
    }
    k.path(&[(262., 300.), (344., 226.)], 26., Snow);
    k.path(&[(268., 294.), (338., 232.)], 5., Water);
    bays(
        &mut k,
        &[(136., 396.), (250., 470.), (130., 620.), (66., 572.)],
        -55.,
    );
    bays(
        &mut k,
        &[
            (0., 600.),
            (40., 604.),
            (92., 640.),
            (30., 760.),
            (0., 780.),
        ],
        -55.,
    );
    bays(
        &mut k,
        &[(1416., 0.), (1499., 0.), (1499., 80.), (1430., 106.)],
        70.,
    );
    k.field(
        &[(320., 480.), (396., 470.), (388., 580.), (330., 588.)],
        |_, _| Concrete,
    );
    // Asphalt everywhere behind the pits and between the inner legs.
    k.field(
        &[(668., 210.), (700., 226.), (640., 486.), (600., 478.)],
        |_, _| Concrete,
    );
    k.path(&[(1010., 380.), (1036., 500.)], 34., Concrete);
    // The club circuit links.
    k.path(
        &[(748., 186.), (820., 255.), (814., 310.), (856., 372.)],
        9.,
        Concrete,
    );
    k.path(
        &[
            (775., 544.),
            (684., 600.),
            (608., 633.),
            (592., 600.),
            (546., 590.),
        ],
        9.,
        Concrete,
    );
    k.path(&[(1084., 618.), (990., 653.), (976., 700.)], 9., Concrete);
    k.path(&[(820., 630.), (690., 664.), (520., 684.)], 9., Concrete);
    // The kart track next to Turn 7.
    k.path(
        &curve(&[
            (1090., 420.),
            (1116., 389.),
            (1199., 327.),
            (1251., 330.),
            (1284., 305.),
            (1302., 330.),
            (1302., 410.),
            (1282., 402.),
            (1264., 351.),
            (1222., 410.),
            (1164., 390.),
            (1146., 414.),
            (1104., 430.),
            (1086., 470.),
            (1078., 440.),
            (1090., 420.),
            (1116., 389.),
            (1199., 327.),
        ]),
        7.,
        Asphalt,
    );

    // Tarmac run-off with gravel behind it.
    for (from, to, near, far) in [
        (170., 420., -12., -34.),   // The snail
        (430., 560., 12., 26.),     // its tail
        (560., 640., -12., -28.),   // Turn 4
        (980., 1110., -12., -40.),  // Turn 6
        (1330., 1540., 12., 32.),   // Turn 7
        (1600., 1730., -12., -34.), // Turn 8
        (1760., 1860., 12., 34.),   // Turn 9
        (1850., 1930., 12., 30.),   // Turn 10
        (2220., 2300., 12., 24.),   // Turn 11
        (2320., 2560., -12., -30.), // Turns 12 and 13
        (3480., 3640., -12., -42.), // The hairpin
        (3790., 3880., 12., 34.),   // Turn 16
    ] {
        k.strip(from..to, near, near + (far - near) * 0.45, Concrete);
        k.strip(from..to, near + (far - near) * 0.45, far, Sand);
    }

    k.gates(&[
        150., 240., 320., 400., 465., 530., 620., 780., 960., 1050., 1200., 1380., 1500., 1660.,
        1810., 1890., 2100., 2270., 2360., 2480., 2620., 2850., 3100., 3350., 3540., 3680., 3860.,
        4040.,
    ]);

    k.pits(4110.0..110., 1., 5);
    k.row(4030.0..120., 46., 11.5, House);
    // The main stand under the two great wings, four deep.
    for (row, side) in [-20., -31., -42., -53.].into_iter().enumerate() {
        k.row(4030.0 + row as f32 * 8.0..140., side, 12., Stand);
    }
    // Stand B wraps round the snail. K and H face each other across the hairpin.
    for side in [-42., -53.] {
        k.row(170.0..330., side, 12., Stand);
    }
    for side in [-19., -30., -41.] {
        k.row(3300.0..3470., side, 12., Stand);
        k.row(3660.0..3780., side, 12., Stand);
    }
    // The crescent outside Turn 13.
    for side in [-38., -49.] {
        k.row(2330.0..2570., side, 12.5, Stand);
    }
    k.row(1000.0..1090., -48., 12., Stand);

    k.row(2950.0..3200., 13.5, 3.8, Barrier);
    k.row(2060.0..2200., -13.5, 5.7, Barrier);

    k.fans(180.0..400., -37., 6.);
    k.fans(440.0..540., 29., 7.);
    k.fans(980.0..1100., -43., 7.);
    k.fans(1350.0..1500., -14., 9.);
    k.fans(1620.0..1720., -37., 8.);
    k.fans(1780.0..1850., 37., 8.);
    k.fans(2330.0..2560., -33., 6.);
    k.fans(3300.0..3460., -14., 7.);
    k.fans(3500.0..3620., -45., 6.);
    k.fans(3670.0..3770., -14., 7.);
    k.fans(4060.0..100., -14., 9.);

    // The team houses on the lake go in as pavilions on the walkways.
    for i in 0..6 {
        let y = 276. + i as f32 * 38.;
        let x = 716. - i as f32 * 6.;
        k.blob((x, y), (8., 8.), 0., Concrete);
        k.prop(x, y, House, 0);
    }
    for (x, y) in [(748., 330.), (752., 392.), (738., 446.), (670., 440.)] {
        k.blob((x, y), (8., 8.), 0., Concrete);
        k.prop(x, y, House, 0);
    }
    // Marshals' houses, the media centre and the offices by the kart track.
    for (x, y) in [
        (268., 288.),
        (280., 278.),
        (330., 238.),
        (342., 230.),
        (349., 510.),
        (360., 520.),
        (928., 50.),
        (969., 28.),
        (985., 34.),
        (999., 39.),
        (1030., 42.),
        (1060., 30.),
        (1074., 40.),
        (1014., 83.),
        (1104., 90.),
        (1194., 104.),
        (1285., 143.),
        (1281., 236.),
        (1191., 281.),
        (1096., 293.),
        (1008., 285.),
        (958., 330.),
        (958., 350.),
        (1011., 390.),
        (1011., 410.),
        (1017., 460.),
        (1030., 480.),
        (1029., 524.),
        (1050., 520.),
        (1111., 521.),
        (1353., 540.),
        (1347., 664.),
        (1289., 748.),
        (979., 775.),
        (731., 769.),
        (632., 777.),
        (491., 556.),
    ] {
        k.prop(x, y, House, 0);
    }
    // Young trees in rows: everything here was planted when the circuit was built.
    for i in 0..44 {
        let a = i as f32 * TAU / 44.;
        k.prop(305. + 140. * a.cos(), 266. + 140. * a.sin(), Tree, 0);
    }
    for i in 0..30 {
        let s = 4000. + i as f32 * 11.;
        let (x, y) = k.beside(s, -76.);
        k.prop(x, y, Tree, 0);
    }
    k.trees(330, 9., 83, |x, y, clearance| {
        let stand = (x * 0.023 + 0.4).sin() + (y * 0.031).cos();
        let infield = (800. ..1100.).contains(&x) && (380. ..640.).contains(&y);
        clearance > 16. && (stand > 0.7 || infield && stand > 0.)
    });
    k.finish()
}
