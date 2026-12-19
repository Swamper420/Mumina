//! Battle log lines for display.

use crate::hats::hat_name;
use crate::moves::move_info;
use crate::types::ELEMENTS;
use mumina_protocol::coop::{BattleEvent, Stat, Status};

/// Display name of a stat, as used in battle messages.
#[must_use]
pub const fn stat_name(stat: Stat) -> &'static str {
    match stat {
        Stat::Attack => "Attack",
        Stat::Defense => "Defense",
        Stat::SpAttack => "Sp. Atk",
        Stat::SpDefense => "Sp. Def",
        Stat::Speed => "Speed",
        Stat::Accuracy => "accuracy",
        Stat::Evasion => "evasiveness",
    }
}

/// One battle event as a sentence; `names` are the chickens of side 0 and side 1.
#[must_use]
pub fn describe(event: &BattleEvent, names: [&str; 2]) -> String {
    use BattleEvent as E;
    let n = |side: u8| names[usize::from(side.min(1))];
    match *event {
        E::Used { side, mv } => format!("{} used {}!", n(side), move_info(mv).name),
        E::Missed { side } => format!("{}'s attack missed!", n(side)),
        E::Failed { .. } => "But it failed!".into(),
        E::Protected { side } => format!("{} protected itself!", n(side)),
        E::Damage {
            side,
            effectiveness: 0,
            ..
        } => format!("It doesn't affect {}…", n(side)),
        E::Damage {
            side,
            amount,
            effectiveness,
            critical,
        } => {
            let crit = if critical { "A critical hit! " } else { "" };
            let eff = match effectiveness {
                e if e > 4 => "It's super effective! ",
                e if e < 4 => "It's not very effective… ",
                _ => "",
            };
            format!("{crit}{eff}{} took {amount} damage.", n(side))
        }
        E::Hits { count: 1 } => "Hit 1 time!".into(),
        E::Hits { count } => format!("Hit {count} times!"),
        E::Healed { side, .. } => format!("{} regained health!", n(side)),
        E::Recoil { side, .. } => format!("{} is hit with recoil!", n(side)),
        E::StatChange { side, stat, delta } => {
            let change = match delta {
                0 => "won't change!",
                1 => "rose!",
                2 => "rose sharply!",
                3.. => "rose drastically!",
                -1 => "fell!",
                -2 => "fell sharply!",
                _ => "fell drastically!",
            };
            format!("{}'s {} {change}", n(side), stat_name(stat))
        }
        E::Afflicted { side, status } => {
            let what = match status {
                Status::Burn => "was burned!",
                Status::Poison => "was poisoned!",
                Status::Paralysis => "is paralyzed! It may be unable to move!",
                Status::Sleep => "fell asleep!",
                Status::Freeze => "was frozen solid!",
                Status::None => "is healthy!",
            };
            format!("{} {what}", n(side))
        }
        E::Hurt { side, status, .. } => {
            let cause = if status == Status::Burn {
                "burn"
            } else {
                "poison"
            };
            format!("{} is hurt by its {cause}!", n(side))
        }
        E::CantMove { side, status } => {
            let why = match status {
                Status::Sleep => "is fast asleep.",
                Status::Freeze => "is frozen solid!",
                Status::Paralysis => "is paralyzed! It can't move!",
                _ => "can't move!",
            };
            format!("{} {why}", n(side))
        }
        E::Flinched { side } => format!("{} flinched and couldn't move!", n(side)),
        E::Woke { side } => format!("{} woke up!", n(side)),
        E::Thawed { side } => format!("{} thawed out!", n(side)),
        E::Fainted { side } => format!("{} fainted!", n(side)),
        E::Forfeited { side } => format!("{} forfeited!", n(side)),
        E::TimedOut { side } => format!("{} took too long, so a move was picked!", n(side)),
        E::HatClaimed { side, hat } => format!("{} claimed the {}!", n(side), hat_name(hat)),
        E::Charging { side } => format!("{} is gathering its strength!", n(side)),
        E::OneHitKo { .. } => "It's a one-hit KO!".into(),
        E::Cured { side, status } => {
            let what = match status {
                Status::Burn => "burn",
                Status::Poison => "poison",
                Status::Paralysis => "paralysis",
                Status::Sleep => "drowsiness",
                Status::Freeze => "frost",
                Status::None => "nothing",
            };
            format!("{} shook off its {what}!", n(side))
        }
        E::ElementRolled { side, element } => match ELEMENTS.get(usize::from(element)) {
            Some(e) => {
                let a = if e.name().starts_with(['A', 'E', 'I', 'O', 'U']) {
                    "an"
                } else {
                    "a"
                };
                format!("{}'s egg hatched {a} {}-type attack!", n(side), e.name())
            }
            None => format!("{}'s egg hatched a mystery attack!", n(side)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use BattleEvent as E;

    fn d(event: E) -> String {
        describe(&event, ["Nugget", "Clucky"])
    }

    #[test]
    fn every_event_reads_well() {
        let damage = |amount, effectiveness, critical| E::Damage {
            side: 1,
            amount,
            effectiveness,
            critical,
        };
        let stat = |delta| E::StatChange {
            side: 0,
            stat: Stat::Attack,
            delta,
        };
        let cases = [
            (E::Used { side: 0, mv: 0 }, "Nugget used Peck!"),
            (E::Missed { side: 0 }, "Nugget's attack missed!"),
            (E::Failed { side: 1 }, "But it failed!"),
            (E::Protected { side: 1 }, "Clucky protected itself!"),
            (damage(0, 0, false), "It doesn't affect Clucky…"),
            (damage(23, 4, false), "Clucky took 23 damage."),
            (
                damage(23, 4, true),
                "A critical hit! Clucky took 23 damage.",
            ),
            (
                damage(40, 8, false),
                "It's super effective! Clucky took 40 damage.",
            ),
            (
                damage(40, 16, true),
                "A critical hit! It's super effective! Clucky took 40 damage.",
            ),
            (
                damage(5, 2, false),
                "It's not very effective… Clucky took 5 damage.",
            ),
            (E::Hits { count: 3 }, "Hit 3 times!"),
            (E::Hits { count: 1 }, "Hit 1 time!"),
            (E::Healed { side: 0, amount: 9 }, "Nugget regained health!"),
            (
                E::Recoil { side: 0, amount: 9 },
                "Nugget is hit with recoil!",
            ),
            (stat(1), "Nugget's Attack rose!"),
            (stat(2), "Nugget's Attack rose sharply!"),
            (stat(3), "Nugget's Attack rose drastically!"),
            (stat(-1), "Nugget's Attack fell!"),
            (stat(-2), "Nugget's Attack fell sharply!"),
            (stat(-4), "Nugget's Attack fell drastically!"),
            (stat(0), "Nugget's Attack won't change!"),
            (
                E::StatChange {
                    side: 1,
                    stat: Stat::Accuracy,
                    delta: -1,
                },
                "Clucky's accuracy fell!",
            ),
            (
                E::Afflicted {
                    side: 1,
                    status: Status::Burn,
                },
                "Clucky was burned!",
            ),
            (
                E::Afflicted {
                    side: 1,
                    status: Status::Poison,
                },
                "Clucky was poisoned!",
            ),
            (
                E::Afflicted {
                    side: 1,
                    status: Status::Paralysis,
                },
                "Clucky is paralyzed! It may be unable to move!",
            ),
            (
                E::Afflicted {
                    side: 1,
                    status: Status::Sleep,
                },
                "Clucky fell asleep!",
            ),
            (
                E::Afflicted {
                    side: 1,
                    status: Status::Freeze,
                },
                "Clucky was frozen solid!",
            ),
            (
                E::Hurt {
                    side: 0,
                    status: Status::Burn,
                    amount: 3,
                },
                "Nugget is hurt by its burn!",
            ),
            (
                E::Hurt {
                    side: 0,
                    status: Status::Poison,
                    amount: 3,
                },
                "Nugget is hurt by its poison!",
            ),
            (
                E::CantMove {
                    side: 0,
                    status: Status::Sleep,
                },
                "Nugget is fast asleep.",
            ),
            (
                E::CantMove {
                    side: 0,
                    status: Status::Freeze,
                },
                "Nugget is frozen solid!",
            ),
            (
                E::CantMove {
                    side: 0,
                    status: Status::Paralysis,
                },
                "Nugget is paralyzed! It can't move!",
            ),
            (
                E::Flinched { side: 1 },
                "Clucky flinched and couldn't move!",
            ),
            (E::Woke { side: 1 }, "Clucky woke up!"),
            (E::Thawed { side: 1 }, "Clucky thawed out!"),
            (E::Fainted { side: 1 }, "Clucky fainted!"),
            (E::Forfeited { side: 0 }, "Nugget forfeited!"),
            (
                E::TimedOut { side: 0 },
                "Nugget took too long, so a move was picked!",
            ),
            (
                E::HatClaimed { side: 0, hat: 6 },
                "Nugget claimed the Top Hat!",
            ),
            (E::Charging { side: 0 }, "Nugget is gathering its strength!"),
            (E::OneHitKo { side: 1 }, "It's a one-hit KO!"),
            (
                E::Cured {
                    side: 0,
                    status: Status::Burn,
                },
                "Nugget shook off its burn!",
            ),
            (
                E::Cured {
                    side: 1,
                    status: Status::Paralysis,
                },
                "Clucky shook off its paralysis!",
            ),
            (
                E::ElementRolled {
                    side: 0,
                    element: 1,
                },
                "Nugget's egg hatched a Fire-type attack!",
            ),
            (
                E::ElementRolled {
                    side: 0,
                    element: 99,
                },
                "Nugget's egg hatched a mystery attack!",
            ),
            (
                E::ElementRolled {
                    side: 1,
                    element: 5,
                },
                "Clucky's egg hatched an Ice-type attack!",
            ),
        ];
        for (event, want) in cases {
            assert_eq!(d(event), want, "{event:?}");
        }
        // Out-of-range sides and unknown moves never panic.
        assert_eq!(d(E::Fainted { side: 9 }), "Clucky fainted!");
        assert!(d(E::Used { side: 0, mv: 200 }).starts_with("Nugget used "));
    }
}
