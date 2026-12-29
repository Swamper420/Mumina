//! State of the Share Screen dialog: which upload result counts, which source is chosen, and the
//! list of qualities that follows from both. Results of tasks that were overtaken are dropped.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::broadcast;
use tokio::task::JoinHandle;

use super::ControllerEvent;
use crate::ClientSession;
use crate::share::device::Checked;
use crate::share::eligible::{Facts, choices};
use crate::share::quality::{Quality, recommend};
use crate::share::results::{Measured, Results};
use crate::share::setup::{ShareSetup, SourceState, TestFailure, TestState};
use crate::share::upload_test::TestError;

/// One way to one server.
#[derive(Clone)]
pub(super) struct NetPath {
    session: Weak<ClientSession>,
    server: [u8; 32],
    endpoint: String,
    /// `None` when the network cannot be recognised. Results then last as long as the connection.
    route: Option<String>,
}

impl NetPath {
    /// Looks at the routes of the system, so call it on a blocking thread.
    pub fn of(session: &Arc<ClientSession>) -> Self {
        let address = session.remote_address();
        Self {
            session: Arc::downgrade(session),
            server: session.server_cert_fingerprint(),
            endpoint: address.to_string(),
            route: crate::share::route::identify(address),
        }
    }

    pub fn is_same(&self, other: &Self) -> bool {
        self.server == other.server
            && self.endpoint == other.endpoint
            && self.route == other.route
            && (self.route.is_some() || self.session.ptr_eq(&other.session))
    }
}

#[derive(Clone)]
pub(super) struct KnownUpload {
    pub measured: Measured,
    pub path: NetPath,
    reused: bool,
}

/// What a share may use, checked at the moment it starts.
pub(super) struct Ready {
    pub quality: Quality,
    pub upload: KnownUpload,
    pub checked: Checked,
}

struct Desk {
    view: ShareSetup,
    /// Counts openings. Tasks of an earlier one have nothing to say any more.
    opening: u64,
    path: Option<NetPath>,
    server_cap_kbps: Option<u32>,
    upload: Option<KnownUpload>,
    test: Option<JoinHandle<()>>,
    test_turn: u64,
    failed: Option<(TestFailure, Instant)>,
    source: Option<Checked>,
    source_id: Option<String>,
    source_turn: u64,
    /// The last share's quality.
    preferred: Option<Quality>,
    /// The choice was made in this dialog.
    picked: Option<Quality>,
}

pub(super) struct ShareDesk {
    desk: Mutex<Desk>,
    events: broadcast::Sender<ControllerEvent>,
    results: PathBuf,
}

impl ShareDesk {
    pub fn new(events: broadcast::Sender<ControllerEvent>, results: PathBuf) -> Self {
        Self {
            desk: Mutex::new(Desk {
                view: ShareSetup::default(),
                opening: 0,
                path: None,
                server_cap_kbps: None,
                upload: None,
                test: None,
                test_turn: 0,
                failed: None,
                source: None,
                source_id: None,
                source_turn: 0,
                preferred: None,
                picked: None,
            }),
            events,
            results,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Change something, work out the list again and tell the UI if it looks different.
    fn change<T>(&self, edit: impl FnOnce(&mut Desk) -> T) -> T {
        let mut desk = self.lock();
        let before = desk.view.clone();
        let out = edit(&mut desk);
        desk.refresh();
        if desk.view != before {
            let _ = self
                .events
                .send(ControllerEvent::ShareSetupChanged(Box::new(
                    desk.view.clone(),
                )));
        }
        out
    }

    pub fn view(&self) -> ShareSetup {
        self.lock().view.clone()
    }

    pub fn is_open(&self, opening: u64) -> bool {
        let desk = self.lock();
        desk.view.open && desk.opening == opening
    }

    pub fn open(&self, sound: bool, preferred: Quality) -> u64 {
        self.change(|desk| {
            desk.reset();
            desk.view.open = true;
            desk.view.sound = sound;
            desk.preferred = Some(preferred);
            desk.opening
        })
    }

    pub fn close(&self) {
        self.change(Desk::reset);
    }

    /// Note how the server is reached now. `true` when there is no result for it.
    pub fn set_path(&self, path: Option<NetPath>, server_cap_kbps: Option<u32>) -> bool {
        let mut stored = None;
        let same = {
            let desk = self.lock();
            let known = desk.upload.as_ref().map(|upload| &upload.path);
            path.as_ref()
                .is_some_and(|path| known.is_some_and(|known| known.is_same(path)))
        };
        if !same && let Some(path) = &path {
            stored = self.stored(path);
        }
        self.change(|desk| {
            if path.is_none() || !same {
                desk.upload = stored;
                if desk.upload.is_some() {
                    desk.failed = None;
                }
            }
            let moved = match (&desk.path, &path) {
                (Some(before), Some(now)) => !before.is_same(now),
                (Some(_), None) => true,
                _ => false,
            };
            if moved && matches!(desk.view.test, TestState::Running { .. }) {
                // It measures another way than the one that counts now.
                desk.stop_test();
                desk.failed = Some((TestFailure::Disconnected, Instant::now()));
            }
            desk.path = path;
            desk.server_cap_kbps = server_cap_kbps;
            desk.upload.is_none()
        })
    }

    /// A result from an earlier day. Reads a small file.
    pub fn stored(&self, path: &NetPath) -> Option<KnownUpload> {
        let route = path.route.as_deref()?;
        let measured = Results::load(&self.results).find(
            &path.server,
            &path.endpoint,
            route,
            SystemTime::now(),
        )?;
        Some(KnownUpload {
            measured,
            path: path.clone(),
            reused: true,
        })
    }

    /// The result for `path`, from this connection or from an earlier day.
    pub fn known(&self, path: &NetPath) -> Option<KnownUpload> {
        let here = self.lock().upload.clone().filter(|upload| {
            upload.path.is_same(path) && upload.measured.age(SystemTime::now()).is_some()
        });
        here.or_else(|| self.stored(path))
    }

    /// A test begins, on this path. `None` when there is no connection or a test already.
    pub fn begin_test(&self) -> Option<(u64, NetPath)> {
        self.change(|desk| {
            let running = matches!(desk.view.test, TestState::Running { .. });
            if !desk.view.open || running {
                return None;
            }
            let path = desk.path.clone()?;
            desk.failed = None;
            desk.test_turn += 1;
            desk.view.test = TestState::Running {
                progress_pct: 0,
                reached_kbps: 0,
            };
            Some((desk.test_turn, path))
        })
    }

    pub fn refuse_test(&self, reason: TestFailure) {
        self.change(|desk| {
            if !matches!(desk.view.test, TestState::Running { .. }) {
                desk.failed = Some((reason, Instant::now()));
            }
        });
    }

    pub fn attach_test(&self, turn: u64, task: JoinHandle<()>) {
        let mut desk = self.lock();
        let running = matches!(desk.view.test, TestState::Running { .. });
        if desk.test_turn == turn && running {
            desk.test = Some(task);
        } else if desk.test_turn != turn {
            task.abort();
        }
    }

    pub fn test_progress(&self, turn: u64, progress_pct: u8, reached_kbps: u32) {
        self.change(|desk| {
            if desk.test_turn == turn {
                desk.view.test = TestState::Running {
                    progress_pct,
                    reached_kbps,
                };
            }
        });
    }

    /// The test is over. Writes a small file.
    pub fn end_test(&self, turn: u64, path: &NetPath, result: Result<u64, TestError>) {
        if self.lock().test_turn != turn {
            return;
        }
        if let (Ok(upload_bps), Some(route)) = (&result, path.route.as_deref()) {
            let mut results = Results::load(&self.results);
            let measured = Measured::now(*upload_bps);
            results.store(
                &path.server,
                &path.endpoint,
                route,
                measured,
                SystemTime::now(),
            );
            if let Err(err) = results.save(&self.results) {
                tracing::warn!(error = %err, "could not keep the result of the upload test");
            }
        }
        self.change(|desk| {
            if desk.test_turn != turn {
                return;
            }
            desk.test = None;
            desk.view.test = TestState::Needed;
            match result {
                Ok(upload_bps) => {
                    desk.upload = Some(KnownUpload {
                        measured: Measured::now(upload_bps),
                        path: path.clone(),
                        reused: false,
                    });
                }
                Err(err) => desk.failed = Some((err.reason, Instant::now() + err.retry_after)),
            }
        });
    }

    pub fn cancel_test(&self) {
        self.change(Desk::stop_test);
    }

    /// The choice of source changed. Returns the turn for [`Self::source_checked`].
    pub fn begin_source(&self, id: Option<String>, state: SourceState) -> u64 {
        self.change(|desk| {
            desk.source = None;
            desk.source_id = id;
            desk.source_turn += 1;
            desk.view.source = state;
            desk.source_turn
        })
    }

    pub fn set_source_state(&self, turn: u64, state: SourceState) {
        self.change(|desk| {
            if desk.source_turn == turn && desk.view.open {
                desk.view.source = state;
            }
        });
    }

    /// The user wants to pick now, or pick again.
    pub fn begin_pick(&self) -> Option<(u64, Option<String>)> {
        self.change(|desk| {
            if !desk.view.open || desk.view.source == SourceState::Checking {
                return None;
            }
            desk.source = None;
            desk.source_turn += 1;
            desk.view.source = SourceState::Checking;
            Some((desk.source_turn, desk.source_id.clone()))
        })
    }

    pub fn source_checked(&self, turn: u64, checked: Result<Checked, String>) {
        self.change(|desk| {
            if desk.source_turn != turn || !desk.view.open {
                return; // Drops the capture as well.
            }
            match checked {
                Ok(checked) => {
                    desk.view.source = SourceState::Ready {
                        width: checked.source.width,
                        height: checked.source.height,
                        refresh_hz: checked.source.refresh_hz,
                    };
                    desk.source = Some(checked);
                }
                Err(message) => desk.view.source = SourceState::Failed { message },
            }
        });
    }

    pub fn set_sound(&self, sound: bool) {
        self.change(|desk| desk.view.sound = sound);
    }

    pub fn select(&self, quality: Quality) {
        self.change(|desk| desk.picked = Some(quality));
    }

    /// Take everything a share needs, if it may start. The dialog keeps the rest.
    pub fn take_ready(&self, sound: bool) -> Result<Ready, String> {
        self.change(|desk| {
            desk.view.sound = sound;
            desk.refresh();
            if !desk.view.can_start() {
                return Err(desk.why_not());
            }
            let missing = || "Choose what to share again.".to_string();
            let quality = desk.view.selected.ok_or_else(missing)?;
            let upload = desk.upload.clone().ok_or_else(missing)?;
            let checked = desk.source.take().ok_or_else(missing)?;
            desk.view.source = SourceState::Checking;
            Ok(Ready {
                quality,
                upload,
                checked,
            })
        })
    }
}

impl Desk {
    fn reset(&mut self) {
        self.stop_test();
        self.opening += 1;
        self.source_turn += 1;
        self.source = None;
        self.source_id = None;
        self.failed = None;
        self.picked = None;
        self.path = None;
        if let Some(upload) = &mut self.upload {
            upload.reused = true;
        }
        self.view = ShareSetup::default();
    }

    fn stop_test(&mut self) {
        // Also makes a result that is already on its way worthless.
        self.test_turn += 1;
        if let Some(task) = self.test.take() {
            task.abort();
        }
        if matches!(self.view.test, TestState::Running { .. }) {
            self.view.test = TestState::Needed;
        }
    }

    fn why_not(&self) -> String {
        match (&self.view.test, &self.view.source) {
            (TestState::Ready { .. }, SourceState::Failed { message }) => message.clone(),
            (TestState::Ready { .. }, SourceState::Ready { .. }) => {
                "This quality is not available any more. Choose another one.".into()
            }
            (TestState::Ready { .. }, _) => "Choose what to share first.".into(),
            _ => "Test the connection first.".into(),
        }
    }

    fn refresh(&mut self) {
        if !self.view.open {
            return;
        }
        let now = SystemTime::now();
        let running = matches!(self.view.test, TestState::Running { .. });
        // Expired while the dialog was open.
        if self
            .upload
            .as_ref()
            .is_some_and(|upload| upload.measured.age(now).is_none())
        {
            self.upload = None;
        }
        if !running {
            self.view.test = match (&self.failed, &self.upload) {
                (Some((reason, retry_at)), _) => TestState::Failed {
                    reason: *reason,
                    retry_after_secs: seconds_until(*retry_at),
                },
                (None, Some(upload)) => TestState::Ready {
                    upload_kbps: u32::try_from(upload.measured.upload_bps / 1_000)
                        .unwrap_or(u32::MAX),
                    // Whole minutes, so that the dialog does not change every second.
                    age_secs: upload
                        .measured
                        .age(now)
                        .map_or(0, |age| age.as_secs() / 60 * 60),
                    reused: upload.reused,
                },
                (None, None) if self.path.is_none() => TestState::Failed {
                    reason: TestFailure::NotConnected,
                    retry_after_secs: 0,
                },
                (None, None) => TestState::Needed,
            };
        }

        self.view.encoder = self
            .source
            .as_ref()
            .and_then(|checked| checked.speeds.encoder.clone());
        let usable = matches!(self.view.test, TestState::Ready { .. });
        let (list, limit) = match (&self.upload, &self.source) {
            (Some(upload), Some(checked)) if usable => choices(&Facts {
                upload_bps: upload.measured.upload_bps,
                server_cap_kbps: self.server_cap_kbps,
                sound: self.view.sound,
                source: checked.source,
                device: &|q| {
                    let size = checked.source.output(q.resolution);
                    checked.speeds.keeps_up(size, q.fps)
                },
            }),
            _ => (Vec::new(), None),
        };
        let pairs: Vec<Quality> = list.iter().map(|c| c.quality).collect();
        self.view.selected = recommend(&pairs, self.picked.or(self.preferred));
        self.view.choices = list;
        self.view.limit = limit;
    }
}

fn seconds_until(at: Instant) -> u32 {
    let left = at.saturating_duration_since(Instant::now());
    u32::try_from((left + Duration::from_millis(999)).as_secs()).unwrap_or(u32::MAX)
}

#[cfg(test)]
#[path = "share_desk_tests.rs"]
mod tests;
