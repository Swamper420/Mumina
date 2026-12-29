//! Talking to the bot: actions whose result is shown, controls, and reading what lists show.

use super::*;

impl MusicWin {
    pub(super) fn show_error(&self, message: &str) {
        self.state().set_error(message.into());
    }

    /// An action's result: shown for a few seconds, never as a banner. `undo`: Undo takes it back.
    pub(super) fn show_status(&self, message: &str, undo: bool) {
        let ms = self.state();
        ms.set_error("".into());
        ms.set_status_text(message.into());
        ms.set_status_undo(undo);
        // Clear it in whichever window shows the player by then.
        let main = self.host.main_weak();
        let own = self.host.own().map(ComponentHandle::as_weak);
        let ttl = if undo { UNDO_TTL } else { STATUS_TTL };
        self.status_timer
            .start(slint::TimerMode::SingleShot, ttl, move || {
                if let Some(main) = main.upgrade() {
                    main.global::<MusicState>().set_status_text("".into());
                }
                if let Some(own) = own.as_ref().and_then(slint::Weak::upgrade) {
                    own.global::<MusicState>().set_status_text("".into());
                }
            });
    }

    pub(super) fn set_busy(&self, delta: i32) {
        let busy = {
            let mut l = self.local.borrow_mut();
            l.busy = l.busy.saturating_add_signed(delta);
            l.busy
        };
        self.state().set_busy(busy > 0);
    }

    /// Send a user action; show its answer and, once it is carried out, run `after`.
    pub(super) fn act(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        request: MusicRequest,
        after: impl FnOnce(&Rc<Self>, &Rc<MusicPresenter>) + 'static,
    ) {
        let after = move |ui: &Rc<Self>, app: &Rc<MusicPresenter>, done: bool| {
            if done {
                after(ui, app);
            }
        };
        self.try_act(app, request, Box::new(after));
    }

    /// `act` that also hears when the action failed (its error is on screen by then).
    pub(super) fn try_act(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        request: MusicRequest,
        after: After,
    ) {
        let Some(bot) = self.bot() else {
            return;
        };
        let undo = matches!(
            request,
            MusicRequest::RemoveQueued { .. } | MusicRequest::ClearQueue { .. }
        );
        let into = match &request {
            MusicRequest::AddToPlaylist { playlist_id, .. } => Some(*playlist_id),
            _ => None,
        };
        self.set_busy(1);
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            ui.set_busy(-1);
            let done = match res {
                Ok(BotPanelResponse::Done { message }) => {
                    if let Some(m) = message {
                        ui.show_status(&m, undo);
                    }
                    true
                }
                Ok(BotPanelResponse::Music(MusicResponse::Duplicates {
                    ticket,
                    duplicates,
                    total,
                    titles,
                })) => {
                    ui.local.borrow_mut().held = Some((ticket, after));
                    ui.ask_duplicates(into, duplicates, total, &titles);
                    return;
                }
                Ok(BotPanelResponse::Failed { message }) => {
                    ui.show_error(&message);
                    false
                }
                Ok(_) => true,
                Err(e) => {
                    ui.show_error(&e);
                    false
                }
            };
            after(&ui, app, done);
        });
    }

    /// Send a control whose effect is plain to see: only its failure is reported.
    pub(super) fn control(self: &Rc<Self>, app: &Rc<MusicPresenter>, request: MusicRequest) {
        let Some(bot) = self.bot() else {
            return;
        };
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request, move |_, res| {
            let error = match res {
                Ok(BotPanelResponse::Failed { message }) => message,
                Ok(_) => return,
                Err(e) => e,
            };
            if let Some(ui) = w.upgrade() {
                ui.show_error(&error);
            }
        });
    }

    /// Ask the bot for something this list shows; answers that a newer request replaced are
    /// dropped.
    pub(super) fn read(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        list: usize,
        request: MusicRequest,
        done: impl FnOnce(&Rc<Self>, &Rc<MusicPresenter>, Result<MusicResponse, String>) + 'static,
    ) {
        let Some(bot) = self.bot() else {
            return;
        };
        let generation = self.next_gen(list);
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.local.borrow().generation[list] != generation {
                return;
            }
            let answer = match res {
                Ok(BotPanelResponse::Music(answer)) => Ok(answer),
                Ok(BotPanelResponse::Failed { message }) => Err(message),
                Ok(_) => Err(UNEXPECTED.to_string()),
                Err(e) => Err(e),
            };
            done(&ui, app, answer);
        });
    }

    /// Answers on their way for `list` no longer count.
    pub(super) fn next_gen(&self, list: usize) -> u64 {
        let mut l = self.local.borrow_mut();
        l.generation[list] += 1;
        l.generation[list]
    }

    pub(super) fn current_gen(&self, list: usize) -> u64 {
        self.local.borrow().generation[list]
    }

    pub(super) fn panel(&self, app: &MusicPresenter) -> Option<MusicPanel> {
        let bot = self.bot()?;
        let local = app.model.local.borrow();
        local.panel(bot).and_then(rows::music).cloned()
    }
}
