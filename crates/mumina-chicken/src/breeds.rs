//! Body styles (breeds) and egg shell styles. Append-only: the index is the wire value
//! (`Chicken::breed`, `Chicken::egg_style`), so never reorder or remove entries.

/// A body style: name and a one-line description for the style editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breed {
    pub name: &'static str,
    pub description: &'static str,
}

/// An egg shell style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EggStyle {
    pub name: &'static str,
    pub description: &'static str,
}

const fn breed(name: &'static str, description: &'static str) -> Breed {
    Breed { name, description }
}

const fn egg(name: &'static str, description: &'static str) -> EggStyle {
    EggStyle { name, description }
}

pub static BREEDS: &[Breed] = &[
    breed("Classic Hen", "The everyday barnyard hen."),
    breed("Silkie", "A round puffball of fur-like fluff."),
    breed("Rooster", "Tall comb, proud chest, sweeping tail."),
    breed("Bantam", "Small, round and feisty."),
    breed("Frizzle", "Feathers curl outwards in every direction."),
    breed("Naked Neck", "A bare, pink neck. Don't stare."),
    breed("Polish", "A huge pom-pom crest flops over the eyes."),
    breed("Cochin", "Fluffy feathered feet like slippers."),
    breed("Phoenix", "Tail streamers that sweep the ground."),
    breed(
        "Araucana",
        "No tail at all, and feather tufts on the cheeks.",
    ),
    breed("Sebright", "Every feather neatly edged in dark lace."),
    breed(
        "Ayam Cemani",
        "Dark comb, dark face, dark legs. Mysterious.",
    ),
];

pub static EGG_STYLES: &[EggStyle] = &[
    egg("Speckled Cream", "The classic speckled shell."),
    egg("Chocolate", "A deep brown shell."),
    egg("Olive", "A muted green shell."),
    egg("Sky Blue", "A pale blue shell."),
    egg("Easter Stripes", "Painted with bright bands."),
    egg("Polka Dot", "Big round spots."),
    egg("Golden", "Shiny like a goose's prize."),
    egg("Dino Scales", "Scaly, like an ancient ancestor."),
    egg("Zigzag", "A jagged painted zigzag belt."),
    egg("Galaxy", "Deep purple with tiny stars."),
    egg("Marble", "Swirled like polished stone."),
    egg("Rotten", "Green, smelly and proud of it."),
    egg("Rainbow", "Every colour, top to bottom."),
    egg("Checkerboard", "Checks in your feather colour."),
    egg("Lava", "Dark rock with glowing cracks."),
    egg("Frosty", "Icy blue with snowflakes."),
];

/// The breed for a wire value, falling back to the classic hen for unknown values.
#[must_use]
pub fn breed_info(id: u8) -> &'static Breed {
    BREEDS.get(usize::from(id)).unwrap_or(&BREEDS[0])
}

/// The egg style for a wire value, falling back to speckled cream for unknown values.
#[must_use]
pub fn egg_style_info(id: u8) -> &'static EggStyle {
    EGG_STYLES.get(usize::from(id)).unwrap_or(&EGG_STYLES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_fit_a_byte_and_have_unique_names() {
        assert!(BREEDS.len() <= 256 && EGG_STYLES.len() <= 256);
        for (i, b) in BREEDS.iter().enumerate() {
            assert!(BREEDS[i + 1..].iter().all(|o| o.name != b.name));
        }
        for (i, e) in EGG_STYLES.iter().enumerate() {
            assert!(EGG_STYLES[i + 1..].iter().all(|o| o.name != e.name));
        }
        assert_eq!(breed_info(255).name, BREEDS[0].name);
        assert_eq!(egg_style_info(255).name, EGG_STYLES[0].name);
    }
}
