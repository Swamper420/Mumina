//! Monaco. A lap of the harbour streets with a wall at both elbows: up the hill from Sainte
//! Dévote to the Casino, down through the slowest hairpin in racing, flat out through the
//! tunnel beside the sea, then along the quays past the yachts and the swimming pool.
use super::{kit::Kit, p, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

type Spot = (f32, f32);

fn spots(flat: &[f32]) -> Vec<Spot> {
    flat.as_chunks().0.iter().map(|&[x, y]| (x, y)).collect()
}

/// World points from pairs of lap distance and offset from the centreline.
fn beside(k: &Kit, flat: &[f32]) -> Vec<Spot> {
    let at = |&[s, side]: &[f32; 2]| k.beside(s, side);
    flat.as_chunks().0.iter().map(at).collect()
}

/// Fill the inside of a closed coastline.
fn flood(k: &mut Kit, shore: &[Spot]) {
    k.ground(|x, y, now| {
        let mut wet = false;
        for (i, a) in shore.iter().enumerate() {
            let b = shore[(i + 1) % shore.len()];
            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                wet = !wet;
            }
        }
        if wet { Water } else { now }
    });
}

/// An asphalt street with pavements.
fn street(k: &mut Kit, line: &[Spot]) {
    k.path(line, 13., Concrete);
    k.path(line, 7., Asphalt);
}

/// A white hull from stern to bow with a teak aft deck and a grey superstructure.
fn yacht(k: &mut Kit, stern: Spot, bow: Spot, beam: f32) {
    let (dx, dy) = (bow.0 - stern.0, bow.1 - stern.1);
    let at = |f: f32| (stern.0 + dx * f, stern.1 + dy * f);
    k.path(&[at(0.), at(0.7)], beam, Snow);
    k.path(&[at(0.7), at(0.87)], beam * 0.6, Snow);
    k.path(&[at(0.87), bow], 1.6, Snow);
    k.path(&[at(0.04), at(0.18)], beam * 0.5, Dirt);
    k.path(&[at(0.3), at(0.56)], beam * 0.45, Concrete);
    k.path(&[at(0.56), at(0.63)], beam * 0.5, Gravel);
}

fn homes(k: &mut Kit, flat: &[f32]) {
    for (x, y) in spots(flat) {
        k.prop(x, y, House, 0);
    }
}

/// Neighbouring apartment houses along the road, starting at each distance.
fn block(k: &mut Kit, side: f32, homes: f32, at: &[f32]) {
    for &s in at {
        k.row(s..s + homes * 10. - 9., side, 10., House);
    }
}

pub fn monaco() -> Track {
    let mut k = Kit::new("Monaco", 3, &survey::monaco::DATA, Concrete);
    sea(&mut k);
    city(&mut k);

    // Kerbs at the corners. Everywhere else the street runs straight into the walls.
    for (a, b) in spots(&[
        290., 420., 930., 1120., 1160., 1270., 1480., 1830., 1870., 1960., 2690., 2810., 3070.,
        3150., 3280., 3400., 3470., 3580., 3730., 3960.,
    ]) {
        k.strip(a..b, 7., 12., Grass);
        k.strip(a..b, -7., -12., Grass);
    }
    k.gates(&[
        200., 335., 480., 700., 930., 1060., 1210., 1380., 1530., 1620., 1690., 1790., 1900.,
        2110., 2290., 2520., 2750., 2920., 3110., 3300., 3430., 3530., 3700., 3890.,
    ]);

    // Pits between the start straight and the harbour, as on Boulevard Albert 1er.
    k.pits(4010.0..60., 1., 4);
    // Armco. There is no run-off, so it stands as close as it can.
    k.row(1925.0..2185., -12.7, 5.8, Barrier); // Portier and the tunnel, sea side
    k.row(2800.0..2955., -12.7, 5.6, Barrier); // harbour quay
    k.row(2738.0..2775., 12.7, 3.8, Barrier); // inside of the Nouvelle Chicane
    k.row(3085.0..3140., 12.7, 5., Barrier); // Tabac
    k.row(1655.0..1705., 12.7, 4.4, Barrier); // Fairmont hairpin
    k.row(3760.0..3830., -12.7, 5.6, Barrier); // Rascasse

    k.row(4040.0..70., -20., 11.5, Stand); // start straight
    k.row(345.0..400., -22., 11.5, Stand); // Sainte Dévote
    k.row(1165.0..1245., -21., 11.5, Stand); // Casino Square
    k.row(2965.0..3080., -19., 11.5, Stand); // Tabac, over the yachts
    k.row(3150.0..3275., 20., 11.5, Stand);
    k.row(3345.0..3470., -19., 11.5, Stand); // swimming pool
    k.row(3590.0..3710., -19., 11.5, Stand); // the run to Rascasse
    k.row(3850.0..3910., -20., 11.5, Stand); // Antony Noghès

    // Fans on every terrace, along the rails and on the grass under the Rock.
    k.fans(300.0..340., -14., 7.);
    k.fans(430.0..700., 13., 22.);
    k.fans(960.0..1090., 14., 10.);
    k.fans(1500.0..1570., -14., 8.);
    k.fans(1640.0..1710., 17., 8.);
    k.fans(1780.0..1880., -14., 12.);
    k.fans(2700.0..2780., -14., 9.);
    k.fans(3090.0..3140., 17., 8.);
    k.fans(3490.0..3570., 14., 9.);
    k.fans(3760.0..3840., -17., 7.);
    for i in 0..24 {
        let (x, y) = (165. + i as f32 * 7., 742. + (i * 7 % 3) as f32 * 4.);
        k.prop(x, y, Spectator, i);
    }
    // Deck parties on the yachts nearest the track.
    for s in [2835., 2856., 2877., 2898., 2919., 2940.] {
        k.fans(s - 1.0..s + 2., -29., 3.);
    }

    buildings(&mut k);
    // Palms along the harbour front, then gardens. The boats stay bare.
    for i in 0..13 {
        let (x, y) = (325. - i as f32 * 4.2, 440. + i as f32 * 16.);
        k.prop(x, y, Tree, 0);
    }
    k.trees(186, 7.5, 7, |x, y, _| {
        let harbour = x > 245. && x < 660. && y > 215. && y < 735.;
        let headland = x > 975. && y > 565. && x < 1120. && y < 600.;
        let bay =
            x > 830. && y > 470. && !headland || x > 640. && y > 530. || x > 1300. && y > 320.;
        let bank = x > 420. && y < x * 0.6 - 84.;
        (!harbour || bank) && !bay
    });
    // The tunnel, drawn as slices of its roof so the cars stay in sight.
    for i in 0..6 {
        let s = 2070. + i as f32 * 80.;
        let (q, turns) = (k.at(s), k.facing(s) + ROTATIONS / 4);
        k.track.objects.push(Object {
            at: p(q.x.round() as u16, q.y.round() as u16),
            kind: Bridge,
            turns: turns % ROTATIONS,
        });
    }
    k.finish()
}

/// The Mediterranean and Port Hercule, following the real shoreline.
fn sea(k: &mut Kit) {
    // Portier, the Auditorium headland, the quays, the pool terrace and the foot of the Rock.
    let mut shore = beside(
        k,
        &[
            1900., -26., 1930., -20., 1980., -18., 2060., -18., 2130., -20., 2180., -26.,
        ],
    );
    shore.extend(spots(&[
        1238., 452., 1212., 480., 1168., 508., 1125., 526., 1106., 560., 1050., 588., 1000., 624.,
        968., 610., 974., 556., 962., 506., 935., 474., 880., 462., 830., 470., 795., 492., 778.,
        522., 735., 522., 700., 490., 674., 450., 658., 410., 652., 362.,
    ]));
    shore.extend(beside(
        k,
        &[
            2805., -26., 2850., -22., 2950., -22., 2965., -29., 3070., -29., 3115., -33., 3160.,
            -30., 3220., -34., 3270., -52.,
        ],
    ));
    shore.extend(spots(&[
        352., 312., 347., 420., 318., 505., 300., 560., 288., 640., 284., 672., 330., 690., 450.,
        710., 580., 722., 640., 748., 700., 800., 1500., 800., 1500., 206.,
    ]));
    flood(k, &shore);
    k.path(&[(1482., 222.), (1500., 208.)], 12., Sand); // Larvotto beach

    // The two old moles close the harbour, the long outer dyke shelters its mouth.
    k.path(&[(676., 446.), (650., 500.), (640., 560.)], 9., Concrete);
    k.path(&[(596., 724.), (612., 680.), (622., 640.)], 9., Concrete);
    k.path(&[(640., 752.), (720., 744.), (900., 650.)], 13., Concrete);
    k.path(&[(757., 518.), (790., 560.), (800., 600.)], 9., Concrete);

    // Superyachts stern-to along the Quai des États-Unis and Tabac.
    for i in 0..11 {
        let (s, quay) = if i < 6 {
            (2835. + i as f32 * 21., -25.)
        } else {
            (2846. + i as f32 * 21., -32.)
        };
        let length = 38. + (i * 7 % 4) as f32 * 6.;
        let (stern, bow) = (k.beside(s, quay), k.beside(s, quay - length));
        yacht(k, stern, bow, 9.);
    }
    // Pontoons with smaller boats on both sides.
    for (x, y, boats) in [(346., 350., 8), (334., 460., 10), (296., 590., 11)] {
        let end = 12. + boats as f32 * 13.;
        k.path(&[(x, y), (x + end, y + end * 0.16)], 4., Concrete);
        for i in 0..boats {
            let (x, y) = (x + 16. + i as f32 * 13., y + 2.6 + i as f32 * 2.1);
            let length = 20. + (i * 5 % 3) as f32 * 4.;
            yacht(k, (x, y - 5.), (x + 3., y - length), 5.);
            yacht(k, (x, y + 5.), (x - 3., y + length), 5.);
        }
    }
    // Quai Antoine 1er, a liner on the dyke, and yachts at anchor in the bay.
    for i in 0..7 {
        let x = 352. + i as f32 * 29.;
        yacht(k, (x, 694. + i as f32 * 3.7), (x + 8., 660.), 7.);
    }
    yacht(k, (742., 710.), (872., 642.), 18.);
    for &[stern, bow] in spots(&[
        880., 520., 915., 560., 1040., 690., 1105., 672., 1230., 560., 1290., 590., 1310., 440.,
        1350., 420., 1400., 520., 1445., 480., 1180., 720., 1215., 745., 1360., 680., 1430., 665.,
        960., 740., 985., 725., 1430., 350., 1460., 330., 560., 560., 590., 612., 545., 440., 590.,
        420.,
    ])
    .as_chunks::<2>()
    .0
    {
        yacht(k, stern, bow, 8.);
    }
}

/// Gardens, streets, escape roads and the swimming pool.
fn city(k: &mut Kit) {
    k.blob((40., 60.), (92., 58.), 0., Grass); // Jardin Exotique
    k.blob((600., 36.), (70., 24.), 20., Grass);
    k.blob((1200., 16.), (90., 14.), -8., Grass);
    k.blob((990., 235.), (36., 66.), 10., Grass); // Casino gardens
    k.blob((1200., 205.), (62., 28.), -14., Grass); // Casino terraces
    k.blob((1200., 366.), (84., 24.), -20., Grass);
    k.blob((890., 372.), (72., 15.), 27., Grass);
    k.blob((1385., 232.), (18., 20.), 0., Grass);
    k.blob((1468., 150.), (34., 36.), 0., Grass); // Japanese garden
    k.blob((1472., 148.), (12., 7.), 20., Water);
    k.blob((722., 415.), (34., 22.), 30., Grass); // the esplanade by the harbour mouth
    k.blob((830., 435.), (40., 12.), 20., Grass);
    k.blob((860., 122.), (62., 13.), 14., Grass);
    k.blob((760., 24.), (26., 14.), 40., Grass);
    k.blob((150., 786.), (60., 9.), 0., Grass); // palace and museum gardens
    k.blob((490., 790.), (44., 7.), 0., Grass);
    k.blob((1150., 264.), (46., 12.), 10., Grass);
    k.blob((1196., 112.), (52., 9.), -14., Grass);
    k.blob((1010., 586.), (18., 14.), 0., Grass);
    k.strip(4110.0..130., 37., 47., Grass); // between the pit lane and the pool
    k.strip(400.0..860., 9., 24., Grass); // bank between the climb and the port
    k.strip(3990.0..240., -76., -92., Grass);
    k.strip(440.0..930., -72., -84., Grass);
    k.path(&[(165., 748.), (330., 742.), (560., 756.)], 26., Grass); // the Rock
    k.path(&[(150., 762.), (330., 757.), (566., 771.)], 4., Gravel); // and its ramparts

    // La Condamine, Moneghetti and Monte Carlo above the circuit.
    let grimaldi = beside(
        k,
        &[
            3925., -52., 4060., -52., 4200., -52., 100., -52., 250., -56.,
        ],
    );
    let suisse = beside(
        k,
        &[380., -58., 480., -46., 640., -46., 800., -46., 985., -58.],
    );
    street(k, &grimaldi);
    street(k, &suisse);
    for s in [4070., 4180., 60., 175., 500., 600., 720., 840.] {
        let lane = beside(k, &[s, -52., s, -112.]);
        street(k, &lane);
    }
    street(k, &spots(&[0., 300., 90., 215., 190., 105., 260., 0.]));
    street(
        k,
        &spots(&[
            480., 0., 540., 50., 700., 120., 860., 160., 965., 170., 1040., 90.,
        ]),
    );
    street(
        k,
        &spots(&[
            700., 0., 820., 70., 980., 95., 1120., 80., 1300., 40., 1500., 30.,
        ]),
    );
    street(
        k,
        &spots(&[
            1072., 306., 1130., 322., 1200., 306., 1262., 250., 1290., 125.,
        ]),
    );
    street(
        k,
        &spots(&[925., 425., 1000., 560., 1100., 505., 1195., 442.]),
    );
    street(k, &spots(&[800., 366., 772., 440., 690., 455.]));
    street(
        k,
        &spots(&[
            262., 470., 250., 560., 246., 650., 264., 710., 450., 724., 600., 738.,
        ]),
    );
    // Escape roads at Sainte Dévote and Mirabeau, straight on past the corner.
    k.path(&[(340., 122.), (388., 62.), (430., 0.)], 13., Asphalt);
    k.path(&[(1318., 105.), (1400., 92.), (1500., 80.)], 13., Asphalt);
    // And behind the wall at the Nouvelle Chicane.
    let escape = beside(k, &[2690., 14., 2755., 22., 2815., 14.]);
    k.path(&escape, 9., Asphalt);

    // Place du Casino and its fountain.
    k.blob((1012., 212.), (21., 21.), 0., Concrete);
    k.blob((1012., 212.), (8., 8.), 0., Water);
    // The coloured hexagon tiles on the roof of the Auditorium.
    k.ground(|x, y, now| {
        let (u, v) = ((x - 1066.).abs(), (y - 486.).abs());
        if v > 20. || u + v * 0.5 > 24. {
            return now;
        }
        [Grass, Snow, Dirt, Sand][((x * 0.25) as usize + (y * 0.25) as usize * 2) % 4]
    });
    // The Stade Nautique inside its own chicane.
    let pool = beside(k, &[3362., -46., 3428., -46.]);
    k.path(&pool, 28., Snow);
    k.path(&pool, 23., Water);
}

/// Apartment blocks stepping up the hill, and the landmarks.
fn buildings(k: &mut Kit) {
    block(k, -38., 2., &[3995., 4040., 4085., 4130., 4175., 4220.]);
    block(k, -38., 2., &[20., 65., 110., 155.]);
    block(k, -67., 3., &[4090., 4140., 80., 130., 195.]);
    block(k, -31., 2., &[430., 520., 610., 700., 780., 860.]);
    block(k, -62., 3., &[520., 640., 780.]);
    // Casino, Hôtel de Paris, and the Fairmont between the hairpin and the tunnel.
    homes(
        k,
        &[
            1096., 206., 1106., 206., 1116., 206., 1096., 217., 1116., 217., 1106., 228., 1000.,
            300., 1010., 303., 1020., 300., 1290., 268., 1290., 278., 1290., 288., 1280., 298.,
            1270., 304., 1260., 310.,
        ],
    );
    // Either side of the Auditorium, the yacht club, the paddock and the bar at La Rascasse.
    homes(
        k,
        &[
            1030., 500., 1030., 490., 1104., 480., 1104., 470., 742., 462., 752., 464., 190., 560.,
            200., 562., 210., 564., 190., 610., 200., 612., 210., 614., 96., 672.,
        ],
    );
    // The Prince's Palace and the old town on the Rock.
    homes(
        k,
        &[
            40., 770., 50., 770., 60., 770., 40., 780., 60., 780., 240., 780., 250., 780., 290.,
            781., 300., 781., 350., 783., 360., 783., 420., 785., 430., 785.,
        ],
    );
    // Monte Carlo and Beausoleil.
    homes(
        k,
        &[
            760., 82., 770., 85., 850., 100., 860., 101., 940., 116., 950., 117., 1080., 108.,
            1090., 107., 1160., 98., 1170., 96., 1240., 82., 1250., 80., 1430., 62., 1440., 61.,
        ],
    );
}
