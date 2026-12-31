//! What the first player of a trial does, such as `1.5:Enter`.

use std::str::FromStr;

use mumina_arcade::abi::{Button, ClientEvent, PointerKind};

/// A step at a time in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub at: f64,
    act: Act,
}

#[derive(Debug, Clone, PartialEq)]
enum Act {
    Press(String),
    Hold(String),
    Release(String),
    Tap(f32, f32),
    Touch(f32, f32),
}

impl FromStr for Step {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let wrong = || format!("\"{text}\" is not like 1.5:Enter, 2:+ArrowUp or 3:tap 100,200");
        let (at, act) = text.split_once(':').ok_or_else(wrong)?;
        let at = at.parse().map_err(|_| wrong())?;
        let place = |text: &str| {
            let (x, y) = text.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        };
        let act = if let Some(at) = act.strip_prefix("tap ") {
            let (x, y) = place(at).ok_or_else(wrong)?;
            Act::Tap(x, y)
        } else if let Some(at) = act.strip_prefix("touch ") {
            let (x, y) = place(at).ok_or_else(wrong)?;
            Act::Touch(x, y)
        } else {
            match (act.chars().next(), act.len()) {
                (None, _) => return Err(wrong()),
                (Some('+'), 2..) => Act::Hold(act[1..].into()),
                (Some('-'), 2..) => Act::Release(act[1..].into()),
                _ => Act::Press(act.into()),
            }
        };
        Ok(Self { at, act })
    }
}

fn key(key: &str, down: bool) -> ClientEvent {
    let types = key.chars().count() == 1;
    ClientEvent::Key {
        down,
        repeat: false,
        key: key.into(),
        text: if types { key.into() } else { String::new() },
    }
}

impl Step {
    /// What the game hears. `finger` tells several fingers apart.
    pub fn events(&self, finger: u32) -> Vec<ClientEvent> {
        let pointer = |kind, x, y| ClientEvent::Pointer {
            id: finger,
            kind,
            x,
            y,
            button: Button::Left,
        };
        match &self.act {
            Act::Press(name) => vec![key(name, true), key(name, false)],
            Act::Hold(name) => vec![key(name, true)],
            Act::Release(name) => vec![key(name, false)],
            &Act::Tap(x, y) => vec![
                pointer(PointerKind::Move, x, y),
                pointer(PointerKind::Down, x, y),
                pointer(PointerKind::Up, x, y),
            ],
            &Act::Touch(x, y) => vec![pointer(PointerKind::Down, x, y)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_read() {
        let act = |text: &str| text.parse::<Step>().map(|step| (step.at, step.act));
        assert_eq!(act("1.5:Enter"), Ok((1.5, Act::Press("Enter".into()))));
        assert_eq!(act("2:+ArrowUp"), Ok((2., Act::Hold("ArrowUp".into()))));
        assert_eq!(act("2:+"), Ok((2., Act::Press("+".into()))));
        assert_eq!(act("3:tap 10, 20"), Ok((3., Act::Tap(10., 20.))));
        for wrong in ["Enter", "x:Enter", "1:", "1:tap 10"] {
            assert!(act(wrong).is_err(), "{wrong}");
        }
    }
}
