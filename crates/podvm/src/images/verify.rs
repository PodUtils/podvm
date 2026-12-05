//! `podvm verify`: hash the blobs of the store against their digests
//! (TODO/image.md T-1321).

use super::*;

pub const VERIFY_USAGE: &str = "\
usage: podvm verify [image|all]

  No argument (or `all`): hash every indexed blob of every record against
  its digest. One image: print its provenance first, then sweep its blobs.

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
        Some(want) => match store.find_one(want) {
            Ok(r) => vec![r],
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
        // TODO/cli.md T-2100 (OR-B41-17): the name as `images` gives it.
        let name = match &record.tag {
            Some(tag) => format!("{}:{tag}", record.display_repository()),
            None => record.display_repository(),
        };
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
