//! The code of Link New Device and its countdown. The timer only runs while a code is live and
//! Settings is open.

use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::InviteSecret;
use mumina_protocol::{AccountRequest, DeviceInfo};
use slint::{SharedString, Timer, TimerMode};

use super::text::{device_name, web_link};
use super::{request, state};
use crate::app::AccountInvitesPresenter;

#[derive(Default)]
pub struct Pairing {
    deadline: Option<Instant>,
    timer: Timer,
}

/// Whole seconds until `deadline`, counting the one that has begun.
fn seconds_left(deadline: Instant, now: Instant) -> i32 {
    let ms = deadline.saturating_duration_since(now).as_millis();
    i32::try_from(ms.div_ceil(1000)).unwrap_or(i32::MAX)
}

pub(super) fn install(app: &Rc<AccountInvitesPresenter>) {
    let st = state(app);
    let a = Rc::clone(app);
    st.on_start_pairing(move || {
        let st = state(&a);
        if !st.get_pairing_busy() {
            st.set_pairing_busy(true);
            st.set_error(SharedString::new());
            request(&a, AccountRequest::CreateDevicePairing);
        }
    });
    let a = Rc::clone(app);
    st.on_cancel_pairing(move || {
        clear(&a);
        request(&a, AccountRequest::CancelDevicePairing);
    });
}

/// The server made a code.
pub(super) fn show(app: &Rc<AccountInvitesPresenter>, code: String, expires_in_secs: u32) {
    let deadline = Instant::now() + Duration::from_secs(expires_in_secs.into());
    let web = {
        let url = app
            .current()
            .as_ref()
            .and_then(|s| s.capabilities.web_url.clone());
        url.map(|url| web_link(&url, "pair", &code.replace('-', "")))
    };
    let link = app.ctrl.share_uri(InviteSecret::Pair(code.clone()));
    let st = state(app);
    st.set_pairing_busy(false);
    st.set_pairing_link(link.unwrap_or_default().into());
    st.set_pairing_web_link(web.unwrap_or_default().into());
    st.set_pairing_code(code.into());
    app.model.borrow_mut().pairing.deadline = Some(deadline);
    resume(app);
}

/// Bring the countdown up to date and keep it going.
pub(super) fn resume(app: &Rc<AccountInvitesPresenter>) {
    if tick(app) == 0 {
        return;
    }
    let weak = Rc::downgrade(app);
    app.model.borrow().pairing.timer.start(
        TimerMode::Repeated,
        Duration::from_secs(1),
        move || {
            if let Some(app) = weak.upgrade() {
                tick(&app);
            }
        },
    );
}

pub(super) fn pause(app: &AccountInvitesPresenter) {
    app.model.borrow().pairing.timer.stop();
}

fn tick(app: &AccountInvitesPresenter) -> i32 {
    let ui = app.model.borrow();
    let pairing = &ui.pairing;
    let left = pairing
        .deadline
        .map_or(0, |deadline| seconds_left(deadline, Instant::now()));
    let st = state(app);
    st.set_pairing_seconds(left);
    if left == 0 {
        pairing.timer.stop();
        // An expired code stays readable, greyed out; its links have no more use.
        st.set_pairing_link(SharedString::new());
        st.set_pairing_web_link(SharedString::new());
    }
    left
}

pub(super) fn clear(app: &AccountInvitesPresenter) {
    {
        let mut ui = app.model.borrow_mut();
        ui.pairing.timer.stop();
        ui.pairing.deadline = None;
    }
    let st = state(app);
    st.set_pairing_busy(false);
    st.set_pairing_code(SharedString::new());
    st.set_pairing_link(SharedString::new());
    st.set_pairing_web_link(SharedString::new());
    st.set_pairing_seconds(0);
}

/// A device that was not there before used the code.
pub(super) fn devices_changed(
    app: &AccountInvitesPresenter,
    before: &[DeviceInfo],
    after: &[DeviceInfo],
) {
    if before.is_empty() || !state(app).get_pairing_live() {
        return;
    }
    let new = after
        .iter()
        .find(|d| before.iter().all(|b| b.pubkey != d.pubkey));
    if let Some(device) = new {
        clear(app);
        app.notice(format!("{} now uses your account.", device_name(device)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_countdown_rounds_up_and_stops_at_zero() {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(300);
        let at = |ms| seconds_left(deadline, start + Duration::from_millis(ms));
        assert_eq!(at(0), 300);
        assert_eq!(at(1), 300);
        assert_eq!(at(1_000), 299);
        assert_eq!(at(299_999), 1);
        assert_eq!(at(300_000), 0);
        assert_eq!(at(900_000), 0);
    }
}
