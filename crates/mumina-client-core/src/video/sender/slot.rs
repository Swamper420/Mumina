//! Hands captured pictures to the encoder. Only the newest one waits.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use mumina_video::CapturedFrame;

/// At most three pixel buffers circulate: capture, pending and last encoded.
/// The encoder keeps its last frame until replacement so static shares can send IDRs.
#[derive(Default)]
struct SlotState {
    pending: Option<CapturedFrame>,
    spare: Vec<u8>,
    closed: bool,
}

#[derive(Default)]
pub(super) struct FrameSlot {
    state: Mutex<SlotState>,
    ready: Condvar,
}

impl FrameSlot {
    /// Return the superseded capture or the buffer released by the encoder.
    pub fn put(&self, frame: CapturedFrame) -> Vec<u8> {
        let Ok(mut state) = self.state.lock() else {
            return Vec::new();
        };
        let replaced = state.pending.replace(frame);
        self.ready.notify_one();
        replaced.map_or_else(|| std::mem::take(&mut state.spare), |old| old.data)
    }

    pub fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            self.ready.notify_all();
        }
    }

    /// Leave the frame in the slot during pacing so capture can recycle it immediately.
    pub fn wait(&self, timeout: Duration) -> Result<bool, ()> {
        let guard = self.state.lock().map_err(|_| ())?;
        let (state, _) = self
            .ready
            .wait_timeout_while(guard, timeout, |state| {
                state.pending.is_none() && !state.closed
            })
            .map_err(|_| ())?;
        if state.closed && state.pending.is_none() {
            return Err(());
        }
        Ok(state.pending.is_some())
    }

    pub fn take_latest(&self, last: &mut Option<CapturedFrame>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let Some(next) = state.pending.take() else {
            return;
        };
        if let Some(previous) = last.replace(next) {
            state.spare = previous.data;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_newest_and_reports_close() {
        let slot = FrameSlot::default();
        let mk = |w: u32| {
            CapturedFrame::cpu(
                w,
                2,
                (w * 3) as usize,
                mumina_video::PixelFormat::Rgb24,
                vec![0; (w * 6) as usize],
            )
        };
        let mut last = None;
        let first = mk(2);
        let first_ptr = first.data.as_ptr();
        assert!(slot.put(first).is_empty());
        assert_eq!(slot.wait(Duration::ZERO), Ok(true));
        let second = mk(4);
        let second_ptr = second.data.as_ptr();
        let superseded = slot.put(second);
        assert_eq!(superseded.as_ptr(), first_ptr);
        slot.take_latest(&mut last);
        assert_eq!(slot.wait(Duration::ZERO), Ok(false));
        assert_eq!(last.as_ref().expect("static frame").width, 4);
        assert!(slot.put(mk(6)).is_empty());
        slot.take_latest(&mut last);
        let released = slot.put(mk(8));
        assert_eq!(released.as_ptr(), second_ptr);
        slot.close();
        assert_eq!(slot.wait(Duration::ZERO), Ok(true));
        slot.take_latest(&mut last);
        assert_eq!(last.expect("last pending frame").width, 8);
        assert!(slot.wait(Duration::ZERO).is_err());
    }
}
