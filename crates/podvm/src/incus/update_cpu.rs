//! The count of CPUs of `podvm update --cpus N` on a running instance,
//! TODO/machine.md T-2304.
//!
//! incusd 6.0 applies `limits.cpu` in its balancer, which runs on an event
//! only. `lxc.Update` sends the event before it commits the config, and a
//! full channel drops an event, so the balancer can keep the old cpuset
//! for good. podvm reads the cpuset of the init process of the instance
//! (`/proc/PID/status` is world readable: no exec, no root), and where the
//! count does not hold it sends a new event: the count N+1 (N-1 where the
//! host has no more CPUs), then N, at most `ROUNDS` times.

use std::collections::BTreeMap;
use std::time::Duration;

use pod_incus::Client;

use crate::run::limits::CPU;

/// Rounds of a new event after the first change.
pub(super) const ROUNDS: u32 = 3;
/// Polls of the cpuset after each change, one each `POLL` (an estimate: the
/// balancer runs within milliseconds of an event that arrives).
pub(super) const POLLS: u32 = 12;
pub(super) const POLL: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Held,
    /// Set this count, then the wanted one, and read again.
    Nudge(u32),
    Failed,
}

/// The count that the cpuset can show: more CPUs than the host has cannot.
pub(super) fn target(want: u32, host: u32) -> u32 {
    want.min(host.max(1))
}

/// A count that differs from `want`, to make incusd send an event.
fn other(want: u32, host: u32) -> Option<u32> {
    if want < host {
        Some(want + 1)
    } else if want > 1 {
        Some(want - 1)
    } else {
        None
    }
}

pub(super) fn decide(want: u32, host: u32, observed: Option<u32>, round: u32) -> Decision {
    if observed == Some(target(want, host)) {
        return Decision::Held;
    }
    match other(want, host) {
        Some(n) if round < ROUNDS => Decision::Nudge(n),
        _ => Decision::Failed,
    }
}

/// The CPUs of a `Cpus_allowed_list` value, for example `0-1,3`.
pub(super) fn count_list(list: &str) -> Option<u32> {
    let mut total = 0u32;
    for part in list.trim().split(',') {
        total = total.checked_add(match part.split_once('-') {
            Some((a, b)) => {
                let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
                b.checked_sub(a)?.checked_add(1)?
            }
            None => part.parse::<u32>().ok().map(|_| 1)?,
        })?;
    }
    Some(total)
}

fn read_count(pid: i64) -> Option<u32> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status
        .lines()
        .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))?;
    count_list(line)
}

async fn set(client: &Client, name: &str, count: u32) -> Result<(), String> {
    let patch = BTreeMap::from([(CPU.to_string(), count.to_string())]);
    client
        .patch_instance_config(name, &patch, None)
        .await
        .map_err(|e| format!("{CPU}: sending a new event: {e}"))
}

async fn observe(client: &Client, name: &str) -> Option<(i64, u32)> {
    let pid = client.instance_state(name).await.ok()?.pid;
    (pid > 0)
        .then_some(pid)
        .and_then(|p| Some((p, read_count(p)?)))
}

/// Check the count of CPUs after a change of `limits.cpu` to `want`, and
/// send a new event where incusd did not apply it.
pub(super) async fn settle(client: &Client, name: &str, want: u32) -> Result<(), String> {
    let host = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let mut round = 0;
    loop {
        let mut seen = None;
        for _ in 0..POLLS {
            seen = observe(client, name).await.map(|(_, n)| n);
            if seen == Some(target(want, host)) || seen.is_none() {
                break;
            }
            tokio::time::sleep(POLL).await;
        }
        if seen.is_none() {
            eprintln!(
                "podvm update: {name}: could not read the CPUs of the instance from \
                 /proc; the count {want} is set in incusd and not checked"
            );
            return Ok(());
        }
        match decide(want, host, seen, round) {
            Decision::Held => return Ok(()),
            Decision::Nudge(n) => {
                round += 1;
                set(client, name, n).await?;
                set(client, name, want).await?;
            }
            Decision::Failed => {
                return Err(format!(
                    "{CPU} did not hold: incusd's CPU balancer did not apply the count {want} \
                     (it runs on an event and dropped the change; the instance has {} CPUs \
                     after {round} new events); set the count again",
                    seen.unwrap_or(0)
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_of_cpus_holds_at_once_after_a_round_or_never() {
        use Decision::*;
        // (want, host, observed, round, decision)
        let cases: &[(u32, u32, Option<u32>, u32, Decision)] = &[
            (1, 4, Some(1), 0, Held),
            (1, 4, Some(2), 0, Nudge(2)),
            (1, 4, Some(2), 2, Nudge(2)),
            (1, 4, Some(2), 3, Failed),
            (4, 4, Some(3), 0, Nudge(3)),
            (8, 4, Some(4), 0, Held),
            (1, 1, Some(1), 0, Held),
            (1, 1, Some(2), 0, Failed),
            (2, 1, Some(1), 0, Held),
            (2, 2, Some(1), 0, Nudge(1)),
            (1, 4, None, 0, Nudge(2)),
        ];
        for &(want, host, seen, round, ref d) in cases {
            assert_eq!(
                decide(want, host, seen, round),
                *d,
                "{want} {host} {seen:?} {round}"
            );
        }
        for (list, n) in [
            ("0", Some(1)),
            (" 0-1,3\t", Some(3)),
            ("0-3", Some(4)),
            ("3-1", None),
            ("x", None),
            ("", None),
        ] {
            assert_eq!(count_list(list), n, "{list:?}");
        }
    }
}
