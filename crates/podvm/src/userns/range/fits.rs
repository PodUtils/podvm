//! TODO/cli.md T-2263 (QA-B46-03): does the user namespace of this process
//! take the subordinate range? The initial namespace takes each range. A
//! namespace that a runtime made (an incus container, map `0 1000000
//! 65536`) takes a range that its own map holds: `/etc/subuid` there names
//! ids of that namespace, and `newuidmap` maps them.

use super::Range;

/// Why the maps of this user namespace (`uid_map`, `gid_map`: the text of
/// `/proc/self/uid_map` and `gid_map`) cannot take the ranges, or `None`.
/// The initial namespace takes each range. Another namespace takes a range
/// that its map holds, and needs uid 0 and gid 0 mapped: else the kernel
/// does not give the setuid tools root. A map that does not read is
/// refused.
pub fn outside(uid_map: &str, gid_map: &str, uids: Range, gids: Range) -> Option<String> {
    if pod_hostprobe::userns::is_initial_map(uid_map) {
        return None;
    }
    let root = Range { start: 0, count: 1 };
    let rows = [
        ("uid", "/etc/subuid", uid_map, uids),
        ("gid", "/etc/subgid", gid_map, gids),
    ];
    for (kind, file, map, r) in rows {
        let shown = map.split_whitespace().collect::<Vec<_>>().join(" ");
        if !holds(map, root) {
            return Some(format!(
                "this process is in a user namespace whose {kind} map ({shown}) does not map \
                 {kind} 0, so newuidmap and newgidmap get no root"
            ));
        }
        if !holds(map, r) {
            let last = r.start.saturating_add(r.count.saturating_sub(1));
            return Some(format!(
                "the range of {file} ({kind}s {}-{last}) lies outside the {kind}s of this user \
                 namespace ({kind} map {shown})",
                r.start
            ));
        }
    }
    None
}

/// True where the lines of a map hold each inside id of `r`. A line that
/// does not read makes the map hold nothing.
pub fn holds(map: &str, r: Range) -> bool {
    let mut lines = Vec::new();
    for l in map.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<u64> = l
            .split_whitespace()
            .filter_map(|w| w.parse().ok())
            .collect();
        let [inside, _, count] = f[..] else {
            return false;
        };
        lines.push((inside, inside.saturating_add(count)));
    }
    lines.sort_unstable();
    let start = u64::from(r.start);
    let (mut at, end) = (start, start + u64::from(r.count));
    for (from, to) in lines {
        if from > at {
            break;
        }
        at = at.max(to);
        if at >= end {
            return true;
        }
    }
    at >= end
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/cli.md T-2263 (QA-B46-03): one rule for each row: a user
    /// namespace takes a range that its own map holds, with uid 0 and gid 0
    /// mapped (an incus container, `0 1000000 65536`); the initial one takes
    /// each range; each other row names the map and the range in one line.
    #[test]
    fn a_range_is_taken_where_the_map_of_the_namespace_holds_it() {
        let r = |start, count| Range { start, count };
        let incus = "         0    1000000      65536\n";
        // (uid_map, gid_map, uids, gids, the words of the refusal, or none)
        let rows = [
            (
                "0 0 4294967295",
                "0 0 4294967295",
                r(165536, 65536),
                r(165536, 65536),
                None,
            ),
            (incus, incus, r(20000, 10000), r(20000, 10000), None),
            (incus, incus, r(1, 65535), r(1, 65535), None),
            (
                "0 1000000 1000\n1000 2000000 64536",
                incus,
                r(500, 2000),
                r(1, 9),
                None,
            ),
            (
                incus,
                incus,
                r(100000, 65536),
                r(1, 9),
                Some("(uids 100000-165535) lies outside"),
            ),
            (
                incus,
                incus,
                r(60000, 10000),
                r(1, 9),
                Some("(uids 60000-69999) lies outside"),
            ),
            (
                incus,
                "0 1000000 100",
                r(1, 9),
                r(20000, 10),
                Some("(gid map 0 1000000 100)"),
            ),
            (
                "1000 1000 1",
                "1000 1000 1",
                r(1, 9),
                r(1, 9),
                Some("does not map uid 0"),
            ),
            (
                "0 1000 1\n2 9 5",
                incus,
                r(1, 5),
                r(1, 9),
                Some("(uids 1-5) lies outside"),
            ),
            (
                "0 x 65536",
                incus,
                r(1, 9),
                r(1, 9),
                Some("does not map uid 0"),
            ),
            ("", "", r(1, 9), r(1, 9), Some("does not map uid 0")),
        ];
        for (um, gm, u, g, words) in rows {
            let got = outside(um, gm, u, g);
            assert_eq!(got.is_some(), words.is_some(), "{um:?} {u:?}: {got:?}");
            if let (Some(l), Some(w)) = (got, words) {
                assert!(l.contains(w) && l.lines().count() == 1, "{l}");
            }
        }
    }
}
