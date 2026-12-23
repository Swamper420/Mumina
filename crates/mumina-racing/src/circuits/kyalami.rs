//! Kyalami, "my home" in Zulu, on the highveld north of Johannesburg. Anticlockwise and never
//! level: over the Kink, down through Crowthorne and the Jukskei Sweep, round Sunset, out to
//! Leeukop, then the plunge down the Mineshaft and the climb from Ingwe back to the pits.
//! Surroundings traced from OpenStreetMap, (c) OpenStreetMap contributors, ODbL 1.0.
use super::{
    kit::{Kit, curve},
    survey,
};
use crate::track::surface;
use mumina_protocol::racing::{Prop::*, Surface::*, *};

/// Highveld grass in a dry winter: straw, with green in the hollows and red soil on the tops.
fn veld(x: f32, y: f32) -> Surface {
    let swell = (x * 0.017 + (y * 0.021).sin() * 1.4).sin() + (y * 0.026 - x * 0.009).cos();
    let tuft = (x * 0.15 + (y * 0.08).sin() * 2.).sin() * (y * 0.19 + (x * 0.06).cos() * 2.).cos();
    let speck = ((x * 12.9898 + y * 78.233).sin() * 43758.547).rem_euclid(1.);
    let dry = swell * 0.4 + tuft * 0.5 + speck * 0.8;
    if dry > 1.45 {
        Dirt
    } else if dry > 0.75 {
        Sand
    } else {
        Grass
    }
}

pub fn kyalami() -> Track {
    let mut k = Kit::new("Kyalami", 2, &survey::kyalami::DATA, Grass);
    k.ground(|x, y, _| veld(x, y));

    // Business parks press against the fence in the north. Their yards are paved.
    k.field(
        &[
            (890., 40.),
            (1010., 30.),
            (1100., 60.),
            (1240., 90.),
            (1460., 110.),
            (1499., 150.),
            (1499., 330.),
            (1400., 352.),
            (880., 374.),
            (872., 300.),
        ],
        |x, y| {
            let street = (x * 0.98 + y * 0.2).rem_euclid(92.) < 7. || (286. ..293.).contains(&y);
            if street { Asphalt } else { Concrete }
        },
    );
    k.field(
        &[(300., 0.), (560., 0.), (520., 34.), (372., 112.)],
        |_, _| Concrete,
    );
    // Service roads, the skid pan behind the pits and the handling track on the infield.
    k.path(
        &curve(&[
            (740., 300.),
            (768., 340.),
            (776., 420.),
            (820., 490.),
            (880., 540.),
            (960., 574.),
            (1015., 594.),
            (1010., 630.),
        ]),
        7.,
        Dirt,
    );
    k.path(&[(1090., 546.), (1360., 520.)], 11., Concrete);
    k.path(&[(1100., 570.), (1350., 546.)], 11., Concrete);
    k.path(
        &curve(&[
            (972., 558.),
            (947., 552.),
            (918., 530.),
            (934., 510.),
            (980., 524.),
            (1030., 520.),
            (1054., 545.),
            (1072., 594.),
            (1130., 606.),
            (1204., 609.),
            (1226., 636.),
            (1280., 606.),
            (1322., 602.),
            (1338., 628.),
            (1296., 660.),
            (1266., 638.),
            (1234., 659.),
            (1196., 640.),
            (1140., 623.),
            (1050., 614.),
            (1028., 552.),
            (1004., 543.),
            (972., 558.),
            (947., 552.),
            (918., 530.),
        ]),
        7.,
        Asphalt,
    );
    // The paddock and the convention centre.
    k.field(
        &[(572., 596.), (822., 604.), (826., 640.), (566., 640.)],
        |_, _| Concrete,
    );
    k.path(&[(690., 560.), (760., 500.), (790., 560.)], 9., Concrete);
    k.path(&[(1024., 760.), (1130., 780.)], 40., Concrete);
    // A spruit runs through the bush in the valley, with a dam on it.
    k.path(
        &curve(&[
            (640., 290.),
            (610., 330.),
            (560., 380.),
            (520., 460.),
            (524., 540.),
            (500., 620.),
            (470., 700.),
            (440., 799.),
            (430., 850.),
        ]),
        5.,
        Water,
    );
    k.blob((400., 420.), (64., 26.), 24., Sand);
    k.blob((400., 420.), (56., 20.), 24., Water);

    // Paved run-off and gravel at every corner since the 2015 rebuild.
    for (from, to, near, far) in [
        (610., 760., 12., 42.),     // Crowthorne
        (850., 940., -12., -30.),   // Jukskei Sweep
        (960., 1150., 12., 36.),    // Barbeque
        (1530., 1740., -12., -40.), // Sunset
        (1930., 2060., 12., 36.),   // Clubhouse
        (2200., 2300., 12., 28.),   // The Esses
        (2370., 2480., -12., -30.),
        (2780., 2990., 12., 40.),   // Leeukop
        (3280., 3440., 12., 38.),   // The Mineshaft
        (3620., 3740., -12., -34.), // The Crocodiles
        (3900., 3990., -12., -34.), // Cheetah
        (4140., 4270., 12., 40.),   // Ingwe
    ] {
        k.strip(from..to, near, near + (far - near) * 0.4, Concrete);
        k.strip(from..to, near + (far - near) * 0.4, far, Sand);
    }

    k.gates(&[
        180., 380., 560., 680., 780., 900., 1020., 1110., 1300., 1480., 1620., 1760., 1900., 2010.,
        2180., 2290., 2430., 2620., 2780., 2890., 3050., 3240., 3380., 3560., 3690., 3860., 3960.,
        4090., 4210.,
    ]);

    // Pits inside the straight, below the long convention centre. The stand is opposite.
    k.pits(4330.0..150., -1., 5);
    k.row(4310.0..140., -44., 11.5, House);
    k.row(4330.0..180., 20., 12., Stand);
    k.row(4350.0..150., 32., 12., Stand);
    k.row(640.0..740., 48., 12., Stand); // Crowthorne
    k.row(1010.0..1100., 42., 12., Stand); // Barbeque
    k.row(1560.0..1700., -46., 12., Stand); // Sunset
    k.row(1950.0..2040., 42., 12., Stand); // Clubhouse
    k.row(2830.0..2920., 46., 12., Stand); // Leeukop
    k.row(4170.0..4250., 46., 12., Stand); // Ingwe

    k.row(300.0..420., 14., 3.8, Barrier);
    k.row(3060.0..3240., -14., 5.7, Barrier);
    k.row(3760.0..3860., 14., 3.8, Barrier);

    // Braai smoke and deck chairs on the banks.
    k.fans(200.0..300., 14., 7.);
    k.fans(620.0..750., 44., 6.);
    k.fans(970.0..1130., 39., 7.);
    k.fans(1540.0..1720., -42., 7.);
    k.fans(1780.0..1880., -14., 9.);
    k.fans(1940.0..2050., 39., 7.);
    k.fans(2790.0..2970., 42., 7.);
    k.fans(3290.0..3420., 41., 7.);
    k.fans(3630.0..3720., -37., 7.);
    k.fans(4150.0..4260., 43., 6.);

    for (x, y) in [
        (676., 539.),
        (700., 526.),
        (730., 494.),
        (742., 482.),
        (818., 460.),
        (1050., 756.),
        (1066., 764.),
        (1112., 780.),
        (357., 78.),
        (372., 96.),
        (410., 60.),
        (430., 52.),
        (454., 40.),
        (480., 16.),
        (510., 14.),
        (540., 10.),
    ] {
        k.prop(x, y, House, 0);
    }
    // Warehouses and showrooms between the streets of the business park.
    for j in 0..13 {
        for i in 0..46 {
            let (x, y) = (888. + i as f32 * 13., 48. + j as f32 * 25.);
            let lot = (i / 3 * 5 + j * 3 + i * j) % 7 < 3;
            let yard = k.clearance(x, y) > 14. && surface(&k.track, x, y) == Concrete;
            if lot && yard {
                k.prop(x, y, House, 0);
            }
        }
    }
    // Thorn trees dot the veld and crowd along the stream.
    k.trees(130, 8., 37, |x, y, _| {
        (430. ..640.).contains(&x) && y > 320. && ((x - 540.) / 90.).abs() < 1.
    });
    k.trees(150, 13., 11, |x, y, clearance| {
        let bush = (x * 0.02 + 2.).sin() + (y * 0.028 + 0.5).cos();
        clearance > 14. && bush > 0.2
    });
    k.finish()
}
