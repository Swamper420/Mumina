//! The half of Cubes that runs on the server: it moves the cubes and tells everybody.
#[path = "shared.rs"]
mod shared;

use std::collections::BTreeMap;

use mumina_arcade_sdk::{PlayerId, ServerEvent, ServerGame, To, server, server_game, unpack};
use shared::{Cube, Push};

const SPEED: f32 = 6.;
const EDGE: f32 = 9.;

#[derive(Default)]
struct Cubes {
    cubes: BTreeMap<PlayerId, (Cube, Push)>,
    last_ms: u64,
}

impl ServerGame for Cubes {
    fn start(_room: Option<String>) -> Self {
        Self::default()
    }

    fn event(&mut self, event: ServerEvent) {
        match event {
            ServerEvent::Join(player) => {
                let turn = player.id as f32 * 2.4;
                let cube = Cube {
                    x: turn.cos() * 3.,
                    z: turn.sin() * 3.,
                    color: [turn.sin() * 0.5 + 0.5, turn.cos() * 0.5 + 0.5, 0.6],
                };
                self.cubes.insert(player.id, (cube, Push::default()));
                server::tick_every(Some(33));
            }
            ServerEvent::Leave(id) => {
                self.cubes.remove(&id);
                if self.cubes.is_empty() {
                    server::tick_every(None);
                }
            }
            ServerEvent::Message { from, data } => {
                // Anything can arrive here, so check it.
                if let Some(push) = unpack::<Push>(&data)
                    && let Some((_, now)) = self.cubes.get_mut(&from)
                    && push.x.is_finite()
                    && push.z.is_finite()
                {
                    *now = Push {
                        x: push.x.clamp(-1., 1.),
                        z: push.z.clamp(-1., 1.),
                    };
                }
            }
            ServerEvent::Tick { now_ms } => {
                let seconds = (now_ms - self.last_ms).min(100) as f32 / 1000.;
                self.last_ms = now_ms;
                for (cube, push) in self.cubes.values_mut() {
                    cube.x = (cube.x + push.x * SPEED * seconds).clamp(-EDGE, EDGE);
                    cube.z = (cube.z + push.z * SPEED * seconds).clamp(-EDGE, EDGE);
                }
                let cubes: Vec<Cube> = self.cubes.values().map(|(cube, _)| *cube).collect();
                server::send_latest(To::Everyone, &cubes);
            }
            _ => {}
        }
    }
}

server_game!(Cubes);
