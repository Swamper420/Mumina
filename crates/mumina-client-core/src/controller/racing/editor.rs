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
    Place(Prop),
    Gate,
    Start(u8),
    Erase,
}

pub struct Draft {
    pub track: Track,
    history: VecDeque<Track>,
    last: Option<Point>,
}

impl Draft {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            history: VecDeque::new(),
            last: None,
        }
    }

    pub fn undo(&mut self) {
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
        if begin {
            self.remember();
            self.last = None;
        }
        let prev = self.last.replace(p).unwrap_or(p);
        let t = &mut self.track;
        let (x, y) = (p.x as f32, p.y as f32);
        match tool {
            Tool::Gate if begin => {
                if t.gates.len() >= MAX_GATES {
                    return Err("Checkpoint limit reached");
                }
                t.gates.push(p);
            }
            Tool::Start(a) if begin => {
                t.start = p;
                t.direction = a % 4;
            }
            Tool::Place(k) if begin || k == Prop::Barrier => {
                if t.objects.len() >= MAX_OBJECTS {
                    return Err("Scenery limit reached");
                }
                if t.objects.iter().all(|(q, _)| distance(*q, x, y) >= 3.) {
                    t.objects.push((p, k));
                }
            }
            Tool::Erase => {
                t.objects.retain(|(q, _)| distance(*q, x, y) > 5.);
                t.gates.retain(|q| distance(*q, x, y) > 5.);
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
                        && let Ok(track) = serde_json::from_slice::<Track>(&bytes)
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
