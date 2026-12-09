use super::*;

/// The rule of [`for_entry`]: with `CAP_SETPCAP` the plan holds the ask or
/// docker's default; with none, no ask keeps the sets, and an ask that
/// is not each capability adds `no_new_privs`.
#[test]
fn an_entry_gets_the_set_or_keeps_the_sets_it_cannot_drop() {
    let some = CapSet::EMPTY.with(0);
    #[rustfmt::skip]
    let table: &[(Option<CapSet>, bool, Option<CapSet>, bool)] = &[
        (None, true, Some(CapSet::DOCKER), false),
        (Some(some), true, Some(some), false),
        (Some(CapSet::ALL), true, Some(CapSet::ALL), false),
        (None, false, None, false),
        (Some(some), false, Some(some), true),
        (Some(CapSet::EMPTY), false, Some(CapSet::EMPTY), true),
        (Some(CapSet::ALL), false, Some(CapSet::ALL), false),
    ];
    for &(asked, setpcap, caps, nnp) in table {
        assert_eq!(
            for_entry(asked, setpcap),
            Entry {
                caps,
                no_new_privs: nnp
            },
            "{asked:?} with CAP_SETPCAP {setpcap}"
        );
    }
}

#[test]
fn the_names_of_a_set_are_those_of_oci() {
    assert_eq!(names_of(CapSet::EMPTY), Vec::<String>::new());
    let docker = names_of(CapSet::DOCKER);
    assert_eq!(docker.len(), 14);
    assert_eq!(docker[0], "CAP_CHOWN");
    assert!(docker.contains(&"CAP_NET_BIND_SERVICE".to_string()));
    assert_eq!(names_of(CapSet::ALL).len(), NAMES.len());
}
