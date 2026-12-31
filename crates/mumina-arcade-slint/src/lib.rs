//! Slint screens for arcade games.
//!
//! Optional: a game can draw itself however it likes. This crate is for games with many menus,
//! lists and text fields. [`Stage`] runs Slint inside the sandbox, and [`library_paths`] offers
//! Mumina's theme and widgets:
//!
//! ```ignore
//! // build.rs, with `mumina-arcade-slint = { ..., default-features = false }` as a build dependency
//! let config = slint_build::CompilerConfiguration::new()
//!     .with_library_paths(mumina_arcade_slint::library_paths())
//!     .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
//! slint_build::compile_with_config("ui/game.slint", config).unwrap();
//!
//! // ui/game.slint
//! // import { Theme } from "@mumina/theme.slint";
//! // import { AeroButton } from "@mumina/widgets.slint";
//! ```
//!
//! A game that draws with the graphics card puts its menus on top with `Overlay` (feature `gpu`).

#[cfg(feature = "stage")]
mod keys;
#[cfg(feature = "gpu")]
mod overlay;
#[cfg(feature = "stage")]
mod platform;
#[cfg(feature = "stage")]
mod stage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[cfg(feature = "gpu")]
pub use overlay::Overlay;
#[cfg(feature = "stage")]
pub use stage::Stage;

/// What Mumina's widgets ask for with `UiSound.play(id)`, for
/// `mumina_arcade_sdk::sound::Clip::from_pcm`.
#[cfg(feature = "stage")]
#[must_use]
pub fn widget_sound(id: i32) -> &'static [u8] {
    match id {
        1 => include_bytes!("../sounds/ui_click.pcm"),
        2 => include_bytes!("../sounds/ui_primary.pcm"),
        3 => include_bytes!("../sounds/ui_danger.pcm"),
        4 => include_bytes!("../sounds/ui_toggle_on.pcm"),
        5 => include_bytes!("../sounds/ui_toggle_off.pcm"),
        6 => include_bytes!("../sounds/ui_select.pcm"),
        7 => include_bytes!("../sounds/ui_back.pcm"),
        _ => &[],
    }
}

/// For `slint_build`: makes `@mumina/...` Mumina's own widgets.
#[must_use]
pub fn library_paths() -> HashMap<String, PathBuf> {
    let widgets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/ui");
    HashMap::from([("mumina".to_owned(), widgets)])
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_widgets_are_where_they_should_be() {
        let paths = super::library_paths();
        assert!(paths["mumina"].join("theme.slint").is_file());
        assert!(paths["mumina"].join("widgets.slint").is_file());
    }
}
