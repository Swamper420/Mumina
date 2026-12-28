//! The Draw & Guess room browser: name and create a room, join one that has space.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mumina_games_ui::{DrawGameRow, DrawState, DrawWindow};
use slint::{ComponentHandle, PhysicalSize};

use crate::harness::{click, headless, model, settle};

fn room(room_id: i32, full: bool) -> DrawGameRow {
    DrawGameRow {
        room_id,
        name: format!("Room {room_id}").into(),
        detail: "hosted by Ann · 2/16 players · in the lobby".into(),
        full,
    }
}

#[test]
fn rooms_are_created_and_joined_from_the_browser() {
    let window = headless();
    let ui = DrawWindow::new().unwrap();
    let draw = ui.global::<DrawState>();
    draw.set_games(model(vec![room(7, true), room(9, false)]));
    draw.set_room_name("Friday".into());
    let joined = Rc::new(RefCell::new(Vec::new()));
    let created = Rc::new(Cell::new(0));
    draw.on_join({
        let joined = Rc::clone(&joined);
        move |id| joined.borrow_mut().push(id)
    });
    draw.on_create({
        let created = Rc::clone(&created);
        move || created.set(created.get() + 1)
    });
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(860, 600));
    settle(&window);
    let sweep = || {
        // The buttons are in the right half of the card, away from Close Window in the middle.
        for y in (120..480).step_by(8) {
            for x in (540..660).step_by(12) {
                click(&window, x as f32, y as f32);
            }
        }
        settle(&window);
    };
    sweep();
    assert!(created.get() > 0, "Create Room is out of reach");
    assert!(!joined.borrow().is_empty(), "Join is out of reach");
    assert!(joined.borrow().iter().all(|id| *id == 9), "7 is full");
    // Nothing to do on a server without the game.
    draw.set_offered(false);
    settle(&window);
    joined.borrow_mut().clear();
    created.set(0);
    sweep();
    assert!(joined.borrow().is_empty() && created.get() == 0);
}
