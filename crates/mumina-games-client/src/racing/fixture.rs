//! Cars for tests.
use mumina_protocol::SessionId;
use mumina_racing::wire::{Car, Model, Paint};

pub fn car(id: SessionId, laps: u8, gates: u8) -> Car {
    Car {
        id,
        name: format!("Driver {id}"),
        paint: Paint::basic(Model::Korolla, 0),
        x: 0.,
        y: 0.,
        heading: 0.,
        speed: 0.,
        z: 0.,
        airborne: false,
        skidding: false,
        on_bridge: false,
        sinking: 0,
        impact_tick: 0,
        impact_speed: 0.,
        stained: 0,
        fuel: 100.,
        tires: 100.,
        service: 0,
        laps,
        gates,
        finished: None,
        best_lap: None,
        ready: false,
        pit: None,
        draft: 0.,
        dirty_air: 0.,
        damage: Default::default(),
        line_grip: 0,
    }
}
