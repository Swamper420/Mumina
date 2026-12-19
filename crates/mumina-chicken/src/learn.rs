//! Hatching and the move offer made at every new level.

use crate::moves::MOVES;
use crate::rng::{Rng, seed_from};
use mumina_protocol::coop::{Chicken, MAX_MOVES, MoveId};

/// The moves every chicken hatches with: Peck and Growl.
pub const STARTERS: [MoveId; 2] = [0, 1];

/// The moves offered for `level` (0 to 2 of them; skipping is always allowed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub level: u8,
    pub moves: Vec<MoveId>,
}

/// Give a freshly hatched chicken its starter moves. True when it just hatched.
pub fn hatch(chicken: &mut Chicken) -> bool {
    if chicken.level().is_none() || chicken.learned_level != 0 {
        return false;
    }
    chicken.moves = STARTERS.to_vec();
    chicken.learned_level = 1;
    true
}

/// How many levels a move counts as freshly unlocked for the first offered slot.
const FRESH_LEVELS: u8 = 10;

/// The next unresolved offer, if any: two distinct moves (fewer when the pool is small) the
/// chicken doesn't know yet, unlocked at the offer's level and fixed for the identity.
///
/// The first move is the newest thing it can learn: one unlocked at exactly this level, else
/// one unlocked in the last `FRESH_LEVELS` levels, so big late-game moves show up when they
/// unlock. The second comes from everything unlocked so far.
#[must_use]
pub fn offer(chicken: &Chicken) -> Option<Offer> {
    let level = chicken.level()?;
    if chicken.learned_level == 0 || chicken.learned_level >= level {
        return None;
    }
    let at = chicken.learned_level + 1;
    let mut pool: Vec<MoveId> = (0..MOVES.len())
        .filter(|&i| MOVES[i].min_level <= at)
        .filter_map(|i| MoveId::try_from(i).ok())
        .filter(|id| !chicken.moves.contains(id))
        .collect();
    let mut rng = Rng::new(seed_from(&chicken.pubkey, u64::from(at)));
    let mut moves = Vec::with_capacity(2);
    let unlocked = |id: &MoveId| MOVES[usize::from(*id)].min_level;
    let fresh_since = at.saturating_sub(FRESH_LEVELS - 1);
    let newest: Vec<usize> = (0..pool.len())
        .filter(|&i| unlocked(&pool[i]) == at)
        .collect();
    let fresh: Vec<usize> = if newest.is_empty() {
        (0..pool.len())
            .filter(|&i| unlocked(&pool[i]) >= fresh_since)
            .collect()
    } else {
        newest
    };
    if !fresh.is_empty() {
        let i = fresh[rng.below(fresh.len() as u64) as usize];
        moves.push(pool.swap_remove(i));
    }
    while moves.len() < 2 && !pool.is_empty() {
        let i = rng.below(pool.len() as u64) as usize;
        moves.push(pool.swap_remove(i));
    }
    Some(Offer { level: at, moves })
}

/// Resolve the offer for `level`: learn `offer.moves[pick]` (replacing `moves[replace]` when the
/// chicken already knows `MAX_MOVES`), or skip it with `pick: None` (`replace` is ignored).
pub fn learn(
    chicken: &mut Chicken,
    level: u8,
    pick: Option<u8>,
    replace: Option<u8>,
) -> Result<(), &'static str> {
    let offer = offer(chicken).ok_or("no move to learn right now")?;
    if level != offer.level {
        return Err("that level's move is not on offer");
    }
    if let Some(pick) = pick {
        let mv = *offer
            .moves
            .get(usize::from(pick))
            .ok_or("no such offered move")?;
        let full = chicken.moves.len() >= MAX_MOVES;
        match replace.map(usize::from) {
            Some(slot) if full && slot < chicken.moves.len() => chicken.moves[slot] = mv,
            Some(_) if full => return Err("no such move to replace"),
            None if full => return Err("pick a move to replace"),
            Some(_) => return Err("there is a free move slot"),
            None => chicken.moves.push(mv),
        }
    }
    chicken.learned_level += 1;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::coop::{HATCH_SECS, LEVEL_SECS};

    fn chicken(level: u64) -> Chicken {
        Chicken {
            pubkey: [9; 32],
            online_secs: HATCH_SECS + (level - 1) * LEVEL_SECS,
            ..Chicken::default()
        }
    }

    #[test]
    fn hatching() {
        let mut egg = Chicken::default();
        assert!(!hatch(&mut egg));
        assert_eq!(offer(&egg), None);
        let mut c = chicken(1);
        assert_eq!(offer(&c), None, "not hatched yet");
        assert!(hatch(&mut c));
        assert_eq!((c.moves.as_slice(), c.learned_level), (&STARTERS[..], 1));
        assert!(!hatch(&mut c));
        assert_eq!(offer(&c), None, "nothing to learn at level 1");
    }

    #[test]
    fn offers_are_deterministic_distinct_and_new() {
        let mut c = chicken(100);
        hatch(&mut c);
        while let Some(o) = offer(&c) {
            assert_eq!(o.level, c.learned_level + 1);
            assert_eq!(offer(&c), Some(o.clone()));
            assert!(o.moves.len() <= 2);
            assert!(o.moves.len() < 2 || o.moves[0] != o.moves[1]);
            for &m in &o.moves {
                assert!(!c.moves.contains(&m));
                assert!(MOVES[usize::from(m)].min_level <= o.level);
            }
            let pick = (!o.moves.is_empty()).then_some(0);
            let replace = (c.moves.len() == MAX_MOVES).then_some(o.level % 4);
            learn(&mut c, o.level, pick, replace).unwrap();
            assert!(c.moves.len() <= MAX_MOVES);
        }
        assert_eq!(c.learned_level, 100);
        assert_eq!(c.moves.len(), MAX_MOVES);
        let mut other = chicken(100);
        other.pubkey = [10; 32];
        hatch(&mut other);
        let all = |c: &Chicken| {
            let mut c = c.clone();
            let mut seen = Vec::new();
            while let Some(o) = offer(&c) {
                seen.push(o.moves);
                learn(&mut c, o.level, None, None).unwrap();
            }
            seen
        };
        let mut fresh = chicken(100);
        hatch(&mut fresh);
        assert_ne!(all(&fresh), all(&other));
    }

    #[test]
    fn newly_unlocked_moves_are_offered() {
        for level in 2..=100u8 {
            let mut c = chicken(100);
            hatch(&mut c);
            c.learned_level = level - 1;
            let o = offer(&c).unwrap();
            let first = MOVES[usize::from(o.moves[0])].min_level;
            let since = level.saturating_sub(FRESH_LEVELS - 1);
            let new = |m: &&crate::moves::Move| m.min_level > 1 && m.min_level <= level;
            if MOVES.iter().filter(new).any(|m| m.min_level == level) {
                assert_eq!(first, level, "level {level}");
            } else if MOVES.iter().filter(new).any(|m| m.min_level >= since) {
                assert!((since..=level).contains(&first), "level {level}");
            }
        }
        let mut c = chicken(100);
        hatch(&mut c);
        c.learned_level = 99;
        let o = offer(&c).unwrap();
        assert_eq!(MOVES[usize::from(o.moves[0])].name, "Cock-a-Doodle-Doom");
        assert_eq!(o.moves.len(), 2);
    }

    #[test]
    fn learn_validates() {
        let mut c = chicken(3);
        hatch(&mut c);
        assert_eq!(
            learn(&mut c, 3, None, None),
            Err("that level's move is not on offer")
        );
        assert_eq!(learn(&mut c, 2, Some(2), None), Err("no such offered move"));
        assert_eq!(
            learn(&mut c, 2, Some(0), Some(0)),
            Err("there is a free move slot")
        );
        let o = offer(&c).unwrap();
        learn(&mut c, 2, Some(1), None).unwrap();
        assert_eq!(c.moves, vec![0, 1, o.moves[1]]);
        assert_eq!(c.learned_level, 2);
        learn(&mut c, 3, None, Some(7)).unwrap();
        assert_eq!(c.learned_level, 3);
        assert_eq!(
            learn(&mut c, 4, None, None),
            Err("no move to learn right now")
        );

        let mut full = chicken(5);
        hatch(&mut full);
        full.moves = vec![0, 1, 2, 3];
        full.learned_level = 4;
        let o = offer(&full).unwrap();
        assert_eq!(
            learn(&mut full, 5, Some(0), None),
            Err("pick a move to replace")
        );
        assert_eq!(
            learn(&mut full, 5, Some(0), Some(4)),
            Err("no such move to replace")
        );
        learn(&mut full, 5, Some(0), Some(2)).unwrap();
        assert_eq!(full.moves, vec![0, 1, o.moves[0], 3]);
    }
}
