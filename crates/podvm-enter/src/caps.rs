//! docker's capability sets of a payload (PodUtils/podvm#751 ask 3):
//! `--cap-add`, `--cap-drop` and `--privileged` to the set of
//! `Plan::caps` (podcrates `v0.90.0`, T-2324 of podcrates), which the
//! child of pod-enter applies before the exec ([`pod_enter::caps`]).

pub use pod_enter::caps::{number, NAMES};
pub use pod_enter::CapSet;

/// The flags of a run that give its set.
#[derive(Debug, Clone, Copy, Default)]
pub struct Flags<'a> {
    pub add: &'a [String],
    pub drop: &'a [String],
    pub privileged: bool,
}

/// One name of `--cap-add` or `--cap-drop`, as docker reads it: `ALL`, or
/// the name of a capability of Linux with or without `CAP_`, in each case.
/// `Ok(None)` is `ALL`. An error is the line of the refusal after the
/// verb.
pub fn name(flag: &str, word: &str) -> Result<Option<u32>, String> {
    if word.eq_ignore_ascii_case("ALL") {
        return Ok(None);
    }
    number(word).map(Some).ok_or_else(|| {
        let upper = word.to_ascii_uppercase();
        let full = match upper.starts_with("CAP_") {
            true => upper,
            false => format!("CAP_{upper}"),
        };
        format!("{flag} {word:?} is refused: unknown capability: {full:?}")
    })
}

/// The set of `f`, as docker's `TweakCapabilities` makes it: `None` where
/// no flag asks for a set (the entry gives docker's default where it can,
/// [`for_entry`]). `--privileged` gives each capability. `--cap-add ALL`
/// gives each capability but those of `--cap-drop`. `--cap-drop ALL`
/// gives those of `--cap-add` only. Else docker's default set, without
/// each `--cap-drop` and with each `--cap-add`. An unknown name is an
/// error ([`name`]), also with `--privileged`, as docker checks each name.
pub fn of_flags(f: Flags<'_>) -> Result<Option<CapSet>, String> {
    let read = |flag: &str, words: &[String]| -> Result<(bool, Vec<u32>), String> {
        let mut all = false;
        let mut caps = Vec::new();
        for w in words {
            match name(flag, w)? {
                None => all = true,
                Some(n) => caps.push(n),
            }
        }
        Ok((all, caps))
    };
    let (add_all, add) = read("--cap-add", f.add)?;
    let (drop_all, drop) = read("--cap-drop", f.drop)?;
    if f.privileged {
        return Ok(Some(CapSet::ALL));
    }
    if f.add.is_empty() && f.drop.is_empty() {
        return Ok(None);
    }
    let set = if add_all {
        drop.iter().fold(CapSet::ALL, |s, &c| s.without(c))
    } else if drop_all {
        add.iter().fold(CapSet::EMPTY, |s, &c| s.with(c))
    } else {
        let s = drop.iter().fold(CapSet::DOCKER, |s, &c| s.without(c));
        add.iter().fold(s, |s, &c| s.with(c))
    };
    Ok(Some(set))
}

/// The sets of one `Plan`: its `caps` and whether it needs
/// `no_new_privs` beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub caps: Option<CapSet>,
    pub no_new_privs: bool,
}

/// The sets of a `Plan` for the set `asked` of the flags ([`of_flags`]),
/// where `setpcap` tells whether the child holds `CAP_SETPCAP` (it is a
/// fork of this process: [`holds_setpcap`]).
///
/// * With `CAP_SETPCAP` the child can drop from its bounding set: the
///   plan takes `asked`, else docker's default set.
/// * With none and no ask, the plan keeps the sets of the caller (`None`):
///   a caller with no `CAP_SETPCAP` holds no capability to give, and a
///   drop of its bounding set would be refused.
/// * With none and an ask that is not each capability, the bounding set
///   cannot change, so the plan sets `no_new_privs` too: pod-enter then
///   empties the permitted and the effective sets past the set, and an
///   exec gets no capability from a file. The payload never runs with a
///   capability out of the set.
pub fn for_entry(asked: Option<CapSet>, setpcap: bool) -> Entry {
    match (asked, setpcap) {
        (asked, true) => Entry {
            caps: Some(asked.unwrap_or(CapSet::DOCKER)),
            no_new_privs: false,
        },
        (None, false) => Entry {
            caps: None,
            no_new_privs: false,
        },
        (Some(set), false) => Entry {
            caps: Some(set),
            no_new_privs: set != CapSet::ALL,
        },
    }
}

/// Does this thread hold `CAP_SETPCAP` in its effective set? A refused
/// `capget` reads as no: the plan then keeps or narrows the sets, and
/// never widens them.
pub fn holds_setpcap() -> bool {
    use pod_hostprobe::sys;
    sys::capget().is_ok_and(|c| c.effective & (1 << sys::CAP_SETPCAP) != 0)
}

/// [`for_entry`] of this process.
pub fn entry(asked: Option<CapSet>) -> Entry {
    for_entry(asked, holds_setpcap())
}

/// Each capability of `set` by its name with `CAP_`, in the order of the
/// kernel: the list of an OCI `process.capabilities`.
pub fn names_of(set: CapSet) -> Vec<String> {
    NAMES
        .iter()
        .enumerate()
        .filter(|(i, _)| set.contains(*i as u32))
        .map(|(_, n)| format!("CAP_{n}"))
        .collect()
}

#[cfg(test)]
mod tests;
