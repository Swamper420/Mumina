//! Local circuit files. Names are hashed for filenames and older layouts are converted once.
use super::{ClientController, validate};
use mumina_protocol::racing::*;
use std::path::PathBuf;

/// Saved terrain is a JSON list of numbers: up to four characters a cell on a grand circuit,
/// or a byte of the packed form on a huge one.
const MAX_TRACK_FILE: u64 = 4 * 1024 * 1024;

impl ClientController {
    async fn track_dir(&self) -> PathBuf {
        self.state.read().await.engine.config_dir().join("tracks")
    }

    async fn garage_path(&self) -> PathBuf {
        self.state
            .read()
            .await
            .engine
            .config_dir()
            .join("garage.json")
    }

    pub async fn saved_cars(&self) -> Result<Vec<SavedCar>, String> {
        let path = self.garage_path().await;
        tokio::task::spawn_blocking(move || {
            if !path.exists() {
                return Ok(Vec::new());
            }
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let mut cars: Vec<SavedCar> = serde_json::from_slice(&bytes).unwrap_or_default();
            for car in &mut cars {
                car.paint = car.paint.normalized();
            }
            cars.truncate(32);
            Ok(cars)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    pub async fn save_car(&self, mut car: SavedCar) -> Result<(), String> {
        car.name = car.name.trim().to_string();
        if car.name.is_empty()
            || car.name.chars().count() > 32
            || car.name.chars().any(char::is_control)
        {
            return Err("Use a car name of 1–32 characters".into());
        }
        car.paint = car.paint.normalized();
        let path = self.garage_path().await;
        tokio::task::spawn_blocking(move || {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut cars: Vec<SavedCar> = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            if let Some(existing) = cars
                .iter_mut()
                .find(|c| c.name.eq_ignore_ascii_case(&car.name))
            {
                *existing = car;
            } else {
                if cars.len() >= 32 {
                    return Err("Garage is full (32 cars max)".into());
                }
                cars.push(car);
            }
            let bytes = serde_json::to_vec(&cars).map_err(|e| e.to_string())?;
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, bytes)
                .and_then(|()| std::fs::rename(tmp, path))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    pub async fn delete_car(&self, name: String) -> Result<(), String> {
        let path = self.garage_path().await;
        tokio::task::spawn_blocking(move || {
            if !path.exists() {
                return Ok(());
            }
            let mut cars: Vec<SavedCar> = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            cars.retain(|c| !c.name.eq_ignore_ascii_case(&name));
            let bytes = serde_json::to_vec(&cars).map_err(|e| e.to_string())?;
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, bytes)
                .and_then(|()| std::fs::rename(tmp, path))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    pub async fn save_track(&self, t: Track) -> Result<(), String> {
        validate(&t)?;
        t.check_size()?;
        let dir = self.track_dir().await;
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            use sha2::{Digest, Sha256};
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            // Names received from peers are never used as paths.
            let file = dir.join(format!(
                "{}.json",
                hex::encode(Sha256::digest(t.name.as_bytes()))
            ));
            let bytes = serde_json::to_vec(&t).map_err(|e| e.to_string())?;
            let tmp = file.with_extension("tmp");
            std::fs::write(&tmp, bytes)
                .and_then(|()| std::fs::rename(tmp, file))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    pub async fn saved_tracks(&self) -> Result<Vec<Track>, String> {
        let dir = self.track_dir().await;
        tokio::task::spawn_blocking(move || {
            let mut tracks = Vec::new();
            if dir.exists() {
                for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
                    let path = entry.path();
                    if path.extension().is_some_and(|e| e == "json")
                        && entry.metadata().is_ok_and(|m| m.len() < MAX_TRACK_FILE)
                        && let Ok(bytes) = std::fs::read(path)
                        && let Some(track) = decode_track(&bytes)
                        && validate(&track).is_ok()
                    {
                        tracks.push(track);
                    }
                }
            }
            tracks.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(tracks)
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

// v7.2 JSON circuits stored circular checkpoints and unrotated prop pairs.
// Orient each replacement line across the approach from the previous checkpoint.
fn decode_track(bytes: &[u8]) -> Option<Track> {
    if let Ok(t) = serde_json::from_slice(bytes) {
        return Some(t);
    }
    #[derive(serde::Deserialize)]
    struct Legacy {
        name: String,
        terrain: Vec<u8>,
        objects: Vec<OldObject>,
        gates: Vec<OldGate>,
        start: Point,
        direction: u8,
        laps: u8,
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum OldObject {
        Pair(Point, Prop),
        Rotated(Object),
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum OldGate {
        Circular(Point),
        Line(Gate),
    }
    let old: Legacy = serde_json::from_slice(bytes).ok()?;
    let mut prev = old.start;
    let gates = old
        .gates
        .into_iter()
        .map(|gate| {
            let p = match gate {
                OldGate::Line(g) => return g,
                OldGate::Circular(p) => p,
            };
            let dx = p.x as f32 - prev.x as f32;
            let dy = p.y as f32 - prev.y as f32;
            prev = p;
            let scale = 8. / dx.hypot(dy).max(1.);
            let end = |sign: f32| Point {
                x: (p.x as f32 + sign * dy * scale)
                    .round()
                    .clamp(0., (WIDTH - 1) as f32) as u16,
                y: (p.y as f32 - sign * dx * scale)
                    .round()
                    .clamp(0., (HEIGHT - 1) as f32) as u16,
            };
            Gate {
                a: end(-1.),
                b: end(1.),
            }
        })
        .collect();
    Some(Track {
        layout: Layout::Classic,
        name: old.name,
        terrain: old.terrain,
        hills: Vec::new(),
        objects: old
            .objects
            .into_iter()
            .map(|o| match o {
                OldObject::Pair(at, kind) => Object { at, kind, turns: 0 },
                OldObject::Rotated(mut obj) => {
                    obj.turns = obj.turns.saturating_mul(6);
                    obj
                }
            })
            .collect(),
        gates,
        start: old.start,
        direction: old.direction.checked_mul(6)?,
        laps: old.laps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::racing::pine_bay;

    #[test]
    fn v73_quarter_turns_convert_once() {
        let mut old = serde_json::to_value(pine_bay()).unwrap();
        old.as_object_mut().unwrap().remove("layout");
        old["direction"] = 2.into();
        old["objects"][0]["turns"] = 3.into();
        let t = decode_track(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!((t.direction, t.objects[0].turns), (12, 18));
        assert_eq!(decode_track(&serde_json::to_vec(&t).unwrap()).unwrap(), t);
    }

    #[test]
    fn a_huge_hilly_circuit_survives_its_file() {
        let mut d = crate::racing::Draft::new(pine_bay());
        d.clear(Layout::Huge);
        for (i, cell) in d.track.terrain.iter_mut().enumerate() {
            *cell = (i / 40 % 10 + i / 90 % 16 * 16) as u8;
        }
        d.track.hills = vec![200; 121 * 65];
        let file = serde_json::to_vec(&d.track).unwrap();
        assert!((file.len() as u64) < MAX_TRACK_FILE, "{}", file.len());
        assert_eq!(decode_track(&file).unwrap(), d.track);
        // Loading skips a damaged file: whatever is left of it doesn't validate.
        let mut value: serde_json::Value = serde_json::from_slice(&file).unwrap();
        value["terrain"].as_array_mut().unwrap().truncate(9);
        let damaged = decode_track(&serde_json::to_vec(&value).unwrap());
        assert!(damaged.is_none_or(|t| validate(&t).is_err()));
    }

    #[test]
    fn v72_circuit_loads_as_lines_and_unrotated_props() {
        let old = serde_json::json!({
            "name":"Lake", "terrain":vec![0;WIDTH*HEIGHT], "start":Point{x:80,y:40},
            "direction":0,"laps":3, "objects":[[Point{x:20,y:20},"Pit"]],
            "gates":[Point{x:120,y:40},Point{x:120,y:80}]
        });
        let t = decode_track(&serde_json::to_vec(&old).unwrap()).unwrap();
        validate(&t).unwrap();
        assert_eq!(t.gates[0].a.x, 120);
        assert_eq!(t.gates[1].a.y, 80);
        assert_eq!(t.objects[0].turns, 0);
    }
}
