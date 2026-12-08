use super::super::*;

/// The dispatch fact follows the census row of pod-hostprobe: `ok` is yes;
/// each other state is a refusal whose line names the row, the errno and the
/// reason (PodUtils/podvm#731).
#[test]
#[cfg(target_arch = "x86_64")]
fn the_dispatch_fact_reads_the_census_row() {
    use crate::verdict::Outcome;
    let name = crate::probes::DISPATCH;
    let rows: Vec<(Option<Outcome>, Result<(), String>)> = vec![
        (Some(Outcome::ok_with("sysctl 1")), Ok(())),
        (None, Err(format!("{name} was not measured"))),
        (
            Some(Outcome {
                reason: "sysctl 0".into(),
                ..Outcome::denied(crate::sys::EPERM)
            }),
            Err(format!("{name} gives EPERM (sysctl 0)")),
        ),
        (
            Some(Outcome::skip(Some(crate::sys::EINVAL), "sysctl absent")),
            Err(format!("{name} gives EINVAL (sysctl absent)")),
        ),
        (
            Some(Outcome::skip(None, "")),
            Err(format!("{name} did not run")),
        ),
    ];
    for (row, want) in rows {
        let f = Findings {
            rows: row.into_iter().map(|o| (name, o)).collect(),
            ..Findings::empty()
        };
        assert_eq!(document::dispatch_fact(&f), want);
    }
}
