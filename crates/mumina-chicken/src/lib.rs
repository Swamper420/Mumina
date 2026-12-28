//! Pure pet-chicken rules shared by the server and clients: types, moves, stats, move offers,
//! the battle engine, hats, the pixel-art sprite, synthesised sounds and the wire types. ZERO
//! I/O, deterministic for a seed.

pub mod ai;
#[cfg(test)]
mod balance_tests;
pub mod battle;
pub mod breeds;
pub mod career;
pub mod describe;
pub mod foes;
pub mod hats;
pub mod league;
pub mod learn;
pub mod look;
pub mod moves;
pub mod rng;
pub mod roam;
pub mod sfx;
pub mod sprite;
pub mod stats;
pub mod types;
pub mod wire;

pub use crate::wire::*;
pub use ai::Skill;
pub use battle::{Battle, Combatant, Outcome};
pub use breeds::{BREEDS, Breed, EGG_STYLES, EggStyle, breed_info, egg_style_info};
pub use career::{BattleResult, Verdict, credit_online, ensure_career, settle, xp_preview};
pub use describe::{describe, stat_name};
pub use foes::{Foe, TRAINERS, Trainer, foe_for, league_foe, league_unlocked, wild_foes};
pub use hats::{HAT_DROP_PERCENT, HATS, Hat, Rarity, hat_info, hat_name, random_hat, roll_hat};
pub use learn::{Offer, STARTERS, hatch, learn, offer};
pub use look::{
    FEATURES, PATTERN_PALETTE, features, palette_color, pattern_mask, pattern_pixel, scale,
    set_pattern_pixel,
};
pub use moves::{Category, Effect, MOVES, Move, STRUGGLE, move_info};
pub use rng::{Rng, seed_from};
pub use roam::RoamWorld;
pub use sfx::ChickenSfx;
pub use sprite::{Look, SPRITE_SIDE, Stage, render, render_hat};
pub use stats::{NATURES, Nature, ivs, nature, stats};
pub use types::{ELEMENTS, Element, effectiveness, element_of};
