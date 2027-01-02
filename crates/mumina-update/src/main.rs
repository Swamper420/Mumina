//! `mumina-update`: install new signed Mumina server and bot releases.
//!
//! Run as root by `mumina-update.timer` (every 15 minutes) and on demand by a bot that finds
//! its server speaking a newer protocol. See `docs/DEPLOYMENT.md` §4.1.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::Parser;
use mumina_update::control::{self, Action, Request, Status};
use mumina_update::release::{DEFAULT_REPO, Http};
use mumina_update::signature::MAX_SIGNATURE_BYTES;
use mumina_update::state::default_state_dir;
use mumina_update::{
    Bundle, Layout, ReleaseSource, UpdateError, UpdateState, Verifier, host_arch, systemd,
};
use semver::Version;
use tracing::{error, info, warn};

/// Back-to-back runs within this many seconds skip the network check (bot-triggered runs can
/// repeat every few seconds while a bot waits for a matching release).
const MIN_CHECK_INTERVAL_SECS: u64 = 60;

#[derive(Debug, Parser)]
#[command(
    name = "mumina-update",
    version,
    about = "Install new signed Mumina server and bot releases"
)]
struct Cli {
    /// Bundle to update; repeatable. Default: every bundle installed under its directory. Naming
    /// a bundle that is not installed yet installs it.
    #[arg(long = "bundle", value_enum)]
    bundles: Vec<Bundle>,
    /// Server install path (a symlink into `<path>-releases/` after the first update).
    #[arg(long, default_value = "/opt/mumina-server")]
    server_dir: PathBuf,
    /// Bot install path (a symlink into `<path>-releases/` after the first update).
    #[arg(long, default_value = "/opt/mumina-bot")]
    bot_dir: PathBuf,
    /// Services restarted after a server update, comma-separated (only running ones restart).
    #[arg(long, value_delimiter = ',')]
    server_units: Option<Vec<String>>,
    /// Services restarted after a bot update, comma-separated (only running ones restart).
    #[arg(long, value_delimiter = ',')]
    bot_units: Option<Vec<String>>,
    /// GitHub repository that publishes the releases.
    #[arg(long, default_value = DEFAULT_REPO)]
    repo: String,
    /// GitHub-style releases URL to use instead of `https://github.com/<repo>/releases`.
    #[arg(long)]
    release_url: Option<String>,
    /// Only report whether updates are available.
    #[arg(long)]
    check: bool,
    /// Check even if the last check was under a minute ago, and retry rolled-back releases.
    #[arg(long)]
    force: bool,
    /// Where to keep the update state (default: `$STATE_DIRECTORY` or /var/lib/mumina-update).
    #[arg(long)]
    state_dir: Option<PathBuf>,
    /// File in which the server says when its updates may be installed. While that server runs,
    /// they wait until it asks for them.
    #[arg(long, default_value = "/var/lib/mumina/update/request")]
    control_file: PathBuf,
    /// Seconds restarted services must stay up before an update counts as good.
    #[arg(long, default_value_t = 10)]
    health_wait_secs: u64,
    /// Log filter (`RUST_LOG` syntax).
    #[arg(long, default_value = "info")]
    log: String,
}

struct Target {
    bundle: Bundle,
    layout: Layout,
    units: Vec<String>,
}

struct Context<'a> {
    cli: &'a Cli,
    rt: tokio::runtime::Runtime,
    http: Http,
    source: ReleaseSource,
    verifier: Verifier,
    latest: Version,
    arch: &'static str,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_new(&cli.log)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_ansi(std::io::stderr().is_terminal())
        .with_writer(std::io::stderr)
        .init();

    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn targets(cli: &Cli) -> Vec<Target> {
    let explicit = !cli.bundles.is_empty();
    let mut bundles = if explicit {
        cli.bundles.clone()
    } else {
        Bundle::ALL.to_vec()
    };
    bundles.sort();
    bundles.dedup();
    bundles
        .into_iter()
        .map(|bundle| {
            let (dir, units) = match bundle {
                Bundle::Server => (&cli.server_dir, &cli.server_units),
                Bundle::Bot => (&cli.bot_dir, &cli.bot_units),
            };
            Target {
                bundle,
                layout: Layout::new(dir.clone()),
                units: units.clone().unwrap_or_else(|| bundle.default_units()),
            }
        })
        .filter(|t| explicit || t.layout.is_installed())
        .collect()
}

fn run(cli: &Cli) -> Result<(), UpdateError> {
    let arch = host_arch()
        .ok_or_else(|| UpdateError::UnsupportedArch(std::env::consts::ARCH.to_owned()))?;
    let targets = targets(cli);
    if targets.is_empty() {
        info!(
            server_dir = %cli.server_dir.display(),
            bot_dir = %cli.bot_dir.display(),
            "no Mumina server or bot bundle is installed; nothing to update"
        );
        return Ok(());
    }

    let state_dir = cli.state_dir.clone().unwrap_or_else(default_state_dir);
    let mut state = UpdateState::load(&state_dir);
    let request = server_request(cli, &targets);
    let asked_install = request.is_some_and(|r| {
        r.action == Action::Install && r.id != u64::MAX && r.id > state.handled_request
    });
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let since = now.saturating_sub(state.last_check_unix);
    if !cli.force && !cli.check && !asked_install && since < MIN_CHECK_INTERVAL_SECS {
        info!("last checked {since} s ago; skipping (use --force to check now)");
        return Ok(());
    }

    let mut latest = None;
    let result = update_all(cli, &targets, arch, &mut state, request, now, &mut latest);
    if cli.check {
        return result;
    }
    if result.is_ok()
        && let Some(request) = request
        && request.id != u64::MAX
        && request.id > state.handled_request
    {
        state.handled_request = request.id;
    }
    save_state(&state, &state_dir);
    let installed = |bundle| {
        let target = targets.iter().find(|t| t.bundle == bundle)?;
        Some(target.layout.installed_version()?.to_string())
    };
    let bad = latest.iter().filter(|v| {
        let is_bad = |t: &Target| state.is_bad(t.bundle, v);
        targets.iter().any(is_bad)
    });
    let status = Status {
        checked_ms: now * 1000,
        bad: bad.map(ToString::to_string).collect(),
        latest: latest.as_ref().map(ToString::to_string),
        server: installed(Bundle::Server),
        bot: installed(Bundle::Bot),
        handled: state.handled_request,
        managed: request.is_some(),
        error: result.as_ref().err().map(ToString::to_string),
    };
    if let Err(err) = status.save(&state_dir) {
        warn!("could not write the report for the server: {err}");
    }
    result
}

/// What the server asks for, if one is running here that wants to decide.
fn server_request(cli: &Cli, targets: &[Target]) -> Option<Request> {
    let request = Request::read(&cli.control_file)?;
    let server = targets.iter().find(|t| t.bundle == Bundle::Server);
    let units = match server {
        Some(target) => target.units.clone(),
        // Only the bots come from a release here.
        None => cli
            .server_units
            .clone()
            .unwrap_or_else(|| Bundle::Server.default_units()),
    };
    if units.iter().any(|unit| systemd::is_active(unit)) {
        Some(request)
    } else {
        info!("the server is not running, so it is updated without asking");
        None
    }
}

/// Check for a release, set `latest` to it, and install it where that is allowed.
fn update_all(
    cli: &Cli,
    targets: &[Target],
    arch: &'static str,
    state: &mut UpdateState,
    request: Option<Request>,
    now: u64,
    latest: &mut Option<Version>,
) -> Result<(), UpdateError> {
    let source = cli.release_url.as_deref().map_or_else(
        || ReleaseSource::github(&cli.repo),
        ReleaseSource::from_base_url,
    );
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| UpdateError::Http(format!("cannot start the async runtime: {e}")))?;
    let http = Http::new()?;
    let newest = rt.block_on(http.latest_version(&source))?;
    info!(latest = %newest, "latest release");
    *latest = Some(newest.clone());
    if !cli.check {
        state.last_check_unix = now;
    }

    let ctx = Context {
        cli,
        rt,
        http,
        source,
        verifier: Verifier::release()?,
        latest: newest,
        arch,
    };
    let handled = state.handled_request;
    let mut failed = Vec::new();
    for target in targets {
        // The server goes first, so this is its version after its own update.
        let server = targets
            .iter()
            .find(|t| t.bundle == Bundle::Server)
            .and_then(|t| t.layout.installed_version());
        let wait = !cli.check
            && !cli.force
            && !control::may_install(
                target.bundle,
                request,
                handled,
                server.as_ref(),
                &ctx.latest,
            );
        if wait {
            info!(
                bundle = target.bundle.label(),
                "the server decides when updates are installed"
            );
            continue;
        }
        if let Err(err) = update_bundle(&ctx, state, target) {
            error!(bundle = target.bundle.label(), "{err}");
            failed.push(target.bundle.label());
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(UpdateError::Failed(failed.join(", ")))
    }
}

fn update_bundle(
    ctx: &Context<'_>,
    state: &mut UpdateState,
    target: &Target,
) -> Result<(), UpdateError> {
    let Target {
        bundle,
        layout,
        units,
    } = target;
    let label = bundle.label();
    let latest = &ctx.latest;
    let installed = layout.installed_version();
    if let Some(current) = &installed
        && current >= latest
    {
        info!(bundle = label, version = %current, "up to date");
        return Ok(());
    }
    let installed_text = installed
        .as_ref()
        .map_or_else(|| "unknown version".to_owned(), ToString::to_string);
    if ctx.cli.check {
        println!("{label}: {installed_text} -> {latest} available");
        return Ok(());
    }
    if !ctx.cli.force && state.is_bad(*bundle, latest) {
        warn!(
            bundle = label,
            "{latest} failed to start before and was rolled back; skipping it (use --force to retry)"
        );
        return Ok(());
    }

    info!(bundle = label, from = %installed_text, to = %latest, "downloading update");
    let asset = bundle.asset_name(ctx.arch);
    let work = layout.scratch_dir("download")?;
    let staged = download_and_stage(ctx, layout, *bundle, &asset, &work);
    let _ = std::fs::remove_dir_all(&work);
    let release = staged?;

    let running: Vec<String> = units
        .iter()
        .filter(|u| systemd::is_active(u))
        .cloned()
        .collect();
    let previous = layout.activate(&release)?;
    info!(bundle = label, release = %release.display(), "activated; restarting {running:?}");

    let unhealthy = restart_and_check(&running, Duration::from_secs(ctx.cli.health_wait_secs));
    if !unhealthy.is_empty() {
        state.mark_bad(*bundle, latest);
        let Some(prev) = previous else {
            return Err(UpdateError::Systemd(format!(
                "{unhealthy:?} did not stay up on {latest}, and there is no earlier release to go back to"
            )));
        };
        error!(
            bundle = label,
            "{unhealthy:?} did not stay up on {latest}; rolling back"
        );
        layout.activate(&prev)?;
        systemd::reset_failed_and_restart(&running)?;
        return Err(UpdateError::Systemd(format!(
            "rolled back to {} because {unhealthy:?} failed on {latest}",
            prev.display()
        )));
    }

    let mut keep: Vec<&Path> = vec![&release];
    if let Some(prev) = previous.as_deref() {
        keep.push(prev);
    }
    if let Err(err) = layout.prune(&keep) {
        warn!(bundle = label, "could not remove old releases: {err}");
    }
    info!(bundle = label, version = %latest, "updated");
    Ok(())
}

fn download_and_stage(
    ctx: &Context<'_>,
    layout: &Layout,
    bundle: Bundle,
    asset: &str,
    work: &Path,
) -> Result<PathBuf, UpdateError> {
    let tarball = work.join(asset);
    let bytes = ctx.rt.block_on(
        ctx.http
            .download(&ctx.source.asset_url(&ctx.latest, asset), &tarball),
    )?;
    let sig_url = ctx.source.asset_url(&ctx.latest, &format!("{asset}.sig"));
    let signature = ctx
        .rt
        .block_on(ctx.http.get_text(&sig_url, MAX_SIGNATURE_BYTES))?;
    ctx.verifier.verify_file(&tarball, &signature, asset)?;
    info!(bundle = bundle.label(), bytes, "signature verified");
    layout.stage(bundle, &tarball, &ctx.latest)
}

/// Restart `running`, wait, and return the units that did not stay up.
fn restart_and_check(running: &[String], wait: Duration) -> Vec<String> {
    if running.is_empty() {
        return Vec::new();
    }
    if let Err(err) = systemd::try_restart(running) {
        warn!("{err}");
        return running.to_vec();
    }
    std::thread::sleep(wait);
    systemd::unhealthy(running)
}

fn save_state(state: &UpdateState, dir: &Path) {
    if let Err(err) = state.save(dir) {
        warn!("could not save update state: {err}");
    }
}
