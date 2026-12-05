//! `podvm verify`: hash the blobs of the store against their digests
//! (TODO/image.md T-1321).

use super::*;

pub const VERIFY_USAGE: &str = "\
usage: podvm verify [image|all]

  No argument (or `all`): hash every indexed blob of every record against
  its digest. One image: for each record that the name gives (one for
  each platform of a tag), print its provenance (the last pull) once,
  then sweep its blobs. A line names the platform where the name has
  more than one record (TODO/cli.md T-2261).

  One line for each blob that fails, plus a summary: `MISSING` where the
  store has no file for the blob, `MISMATCH` where its bytes hash to
  another digest. Verify reports; it never refetches (TODO/image.md T-1321).

  Exit codes:
    0    each blob is present and hashes to its digest
    1    the image is not in the store, or the operands are not valid
    125  a blob is missing or does not match, the store cannot be read,
         or a flag is not valid
";

/// What `verify` was asked for.
pub(super) struct VerifyArgs {
    pub(super) want: Option<String>,
}

pub(super) fn parse_verify(args: &[String]) -> std::result::Result<VerifyArgs, i32> {
    let mut positionals: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{VERIFY_USAGE}");
                return Err(0);
            }
            other if other.starts_with('-') => {
                crate::parity::admit("verify", other, VERIFY_USAGE)?;
                return Err(crate::parity::no_arm("verify", other));
            }
            other => positionals.push(other.to_string()),
        }
    }
    if positionals.len() > 1 {
        eprintln!("podvm verify: verify takes one image or `all`");
        return Err(EXIT_CLI_ERROR);
    }
    Ok(VerifyArgs {
        want: positionals.into_iter().next(),
    })
}

pub fn verify(verb: &str, args: &[String]) -> i32 {
    // ⭐ TODO/cli.md T-1330: bundled shorts expand before admission.
    let expanded: Vec<String> = match crate::parity::expand(verb, args) {
        Ok(a) => a,
        Err(member) => return crate::parity::refuse_member(verb, &member, VERIFY_USAGE),
    };
    let args: &[String] = &expanded;
    if let Some(c) = crate::parity::admit_all(verb, args, VERIFY_USAGE) {
        return c;
    }
    let o = match parse_verify(args) {
        Ok(o) => o,
        Err(c) => return c,
    };
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let records: Vec<podvm_image::Record> = match o.want.as_deref() {
        None | Some("all") => match store.list() {
            Ok(r) => r,
            Err(e) => return fail(e),
        },
        // TODO/cli.md T-2261 (QA-B45-10): each record that the reference
        // names, so each platform of a tag is swept and has its block.
        Some(want) => match store.find(want) {
            Ok(r) if !r.is_empty() => r,
            Ok(_) => {
                let e = podvm_image::Error::NoSuchImage(want.to_string());
                eprintln!("podvm verify: {e}");
                return e.exit_code();
            }
            Err(e) => {
                eprintln!("podvm verify: {e}");
                return e.exit_code();
            }
        },
    };
    let single = o.want.as_deref().is_some_and(|w| w != "all");
    let mut checked = 0usize;
    let mut mismatched = 0usize;
    let mut code = 0;
    for record in &records {
        if single {
            print_provenance(&store, record);
        }
        let name = record_name(record, &records);
        let digests: Vec<String> = record.blobs().iter().map(|s| s.to_string()).collect();
        match store.verify_blobs(&digests) {
            Ok(hits) => {
                checked += digests.len();
                mismatched += hits.len();
                for hit in &hits {
                    println!("{}", blob_line(&name, &hit.want, &hit.got));
                }
                if hits.is_empty() {
                    println!("OK {name} ({} blobs)", digests.len());
                } else {
                    code = EXIT_RUNTIME_ERROR;
                }
            }
            Err(e) => {
                eprintln!("podvm verify: {e}");
                code = EXIT_RUNTIME_ERROR;
            }
        }
    }
    println!("verify: {checked} blobs checked, {mismatched} mismatched");
    code
}

/// The line of one blob that failed. TODO/cli.md T-2260 (QA-B44-09): a
/// blob with no file is `MISSING`, not a mismatch with a computed digest of
/// "absent"; a blob whose bytes hash to another digest is `MISMATCH`.
pub(super) fn blob_line(name: &str, want: &str, got: &str) -> String {
    if got == "absent" {
        format!("MISSING {name} {want}: the store has no file for this blob")
    } else {
        format!("MISMATCH {name} {want}: computed {got}")
    }
}

/// The name of `record` in the lines of `verify`. TODO/cli.md T-2100
/// (OR-B41-17): the name as `images` gives it. TODO/cli.md T-2261
/// (QA-B45-10): with the platform where `all` holds another record of the
/// same name, so a line says which platform has the blob.
pub(super) fn record_name(record: &podvm_image::Record, all: &[podvm_image::Record]) -> String {
    let name = match &record.tag {
        Some(tag) => format!("{}:{tag}", record.display_repository()),
        None => record.display_repository(),
    };
    let shared = all.iter().any(|o| {
        o.repository == record.repository && o.tag == record.tag && o.platform != record.platform
    });
    if shared {
        format!("{name} ({})", record.platform)
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::super::inspect::last_pull;
    use super::record_name;

    fn record(
        repo: &str,
        tag: Option<&str>,
        platform: &str,
        manifest: &str,
    ) -> podvm_image::Record {
        podvm_image::Record {
            repository: repo.into(),
            tag: tag.map(str::to_string),
            digest: format!("sha256:{}", "1".repeat(64)),
            digest_media_type: "application/vnd.oci.image.index.v1+json".into(),
            manifest_digest: manifest.into(),
            config_digest: format!("sha256:{}", "3".repeat(64)),
            platform: platform.into(),
            layers: vec![],
            stored_bytes: 0,
            unpacked_bytes: None,
            architecture: "amd64".into(),
            os: "linux".into(),
            created: None,
            pulled_at: "2024-01-01T00:00:00Z".into(),
        }
    }

    fn pull(repo: &str, manifest: &str, at: &str) -> podvm_image::health::Provenance {
        podvm_image::health::Provenance {
            registry: "mirror.gcr.io".into(),
            repository: repo.into(),
            tag: Some("1.36".into()),
            manifest_digest: manifest.into(),
            pulled_at: at.into(),
            podvm_version: "0".into(),
        }
    }

    const BB: &str = "mirror.gcr.io/library/busybox";

    /// TODO/cli.md T-2261 (QA-B45-10): one table of the records of a
    /// store. A line of `verify` names the platform only where the name
    /// has another record of another platform.
    #[test]
    fn a_line_names_the_platform_where_the_name_has_more_than_one() {
        let amd = record(BB, Some("1.36"), "linux/amd64", "sha256:a");
        let arm = record(BB, Some("1.36"), "linux/arm64/v8", "sha256:b");
        let other = record(BB, Some("1.37"), "linux/arm64/v8", "sha256:c");
        let rows: Vec<(Vec<podvm_image::Record>, usize, &str)> = vec![
            (vec![amd.clone()], 0, "mirror.gcr.io/library/busybox:1.36"),
            (
                vec![amd.clone(), arm.clone()],
                1,
                "mirror.gcr.io/library/busybox:1.36 (linux/arm64/v8)",
            ),
            (
                vec![amd.clone(), arm.clone()],
                0,
                "mirror.gcr.io/library/busybox:1.36 (linux/amd64)",
            ),
            (vec![amd, other], 1, "mirror.gcr.io/library/busybox:1.37"),
        ];
        for (all, i, want) in rows {
            assert_eq!(record_name(&all[i], &all), want);
        }
    }

    /// TODO/cli.md T-2261 (QA-B45-10): one table of the lines of the
    /// sidecar. A record has one block: the newest line of its manifest,
    /// of its own repository where one is.
    #[test]
    fn a_record_has_the_block_of_its_last_pull_once() {
        let amd = record(BB, Some("1.36"), "linux/amd64", "sha256:a");
        let tagged = record("docker.io/my/t", Some("v1"), "linux/amd64", "sha256:a");
        let lines = vec![
            pull(BB, "sha256:a", "2026-12-05T04:22:58Z"),
            pull(BB, "sha256:b", "2026-12-05T04:23:04Z"),
            pull(BB, "sha256:a", "2026-12-05T04:23:07Z"),
        ];
        // (the record, the lines, the time of the block or None)
        let rows: Vec<(
            &podvm_image::Record,
            &[podvm_image::health::Provenance],
            Option<&str>,
        )> = vec![
            (&amd, &lines, Some("2026-12-05T04:23:07Z")),
            (&tagged, &lines, Some("2026-12-05T04:23:07Z")),
            (&amd, &lines[1..2], None),
            (&amd, &[], None),
        ];
        for (r, lines, want) in rows {
            assert_eq!(last_pull(lines, r).map(|p| p.pulled_at.as_str()), want);
        }
    }
}
