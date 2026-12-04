use super::*;

/// TODO/enter.md T-2009: the pins of each host come from `pod-services`,
/// with the form that `pod_release::tool` checks: the publisher's archive
/// first and the mirror of podcrates second, the SHA-256 and the length of
/// the archive, and `runsc` with each file of `gvisor-bin/` by its SHA-256.
/// The x86_64 pin is the one that experiment 436 read (T-2009, "Blocker").
#[test]
fn the_pins_of_gvisor_give_runsc_and_gvisor_bin_for_each_host() {
    let t = tool().expect("the pins of gvisor-release have their form");
    assert_eq!(
        (t.name.as_str(), t.version.as_str()),
        ("gvisor", "20261102.0")
    );
    let rows = [
        (
            "x86_64",
            "6f6b1a8f0f4665a403238135167d0d990bfaeaff5544abf68f5e0d822b35484a",
            75_332_313,
            "c5a5a7ba1209b605d08874fdd4429035f95afcb2d482bc95ed3fb13d31a25098",
        ),
        (
            "aarch64",
            "909c95f245a46000d3bb0d5285f07dde23597056e7c3a4aab758b218e95bdab0",
            69_097_022,
            "cbca2f059fdbfd3563d7d7c10b4d77d534aaaa1f524ddb47d76b36285acc6499",
        ),
    ];
    for (arch, sha, bytes, runsc) in rows {
        let a = t
            .for_arch(arch)
            .unwrap_or_else(|| panic!("an asset for {arch}"));
        assert_eq!(
            a.urls,
            [
                format!("https://storage.googleapis.com/gvisor/releases/release/20261102/{arch}/gvisor.tar.bz2"),
                format!(
                    "https://github.com/PodUtils/podcrates/releases/download/v0.88.0/gvisor-20261102.0-{arch}.tar.bz2"
                ),
            ],
            "{arch}"
        );
        assert_eq!(
            (a.sha256.as_str(), a.bytes, a.pack),
            (sha, bytes, Pack::TarBz2),
            "{arch}"
        );
        let paths: Vec<&str> = a.members.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths.first(), Some(&RUNSC), "{arch}");
        assert_eq!(
            paths
                .iter()
                .filter(|p| p.starts_with("gvisor-bin/"))
                .count(),
            6,
            "{arch}"
        );
        assert!(paths.contains(&"gvisor-bin/gvisor_sentry"), "{arch}");
        assert_eq!(a.members[0].sha256, runsc, "{arch}");
    }
    assert_eq!(
        member_fact("amd64", "gvisor-bin/gvisor_sentry"),
        "amd64-gvisor-bin-gvisor-sentry"
    );
}
