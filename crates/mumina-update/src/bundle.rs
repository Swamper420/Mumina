//! The two auto-updated release bundles and what each one must contain.

use std::path::PathBuf;

/// A Linux release bundle that `mumina-update` can keep current.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum Bundle {
    /// `mumina-server-linux-<arch>.tar.gz`
    Server,
    /// `mumina-bot-linux-<arch>.tar.gz` (party bot, music bot, bridge)
    Bot,
}

impl Bundle {
    pub const ALL: [Bundle; 2] = [Bundle::Server, Bundle::Bot];

    /// Name of the single top-level directory inside the tarball.
    #[must_use]
    pub fn top_dir(self) -> &'static str {
        match self {
            Bundle::Server => "mumina-server",
            Bundle::Bot => "mumina-bot",
        }
    }

    /// Short name used in logs and the state file.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Bundle::Server => "server",
            Bundle::Bot => "bot",
        }
    }

    /// Release asset file name for `arch` (`x86_64` or `aarch64`).
    #[must_use]
    pub fn asset_name(self, arch: &str) -> String {
        format!("{}-linux-{arch}.tar.gz", self.top_dir())
    }

    /// Executables a bundle must contain before it is activated.
    #[must_use]
    pub fn required_binaries(self) -> &'static [&'static str] {
        match self {
            Bundle::Server => &["mumina-server", "mumina-update"],
            Bundle::Bot => &[
                "mumina-bot",
                "mumina-music-bot",
                "mumina-bot-bridge",
                "mumina-update",
            ],
        }
    }

    /// Where the documented install puts the bundle (a symlink once auto-updated).
    #[must_use]
    pub fn default_install_dir(self) -> PathBuf {
        PathBuf::from("/opt").join(self.top_dir())
    }

    /// systemd units restarted after an update (only those already running).
    #[must_use]
    pub fn default_units(self) -> Vec<String> {
        match self {
            Bundle::Server => vec!["mumina-server.service".into()],
            Bundle::Bot => vec![
                "mumina-bot.service".into(),
                "mumina-music-bot.service".into(),
            ],
        }
    }
}

/// The release architecture name for this machine, if bundles are published for it.
#[must_use]
pub fn host_arch() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Some("x86_64"),
        "aarch64" => Some("aarch64"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_names_match_the_release_workflow() {
        assert_eq!(
            Bundle::Server.asset_name("x86_64"),
            "mumina-server-linux-x86_64.tar.gz"
        );
        assert_eq!(
            Bundle::Bot.asset_name("aarch64"),
            "mumina-bot-linux-aarch64.tar.gz"
        );
        assert_eq!(
            Bundle::Server.default_install_dir(),
            PathBuf::from("/opt/mumina-server")
        );
    }
}
