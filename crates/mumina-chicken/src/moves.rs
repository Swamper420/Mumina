//! The move catalog. Append-only: a move's id is its index in `MOVES`.

use crate::types::Element::{self, *};
use mumina_protocol::coop::{MoveId, Stat, Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Physical,
    Special,
    Status,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Inflict a status on the target with this chance in percent (status moves use 100).
    Ailment(Status, u8),
    /// Change the target's stat stages with this chance in percent.
    Foe(&'static [(Stat, i8)], u8),
    /// Change the user's stat stages (boosts, or the drawback after a hit).
    User(&'static [(Stat, i8)]),
    /// Make a slower target flinch with this chance in percent.
    Flinch(u8),
    /// Hit 2-5 times.
    MultiHit,
    /// Heal half the damage dealt.
    Drain,
    /// Take a third of the damage dealt.
    Recoil,
    /// Heal half the user's max HP.
    Heal,
    /// Fully heal, then sleep for two turns.
    PowerNap,
    /// Block the foe's moves this turn; chains get less reliable.
    Protect,
    /// Charge on the first turn (PP is spent then), strike on the next.
    Charge,
    /// The user faints after using the move, hit or miss.
    Sacrifice,
    /// Deal damage equal to the user's level (power 0; only immunity applies).
    LevelDamage,
    /// Knock the foe out in one hit. Fails on a higher-level foe; accuracy rises by the level
    /// gap and ignores accuracy/evasion stages.
    Ohko,
    /// The move's element is rolled at random on every use.
    RandomElement,
    /// Take the foe's positive stat stages (before the hit, for attacks).
    StealBoosts,
    /// Cure the user's own status condition.
    Cure,
    /// Power scales with the user's remaining HP (full power at full HP).
    HpPower,
    /// Power grows as the user's HP falls: up to triple at 1 HP.
    Comeback,
    /// Always a critical hit.
    SureCrit,
    /// Hits through Protect.
    PierceProtect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub name: &'static str,
    pub element: Element,
    pub category: Category,
    pub power: u8,
    /// Percent; 0 never misses.
    pub accuracy: u8,
    pub pp: u8,
    pub priority: i8,
    pub effect: Effect,
    pub high_crit: bool,
    pub min_level: u8,
    pub description: &'static str,
}

impl Move {
    /// Whether the move acts on the foe (so accuracy and Protect apply).
    #[must_use]
    pub const fn targets_foe(&self) -> bool {
        !matches!(self.category, Category::Status)
            || matches!(
                self.effect,
                Effect::Ailment(..) | Effect::Foe(..) | Effect::StealBoosts
            )
    }

    /// Whether the damage ignores power (fixed or one-hit-KO damage).
    #[must_use]
    pub const fn fixed_damage(&self) -> bool {
        matches!(self.effect, Effect::LevelDamage | Effect::Ohko)
    }

    const fn pri(mut self, priority: i8) -> Self {
        self.priority = priority;
        self
    }

    const fn crit(mut self) -> Self {
        self.high_crit = true;
        self
    }
}

/// Used when every move is out of PP: typeless, never misses, the user loses ¼ of its max HP.
pub const STRUGGLE: MoveId = 255;

static STRUGGLE_MOVE: Move = m(
    "Desperate Flap",
    Normal,
    PHY,
    [50, 0, 0],
    1,
    Effect::None,
    "Flails wildly with no PP left. Hurts the user too.",
);

/// The move for `id`; `STRUGGLE` (and any id outside the catalog) gives the Struggle move.
#[must_use]
pub fn move_info(id: MoveId) -> &'static Move {
    MOVES.get(usize::from(id)).unwrap_or(&STRUGGLE_MOVE)
}

const PHY: Category = Category::Physical;
const SPE: Category = Category::Special;
const STA: Category = Category::Status;

/// `[power, accuracy, pp]`.
const fn m(
    name: &'static str,
    element: Element,
    category: Category,
    [power, accuracy, pp]: [u8; 3],
    min_level: u8,
    effect: Effect,
    description: &'static str,
) -> Move {
    Move {
        name,
        element,
        category,
        power,
        accuracy,
        pp,
        priority: 0,
        effect,
        high_crit: false,
        min_level,
        description,
    }
}

const fn burn(pct: u8) -> Effect {
    Effect::Ailment(Status::Burn, pct)
}
const fn poison(pct: u8) -> Effect {
    Effect::Ailment(Status::Poison, pct)
}
const fn paralyze(pct: u8) -> Effect {
    Effect::Ailment(Status::Paralysis, pct)
}
const fn freeze(pct: u8) -> Effect {
    Effect::Ailment(Status::Freeze, pct)
}

use Effect::{
    Charge, Comeback, Cure, Drain, Flinch, Foe, Heal, HpPower, LevelDamage, MultiHit, Ohko,
    PierceProtect, PowerNap, Protect, RandomElement, Recoil, Sacrifice, StealBoosts, SureCrit,
    User,
};
use Stat::{Accuracy, Attack, Defense, Evasion, SpAttack, SpDefense, Speed};

#[rustfmt::skip]
pub static MOVES: &[Move] = &[
    // 0
    m("Peck", Flying, PHY, [35, 100, 35], 1, Effect::None, "A quick jab with the beak."),
    m("Growl", Normal, STA, [0, 100, 40], 1, Foe(&[(Attack, -1)], 100), "A menacing growl that lowers the foe's Attack."),
    m("Wing Slap", Normal, PHY, [40, 100, 35], 1, Effect::None, "Slaps the foe with a flapping wing."),
    m("Dust Bath", Ground, STA, [0, 100, 15], 2, Foe(&[(Accuracy, -1)], 100), "Kicks up a cloud of dust that lowers the foe's accuracy."),
    m("Pecking Order", Normal, PHY, [15, 85, 20], 3, MultiHit, "Pecks the foe 2 to 5 times in a row."),
    // 5
    m("Quick Scurry", Normal, PHY, [40, 100, 30], 5, Effect::None, "Darts in before the foe can react. Usually goes first.").pri(1),
    m("Grit Toss", Rock, PHY, [50, 90, 15], 6, Effect::None, "Flings a beakful of gizzard grit."),
    m("Cinder Peck", Fire, PHY, [60, 100, 25], 7, burn(10), "A red-hot peck. May burn the foe."),
    m("Puddle Splash", Water, SPE, [60, 100, 20], 7, Effect::None, "Splashes the foe with muddy puddle water."),
    m("Bug Gobble", Bug, PHY, [60, 100, 20], 8, Effect::None, "Snaps at the foe like a tasty beetle."),
    // 10
    m("Wing Buffet", Flying, PHY, [60, 100, 35], 8, Effect::None, "Batters the foe with both wings."),
    m("Frost Peck", Ice, PHY, [60, 100, 25], 9, freeze(10), "An icy peck. May freeze the foe."),
    m("Mud Kick", Ground, SPE, [55, 95, 15], 9, Foe(&[(Speed, -1)], 100), "Kicks sticky mud that lowers the foe's Speed."),
    m("Phantom Peck", Ghost, PHY, [60, 100, 20], 9, Effect::None, "A peck from a beak that isn't quite there."),
    m("Pixie Feather", Fairy, SPE, [60, 100, 20], 10, Effect::None, "Flicks a glittering feather at the foe."),
    // 15
    m("Spur Kick", Fighting, PHY, [65, 95, 20], 10, Effect::None, "A kick with sharp leg spurs. High critical-hit ratio.").crit(),
    m("Cheap Shot", Dark, PHY, [60, 0, 20], 11, Effect::None, "Strikes while the foe looks away. Never misses."),
    m("Zap Peck", Electric, PHY, [65, 100, 20], 11, paralyze(30), "A crackling peck. May paralyze the foe."),
    m("Rotten Egg Toss", Poison, SPE, [65, 100, 20], 11, poison(30), "Lobs a reeking egg. May poison the foe."),
    m("Beady Glare", Psychic, SPE, [65, 100, 20], 11, Foe(&[(SpDefense, -1)], 10), "An unnerving stare. May lower the foe's Sp. Def."),
    // 20
    m("Iron Beak", Steel, PHY, [65, 95, 25], 12, Effect::None, "Strikes with a beak as hard as iron."),
    m("Dino Breath", Dragon, SPE, [60, 100, 20], 12, paralyze(30), "An ancestral roar of breath. May paralyze the foe."),
    m("Grain Gulp", Grass, SPE, [60, 100, 15], 12, Drain, "Saps the foe's energy like scattered grain. Heals half the damage."),
    m("Shrill Squawk", Normal, STA, [0, 85, 40], 12, Foe(&[(Defense, -2)], 100), "An ear-splitting squawk that sharply lowers the foe's Defense."),
    m("Crest Butt", Normal, PHY, [70, 100, 15], 12, Flinch(30), "Rams the foe with the comb. May make it flinch."),
    // 25
    m("Fluff Up", Normal, STA, [0, 0, 15], 13, User(&[(Defense, 2)]), "Puffs up its feathers to sharply raise Defense."),
    m("Feather Blur", Normal, STA, [0, 0, 15], 14, User(&[(Evasion, 1)]), "A flurry of loose feathers raises evasiveness."),
    m("Static Ruffle", Electric, STA, [0, 90, 20], 15, paralyze(100), "Ruffles charged feathers to paralyze the foe."),
    m("Lullaby Cluck", Normal, STA, [0, 55, 15], 16, Effect::Ailment(Status::Sleep, 100), "A soothing cluck that puts the foe to sleep."),
    m("Hunker Down", Normal, STA, [0, 0, 10], 16, Protect, "Hides under its wings to block moves this turn. Fails more if repeated.").pri(4),
    // 30
    m("Foul Fumes", Poison, STA, [0, 90, 10], 17, poison(100), "Coop fumes that poison the foe."),
    m("Perch", Flying, STA, [0, 0, 10], 18, Heal, "Rests on a high perch to restore half its max HP."),
    m("Headless Dash", Normal, STA, [0, 0, 30], 18, User(&[(Speed, 2)]), "Runs around frantically to sharply raise Speed."),
    m("Hot Coals", Fire, STA, [0, 85, 15], 20, burn(100), "Scatters smouldering coals that burn the foe."),
    m("Cocky Strut", Normal, STA, [0, 0, 20], 20, User(&[(Attack, 2)]), "A swaggering strut that sharply raises Attack."),
    // 35
    m("Meditative Brood", Psychic, STA, [0, 0, 20], 22, User(&[(SpAttack, 1), (SpDefense, 1)]), "Broods calmly to raise Sp. Atk and Sp. Def."),
    m("Scheming Cluck", Dark, STA, [0, 0, 20], 24, User(&[(SpAttack, 2)]), "Clucks up a devious plan to sharply raise Sp. Atk."),
    m("Power Nap", Psychic, STA, [0, 0, 10], 25, PowerNap, "Sleeps for two turns to fully restore HP and cure status."),
    m("Draining Spur", Fighting, PHY, [75, 100, 10], 26, Drain, "A spur strike that heals half the damage dealt."),
    m("Chicken Dance", Normal, STA, [0, 0, 20], 28, User(&[(Attack, 1), (Speed, 1)]), "A rousing dance that raises Attack and Speed."),
    // 40
    m("Raptor Claw", Dragon, PHY, [80, 100, 15], 30, Effect::None, "Rakes the foe with dinosaur-like talons."),
    m("Pond Plunge", Water, PHY, [80, 100, 15], 30, Flinch(20), "Dives through the pond into the foe. May make it flinch."),
    m("Mind Peck", Psychic, PHY, [80, 90, 15], 31, Flinch(20), "A peck guided by psychic focus. May make the foe flinch."),
    m("Ghostly Cackle", Ghost, SPE, [80, 100, 15], 32, Foe(&[(SpDefense, -1)], 20), "An eerie cackle. May lower the foe's Sp. Def."),
    m("Fox Fang", Dark, PHY, [80, 100, 15], 33, Foe(&[(Defense, -1)], 20), "Bites like the coop's worst enemy. May lower the foe's Defense."),
    // 45
    m("Blazing Plumage", Fire, SPE, [90, 100, 15], 34, burn(10), "Engulfs the foe in burning feathers. May burn."),
    m("Thundercluck", Electric, SPE, [90, 100, 15], 34, paralyze(10), "A booming cluck of lightning. May paralyze."),
    m("Steel Spurs", Steel, PHY, [80, 100, 15], 34, Flinch(30), "Slashes with steel-hard spurs. May make the foe flinch."),
    m("Hailstorm Flap", Ice, SPE, [90, 100, 10], 36, freeze(10), "Flaps up a freezing gale. May freeze the foe."),
    m("Sky Talon", Flying, PHY, [90, 95, 15], 36, Effect::None, "Swoops down talons first. High critical-hit ratio.").crit(),
    // 50
    m("Muck Bomb", Poison, SPE, [90, 100, 10], 36, poison(30), "Hurls a ball of barnyard muck. May poison the foe."),
    m("Locust Swarm", Bug, SPE, [90, 100, 10], 37, Foe(&[(SpDefense, -1)], 10), "Summons a buzzing swarm. May lower the foe's Sp. Def."),
    m("Haystack Hurl", Grass, PHY, [90, 100, 15], 37, Effect::None, "Hurls a whole bale of hay at the foe."),
    m("Moonrise Crow", Fairy, SPE, [95, 100, 15], 38, Foe(&[(SpAttack, -1)], 30), "A crow to the rising moon. May lower the foe's Sp. Atk."),
    m("Lightning Scramble", Normal, PHY, [80, 100, 5], 40, Effect::None, "A blindingly fast scramble. Almost always goes first.").pri(2),
    // 55
    m("Tremor Stomp", Ground, PHY, [100, 100, 10], 40, Effect::None, "Stomps so hard the whole yard shakes."),
    m("Gizzard Stone", Rock, PHY, [100, 80, 5], 42, Effect::None, "Spits a jagged stone. High critical-hit ratio.").crit(),
    m("Dive Bomb", Flying, PHY, [120, 100, 5], 46, Recoil, "A reckless dive from the rafters. The user takes a third of the damage."),
    m("Henhouse Brawl", Fighting, PHY, [120, 100, 5], 46, User(&[(Defense, -1), (SpDefense, -1)]), "An all-out brawl that lowers the user's Defense and Sp. Def."),
    m("Dawn Chorus", Normal, SPE, [120, 90, 5], 50, Effect::None, "A deafening sunrise crow."),
    // 60
    m("Rotisserie Blast", Fire, SPE, [110, 85, 5], 52, burn(10), "A roaring blast of oven heat. May burn the foe."),
    m("Jurassic Fury", Dragon, PHY, [130, 90, 5], 60, Effect::None, "Unleashes the fury of its dinosaur ancestors."),
    m("Henpeck Barrage", Flying, PHY, [25, 90, 10], 24, MultiHit, "A furious flurry of henpecks that hits 2 to 5 times."),
    m("Preen", Normal, STA, [0, 0, 10], 26, Cure, "Preens its feathers spotless, curing its own status condition."),
    m("Seniority Peck", Fighting, PHY, [0, 100, 15], 27, LevelDamage, "Pecks with the full weight of the pecking order. Deals damage equal to the user's level."),
    m("Midnight Crow", Ghost, SPE, [0, 100, 15], 29, LevelDamage, "A haunting crow at the witching hour. Deals damage equal to the user's level."),
    // 66
    m("Fence Phase", Ghost, PHY, [70, 100, 15], 31, PierceProtect, "Phases straight through the coop fence. Hits even a protected foe."),
    m("Cornered Critter", Bug, PHY, [50, 100, 15], 33, Comeback, "A cornered bug bites back hardest. Stronger the lower the user's HP."),
    m("Fowl Play", Dark, PHY, [70, 100, 15], 35, SureCrit, "A dirty barnyard trick that always lands a critical hit."),
    m("Egg Bomb", Normal, SPE, [100, 75, 10], 37, Effect::None, "Lobs a hard-boiled egg that bursts on impact."),
    m("Grit Avalanche", Rock, PHY, [25, 90, 10], 38, MultiHit, "Spits a torrent of gizzard gravel 2 to 5 times."),
    // 71
    m("Dew Bath", Water, STA, [0, 0, 10], 39, Cure, "Splashes about in the morning dew, curing its own status condition."),
    m("Mystery Egg", Normal, SPE, [90, 100, 10], 40, RandomElement, "Cracks open an egg of unknown type. Its element is a surprise every time."),
    m("Coop Breaker", Fighting, PHY, [80, 100, 10], 41, PierceProtect, "Smashes through any barricade. Hits even a protected foe."),
    m("Gizzard Acid", Poison, PHY, [85, 100, 10], 41, Foe(&[(Defense, -1)], 30), "Spits sour gizzard acid. May lower the foe's Defense."),
    m("Last Cluck Stand", Fighting, PHY, [50, 100, 10], 42, Comeback, "Fights hardest when cornered: up to triple power at low HP."),
    // 76
    m("Scrambled Brain", Psychic, SPE, [90, 100, 10], 43, Foe(&[(Accuracy, -1)], 30), "Scrambles the foe's thoughts like breakfast eggs. May lower its accuracy."),
    m("Icicle Spurs", Ice, PHY, [25, 100, 15], 44, MultiHit, "Rakes the foe with frozen spurs 2 to 5 times."),
    m("Nest Robbery", Dark, STA, [0, 100, 10], 45, StealBoosts, "Raids the foe's nest and steals all of its stat boosts."),
    m("Omelette Slam", Normal, PHY, [100, 95, 10], 45, Flinch(20), "Body-slams the foe flat as an omelette. May make it flinch."),
    m("Tin Can Clang", Steel, SPE, [95, 100, 10], 46, Foe(&[(SpDefense, -1)], 20), "Clangs the feed tins together. May lower the foe's Sp. Def."),
    // 81
    m("Scarecrow Smash", Grass, PHY, [100, 95, 10], 48, Flinch(20), "Topples the scarecrow onto the foe. May make it flinch."),
    m("Wishbone Snap", Fairy, PHY, [75, 100, 10], 50, SureCrit, "Snaps a lucky wishbone. Always a critical hit."),
    m("Weathervane Pose", Steel, STA, [0, 0, 10], 50, User(&[(Defense, 2), (SpDefense, 1)]), "Holds still as a rooster weathervane. Sharply raises Defense and raises Sp. Def."),
    m("Wet Hen Fury", Water, PHY, [90, 100, 10], 52, User(&[(Attack, 1)]), "Nothing is angrier than a soaked hen. Raises the user's Attack."),
    m("Shell Shock", Electric, SPE, [100, 100, 10], 54, paralyze(20), "A shocking crack of eggshell lightning. May paralyze the foe."),
    // 86
    m("Corn Cannon", Grass, SPE, [130, 100, 5], 55, Charge, "Loads its crop with corn on the first turn, then fires it on the second."),
    m("Fossil Breath", Dragon, SPE, [100, 100, 10], 56, Foe(&[(SpAttack, -1)], 20), "Exhales the dust of ages. May lower the foe's Sp. Atk."),
    m("Fox Raid", Dark, PHY, [90, 100, 10], 58, StealBoosts, "A sly henhouse raid that steals the foe's stat boosts before striking."),
    m("Worm Tunnel", Ground, PHY, [130, 100, 5], 60, Charge, "Tunnels underground after worms on the first turn, then bursts up beneath the foe."),
    m("Freezer Burn", Ice, SPE, [110, 90, 5], 62, freeze(20), "A blast from the back of the farmhouse freezer. May freeze the foe."),
    // 91
    m("Rooster Roar", Normal, SPE, [140, 100, 5], 64, HpPower, "A full-throated rooster roar. Weaker the more hurt the user is."),
    m("Toxic Compost", Poison, SPE, [120, 90, 5], 66, poison(40), "Dumps a steaming compost heap on the foe. May poison it."),
    m("Boulder Brood", Rock, PHY, [130, 90, 5], 68, User(&[(Speed, -1)]), "Sits on the foe like a boulder-sized egg. Lowers the user's Speed."),
    m("Featherstorm", Flying, SPE, [140, 100, 5], 70, Charge, "Whips up a storm of loose feathers on the first turn, unleashes it on the second."),
    m("Molten Yolk", Fire, SPE, [140, 100, 5], 72, HpPower, "Erupts in a torrent of molten yolk. Weaker the more hurt the user is."),
    // 96
    m("Pond Deluge", Water, SPE, [130, 90, 5], 74, Effect::None, "Dumps the entire duck pond onto the foe."),
    m("Chopping Block", Steel, PHY, [0, 30, 5], 75, Ohko, "The dreaded farmhouse axe. Knocks the foe out in one hit if it lands."),
    m("Grasshopper Stampede", Bug, PHY, [120, 100, 5], 76, Recoil, "Charges with a plague of grasshoppers. The user takes a third of the damage."),
    m("Thunder Roost", Electric, SPE, [140, 100, 5], 78, Charge, "Charges up on the metal weathervane, then calls down the lightning."),
    m("Final Clutch", Normal, PHY, [140, 100, 5], 80, Sacrifice, "Gives everything in one last glorious blow. The user faints."),
    // 101
    m("Third Eye Crow", Psychic, SPE, [130, 90, 5], 82, Foe(&[(SpDefense, -1)], 30), "A prophetic crow from the third eye. May lower the foe's Sp. Def."),
    m("Haunted Henhouse", Ghost, SPE, [120, 100, 5], 84, Foe(&[(SpDefense, -1)], 20), "Unleashes every spirit of the old henhouse. May lower the foe's Sp. Def."),
    m("Coop Quake", Ground, PHY, [0, 30, 5], 86, Ohko, "Brings the whole coop down on the foe. A one-hit KO if it lands."),
    m("Pterodactyl Plunge", Dragon, PHY, [140, 90, 5], 88, Charge, "Soars sky-high on the first turn, then plunges like its ancestors on the second."),
    m("Nugget Nova", Fire, SPE, [130, 90, 5], 90, burn(30), "Explodes in a golden blast of crispy batter. May burn the foe."),
    // 106
    m("Golden Egg Blessing", Fairy, SPE, [120, 100, 5], 93, Drain, "Lays a shimmering golden egg of light. Heals half the damage dealt."),
    m("Hive Mind Swarm", Bug, SPE, [130, 90, 5], 95, Foe(&[(SpDefense, -1)], 30), "Every insect in the yard swarms as one. May lower the foe's Sp. Def."),
    m("Mother Hen's Wrath", Fighting, PHY, [140, 90, 5], 97, Flinch(30), "Nothing stands before a hen defending her chicks. May make the foe flinch."),
    m("Cock-a-Doodle-Doom", Normal, SPE, [140, 100, 5], 100, PierceProtect, "The ultimate crow, heard through any defence. Hits even a protected foe."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::coop::MAX_MOVES;

    #[test]
    fn required_moves() {
        let peck = move_info(0);
        assert_eq!(
            (peck.name, peck.element, peck.category),
            ("Peck", Flying, PHY)
        );
        assert_eq!(
            (peck.power, peck.accuracy, peck.pp, peck.min_level),
            (35, 100, 35, 1)
        );
        let growl = move_info(1);
        assert_eq!(
            (growl.name, growl.element, growl.category),
            ("Growl", Normal, STA)
        );
        assert_eq!((growl.accuracy, growl.pp, growl.min_level), (100, 40, 1));
        assert_eq!(growl.effect, Foe(&[(Attack, -1)], 100));
        let s = move_info(STRUGGLE);
        assert_eq!((s.power, s.accuracy, s.category), (50, 0, PHY));
        assert_eq!(move_info(254), s);
    }

    #[test]
    fn catalog_is_sane() {
        assert!(MOVES.len() < usize::from(STRUGGLE) && MOVES.len() > 2 * MAX_MOVES);
        for (id, mv) in MOVES.iter().enumerate() {
            let what = format!("{id} {}", mv.name);
            assert!(
                mv.pp > 0 && mv.accuracy <= 100 && mv.min_level >= 1,
                "{what}"
            );
            assert!(!mv.description.is_empty(), "{what}");
            assert_eq!(
                mv.category == STA || mv.fixed_damage(),
                mv.power == 0,
                "{what}"
            );
            assert!(mv.power <= 140, "{what}");
            if mv.category != STA && mv.min_level <= 2 {
                assert!(mv.power <= 40, "{what}");
            }
            if !mv.targets_foe() {
                assert_eq!(mv.accuracy, 0, "{what}");
            }
            assert!(
                MOVES[..id].iter().all(|o| o.name != mv.name),
                "duplicate {what}"
            );
        }
    }

    #[test]
    fn late_game_moves() {
        assert_eq!(move_info(62).name, "Henpeck Barrage", "append-only ids");
        assert!(MOVES.len() >= 62 + 35);
        assert_eq!(MOVES.iter().map(|m| m.min_level).max(), Some(100));
        for e in crate::types::ELEMENTS {
            assert!(
                MOVES
                    .iter()
                    .any(|m| m.element == e && m.category != STA && m.min_level >= 50),
                "{e:?} has no late attack"
            );
        }
        for effect in [
            Charge,
            Sacrifice,
            LevelDamage,
            Ohko,
            RandomElement,
            StealBoosts,
            Cure,
            HpPower,
            Comeback,
            SureCrit,
            PierceProtect,
        ] {
            assert!(MOVES.iter().any(|m| m.effect == effect), "{effect:?}");
        }
        for mv in MOVES.iter().filter(|m| m.effect == Ohko) {
            assert!(mv.accuracy <= 30 && mv.min_level >= 70, "{}", mv.name);
        }
    }

    #[test]
    fn every_chicken_type_has_a_mid_and_a_strong_attack() {
        for e in crate::types::ELEMENTS {
            let attacks = || MOVES.iter().filter(|m| m.element == e && m.category != STA);
            assert!(
                attacks().any(|m| m.min_level <= 12 && m.power >= 50),
                "{e:?} mid"
            );
            assert!(attacks().any(|m| m.power >= 80), "{e:?} strong");
        }
    }
}
