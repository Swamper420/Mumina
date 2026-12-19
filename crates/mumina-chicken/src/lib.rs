//! Pure pet-chicken rules shared by the server and clients: types, moves, stats, move offers,
//! the battle engine, hats and the pixel-art sprite. ZERO I/O, deterministic for a seed.

pub mod battle;
pub mod breeds;
pub mod describe;
pub mod hats;
pub mod learn;
pub mod look;
pub mod moves;
pub mod rng;
pub mod roam;
pub mod sprite;
pub mod stats;
pub mod types;

pub use battle::{Battle, Combatant, Outcome};
pub use breeds::{BREEDS, Breed, EGG_STYLES, EggStyle, breed_info, egg_style_info};
pub use describe::{describe, stat_name};
pub use hats::{HAT_DROP_PERCENT, HATS, Hat, Rarity, hat_info, hat_name, random_hat, roll_hat};
pub use learn::{Offer, STARTERS, hatch, learn, offer};
pub use look::{
    FEATURES, PATTERN_PALETTE, features, palette_color, pattern_mask, pattern_pixel, scale,
    set_pattern_pixel,
};
pub use moves::{Category, Effect, MOVES, Move, STRUGGLE, move_info};
pub use mumina_protocol::coop::*;
pub use rng::{Rng, seed_from};
pub use roam::RoamWorld;
pub use sprite::{Look, SPRITE_SIDE, Stage, render};
pub use stats::{NATURES, Nature, ivs, nature, stats};
pub use types::{ELEMENTS, Element, effectiveness, element_of};
