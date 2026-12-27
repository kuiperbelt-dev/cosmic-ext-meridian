//! How long the displays have had to warm up.

use std::process::Command;
use std::time::Duration;

use rustix::time::{ClockId, clock_gettime};

const SLEEPS: [&str; 4] = [
    "systemd-suspend.service",
    "systemd-hibernate.service",
    "systemd-hybrid-sleep.service",
    "systemd-suspend-then-hibernate.service",
];

/// Time since the computer started or last woke. `None` where that cannot be asked.
pub fn awake_for() -> Option<Duration> {
    let said = Command::new("systemctl")
        .args(["show", "--value", "-p", "ExecMainExitTimestampMonotonic"])
        .args(SLEEPS)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let now = clock_gettime(ClockId::Monotonic);
    let now = Duration::new(now.tv_sec.try_into().ok()?, now.tv_nsec.try_into().ok()?);
    Some(since_wake(now, &String::from_utf8_lossy(&said.stdout)))
}

/// `woke` holds the microsecond, on the same clock as `now`, at which each way of sleeping
/// last ended, and 0 for one never used.
fn since_wake(now: Duration, woke: &str) -> Duration {
    let last = woke.lines().filter_map(|l| l.trim().parse().ok()).max();
    now.saturating_sub(Duration::from_micros(last.unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_starts_at_the_last_wake() {
        let now = Duration::from_secs(3600);
        assert_eq!(since_wake(now, "0\n\n0\n"), now);
        assert_eq!(
            since_wake(now, "3000000000\n\n0\n\n3540000000\n"),
            Duration::from_secs(60)
        );
    }
}
