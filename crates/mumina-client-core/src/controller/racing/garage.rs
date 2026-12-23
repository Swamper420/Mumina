//! Reading saved builds, including the ones older versions wrote.
use mumina_protocol::racing::{SavedCar, TUNE_MAX, Tune};
use serde::Deserialize;

/// Up to v8.4 a tune shared 12 points with 4 as neutral; now it is 18 with 6. Builds from
/// before that have no tire choice either, which is how they are told apart.
#[derive(Deserialize)]
struct Probe {
    paint: PaintProbe,
}

#[derive(Deserialize)]
struct PaintProbe {
    tires: Option<serde::de::IgnoredAny>,
}

pub(super) fn read(bytes: &[u8]) -> Vec<SavedCar> {
    let mut cars: Vec<SavedCar> = serde_json::from_slice(bytes).unwrap_or_default();
    let probes: Vec<Probe> = serde_json::from_slice(bytes).unwrap_or_default();
    for (car, probe) in cars.iter_mut().zip(probes) {
        // Without a tune at all the default is already the new neutral build.
        if probe.paint.tires.is_none() && car.paint.tune != Tune::default() {
            let grow = |points: u8| (points.min(6) * 3).div_ceil(2).min(TUNE_MAX);
            let t = &mut car.paint.tune;
            (t.engine, t.handling, t.drift) = (grow(t.engine), grow(t.handling), grow(t.drift));
        }
        car.paint = car.paint.normalized();
    }
    cars
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::racing::{Model, Paint, Tires};

    #[test]
    fn builds_from_older_versions_keep_their_character() {
        let old = br#"[
            {"name":"Stock","paint":{"model":"Korolla","rgb":255,
                "tune":{"engine":4,"handling":4,"drift":4}}},
            {"name":"Fast","paint":{"model":"Vipera","rgb":255,"spoiler":"Lip",
                "tune":{"engine":6,"handling":5,"drift":1}}},
            {"name":"Oldest","paint":{"model":"Brawler","rgb":7}}
        ]"#;
        let cars = read(old);
        let tune = |i: usize| {
            let t: Tune = cars[i].paint.tune;
            (t.engine, t.handling, t.drift)
        };
        assert_eq!(tune(0), (6, 6, 6));
        assert_eq!(tune(1), (8, 8, 2), "9/8/2 trimmed to the budget");
        assert_eq!(tune(2), (6, 6, 6));
        assert!(cars.iter().all(|c| c.paint.tires == Tires::Road));
    }

    #[test]
    fn new_builds_are_read_back_as_they_were_saved() {
        let car = SavedCar {
            name: "Mud".into(),
            paint: Paint {
                tires: Tires::OffRoad,
                tune: Tune {
                    engine: 4,
                    handling: 4,
                    drift: 10,
                },
                ..Paint::basic(Model::Nauris, 1)
            },
        };
        let bytes = serde_json::to_vec(&vec![car.clone()]).unwrap();
        assert_eq!(read(&bytes), [car]);
        assert!(read(b"not json").is_empty());
    }
}
