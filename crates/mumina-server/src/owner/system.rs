//! What the machine says about itself. Everything is 0 where it cannot be read.

use std::path::Path;

/// Total and available memory in bytes.
pub(crate) fn memory() -> (u64, u64) {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };
    (field("MemTotal:"), field("MemAvailable:"))
}

/// Memory only this process uses, without mapped files.
pub(crate) fn own_memory() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("RssAnon:"))
        .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
        .unwrap_or(0)
        * 1024
}

/// Processor time this process has used, in milliseconds.
#[cfg(target_os = "linux")]
pub(crate) fn cpu_time_ms() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // The name in brackets may hold spaces. The 12th and 13th field after it are user and system
    // time.
    let ticks: u64 = stat
        .rsplit_once(')')
        .map(|(_, rest)| {
            rest.split_whitespace()
                .skip(11)
                .take(2)
                .filter_map(|n| n.parse::<u64>().ok())
                .sum()
        })
        .unwrap_or(0);
    ticks * 1000 / rustix::param::clock_ticks_per_second().max(1)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn cpu_time_ms() -> u64 {
    0
}

pub(crate) fn cores() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(1))
}

/// Free (for this user) and total bytes of the filesystem `path` is on.
#[cfg(target_os = "linux")]
pub(crate) fn disk(path: &Path) -> (u64, u64) {
    rustix::fs::statvfs(path).map_or((0, 0), |s| {
        (
            s.f_bavail.saturating_mul(s.f_frsize),
            s.f_blocks.saturating_mul(s.f_frsize),
        )
    })
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn disk(_path: &Path) -> (u64, u64) {
    (0, 0)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn linux_answers_every_question() {
        let (total, available) = memory();
        assert!(total > 0 && available > 0 && available <= total);
        assert!(own_memory() > 0);
        let (free, all) = disk(Path::new("/"));
        assert!(all > 0 && free <= all);
        let begin = cpu_time_ms();
        let started = std::time::Instant::now();
        while started.elapsed().as_millis() < 60 {
            std::hint::spin_loop();
        }
        assert!(cpu_time_ms() > begin);
    }
}
