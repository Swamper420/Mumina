//! Transport, volume, seeking and queueing the link in the top box.

use super::*;

impl MusicWin {
    pub(super) fn transport(self: &Rc<Self>, app: &Rc<MusicPresenter>, action: i32) {
        let Some(music) = self.panel(app) else {
            return;
        };
        let clear = |scope| MusicRequest::ClearQueue {
            scope,
            revision: music.queue_revision,
        };
        let request = match action {
            0 if music.status == MusicStatus::Playing => MusicRequest::Pause,
            0 => MusicRequest::Resume,
            1 => MusicRequest::Stop,
            2 => MusicRequest::Next,
            3 => MusicRequest::Previous,
            4 => MusicRequest::Shuffle,
            5 => MusicRequest::SetRepeat(match music.repeat {
                MusicRepeat::Off => MusicRepeat::All,
                MusicRepeat::All => MusicRepeat::One,
                MusicRepeat::One => MusicRepeat::Off,
            }),
            6 => clear(MusicClear::All),
            7 => clear(MusicClear::Played),
            8 => clear(MusicClear::Upcoming),
            9 => MusicRequest::UndoQueue,
            _ => return,
        };
        if matches!(action, 0..=3 | 5) {
            self.control(app, request);
        } else {
            self.act(app, request, |_, _| {});
        }
    }

    /// Queue the link in the box.
    pub(super) fn add(self: &Rc<Self>, app: &Rc<MusicPresenter>, placement: i32) {
        let ms = self.state();
        let url = ms.get_add_text().trim().to_string();
        // Words are searched while they are typed; Enter only says "now".
        if !looks_like_link(&url) {
            if ms.get_search_open() && self.search_timer.running() {
                self.search_timer.stop();
                self.find_songs(app, false);
            }
            return;
        }
        let sent = ms.get_add_text();
        let request = enqueue_request(
            vec![MusicSource::Link { url }],
            placement_of(placement),
            false,
        );
        self.act(app, request, move |ui, _| {
            if ui.state().get_add_text() == sent {
                ui.close_search();
            }
        });
    }

    pub(super) fn seek(self: &Rc<Self>, app: &Rc<MusicPresenter>, position: f32) {
        self.local.borrow_mut().seek_hold = Some(Instant::now());
        let position_ms = position.max(0.0) as u64;
        self.state()
            .set_position_text(rows::clock(position_ms).into());
        self.control(app, MusicRequest::Seek { position_ms });
    }

    /// The volume slider moved: send a few steps a second, and always the last one.
    pub(super) fn set_volume(self: &Rc<Self>, app: &Rc<MusicPresenter>, pct: i32, released: bool) {
        let pct = u8::try_from(pct.clamp(0, 100)).unwrap_or(100);
        let wait = self
            .local
            .borrow_mut()
            .volume
            .push(pct, released, Instant::now());
        if wait.is_zero() {
            self.volume_timer.stop();
            self.send_volume(app);
        } else if !self.volume_timer.running() {
            let w = Rc::downgrade(self);
            let a = Rc::downgrade(app);
            self.volume_timer
                .start(slint::TimerMode::SingleShot, wait, move || {
                    if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade()) {
                        ui.send_volume(&app);
                    }
                });
        }
    }

    fn send_volume(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let pct = self.local.borrow_mut().volume.flush(Instant::now());
        if let Some(pct) = pct {
            self.control(app, MusicRequest::SetVolume { pct });
        }
    }

    /// Follow the bot's volume, unless ours is being changed: then a little later.
    pub(super) fn show_volume(self: &Rc<Self>, app: &Rc<MusicPresenter>, pct: u8) {
        let held = self.local.borrow().volume.held(Instant::now());
        let Some(left) = held else {
            self.state().set_volume(f32::from(pct));
            return;
        };
        let w = Rc::downgrade(self);
        let a = Rc::downgrade(app);
        self.volume_settle
            .start(slint::TimerMode::SingleShot, left, move || {
                if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade())
                    && let Some(music) = ui.panel(&app)
                {
                    ui.show_volume(&app, music.volume_pct);
                }
            });
    }
}

/// `Now` starts at once; everywhere else songs that are there already are asked about first.
pub(super) fn enqueue_request(
    sources: Vec<MusicSource>,
    placement: MusicPlacement,
    shuffle: bool,
) -> MusicRequest {
    MusicRequest::Enqueue {
        sources,
        placement,
        shuffle,
        ask_duplicates: placement != MusicPlacement::Now,
    }
}
