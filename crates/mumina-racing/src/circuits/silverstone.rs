//! Silverstone. A wartime bomber airfield turned Grand Prix circuit: flat, open and fast,
//! with the old runways still crossing the infield. Off the Hamilton Straight past the Wing,
//! round the Loop and Luffield, then flat out through Copse, Maggotts and Becketts to Stowe.
use super::{centerline, kit::Kit, survey};
use mumina_protocol::racing::{Prop::*, Surface::*, *};

pub fn silverstone() -> Track {
    let mut k = Kit::new("Silverstone", 2, &survey::silverstone::DATA, Grass);

    // Farmland around the perimeter: ploughed fields and strips of wheat.
    field(&mut k, (24., 560.), (200., 20.), 10, Dirt);
    field(&mut k, (20., 650.), (420., 55.), 12, Sand);
    field(&mut k, (770., 22.), (250., 10.), 9, Dirt);
    field(&mut k, (1300., 20.), (180., 20.), 11, Sand);
    field(&mut k, (1050., 740.), (420., -45.), 8, Dirt);
    field(&mut k, (20., 30.), (150., 20.), 14, Sand);
    // Dadford Road and the perimeter lanes.
    k.path(
        &[(0., 215.), (110., 200.), (190., 120.), (215., 0.)],
        6.,
        Concrete,
    );
    k.path(
        &[(1499., 320.), (1472., 420.), (1478., 600.), (1499., 680.)],
        6.,
        Concrete,
    );

    // What is left of the crossing runways, with their centreline dashes.
    runway(&mut k, (236., 372.), (676., 446.), 24.);
    runway(&mut k, (470., 226.), (606., 606.), 24.);
    runway(&mut k, (880., 440.), (1318., 490.), 24.);
    k.path(
        &[(1240., 300.), (1286., 420.), (1190., 560.), (1010., 640.)],
        9.,
        Concrete,
    );
    // The little Stowe Circuit sits inside the Hangar Straight.
    let stowe = [
        (300., 440.),
        (380., 446.),
        (470., 462.),
        (520., 490.),
        (500., 528.),
        (450., 520.),
        (420., 486.),
        (380., 480.),
        (360., 510.),
        (310., 500.),
        (276., 470.),
    ];
    let lap: Vec<_> = (0..=stowe.len() * 8)
        .map(|i| centerline(&stowe, i / 8, (i % 8) as f32 / 8.))
        .collect();
    k.path(&lap, 8., Asphalt);

    // Wide tarmac run-off right at the road, with gravel beyond it at the big stops.
    k.strip(200.0..350., -9., -32., Concrete); // Abbey
    k.strip(370.0..470., 9., 28., Concrete); // Farm
    k.strip(550.0..660., -9., -24., Concrete); // Village
    k.strip(560.0..650., -24., -42., Sand);
    k.strip(670.0..770., 13., 38., Sand); // The Loop
    k.strip(810.0..910., 9., 28., Concrete); // Aintree
    k.strip(1320.0..1450., 13., 42., Sand); // Brooklands
    k.strip(1470.0..1660., -13., -42., Sand); // Luffield
    k.strip(1710.0..1850., -9., -24., Concrete); // Woodcote
    k.strip(2120.0..2290., -9., -30., Concrete); // Copse
    k.strip(2150.0..2260., -30., -48., Sand);
    k.strip(2540.0..2630., 9., 26., Concrete); // Maggotts
    k.strip(2620.0..2720., -9., -28., Concrete);
    k.strip(2730.0..2840., 13., 38., Sand); // Becketts
    k.strip(2820.0..2950., -9., -24., Concrete);
    k.strip(2830.0..2940., -24., -40., Sand);
    k.strip(2960.0..3060., 9., 28., Concrete); // Chapel
    k.strip(3540.0..3740., -9., -26., Concrete); // Stowe
    k.strip(3560.0..3720., -26., -48., Sand);
    k.strip(3910.0..4000., 9., 24., Concrete); // Vale
    k.strip(3920.0..3990., 24., 40., Sand);
    k.strip(4010.0..4190., -9., -28., Concrete); // Club
    k.strip(4030.0..4170., -28., -42., Sand);

    k.gates(&[
        240., 330., 420., 590., 690., 770., 880., 1100., 1370., 1490., 1590., 1780., 2000., 2200.,
        2400., 2590., 2670., 2790., 2890., 3010., 3300., 3630., 3960., 4110.,
    ]);

    // The pit lane and the long white roof of the Wing beside the Hamilton Straight.
    k.pits(4205.0..165., 1., 5);
    k.strip(4210.0..150., 37., 54., Snow);
    k.strip(4225.0..135., 44., 47., Gravel);
    k.row(4220.0..140., 59., 12., House);
    // The former National pits, garages and paddock between Woodcote and Copse.
    k.strip(1850.0..2130., 8., 34., Concrete);
    k.row(1910.0..2070., 15., 3.8, Barrier);
    k.row(1890.0..2100., 28., 10., House);
    k.row(1930.0..2050., 48., 20., House);

    // Grandstands, clockwise from the start.
    k.row(4210.0..190., -20., 12., Stand);
    k.row(4250.0..60., -32., 12., Stand);
    k.row(230.0..340., -40., 12., Stand); // Abbey
    k.row(560.0..660., -50., 12., Stand); // Village
    k.row(1330.0..1412., 50., 12., Stand); // Brooklands
    k.row(1480.0..1660., -50., 12., Stand); // Luffield
    k.row(1700.0..1850., -32., 12., Stand); // Woodcote
    k.row(1900.0..2060., -20., 12., Stand); // National
    k.row(2160.0..2260., -56., 12., Stand); // Copse
    k.row(2740.0..2830., 46., 12., Stand); // Becketts
    k.row(3560.0..3720., -56., 12., Stand); // Stowe
    k.row(3780.0..3900., -20., 12., Stand); // Vale
    k.row(4040.0..4110., -50., 12., Stand); // Club

    // Fans on the spectator banks.
    k.fans(220.0..340., -34.5, 10.);
    k.fans(570.0..650., -44., 8.);
    k.fans(1340.0..1420., 44., 9.);
    k.fans(1490.0..1640., -44., 8.);
    k.fans(1730.0..1840., -26.5, 10.);
    k.fans(2160.0..2260., -50., 8.);
    k.fans(2640.0..2700., -31., 8.);
    k.fans(2740.0..2830., 40., 8.);
    k.fans(2840.0..2940., -43., 8.);
    k.fans(3100.0..3500., -17., 20.);
    k.fans(3570.0..3710., -50., 8.);
    k.fans(4040.0..4170., -44., 8.);

    // Campsites full of tents, and the farms and hangars outside the fence.
    camp(&mut k, (800., 112.), 14, 6);
    camp(&mut k, (246., 606.), 9, 5);
    camp(&mut k, (1396., 152.), 9, 6);
    for (x, y) in [
        (30., 236.),
        (48., 226.),
        (40., 256.),
        (60., 180.),
        (1456., 420.),
        (1456., 436.),
        (1460., 640.),
        (1290., 690.),
        (1306., 680.),
        (460., 690.),
        (476., 704.),
        (640., 60.),
        (656., 48.),
        (640., 330.),
        (640., 344.),
        (640., 358.),
        (420., 330.),
        (434., 334.),
        (1226., 380.),
        (1242., 382.),
    ] {
        k.prop(x, y, House, 0);
    }
    // Few trees on an airfield: hedgerows along the lanes and small copses outside.
    k.trees(170, 7., 47, |x, y, clearance| {
        let edge = !(70. ..1420.).contains(&x) || !(50. ..745.).contains(&y);
        let copse = (x * 0.021 + 2.).sin() + (y * 0.031).cos();
        let crops = y > 560. && !(460. ..1040.).contains(&x)
            || y < 140. && x < 210.
            || y < 215. && x > 1290.
            || y < 180. && (765. ..1030.).contains(&x);
        !crops && clearance > 40. && copse > if edge { 0.1 } else { 1.2 }
    });
    k.finish()
}

/// A worked field of parallel rows, 8 m apart, running along `run` from its top corner.
fn field(k: &mut Kit, at: (f32, f32), run: (f32, f32), rows: usize, crop: Surface) {
    for i in 0..rows {
        let y = at.1 + i as f32 * 8.;
        k.path(&[(at.0, y), (at.0 + run.0, y + run.1)], 3.2, crop);
    }
}

fn runway(k: &mut Kit, a: (f32, f32), b: (f32, f32), width: f32) {
    k.path(&[a, b], width, Concrete);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let at = |s: f32, o: f32| (a.0 + (dx * s - dy * o) / len, a.1 + (dy * s + dx * o) / len);
    for i in 1..(len / 24.) as usize {
        let s = i as f32 * 24.;
        k.path(&[at(s, 0.), at(s + 11., 0.)], 0.4, Snow);
    }
    // Threshold bars at both ends.
    for s in [4., len - 12.] {
        for o in [-8., -4., 4., 8.] {
            k.path(&[at(s, o), at(s + 8., o)], 0.4, Snow);
        }
    }
}

/// Rows of tents, a few metres each, with campers in between.
fn camp(k: &mut Kit, at: (f32, f32), columns: usize, rows: usize) {
    for j in 0..rows {
        for i in 0..columns {
            let (x, y) = (at.0 + i as f32 * 10., at.1 + j as f32 * 10.);
            let tent = [Snow, Dirt, Sand, Snow, Concrete][(i * 3 + j * 7 + i * j) % 5];
            k.path(&[(x, y), (x + 3., y)], 4., tent);
            if (i + j * 2) % 6 == 0 {
                k.prop(x + 6., y + 5., Spectator, (i + j) as u8);
            }
        }
    }
}
