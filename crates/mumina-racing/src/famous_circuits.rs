//! Iconic `Layout::Grand` circuits: Laguna Seca and Spa-Francorchamps.
use super::{crowds, forest, gate, object, p, ribbon};
use mumina_protocol::racing::{Layout, Prop, Surface, Track};

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn sq(v: f32) -> f32 {
    v * v
}

pub(crate) const LAGUNA_SECA: &[(f32, f32)] = &[
    (440., 668.),  // Exit Turn 11 onto main straight
    (740., 668.),  // Start/finish straight
    (1020., 668.), // End of main straight
    (1200., 632.), // Turn 1 crest (slight left)
    (1372., 530.), // Andretti Hairpin entry
    (1352., 408.), // Andretti Hairpin exit
    (1185., 412.), // Short chute toward Turn 3
    (1070., 335.), // Turn 3 right
    (1095., 208.), // Turn 4 uphill right
    (960., 142.),  // Turn 5 left
    (800., 185.),  // Turn 6 uphill left
    (640., 130.),  // Rahal straight climb
    (450., 106.),  // Turn 7 ridge crest (h=14)
    (300., 144.),  // The Corkscrew entry left (h=14)
    (228., 242.),  // The Corkscrew plunge
    (302., 348.),  // The Corkscrew right exit (h=4)
    (216., 442.),  // Rainey Curve entry
    (150., 542.),  // Rainey Curve / Turn 10
    (240., 638.),  // Turn 11 hairpin
];

/// Counter-clockwise coastal hills circuit featuring Andretti Hairpin, uphill
/// right-handers to ridge elevation 14, and The Corkscrew drop down to 4.
pub fn laguna_seca() -> Track {
    use Prop::*;
    use Surface::*;
    let layout = Layout::Grand;
    let mut t = Track {
        layout,
        name: "Laguna Seca".into(),
        laps: 3,
        start: p(740, 668),
        direction: 0,
        terrain: vec![0; layout.cells()],
        gates: vec![
            gate(1211, 660, 1189, 604),
            gate(1368, 383, 1336, 433),
            gate(1111, 283, 1056, 259),
            gate(962, 112, 958, 172),
            gate(647, 101, 633, 159),
            gate(284, 118, 316, 170),
            gate(272, 346, 332, 350),
            gate(120, 546, 180, 538),
            gate(438, 698, 442, 638),
        ],
        objects: vec![
            object(700, 720, Pit),
            object(740, 720, Pit),
            object(780, 720, Pit),
        ],
    };
    let cols = layout.columns();
    for j in 0..layout.rows() {
        for i in 0..cols {
            let (x, y) = ((2 * i) as f32, (2 * j) as f32);
            let wave = (x * 0.011).sin() * (y * 0.013).cos() + 0.5 * ((x + y) * 0.008).sin();
            let andretti_trap = ((x - 1408.) * 0.85).hypot((y - 472.) * 0.65) < 55.;
            let t5_trap = ((x - 955.) * 0.8).hypot((y - 102.) * 1.4) < 38.;
            let corkscrew_trap = ((x - 196.) * 0.9).hypot((y - 210.) * 0.65) < 42.;
            let t11_trap = ((x - 195.) * 0.85).hypot((y - 665.) * 0.85) < 42.;
            let s = if (600. ..888.).contains(&x) && (670. ..742.).contains(&y) {
                Concrete
            } else if andretti_trap || t5_trap || corkscrew_trap || t11_trap {
                Gravel
            } else if wave > 0.35 {
                Grass
            } else if wave > -0.15 {
                Sand
            } else {
                Dirt
            };
            let ridge = 12. * (-(sq((x - 425.) / 260.) + sq((y - 132.) / 145.))).exp();
            let east_hill = 6.2 * (-(sq((x - 1060.) / 310.) + sq((y - 205.) / 240.))).exp();
            let cork_drop = smoothstep(160., 365., y);
            let south_mask = 1. - smoothstep(430., 610., y);
            let mut h_f = 2. + (ridge * (1. - cork_drop * 0.78) + east_hill) * south_mask;
            let crest = (-(sq((x - 375.) / 160.) + sq((y - 130.) / 68.))).exp();
            h_f = (h_f + 4.5 * crest * (1. - smoothstep(145., 250., y))).min(14.);
            let cork_base = 1.3 * (-(sq((x - 295.) / 115.) + sq((y - 345.) / 75.))).exp();
            h_f = (h_f + cork_base * smoothstep(235., 310., y)).min(14.);
            let flat_x = smoothstep(460., 560., x) * (1. - smoothstep(920., 1020., x));
            let flat_y = smoothstep(540., 620., y);
            let flat = flat_x * flat_y;
            h_f = h_f * (1. - flat) + 2. * flat;
            let h = h_f.round().clamp(0., 15.) as u8;
            t.terrain[j * cols + i] = (h << 4) | s as u8;
        }
    }
    ribbon(&mut t, LAGUNA_SECA, |_| Asphalt);
    for x in (644..=836).step_by(4) {
        t.objects.push(object(x, 691, Barrier));
    }
    for x in (640..856).step_by(16) {
        t.objects.push(object(x, 628, Stand));
    }
    crowds(&mut t, LAGUNA_SECA);
    forest(&mut t, Grass);
    t
}

pub(crate) const SPA_CIRCUIT: &[(f32, f32)] = &[
    (800., 665.),  // Exit Bus Stop onto start straight (westbound)
    (580., 665.),  // Start/finish straight
    (350., 665.),  // Braking for La Source
    (175., 635.),  // La Source entry
    (138., 525.),  // La Source hairpin apex
    (235., 450.),  // Plunge toward Eau Rouge (h=2)
    (385., 415.),  // Eau Rouge bottom (h=2)
    (455., 285.),  // Raidillon climb
    (515., 155.),  // Raidillon crest (h=13)
    (730., 118.),  // Kemmel Straight
    (980., 118.),  // End of Kemmel Straight
    (1220., 125.), // Les Combes entry
    (1365., 195.), // Les Combes chicane
    (1365., 325.), // Bruxelles entry
    (1235., 385.), // Bruxelles hairpin
    (1090., 325.), // Run toward Pouhon
    (980., 405.),  // Pouhon double-left entry
    (1055., 520.), // Pouhon exit
    (1240., 522.), // Approach to Stavelot
    (1360., 605.), // Stavelot right
    (1265., 700.), // Blanchimont
    (1055., 692.), // Approach to Bus Stop
    (925., 642.),  // Bus Stop chicane
];

/// Clockwise Ardennes forest circuit featuring La Source, the plunge into Eau Rouge
/// (elevation 2), Raidillon up to Kemmel Straight (elevation 13), Les Combes,
/// Bruxelles, Pouhon, Stavelot, Blanchimont, and the Bus Stop chicane.
pub fn spa_circuit() -> Track {
    use Prop::*;
    use Surface::*;
    let layout = Layout::Grand;
    let mut t = Track {
        layout,
        name: "Spa-Francorchamps".into(),
        laps: 2,
        start: p(580, 665),
        direction: 12,
        terrain: vec![0; layout.cells()],
        gates: vec![
            gate(167, 534, 109, 516),
            gate(403, 439, 367, 391),
            gate(531, 181, 499, 129),
            gate(980, 148, 980, 88),
            gate(1341, 213, 1389, 177),
            gate(1235, 355, 1235, 415),
            gate(950, 400, 1010, 410),
            gate(1232, 551, 1248, 493),
            gate(1312, 637, 1355, 679),
            gate(1060, 662, 1050, 722),
            gate(859, 622, 877, 679),
        ],
        objects: vec![
            object(540, 720, Pit),
            object(580, 720, Pit),
            object(620, 720, Pit),
        ],
    };
    let cols = layout.columns();
    for j in 0..layout.rows() {
        for i in 0..cols {
            let (x, y) = ((2 * i) as f32, (2 * j) as f32);
            let la_source_trap = ((x - 108.) * 0.9).hypot((y - 548.) * 0.7) < 42.;
            let les_combes_trap = ((x - 1412.) * 0.9).hypot((y - 210.) * 0.7) < 42.;
            let bruxelles_trap = ((x - 1295.) * 0.8).hypot((y - 425.) * 1.1) < 38.;
            let pouhon_trap = ((x - 942.) * 0.9).hypot((y - 430.) * 0.8) < 36.;
            let stavelot_trap = ((x - 1405.) * 0.9).hypot((y - 625.) * 0.8) < 38.;
            let s = if (445. ..720.).contains(&x) && (668. ..742.).contains(&y) {
                Concrete
            } else if la_source_trap
                || les_combes_trap
                || bruxelles_trap
                || pouhon_trap
                || stavelot_trap
            {
                Gravel
            } else {
                Grass
            };
            let kemmel = 7.
                * (1. - smoothstep(145., 365., y))
                * smoothstep(325., 475., x)
                * (1. - smoothstep(1235., 1480., x));
            let eau_rouge = -4.2 * (-(sq((x - 310.) / 150.) + sq((y - 432.) / 85.))).exp();
            let stavelot_dip = -1.1 * (-(sq((x - 1180.) / 220.) + sq((y - 530.) / 120.))).exp();
            let mut h_f = (6. + kemmel + eau_rouge + stavelot_dip).max(2.);
            let flat_x = smoothstep(260., 340., x) * (1. - smoothstep(820., 900., x));
            let flat_y = smoothstep(555., 615., y);
            let flat = flat_x * flat_y;
            h_f = h_f * (1. - flat) + 6. * flat;
            let h = h_f.round().clamp(0., 15.) as u8;
            t.terrain[j * cols + i] = (h << 4) | s as u8;
        }
    }
    ribbon(&mut t, SPA_CIRCUIT, |_| Asphalt);
    for x in (484..=676).step_by(4) {
        t.objects.push(object(x, 691, Barrier));
    }
    for x in (480..696).step_by(16) {
        t.objects.push(object(x, 628, Stand));
    }
    crowds(&mut t, SPA_CIRCUIT);
    forest(&mut t, Grass);
    t
}
