//! `--format`: docker's Go templates, through the crate `pod-gotmpl` of
//! podcrates (COORD-272, PodUtils/podvm#703; TODO/cli.md T-2087).
//!
//! The crate reads a bounded part of Go's `text/template` (fields, string
//! and integer literals, `true` and `false`, `( )`, `|`, `range`, `if` and
//! `with` with `else` and `end`, the functions `json`, `index`, `join`,
//! `upper`, `lower`, `len` and `println`, the `table` prefix and `json`
//! alone) and refuses each other word by name with one line. podvm keeps the
//! wiring of each verb: its fields, its names of columns and its own default
//! table (`ps`, `images`, `inspect`, `system info`).
//!
//! ⛔ **Called BEFORE the loop over records.** A verb checks its template
//! with [`check`] or [`list_template`] before it reads a record: with the
//! check inside the loop only, `podvm images --format '{{.Nope}}'` against
//! an empty store printed nothing and exited 0 (measured on 2026-09-08).

pub use pod_gotmpl::{check, go_text, list_template, render_with_documents, Bad, Data, Template};
#[cfg(test)]
pub use pod_gotmpl::{render, render_typed};

#[cfg(test)]
mod tests;
