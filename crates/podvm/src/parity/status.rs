//! The statuses of a row of the parity table (`TOOL.md` section 6.8), and
//! the row.
//!
//! ⭐ The posture is `dockless`'s, at
//! `references/ylang-ylang__dockless/tree/dockless/run.py:129-160`: it refuses
//! `run --name` up front because the engine beneath it cannot honour it, rather
//! than accepting the flag and losing it. ⛔ dockless carries no licence statement of any
//! kind ([`TODO/reference-map.md`](../../../../TODO/reference-map.md)): the posture is a design, and no line of it is copied.
//! ⚠ Its other half is worth keeping too: where it cannot determine the target
//! it says the guardrail itself is degraded and continues. A guard that goes
//! quiet is worse than one that says it went quiet.

/// The four statuses `TOOL.md` section 6.8 defines, and podvm has no fifth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Real semantics: what docker does, for the same input.
    Native,
    /// Works, with a documented difference that the banner states every time.
    Degraded,
    /// Accepted and does nothing. Listed here, so a caller can see it is a
    /// no-op instead of concluding it worked.
    Stub,
    /// Fails, with a named reason. ⛔ Never silently ignored.
    None,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Native => "Native",
            Status::Degraded => "Degraded",
            Status::Stub => "Stub",
            Status::None => "None",
        }
    }
}

/// One row: a verb, or a flag of a verb.
///
/// ⚠ `flag` carries every spelling the parser accepts, comma-separated, because
/// the row is the flag rather than one of its names: a table listing `--env`
/// and a parser accepting `-e` is two answers to one question.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub verb: &'static str,
    pub flag: Option<&'static str>,
    pub status: Status,
    pub note: &'static str,
}

impl Row {
    /// True when `name` is one of this row's spellings.
    pub(super) fn names(&self, name: &str) -> bool {
        match self.flag {
            None => false,
            Some(spellings) => spellings.split(',').any(|s| s.trim() == name),
        }
    }
}
