//! How a circuit is encoded, on the wire and in saved files. A `Layout::Huge` terrain is over
//! a mebibyte, more than a frame may hold, so its `terrain` bytes are run-length encoded.
//! Every other layout keeps the plain bytes that earlier releases read.
use super::*;
use serde::{Deserializer, Serializer, de, ser};
use std::borrow::Cow;

/// Most bytes a packed terrain may take. Whatever is decoded under this limit also fits
/// `MAX_FRAME_BYTES` again together with a full set of scenery, checkpoints and hills.
pub const MAX_PACKED_TERRAIN: usize = 768 * 1024;

const TOO_DETAILED: &str =
    "This circuit's ground is too detailed to save or share. Fill or smooth some of it.";

#[derive(Serialize)]
#[serde(rename = "Track")]
struct Outgoing<'a> {
    layout: Layout,
    name: &'a str,
    #[serde(serialize_with = "bytes")]
    terrain: &'a [u8],
    #[serde(serialize_with = "bytes")]
    hills: &'a [u8],
    objects: &'a [Object],
    gates: &'a [Gate],
    start: Point,
    direction: u8,
    laps: u8,
}

#[derive(Deserialize)]
struct Incoming {
    layout: Layout,
    name: String,
    #[serde(with = "mumina_protocol::cbor_bytes")]
    terrain: Vec<u8>,
    #[serde(default, with = "mumina_protocol::cbor_bytes")]
    hills: Vec<u8>,
    objects: Vec<Object>,
    gates: Vec<Gate>,
    start: Point,
    direction: u8,
    laps: u8,
}

fn bytes<S: Serializer>(bytes: &&[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

impl Track {
    fn packed(&self) -> bool {
        self.layout == Layout::Huge
    }

    /// Whether the circuit can be sent and saved. Only a huge one with noise in nearly every
    /// cell can't.
    pub fn check_size(&self) -> Result<(), &'static str> {
        if self.packed() && pack(&self.terrain).len() > MAX_PACKED_TERRAIN {
            return Err(TOO_DETAILED);
        }
        Ok(())
    }
}

impl Serialize for Track {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let terrain = if self.packed() {
            Cow::Owned(pack(&self.terrain))
        } else {
            Cow::Borrowed(self.terrain.as_slice())
        };
        if self.packed() && terrain.len() > MAX_PACKED_TERRAIN {
            return Err(ser::Error::custom(TOO_DETAILED));
        }
        Outgoing {
            layout: self.layout,
            name: &self.name,
            terrain: &terrain,
            hills: &self.hills,
            objects: &self.objects,
            gates: &self.gates,
            start: self.start,
            direction: self.direction,
            laps: self.laps,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Track {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let t = Incoming::deserialize(deserializer)?;
        let terrain = if t.layout == Layout::Huge {
            unpack(&t.terrain, t.layout.cells()).map_err(de::Error::custom)?
        } else {
            t.terrain
        };
        Ok(Self {
            layout: t.layout,
            name: t.name,
            terrain,
            hills: t.hills,
            objects: t.objects,
            gates: t.gates,
            start: t.start,
            direction: t.direction,
            laps: t.laps,
        })
    }
}

/// Runs of equal cells: the cell, then the number of repeats after it, seven bits at a time.
fn pack(cells: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for run in cells.chunk_by(|a, b| a == b) {
        out.push(run[0]);
        let mut more = run.len() - 1;
        while more > 127 {
            out.push(more as u8 | 128);
            more >>= 7;
        }
        out.push(more as u8);
    }
    out
}

/// Undo [`pack`]. The input comes from peers and files: the output never grows past `cells`,
/// which the caller knows, whatever the runs claim.
fn unpack(packed: &[u8], cells: usize) -> Result<Vec<u8>, &'static str> {
    if packed.len() > MAX_PACKED_TERRAIN {
        return Err("packed terrain is too long");
    }
    let mut out = Vec::with_capacity(cells);
    let mut input = packed.iter().copied();
    while let Some(cell) = input.next() {
        let mut run = 1;
        // Four groups of seven bits reach past any layout.
        for shift in [0, 7, 14, 21] {
            let group = input.next().ok_or("packed terrain ends in a run")?;
            run += usize::from(group & 127) << shift;
            if group < 128 {
                break;
            }
            if shift == 21 {
                return Err("packed terrain has an endless run");
            }
        }
        if run > cells - out.len() {
            return Err("packed terrain overflows the circuit");
        }
        out.resize(out.len() + run, cell);
    }
    if out.len() != cells {
        return Err("packed terrain is too short");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::{MAX_FRAME_BYTES, decode_cbor_payload, encode_cbor_frame};

    /// `Track` as 8.4 declares it.
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Plain {
        layout: Layout,
        name: String,
        #[serde(with = "mumina_protocol::cbor_bytes")]
        terrain: Vec<u8>,
        objects: Vec<Object>,
        gates: Vec<Gate>,
        start: Point,
        direction: u8,
        laps: u8,
    }

    fn track(layout: Layout, cell: impl Fn(usize) -> u8) -> Track {
        let p = Point { x: 40, y: 50 };
        Track {
            layout,
            name: "Somewhere".into(),
            terrain: (0..layout.cells()).map(cell).collect(),
            hills: (0..layout.hill_grid().0 * layout.hill_grid().1)
                .map(|i| i as u8)
                .collect(),
            objects: vec![
                Object {
                    at: p,
                    kind: Prop::Spectator,
                    turns: 23,
                };
                MAX_OBJECTS
            ],
            gates: vec![
                Gate {
                    a: p,
                    b: Point { x: 2999, y: 1599 }
                };
                MAX_GATES
            ],
            start: p,
            direction: 3,
            laps: 12,
        }
    }

    /// Swap the packed terrain of an encoded huge circuit for other bytes.
    fn forged(terrain: Vec<u8>) -> Result<Track, mumina_protocol::ProtocolError> {
        let t = track(Layout::Huge, |_| 0);
        let wire = Plain {
            layout: t.layout,
            name: t.name,
            terrain,
            objects: vec![],
            gates: vec![],
            start: t.start,
            direction: 0,
            laps: 1,
        };
        decode_cbor_payload(&encode_cbor_frame(&wire).unwrap()[4..])
    }

    #[test]
    fn earlier_layouts_keep_their_plain_encoding_both_ways() {
        for layout in [Layout::Classic, Layout::Standard, Layout::Grand] {
            let t = track(layout, |i| (i % 10) as u8);
            let frame = encode_cbor_frame(&t).unwrap();
            let old: Plain = decode_cbor_payload(&frame[4..]).unwrap();
            assert_eq!(old.terrain, t.terrain);
            assert_eq!(old.objects, t.objects);
            let back: Track = decode_cbor_payload(&encode_cbor_frame(&old).unwrap()[4..]).unwrap();
            assert_eq!(back, Track { hills: vec![], ..t });
        }
    }

    #[test]
    fn a_huge_circuit_fits_a_frame() {
        // Long runs, short runs and single cells, with a run across every length group.
        let t = track(Layout::Huge, |i| match i {
            0..200_000 => 0,
            200_000..400_000 => (i / 3 % 160) as u8,
            400_000..500_000 => (i % 7) as u8,
            _ => (i / 700 % 16 * 16) as u8,
        });
        let frame = encode_cbor_frame(&t).unwrap();
        assert!(frame.len() < MAX_FRAME_BYTES);
        assert_eq!(decode_cbor_payload::<Track>(&frame[4..]).unwrap(), t);
    }

    #[test]
    fn the_noisiest_circuit_that_decodes_can_be_sent_on() {
        // Two bytes per run: exactly at the limit, then one run over it.
        let runs = MAX_PACKED_TERRAIN / 2;
        let noisy = |runs: usize| track(Layout::Huge, move |i| (i.min(runs - 1) % 2) as u8);
        let mut t = noisy(runs - 1);
        t.check_size().unwrap();
        let frame = encode_cbor_frame(&t).unwrap();
        assert_eq!(decode_cbor_payload::<Track>(&frame[4..]).unwrap(), t);
        t = noisy(runs + 1);
        assert_eq!(t.check_size(), Err(TOO_DETAILED));
        assert!(encode_cbor_frame(&t).is_err());
    }

    #[test]
    fn forged_terrain_is_refused_before_it_grows() {
        let cells = Layout::Huge.cells();
        let whole = pack(&vec![0; cells]);
        assert_eq!(whole.len(), 4);
        assert!(forged(whole.clone()).is_ok());
        let longest = [5, 255, 255, 255, 127];
        for bad in [
            // A bomb: a quarter of a billion cells from five bytes, once and many times over.
            longest.to_vec(),
            longest.repeat(1000),
            [whole.clone(), vec![0, 0]].concat(),
            // Too few cells, a cut-off run, a run that never ends, and plain cells.
            vec![],
            vec![1, 9],
            vec![1],
            vec![1, 255, 255, 255, 255, 0],
            vec![0; 4096],
            vec![0; MAX_PACKED_TERRAIN + 1],
        ] {
            assert!(forged(bad).is_err());
        }
    }
}
