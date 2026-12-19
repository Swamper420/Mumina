//! The coop view: a pure fold of server events, testable without a network.
use mumina_chicken::describe::describe;
use mumina_protocol::coop::{
    BattlePhase, BattleView, Challenge, Chicken, CoopEvent, CoopPlayer, HatId, Obituary,
    RoamSnapshot,
};

/// Shown when the server closes the stream before saying anything (it predates chickens).
pub const NO_COOP: &str = "This server doesn't keep chickens yet.";

/// Everything the coop UI shows. Replaced as a whole on every change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoopView {
    /// My chicken (`None` until the server's first `Me`).
    pub me: Option<Chicken>,
    /// Everyone else with an open coop stream.
    pub players: Vec<CoopPlayer>,
    /// Open challenges involving me.
    pub challenges: Vec<Challenge>,
    /// The battle I am in, kept after it ends (phase `Over`) until [`super::Coop::dismiss_battle`]
    /// or the next battle starts.
    pub battle: Option<BattleView>,
    /// Every described event of the current battle, oldest first.
    pub battle_log: Vec<String>,
    /// Hats found since the stream opened, newest last.
    pub found_hats: Vec<HatId>,
    /// The latest `Error` from the server (or why the stream never opened).
    pub error: Option<String>,
    /// The stream ended; reopen with `ClientController::open_coop`.
    pub closed: bool,
    /// My previous chicken, when it died of neglect; cleared by `Coop::dismiss_obituary`.
    pub obituary: Option<Obituary>,
    /// Latest channel-synced desktop roaming snapshot.
    pub roam: RoamSnapshot,
    /// Bumped on every change, including a newly cached cluck.
    pub revision: u64,
}

impl CoopView {
    /// Fold one server event into the view.
    pub(super) fn apply(&mut self, event: CoopEvent) {
        match event {
            CoopEvent::Me(chicken) => self.me = Some(chicken),
            CoopEvent::Players(players) => self.players = players,
            // Clucks live in the handle's cache; the revision bump tells the UI one arrived.
            CoopEvent::Cluck { .. } => {}
            CoopEvent::HatFound { hat } => self.found_hats.push(hat),
            CoopEvent::Challenges(challenges) => self.challenges = challenges,
            CoopEvent::Battle(view) => {
                if self.battle.as_ref().map(|b| b.battle_id) != Some(view.battle_id) {
                    self.battle_log.clear();
                }
                let names = [
                    view.fighters[0].chicken.name.as_str(),
                    view.fighters[1].chicken.name.as_str(),
                ];
                self.battle_log
                    .extend(view.log.iter().map(|event| describe(event, names)));
                self.battle = Some(*view);
            }
            // The final `Over` view stays up for the result screen; anything else just vanishes.
            CoopEvent::BattleClosed { battle_id } => {
                if self.battle.as_ref().is_some_and(|b| {
                    b.battle_id == battle_id && !matches!(b.phase, BattlePhase::Over { .. })
                }) {
                    self.battle = None;
                    self.battle_log.clear();
                }
            }
            CoopEvent::Error(text) => self.error = Some(text),
            CoopEvent::Roam(roam) => self.roam = roam,
            CoopEvent::Obituary(obituary) => self.obituary = Some(obituary),
        }
        self.revision += 1;
    }

    /// Close the result screen of a finished battle. False while a battle is running.
    pub(super) fn dismiss_battle(&mut self) -> bool {
        if !self
            .battle
            .as_ref()
            .is_some_and(|b| matches!(b.phase, BattlePhase::Over { .. }))
        {
            return false;
        }
        self.battle = None;
        self.battle_log.clear();
        self.revision += 1;
        true
    }

    /// Close the obituary of a chicken that died of neglect. False when there is none.
    pub(super) fn dismiss_obituary(&mut self) -> bool {
        if self.obituary.take().is_none() {
            return false;
        }
        self.revision += 1;
        true
    }

    /// The stream ended. `heard` is whether the server ever sent a frame.
    pub(super) fn close(&mut self, heard: bool) {
        self.closed = true;
        if !heard {
            self.error = Some(NO_COOP.to_string());
        }
        self.revision += 1;
    }

    /// Whether `pubkey`'s chicken has a cluck, when it is known.
    #[must_use]
    pub fn has_cluck(&self, pubkey: &[u8; 32]) -> Option<bool> {
        self.me
            .iter()
            .chain(self.players.iter().map(|p| &p.chicken))
            .find(|c| &c.pubkey == pubkey)
            .map(|c| c.has_cluck)
    }
}
