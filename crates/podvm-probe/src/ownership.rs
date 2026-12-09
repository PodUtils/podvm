//! TODO/probe.md T-2286 and T-2220: the ownership that the user namespace
//! of a run gives, in one set of words for the banner, `--report` and
//! `inspect`.

/// What the user namespace of a run maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ownership {
    /// Uid 0 of the host: inside 0 maps to `start`, with `count` ids.
    Root { start: u32, count: u32 },
    /// A caller that is not root: inside 0 is the caller, and inside 1
    /// maps to `start`, with `count` ids (its subordinate range).
    Range { start: u32, count: u32 },
    /// One id, the caller's.
    OneId,
}

impl Ownership {
    /// The words of the banner, of `--report` (`ownership`) and of `inspect`.
    pub fn words(self) -> String {
        match self {
            Ownership::Root { start, count } => format!("mapped (0 -> {start}, {count} ids)"),
            Ownership::Range { start, count } => format!("mapped (1 -> {start}, {count} ids)"),
            Ownership::OneId => "one id".to_string(),
        }
    }

    /// The ownership that the lines `INSIDE OUTSIDE COUNT` of a `uid_map`
    /// show for a namespace that a run opened. `None`: the map of the
    /// initial namespace, an empty map or a map that podvm does not read.
    pub fn of_uid_map(map: &str) -> Option<Ownership> {
        let mut lines = Vec::new();
        for l in map.lines().filter(|l| !l.trim().is_empty()) {
            let n: Vec<u64> = l
                .split_whitespace()
                .map(|w| w.parse().ok())
                .collect::<Option<_>>()?;
            let [inside, outside, count] = n[..] else {
                return None;
            };
            lines.push((
                inside,
                u32::try_from(outside).ok()?,
                u32::try_from(count).ok()?,
            ));
        }
        match lines[..] {
            [(0, 0, c)] if u64::from(c) >= u64::from(u32::MAX) => None,
            [(_, _, 1)] => Some(Ownership::OneId),
            [(0, start, count)] if count > 1 => Some(Ownership::Root { start, count }),
            [(0, _, 1), (1, start, count)] if count > 1 => Some(Ownership::Range { start, count }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Ownership::{self, OneId, Range, Root};

    /// One rule: the words of each ownership, and the ownership of each map.
    #[test]
    fn the_words_and_the_map_of_each_ownership() {
        let table: &[(&str, Option<Ownership>, &str)] = &[
            (
                "0 1000 1\n1 100000 65536\n",
                Some(Range {
                    start: 100000,
                    count: 65536,
                }),
                "mapped (1 -> 100000, 65536 ids)",
            ),
            (
                "0 100000 65536\n",
                Some(Root {
                    start: 100000,
                    count: 65536,
                }),
                "mapped (0 -> 100000, 65536 ids)",
            ),
            ("0 1000 1\n", Some(OneId), "one id"),
            ("1000 1000 1\n", Some(OneId), "one id"),
            ("0 0 4294967295\n", None, ""),
            ("", None, ""),
            ("0 x 1\n", None, ""),
            ("0 1 2 3\n", None, ""),
        ];
        for (map, want, words) in table {
            let got = Ownership::of_uid_map(map);
            assert_eq!(got, *want, "{map:?}");
            if let Some(o) = got {
                assert_eq!(o.words(), *words, "{map:?}");
            }
        }
    }
}
