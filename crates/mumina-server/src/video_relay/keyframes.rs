//! Keyframe requests of all watchers to one presenter, merged into few.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use mumina_protocol::ControlMessage;
use tokio::sync::mpsc;
use tokio::time::Instant;

/// Least time between two requests.
const SPACING: Duration = Duration::from_millis(300);
/// While a request is unanswered, its keyframe is taken to be on its way for this long.
const ANSWER_WITHIN: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
struct Asked {
    last: Option<Instant>,
    answered: bool,
}

#[derive(Debug)]
pub struct KeyframeGate {
    presenter: mpsc::Sender<ControlMessage>,
    asked: Mutex<Asked>,
}

impl KeyframeGate {
    pub(super) fn new(presenter: mpsc::Sender<ControlMessage>) -> Self {
        Self {
            presenter,
            asked: Mutex::default(),
        }
    }

    /// Ask the presenter for a keyframe, or say when to try again if nothing was sent. In that
    /// case the keyframe asked for earlier will most likely do.
    pub(super) fn request(&self, now: Instant) -> Result<(), Instant> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = asked.last {
            let wait = if asked.answered {
                SPACING
            } else {
                ANSWER_WITHIN
            };
            if now < last + wait {
                return Err(last + wait);
            }
        }
        self.presenter
            .try_send(ControlMessage::RequestVideoKeyframe)
            .map_err(|_| now + SPACING)?;
        *asked = Asked {
            last: Some(now),
            answered: false,
        };
        Ok(())
    }

    /// A keyframe arrived.
    pub(super) fn answered(&self) {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .answered = true;
    }

    /// Send a report, unless the presenter does not even take control messages.
    pub(super) fn report(&self, report: ControlMessage) {
        let _ = self.presenter.try_send(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_merged_until_they_are_answered() {
        let (tx, mut rx) = mpsc::channel(8);
        let gate = KeyframeGate::new(tx);
        let now = Instant::now();
        let mut sent = || std::iter::from_fn(|| rx.try_recv().ok()).count();
        assert_eq!(gate.request(now), Ok(()));
        assert_eq!(gate.request(now), Err(now + ANSWER_WITHIN));
        assert_eq!(gate.request(now + SPACING), Err(now + ANSWER_WITHIN));
        assert_eq!(sent(), 1);
        gate.answered();
        assert_eq!(gate.request(now), Err(now + SPACING));
        assert_eq!(gate.request(now + SPACING), Ok(()));
        // Lost or ignored: asked again.
        assert_eq!(gate.request(now + SPACING + ANSWER_WITHIN), Ok(()));
        assert_eq!(sent(), 2);
    }
}
