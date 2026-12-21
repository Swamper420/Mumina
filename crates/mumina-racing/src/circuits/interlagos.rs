//! Interlagos, the Autódromo José Carlos Pace. Anticlockwise through a natural bowl in São
//! Paulo: down the Senna S, along the Reta Oposta to the lakes, a tangle of slow infield
//! corners, then the long climb from Junção back to the line. The abandoned outer circuit
//! still sweeps around the outside and the city presses against the fence.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// City blocks: concrete streets around red-earth lots, with a house or a yard on
/// every lot that has room. `turn` is in degrees clockwise.
fn town(k: &mut Kit, at: (f32, f32), turn: f32, columns: usize, rows: usize) {
    let (sin, cos) = turn.to_radians().sin_cos();
    let place = |u: f32, v: f32| (at.0 + u * cos - v * sin, at.1 + u * sin + v * cos);
    let (wide, deep) = (columns as f32 * 12., rows as f32 * 15. - 5.);
    let (mut u, mut v) = (-6., -8.);
    while v < deep {
        while u < wide {
            let (x, y) = place(u, v);
            if k.clearance(x, y) > 28. {
                // A street along every second row and across every sixth column.
                let street = (v + 8.).rem_euclid(30.) < 6. || (u + 6.).rem_euclid(72.) < 5.;
                k.dab(x, y, if street { Concrete } else { Dirt });
            }
            u += 1.2;
        }
        u = -6.;
        v += 1.2;
    }
    for j in 0..rows {
        for i in 0..columns {
            // Every fourth lot or so is a yard with a tree in it.
            let yard = (i * 7 + j * 5 + i * i * 3) % 11 < 3;
            let nudge = if j % 2 == 0 { 3. } else { 0. };
            let (x, y) = place(i as f32 * 12. + 2., j as f32 * 15. + nudge);
            if k.clearance(x, y) > 33. {
                k.prop(x, y, if yard { Tree } else { House }, 0);
            }
        }
    }
}

pub fn interlagos() -> Track {
    let mut k = Kit::new("Interlagos", 2, &survey::interlagos::DATA, Grass);

    // The old outer circuit: Curvas 1 and 2 outside the Senna S, then Curvas 3 and 4 from
    // the end of the Reta Oposta up to Junção.
    let west = [
        (225., 350.),
        (160., 388.),
        (112., 428.),
        (80., 480.),
        (68., 540.),
        (76., 600.),
        (104., 660.),
        (150., 712.),
        (212., 746.),
        (290., 762.),
        (400., 762.),
    ];
    let east = [
        (1050., 757.),
        (1130., 766.),
        (1220., 766.),
        (1300., 742.),
        (1362., 700.),
        (1402., 640.),
        (1418., 570.),
        (1412., 500.),
        (1390., 440.),
        (1350., 390.),
    ];
    for bend in [&west[..], &east[..]] {
        k.path(bend, 16., Dirt);
        k.path(bend, 13., Concrete);
    }
    k.ground(|x, y, now| {
        let wear = (x * 0.09).sin() + (y * 0.13).cos() + (x * 0.71 + y * 1.13).sin() * 0.9;
        let crack = (x * 12.9898 + y * 78.233).sin().abs();
        match now {
            Concrete if wear > 1.85 => Grass,
            Concrete if crack < 0.09 => Gravel,
            _ => now,
        }
    });

    // The two lakes in the bowl, with a stream between them, and banks of red earth.
    k.blob((900., 610.), (122., 62.), 12., Dirt);
    k.blob((900., 612.), (112., 52.), 12., Water);
    k.blob((500., 610.), (72., 44.), -25., Dirt);
    k.blob((500., 612.), (62., 35.), -25., Water);
    k.path(
        &[(555., 610.), (640., 640.), (720., 620.), (800., 600.)],
        5.,
        Water,
    );

    // Cuttings and terraces of red earth where the slopes were dug out for the corners.
    k.strip(2180.0..2440., -34., -48., Dirt);
    k.strip(2670.0..2840., 30., 44., Dirt);
    k.strip(3740.0..3990., -18., -30., Dirt);
    k.strip(1690.0..1870., 26., 38., Dirt);

    // The kart track, and service roads from the paddock to the infield.
    k.path(
        &[
            (1240., 560.),
            (1330., 560.),
            (1345., 580.),
            (1330., 600.),
            (1290., 598.),
            (1280., 612.),
            (1295., 630.),
            (1335., 632.),
            (1330., 655.),
            (1250., 660.),
            (1232., 640.),
            (1250., 610.),
            (1228., 590.),
            (1240., 560.),
        ],
        7.,
        Asphalt,
    );
    k.path(
        &[(420., 300.), (470., 390.), (590., 440.), (750., 385.)],
        6.,
        Dirt,
    );
    k.path(
        &[(470., 390.), (400., 500.), (330., 640.), (350., 750.)],
        6.,
        Dirt,
    );
    k.path(
        &[(1130., 160.), (1170., 250.), (1240., 330.), (1282., 440.)],
        6.,
        Dirt,
    );

    // Run-off.
    k.strip(285.0..400., 13., 34., Concrete); // Senna S
    k.strip(420.0..530., -13., -32., Sand);
    k.strip(560.0..820., 13., 26., Concrete); // Curva do Sol
    k.strip(1470.0..1640., 13., 36., Sand); // Descida do Lago
    k.strip(1700.0..1860., 13., 28., Sand);
    k.strip(2190.0..2430., -13., -36., Sand); // Ferradura
    k.strip(2560.0..2670., -13., -34., Sand); // Laranja
    k.strip(2680.0..2830., 13., 34., Sand); // Pinheirinho
    k.strip(3010.0..3130., -13., -34., Sand); // Bico de Pato
    k.strip(3200.0..3400., 13., 28., Sand); // Mergulho
    k.strip(3555.0..3680., 13., 34., Concrete); // Junção

    k.gates(&[
        200., 325., 400., 470., 650., 850., 1150., 1450., 1590., 1790., 2000., 2220., 2380., 2520.,
        2610., 2740., 2900., 3055., 3170., 3320., 3480., 3640., 3900., 4300.,
    ]);

    // Pits and paddock inside the main straight, below the big covered grandstands.
    k.pits(4690.0..120., -1., 5);
    k.row(4730.0..90., -44., 16., House);
    k.row(4560.0..4842., 20.5, 12., Stand);
    k.row(6.0..258., 20.5, 12., Stand);
    k.row(4704.0..4842., 34., 12., Stand);
    k.row(6.0..70., 34., 12., Stand);
    k.row(4400.0..4544., 21., 12., Stand);
    k.row(980.0..1220., 19.5, 12., Stand); // Reta Oposta

    // Walls at the road on the climb to the line.
    k.row(3860.0..3990., 14.4, 4., Barrier);
    for (x, y, turns) in [
        (108., 433., 3),
        (250., 755., 7),
        (1180., 768., 6),
        (1392., 446., 11),
    ] {
        for step in [-5.7, -1.9, 1.9, 5.7_f32] {
            let (sin, cos) = (turns as f32 * 15_f32).to_radians().sin_cos();
            k.prop(x + cos * step, y + sin * step, Barrier, turns);
        }
    }

    // The torcida.
    k.fans(320.0..400., 38., 8.);
    k.fans(440.0..520., -36., 7.);
    k.fans(620.0..780., 30., 13.);
    k.fans(890.0..970., 18., 11.);
    k.fans(1230.0..1330., 18., 12.);
    k.fans(1500.0..1620., 39., 12.);
    k.fans(2220.0..2390., -40., 16.);
    k.fans(2580.0..2660., -37., 9.);
    k.fans(3030.0..3110., -37., 9.);
    k.fans(3580.0..3660., 38., 8.);
    k.fans(4090.0..4380., 20., 24.);

    // Neighbourhoods against the fence on every side.
    town(&mut k, (166., 260.), -29.5, 36, 4);
    town(&mut k, (1306., 42.), 58., 28, 4);
    town(&mut k, (48., 440.), 90., 19, 2);

    // Open grassland, with a few trees around the lakes, the paddock and the infield bends.
    let groves = [
        (430., 575., 36.),
        (640., 580., 34.),
        (760., 690., 36.),
        (1030., 670., 34.),
        (560., 330., 40.),
        (960., 190., 40.),
        (1190., 330., 50.),
        (740., 230., 30.),
        (1290., 510., 36.),
        (130., 620., 36.),
        (1150., 240., 24.),
    ];
    k.trees(48, 7., 1977, |x, y, _| {
        groves.iter().any(|&(u, v, r)| (x - u).hypot(y - v) < r)
    });
    k.finish()
}
