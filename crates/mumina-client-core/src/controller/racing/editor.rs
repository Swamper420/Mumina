//! A reversible editor. One continuous stroke is one undo operation, even across sparse pointer events.
use super::{ClientController, distance, validate};
use mumina_protocol::racing::*;
use std::collections::VecDeque;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Paint(Surface),
    Raise,
    Lower,
    Place(Prop, u8),
    Gate,
    Start(u8),
    Erase,
}

pub struct Draft {
    pub track: Track,
    history: VecDeque<Track>,
    last: Option<Point>,
    pub anchor: Option<Point>,
}

impl Draft {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            history: VecDeque::new(),
            last: None,
            anchor: None,
        }
    }

    pub fn undo(&mut self) {
        if self.anchor.take().is_some() {
            return;
        }
        if let Some(t) = self.history.pop_back() {
            self.track = t;
        }
        self.last = None;
    }

    fn remember(&mut self) {
        if self.history.len() >= 40 {
            self.history.pop_front();
        }
        self.history.push_back(self.track.clone());
    }

    pub fn clear(&mut self) {
        self.remember();
        self.anchor = None;
        self.track.terrain.fill(0);
        self.track.objects.clear();
        self.track.gates.clear();
        self.track.name = "New circuit".into();
        self.last = None;
    }

    pub fn stroke(
        &mut self,
        p: Point,
        tool: Tool,
        radius: u8,
        begin: bool,
    ) -> Result<(), &'static str> {
        if p.x as usize >= WIDTH || p.y as usize >= HEIGHT {
            return Err("Outside track");
        }
        let (x, y) = (p.x as f32, p.y as f32);
        if tool == Tool::Gate {
            if !begin {
                return Ok(());
            }
            if self.track.gates.len() >= MAX_GATES {
                return Err("Checkpoint limit reached");
            }
            let Some(a) = self.anchor else {
                self.anchor = Some(p);
                return Ok(());
            };
            if a == p {
                return Err("Click a different point to complete the gate");
            }
            self.remember();
            self.track.gates.push(Gate { a, b: p });
            self.anchor = None;
            return Ok(());
        }
        self.anchor = None;
        if let Tool::Place(kind, turns) = tool {
            if !begin && kind != Prop::Barrier {
                return Ok(());
            }
            let obj = Object {
                at: p,
                kind,
                turns: turns % 4,
            };
            if !mumina_racing::fits(obj) {
                return Err("Leave room for both bridge ramps");
            }
            if self.track.objects.len() >= MAX_OBJECTS {
                return Err("Scenery limit reached");
            }
            if self.track.objects.iter().any(|o| distance(o.at, x, y) < 3.) {
                return if begin {
                    Err("Too close to another object")
                } else {
                    Ok(())
                };
            }
            if begin {
                self.remember();
            }
            self.track.objects.push(obj);
            return Ok(());
        }
        if begin {
            self.remember();
            self.last = None;
        }
        let prev = self.last.replace(p).unwrap_or(p);
        let t = &mut self.track;
        match tool {
            Tool::Start(a) if begin => {
                t.start = p;
                t.direction = a % 4;
            }
            Tool::Erase => {
                let r = radius.clamp(1, 16) as f32;
                t.objects.retain(|o| {
                    distance(o.at, x, y) > r
                        && (o.kind != Prop::Bridge
                            || mumina_racing::bridge_lift(*o, x, y).is_none())
                });
                t.gates.retain(|g| super::gate_distance(*g, x, y) > r);
            }
            Tool::Paint(_) | Tool::Raise | Tool::Lower => {
                let r = radius.clamp(1, 16) as usize;
                let (dx, dy) = (prev.x as f32 - x, prev.y as f32 - y);
                let len = (dx * dx + dy * dy).max(1.);
                let original = self.history.back().ok_or("Begin a stroke first")?;
                for j in (prev.y.min(p.y) as usize).saturating_sub(r)
                    ..=(prev.y.max(p.y) as usize + r).min(HEIGHT - 1)
                {
                    for i in (prev.x.min(p.x) as usize).saturating_sub(r)
                        ..=(prev.x.max(p.x) as usize + r).min(WIDTH - 1)
                    {
                        let (a, b) = (i as f32 - x, j as f32 - y);
                        let u = ((a * dx + b * dy) / len).clamp(0., 1.);
                        let d = (a - u * dx).hypot(b - u * dy);
                        if d > r as f32 {
                            continue;
                        }
                        let idx = j * WIDTH + i;
                        let v = &mut t.terrain[idx];
                        if let Tool::Paint(s) = tool {
                            *v = (*v & 240) | s as u8;
                        } else {
                            let delta = (3. * (1. - d / r as f32)).ceil() as u8 * 16;
                            let base = original.terrain[idx] & 240;
                            let h = if tool == Tool::Raise {
                                (*v & 240).max(base.saturating_add(delta) & 240)
                            } else {
                                (*v & 240).min(base.saturating_sub(delta))
                            };
                            *v = (*v & 15) | h;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl ClientController {
    async fn track_dir(&self) -> PathBuf {
        self.state.read().await.engine.config_dir().join("tracks")
    }

    pub async fn save_track(&self, t: Track) -> Result<(), String> {
        validate(&t)?;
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
                        && entry.metadata().is_ok_and(|m| m.len() < 256 * 1024)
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
        objects: Vec<(Point, Prop)>,
        gates: Vec<Point>,
        start: Point,
        direction: u8,
        laps: u8,
    }
    let old: Legacy = serde_json::from_slice(bytes).ok()?;
    let mut prev = old.start;
    let gates = old
        .gates
        .into_iter()
        .map(|p| {
            let dx = p.x as f32 - prev.x as f32;
            let dy = p.y as f32 - prev.y as f32;
            prev = p;
            let scale = 8. / dx.hypot(dy).max(1.);
            let end = |sign: f32| Point {
                x: (p.x as f32 + sign * dy * scale)
                    .round()
                    .clamp(0., (WIDTH - 1) as f32) as u8,
                y: (p.y as f32 - sign * dx * scale)
                    .round()
                    .clamp(0., (HEIGHT - 1) as f32) as u8,
            };
            Gate {
                a: end(-1.),
                b: end(1.),
            }
        })
        .collect();
    Some(Track {
        name: old.name,
        terrain: old.terrain,
        objects: old
            .objects
            .into_iter()
            .map(|(at, kind)| Object { at, kind, turns: 0 })
            .collect(),
        gates,
        start: old.start,
        direction: old.direction,
        laps: old.laps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::racing::pine_bay;

    #[test]
    fn two_click_gate_is_one_edit_and_can_be_erased_in_the_middle() {
        let mut d = Draft::new(pine_bay());
        d.clear();
        let a = Point { x: 10, y: 30 };
        let b = Point { x: 60, y: 30 };
        d.stroke(a, Tool::Gate, 1, true).unwrap();
        d.stroke(b, Tool::Gate, 1, false).unwrap();
        assert_eq!(d.anchor, Some(a));
        assert!(d.track.gates.is_empty());
        d.undo();
        assert!(d.anchor.is_none() && d.track.gates.is_empty());
        d.stroke(a, Tool::Gate, 1, true).unwrap();
        assert!(d.stroke(a, Tool::Gate, 1, true).is_err());
        d.stroke(b, Tool::Gate, 1, true).unwrap();
        d.stroke(Point { x: 35, y: 31 }, Tool::Erase, 2, true)
            .unwrap();
        assert!(d.track.gates.is_empty());
        d.undo();
        assert_eq!(d.track.gates, vec![Gate { a, b }]);
        d.undo();
        assert!(d.track.gates.is_empty());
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
