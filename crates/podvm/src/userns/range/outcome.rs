//! TODO/probe.md T-2220: the outcome of the real entry of a run that has a
//! user namespace. The plan of the range decides before the entry; the
//! kernel's map after it says what the run got. The banner, `--report`,
//! `inspect` and `--strict=all` read this one source.

use podvm_probe::ownership::Ownership;

/// Whether a range was planned at the entry ([`super::remember`]).
pub(super) static PLANNED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// What the user namespace of this process maps: the range of uid 0
/// (T-2286), else the map of the namespace that podvm opened (`/proc/self/uid_map`).
/// `None` where podvm opened no user namespace.
pub fn ownership() -> Option<Ownership> {
    if let Some((start, count)) = super::root_mapped() {
        return Some(Ownership::Root { start, count });
    }
    if !super::super::active() {
        return None;
    }
    std::fs::read_to_string("/proc/self/uid_map")
        .ok()
        .and_then(|m| Ownership::of_uid_map(&m))
}

/// The line of the `--strict=all` refusal: the user namespace maps one id
/// where a range was planned (the tools refused, or the entry fell back).
/// `got` is what the entry gave; `planned` is whether a range was planned.
pub fn strict_reason(got: Option<Ownership>, planned: bool) -> Option<String> {
    (planned && got == Some(Ownership::OneId)).then(|| {
        "the user namespace maps one id where a subordinate range was planned, so the ids of \
         the image and `--user` do not map as under rootless podman (TODO/probe.md T-2220)"
            .to_string()
    })
}

/// True where a range was planned at the entry of this process.
pub fn planned() -> bool {
    PLANNED.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::{strict_reason, Ownership};
    use crate::complete::{strict_refusal, Ask, StrictCtx};

    /// One rule: only one id after a plan is refused by `--strict=all`.
    #[test]
    fn strict_all_refuses_one_id_only_where_a_range_was_planned() {
        let range = Ownership::Range {
            start: 100000,
            count: 65536,
        };
        let table = [
            (Some(Ownership::OneId), true, true),
            (Some(Ownership::OneId), false, false),
            (Some(range), true, false),
            (None, true, false),
        ];
        for (got, planned, refused) in table {
            assert_eq!(
                strict_reason(got, planned).is_some(),
                refused,
                "{got:?} {planned}"
            );
            // The refusal itself: one reason, exit 125, only under `--strict=all`.
            for (all, exit) in [(true, refused.then_some(125)), (false, None)] {
                let ask = Ask {
                    strict: true,
                    strict_all: all,
                    ..Ask::default()
                };
                let ctx = StrictCtx {
                    chroot_usable: true,
                    one_id: strict_reason(got, planned),
                    ..StrictCtx::default()
                };
                let mut out = Vec::new();
                let r = strict_refusal(
                    "run",
                    &ask,
                    "namespace",
                    &Default::default(),
                    &mut out,
                    &ctx,
                );
                assert_eq!(r.err(), exit, "{got:?} {planned} all={all}");
                let text = String::from_utf8(out).unwrap();
                assert_eq!(text.contains("maps one id"), refused, "{text}");
            }
        }
    }
}
