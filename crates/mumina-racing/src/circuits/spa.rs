//! Spa-Francorchamps. La Source, the plunge through Eau Rouge and Raidillon, the Kemmel
//! straight up to Les Combes, then downhill through Pouhon to Stavelot and back past
//! Blanchimont to the Bus Stop.
use super::{kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

pub fn spa() -> Track {
    let mut k = Kit::new("Spa-Francorchamps", 2, &survey::spa::DATA, Grass);

    // The Eau Rouge stream runs under the bottom of the hill, ending in a pond.
    k.path(
        &[(1130., 372.), (1112., 410.), (1118., 440.), (1100., 465.)],
        5.,
        Water,
    );
    k.path(
        &[(1066., 497.), (1050., 540.), (1068., 590.), (1052., 660.)],
        5.,
        Water,
    );
    k.blob((1040., 690.), (46., 22.), 15., Water);
    // Forest tracks and the road to Stavelot village.
    k.path(&[(40., 60.), (150., 90.), (196., 40.)], 5., Dirt);
    k.path(
        &[(330., 330.), (420., 260.), (640., 240.), (800., 90.)],
        5.,
        Dirt,
    );
    k.path(&[(700., 560.), (860., 470.), (960., 420.)], 5., Dirt);

    // Gravel and tarmac run-off, set back behind a grass verge.
    k.strip(60.0..170., -13., -38., Concrete); // La Source, outside
    k.strip(520.0..620., 13., 30., Sand); // Eau Rouge exit
    k.strip(600.0..720., -13., -34., Concrete); // Raidillon crest
    k.strip(1180.0..1290., -13., -40., Sand); // Les Combes
    k.strip(1290.0..1360., 13., 30., Sand);
    k.strip(1370.0..1480., -13., -30., Sand); // Malmedy
    k.strip(1520.0..1680., -13., -38., Sand); // Bruxelles
    k.strip(1690.0..1790., 13., 34., Sand); // Turn 9
    k.strip(1960.0..2190., 13., 44., Sand); // Pouhon
    k.strip(2340.0..2430., -13., -36., Sand); // Fagnes
    k.strip(2450.0..2540., 13., 32., Sand);
    k.strip(2570.0..2690., -13., -40., Sand); // Stavelot
    k.strip(2690.0..2830., -13., -28., Sand); // Paul Frère
    k.strip(3150.0..3380., 13., 34., Sand); // Blanchimont
    k.strip(3590.0..3670., -13., -34., Concrete); // Bus Stop
    k.strip(3670.0..3730., 13., 26., Sand);

    k.gates(&[
        150., 330., 480., 560., 640., 900., 1150., 1270., 1400., 1600., 1740., 1950., 2110., 2300.,
        2480., 2640., 2800., 3000., 3250., 3480., 3650.,
    ]);

    // Pits on the inside of the start straight, grandstands across from them.
    k.pits(3738.0..58., 1., 4);
    k.row(3745.0..70., -20., 12., Stand);
    k.row(3750.0..60., -31., 13., House);
    k.row(95.0..160., -46., 12., Stand);
    // The old pits and endurance paddock on the run down to Eau Rouge.
    k.row(210.0..400., -19., 12., Stand);
    k.row(230.0..330., 18., 13., House);
    // The Raidillon and Kemmel grandstands.
    k.row(560.0..610., 38., 12., Stand);
    k.row(640.0..760., -42., 12., Stand);
    k.row(720.0..800., 19., 12., Stand);
    k.row(1200.0..1270., -48., 12., Stand);
    k.row(2030.0..2130., 52., 12., Stand);
    k.row(3610.0..3680., -42., 12., Stand);

    // Guard rail where the road runs close to a drop.
    k.row(420.0..500., -14.5, 3.8, Barrier);
    k.row(440.0..490., 14.5, 3.8, Barrier);
    k.row(3000.0..3090., 14.5, 3.8, Barrier);

    // Fans pack the banks at the famous corners.
    k.fans(80.0..170., -41., 6.);
    k.fans(400.0..520., -18., 5.);
    k.fans(520.0..600., 33., 5.);
    k.fans(610.0..720., -37., 6.);
    k.fans(1190.0..1280., -43., 6.);
    k.fans(1530.0..1680., -41., 7.);
    k.fans(1980.0..2170., 47., 7.);
    k.fans(2590.0..2680., -43., 7.);
    k.fans(3190.0..3340., 37., 8.);
    k.fans(3600.0..3670., -37., 6.);

    // Houses at Stavelot and a farm above Kemmel.
    for (x, y) in [
        (150., 70.),
        (166., 82.),
        (182., 62.),
        (132., 86.),
        (118., 66.),
        (170., 46.),
        (800., 72.),
        (816., 84.),
        (640., 262.),
        (656., 254.),
    ] {
        k.prop(x, y, House, 0);
    }
    // The Ardennes forest lines the road everywhere except around the start.
    k.trees(420, 7.5, 61, |x, y, clearance| {
        let open = ((x - 1250.) / 170.).hypot((y - 240.) / 100.) < 1.;
        let stand = (x * 0.019 + 1.).sin() + (y * 0.027).cos();
        !open && (clearance < 26. || stand > 0.35)
    });
    k.finish()
}
