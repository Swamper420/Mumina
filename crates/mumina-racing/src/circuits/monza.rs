//! Autodromo Nazionale Monza. Flat out through the woods of the Royal Park, with three
//! chicanes, the two Lesmos and the long Parabolica in between. The abandoned banked oval
//! of the 1950s still runs through the trees and crosses over the lap before Ascari.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// A quarter turn or more of an ellipse, from one angle to another in degrees.
fn arc(at: (f32, f32), size: (f32, f32), from: i32, to: i32) -> Vec<(f32, f32)> {
    (from / 5..=to / 5)
        .map(|k| {
            let (sin, cos) = (k as f32 * 5.).to_radians().sin_cos();
            (at.0 + size.0 * cos, at.1 + size.1 * sin)
        })
        .collect()
}

pub fn monza() -> Track {
    let mut k = Kit::new("Monza", 3, &survey::monza::DATA, Grass);
    k.width(3420.0..340., 12.);

    // The river Lambro winds through the park, with the lake of the royal gardens beside it.
    k.path(
        &[
            (1140., 799.),
            (1090., 742.),
            (1010., 716.),
            (940., 726.),
            (870., 700.),
            (800., 640.),
            (730., 622.),
            (660., 640.),
            (600., 690.),
            (530., 706.),
            (470., 690.),
            (420., 726.),
            (400., 799.),
        ],
        9.,
        Water,
    );
    k.blob((335., 640.), (44., 22.), -20., Water);
    k.blob((338., 638.), (9., 6.), 0., Grass);

    // The banked oval: north curve, back straight and south curve, cracked and overgrown.
    let mut oval = vec![(700., 92.), (800., 98.)];
    oval.extend(arc((905., 284.), (205., 182.), -90, 90));
    oval.extend(arc((203., 272.), (194., 194.), 90, 210));
    k.path(&oval, 13., Dirt);
    k.path(&oval, 10., Concrete);
    k.ground(|x, y, now| {
        let wear = (x * 0.09).sin() + (y * 0.13).cos() + (x * 0.71 + y * 1.13).sin() * 0.9;
        let crack = (x * 12.9898 + y * 78.233).sin().abs();
        match now {
            Concrete if wear > 1.75 => Grass,
            Concrete if crack < 0.05 => Gravel,
            Dirt if crack < 0.6 => Grass,
            _ => now,
        }
    });

    // Avenues of the Royal Park, meeting in front of the Villa Reale.
    let avenues: [&[(f32, f32)]; 4] = [
        &[
            (120., 640.),
            (300., 560.),
            (560., 540.),
            (1000., 640.),
            (1170., 730.),
            (1230., 799.),
        ],
        &[(560., 540.), (560., 462.)],
        &[(300., 560.), (660., 799.)],
        &[(860., 607.), (900., 540.), (1000., 475.)],
    ];
    for avenue in avenues {
        k.path(avenue, 6., Dirt);
    }
    k.blob((126., 646.), (62., 46.), 0., Gravel);
    k.blob((126., 646.), (40., 28.), 0., Grass);

    // Run-off: tarmac escape roads at the first chicane, deep tan gravel elsewhere.
    k.path(&[(880., 57.), (1010., 54.)], 15., Concrete); // Variante del Rettifilo
    k.strip(405.0..470., 13., 26., Sand);
    k.strip(590.0..930., -13., -36., Sand); // Curva Grande
    k.strip(1115.0..1215., 13., 32., Sand); // Variante della Roggia
    k.strip(1160.0..1250., -13., -26., Sand);
    k.strip(1320.0..1470., -13., -38., Sand); // Lesmo 1
    k.strip(1560.0..1700., -13., -38., Sand); // Lesmo 2
    k.strip(2215.0..2330., 13., 34., Sand); // Variante Ascari
    k.strip(2280.0..2390., -13., -34., Sand);
    k.strip(2360.0..2460., 13., 30., Sand);
    k.strip(2940.0..3260., -13., -20., Concrete); // Parabolica
    k.strip(2950.0..3230., -20., -40., Sand);

    k.gates(&[
        200., 392., 414., 470., 640., 820., 1000., 1130., 1165., 1300., 1390., 1500., 1605., 1780.,
        1920., 2130., 2255., 2325., 2395., 2650., 2930., 3045., 3180., 3400.,
    ]);

    // The old banking passes over the lap on a bridge.
    k.track.objects.push(Object {
        at: Point { x: 1004, y: 447 },
        kind: Bridge,
        turns: 10,
    });

    // Pits and paddock inside the main straight, one endless grandstand across from them.
    k.blob((560., 118.), (120., 22.), 0., Concrete);
    k.pits(3470.0..170., 1., 5);
    k.row(3490.0..130., 42., 14., House);
    k.row(3540.0..40., 58., 24., House);
    k.row(3390.0..3598., -20.5, 12., Stand);
    k.row(6.0..325., -20.5, 12., Stand);
    k.row(350.0..390., -38., 12., Stand);
    k.row(1090.0..1150., -22., 12., Stand);
    k.row(1330.0..1440., -46., 12., Stand);
    k.row(2190.0..2330., 43., 12., Stand);
    k.row(2400.0..2470., 38., 12., Stand);
    k.row(2850.0..2940., -21., 12., Stand);
    k.row(3240.0..3330., -21., 12., Stand);

    // Guard rail at the edge of the woods, and fences closing off the old oval.
    k.row(1475.0..1545., -14., 4., Barrier);
    k.row(1950.0..1975., 14.5, 4., Barrier);
    k.row(2035.0..2060., 14.5, 4., Barrier);
    for (x, y, turns) in [(818., 100., 6), (1042., 426., 4), (962., 460., 6)] {
        for step in [-5.7, -1.9, 1.9, 5.7_f32] {
            let (sin, cos) = (turns as f32 * 15_f32).to_radians().sin_cos();
            k.prop(x + cos * step, y + sin * step, Barrier, turns);
        }
    }

    // The tifosi.
    k.fans(330.0..378., -29., 4.);
    k.fans(610.0..890., -39., 14.);
    k.fans(1115.0..1190., 36., 7.);
    k.fans(1330.0..1440., -41., 8.);
    k.fans(1580.0..1680., -41., 8.);
    k.fans(2215.0..2310., 37., 6.);
    k.fans(2295.0..2375., -38., 9.);
    k.fans(2390.0..2460., 32., 7.);
    k.fans(2860.0..2950., -29., 8.);
    k.fans(3240.0..3370., -29., 8.);

    // The Villa Reale, its wings around a courtyard, and farmhouses along the Lambro.
    for (x, y) in [
        (88., 622.),
        (88., 634.),
        (88., 646.),
        (88., 658.),
        (88., 670.),
        (100., 616.),
        (112., 616.),
        (100., 676.),
        (112., 676.),
        (700., 600.),
        (714., 606.),
        (704., 590.),
        (980., 690.),
        (994., 684.),
        (1050., 700.),
    ] {
        k.prop(x, y, House, 0);
    }
    // Avenue trees first, then the forest that closes in on the lap.
    for i in 0..12 {
        let (x, y) = (165. + i as f32 * 12., 619. - i as f32 * 5.3);
        k.prop(x, y + 9., Tree, 0);
        k.prop(x - 4., y - 8., Tree, 0);
    }
    let paddock = |x: f32, y: f32| x < 870. && (24. ..140.).contains(&y);
    k.row(600.0..930., -45., 13., Tree);
    k.row(607.0..930., -50., 20., Tree);
    for seed in [1922, 1950, 1971, 1988] {
        k.trees(60, 5., seed, |x, y, clearance| {
            let grove = (x * 0.043).sin() + (y * 0.051 + 1.).cos();
            !paddock(x, y) && clearance < 20. && grove > -0.35 && (x > 640. || clearance < 13.)
        });
    }
    k.trees(14, 9., 1950, |x, y, _| {
        y < 22. && (300. ..860.).contains(&x)
    });
    k.finish()
}
