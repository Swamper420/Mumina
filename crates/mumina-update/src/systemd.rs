//! Restarting a bundle's services and checking they stay up.

use std::process::Command;

use crate::{Result, UpdateError};

/// Whether `unit` is currently active.
#[must_use]
pub fn is_active(unit: &str) -> bool {
    Command::new("systemctl")
        .args(["is-active", "--quiet", unit])
        .status()
        .is_ok_and(|s| s.success())
}

/// How often systemd has automatically restarted `unit` since it was last started by hand.
#[must_use]
pub fn restart_count(unit: &str) -> Option<u32> {
    let out = Command::new("systemctl")
        .args(["show", "--property=NRestarts", "--value", unit])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Restart the units that are running; stopped units stay stopped.
pub fn try_restart(units: &[String]) -> Result<()> {
    if units.is_empty() {
        return Ok(());
    }
    let status = Command::new("systemctl")
        .arg("try-restart")
        .args(units)
        .status()
        .map_err(|e| UpdateError::Systemd(format!("cannot run systemctl: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(UpdateError::Systemd(format!(
            "try-restart {} exited with {status}",
            units.join(" ")
        )))
    }
}

/// Reset failed state (best effort) and restart `units` so crashed units can recover on rollback.
pub fn reset_failed_and_restart(units: &[String]) -> Result<()> {
    if units.is_empty() {
        return Ok(());
    }
    let _ = Command::new("systemctl")
        .arg("reset-failed")
        .args(units)
        .status();
    let status = Command::new("systemctl")
        .arg("restart")
        .args(units)
        .status()
        .map_err(|e| UpdateError::Systemd(format!("cannot run systemctl: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(UpdateError::Systemd(format!(
            "restart {} exited with {status}",
            units.join(" ")
        )))
    }
}

/// Units from `units` that are not running, or that systemd had to restart since our restart.
#[must_use]
pub fn unhealthy(units: &[String]) -> Vec<String> {
    units
        .iter()
        .filter(|u| !is_active(u) || restart_count(u).unwrap_or(0) > 0)
        .cloned()
        .collect()
}
