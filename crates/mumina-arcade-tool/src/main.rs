//! `mumina-arcade`: for people who make arcade games.
//!
//! ```text
//! mumina-arcade pack game.toml --server server.wasm --client client.wasm -o pong.mgame
//! mumina-arcade info pong.mgame
//! mumina-arcade try pong.mgame --players 2 --picture pong.png
//! ```

mod trial;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mumina_arcade::Manifest;
use mumina_arcade::package::Package;

#[derive(Parser)]
#[command(version, about = "Pack and try arcade games for Mumina")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Make a .mgame file, ready for a server's arcade folder
    Pack {
        /// The game's description
        manifest: PathBuf,
        /// The half that runs on the server
        #[arg(long)]
        server: PathBuf,
        /// The half that runs in the players' apps
        #[arg(long)]
        client: PathBuf,
        /// A square PNG [default: icon.png beside the description, if there is one]
        #[arg(long)]
        icon: Option<PathBuf>,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Show what is in a .mgame file
    Info { game: PathBuf },
    /// Run both halves of a game for a while without a server or a window
    Try(trial::Options),
}

fn read(path: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn open(path: &Path) -> Result<Package, Box<dyn Error>> {
    Package::from_file(&read(path)?).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn run(command: Command) -> Result<(), Box<dyn Error>> {
    match command {
        Command::Pack {
            manifest: path,
            server,
            client,
            icon,
            output,
        } => {
            let text = String::from_utf8(read(&path)?)?;
            let manifest: Manifest =
                toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            let beside = path.with_file_name("icon.png");
            let icon = match icon.or_else(|| beside.exists().then_some(beside)) {
                Some(icon) => read(&icon)?,
                None => Vec::new(),
            };
            let package = Package {
                manifest,
                icon,
                server: read(&server)?,
                client: read(&client)?,
            };
            let file = package.to_file()?;
            std::fs::write(&output, &file)
                .map_err(|e| format!("{}: {e}", output.display()))?;
            println!(
                "{} {} is in {} ({} KiB, players download {} KiB)",
                package.manifest.name,
                package.manifest.version,
                output.display(),
                file.len().div_ceil(1024),
                package.client_file()?.len().div_ceil(1024),
            );
        }
        Command::Info { game } => {
            print!("{}", toml::to_string_pretty(&open(&game)?.manifest)?);
        }
        Command::Try(options) => trial::run(&open(&options.game)?, &options)?,
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Args::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
