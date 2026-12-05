use super::*;

use super::record_keys::{
    fits, normal_platform, once_each, one_per_manifest, same_record, untagged_names,
};

impl Store {
    // ----------------------------------------------------------- the queries

    /// Every record, newest pull first.
    pub fn list(&self) -> Result<Vec<Record>> {
        let mut images = self.read_index()?.images;
        images.sort_by(|a, b| {
            b.pulled_at
                .cmp(&a.pulled_at)
                .then(a.repository.cmp(&b.repository))
                .then(a.tag.cmp(&b.tag))
        });
        // TODO/cli.md T-2263 (QA-B46-05): one record for each name of one
        // image, the newest, with the platform in its normal form.
        Ok(once_each(images))
    }

    /// Records a reference names. A tag or digest names at most one; a bare
    /// repository or an image id may name several.
    ///
    /// ⚠ Selected by NAME, never by position: `docs/conventions/code.md`.
    pub fn find(&self, want: &str) -> Result<Vec<Record>> {
        let all = self.list()?;
        // An image id, full or docker's twelve-digit short form.
        let id_like = want.len() >= 12
            && want
                .trim_start_matches("sha256:")
                .bytes()
                .all(|b| b.is_ascii_hexdigit());
        if id_like {
            let hex = want.trim_start_matches("sha256:");
            let hits: Vec<Record> = all
                .iter()
                .filter(|r| {
                    r.config_digest
                        .trim_start_matches("sha256:")
                        .starts_with(hex)
                })
                .cloned()
                .collect();
            if !hits.is_empty() {
                return Ok(hits);
            }
        }
        let Ok(reference) = Reference::parse(want) else {
            return Ok(Vec::new());
        };
        let repo = reference.canonical_repository();
        let hits: Vec<Record> = all
            .into_iter()
            .filter(|r| {
                r.repository == repo
                    && match (&reference.digest, &reference.tag) {
                        (Some(d), _) => r.digest == d.to_string(),
                        (None, Some(t)) => r.tag.as_deref() == Some(t.as_str()),
                        (None, None) => true,
                    }
            })
            .collect();
        Ok(hits)
    }

    /// The records a reference names, narrowed to one platform.
    ///
    /// ⛔ `None` means **this machine's**, not "any". A caller that asked for
    /// no platform is asking about the image it could run, and handing it an
    /// arm64 record on an amd64 host is the `Exec format error` this whole
    /// module exists to turn into a sentence. ⚠ Where nothing matches the host
    /// the hits are returned unfiltered rather than emptied, so the caller can
    /// say "podvm holds this image, for another platform" instead of "no such
    /// image", which is a different and more useful failure.
    pub fn find_for(
        &self,
        want: &str,
        platform: Option<&crate::platform::Platform>,
    ) -> Result<Found> {
        let hits = self.find(want)?;
        let host = crate::platform::Platform::host();
        let want_p = platform.unwrap_or(&host);
        // ⛔ Filtered whatever the count. An earlier version short-circuited on
        // a single hit, and a store holding only `linux/amd64` then answered a
        // `--platform linux/arm64` request with the amd64 record: podvm ran the
        // wrong architecture and said nothing. A count is not a match.
        let matched: Vec<Record> = hits
            .iter()
            .filter(|r| fits(want_p, &r.platform))
            .cloned()
            .collect();
        Ok(Found {
            other_platforms: if matched.is_empty() {
                let mut p: Vec<String> = hits.iter().map(|r| r.platform.clone()).collect();
                p.sort_unstable();
                p.dedup();
                p
            } else {
                Vec::new()
            },
            matched,
        })
    }

    pub fn find_one(&self, want: &str) -> Result<Record> {
        self.find_one_for(want, None)
    }

    /// One record, or a refusal that says why there is more than one.
    ///
    /// ⛔ **NEVER `.next()` ON AN AMBIGUOUS REFERENCE.** Until 2026-09-09 this
    /// took the first hit, and that was harmless only because a store could not
    /// hold two records for one tag. [T-0212](../../../TODO/image.md) made it
    /// hold one per platform, and the same line then meant `podvm extract
    /// alpine` silently unpacked whichever platform was pulled most recently:
    /// selected **by position**, which `docs/conventions/code.md` forbids and
    /// which `Store::find`'s own comment calls out three functions above.
    ///
    /// ⚠ The host's platform is preferred rather than demanded, because a store
    /// holding exactly one foreign platform and asked for no platform in
    /// particular is not ambiguous: there is one answer and refusing it would be
    /// pedantry. Ambiguity is two or more surviving that preference.
    pub fn find_one_for(
        &self,
        want: &str,
        platform: Option<&crate::platform::Platform>,
    ) -> Result<Record> {
        let hits = one_per_manifest(self.find(want)?);
        if hits.is_empty() {
            return Err(Error::NoSuchImage(want.to_string()));
        }
        if hits.len() == 1 && platform.is_none() {
            return Ok(hits.into_iter().next().expect("length checked"));
        }
        let host = crate::platform::Platform::host();
        let prefer = platform.unwrap_or(&host);
        // PodUtils/podvm#528, #544: an exact platform first, then one that
        // `Platform::matches` takes (a missing variant on either side).
        let exact: Vec<Record> = hits
            .iter()
            .filter(|r| r.platform == normal_platform(&prefer.to_string()))
            .cloned()
            .collect();
        let narrowed: Vec<Record> = if exact.is_empty() {
            hits.iter()
                .filter(|r| fits(prefer, &r.platform))
                .cloned()
                .collect()
        } else {
            exact
        };
        match narrowed.len() {
            1 => Ok(narrowed.into_iter().next().expect("length checked")),
            0 if platform.is_some() => {
                let mut have: Vec<String> = hits.iter().map(|r| r.platform.clone()).collect();
                have.sort_unstable();
                have.dedup();
                Err(Error::NoSuchImage(format!(
                    "{want} for {prefer}. The store holds it for {}",
                    have.join(", ")
                )))
            }
            0 if hits.len() == 1 => Ok(hits.into_iter().next().expect("length checked")),
            _ => {
                let mut have: Vec<String> = hits.iter().map(|r| r.platform.clone()).collect();
                have.sort_unstable();
                have.dedup();
                Err(Error::Usage(format!(
                    "{want} names {} images in this store, for {}. podvm will \
                     not pick one by position: name the platform with \
                     --platform, or the image by its digest",
                    hits.len(),
                    have.join(", ")
                )))
            }
        }
    }

    // ------------------------------------------------------------ the writes

    /// Record a pull. Replaces the record for the same repository, tag **and
    /// platform**, because a moving tag is the normal case.
    ///
    /// ⛔ **The platform is part of the key and that is a multi-architecture
    /// decision.** `alpine:latest` for `linux/amd64` and for `linux/arm64` are
    /// two different images that share one name, and keying without the
    /// platform means the second pull silently deletes the first: the record
    /// goes, the blobs are collected, and a caller who pulled both has one.
    /// podman keeps both and so does podvm. `Store::find` is where the
    /// resulting ambiguity is resolved, by name and never by position.
    pub fn put_record(&self, record: Record) -> Result<()> {
        let guard = self.lock()?;
        self.put_record_locked(record, &guard)
    }

    /// [`Store::put_record`] for a writer (`pull`, `load`, `import`): the
    /// record is written only where each blob that it names is in the
    /// store, checked under the index lock (TODO/image.md T-2068).
    ///
    /// ⛔ A writer commits each blob before its record, and a blob that
    /// it found in the store is a blob of another record. An `rmi` or an
    /// `image prune` of that record in between removes the blob, as no
    /// record names it for this writer yet. [`Store::delete`] takes the
    /// same lock, so after this check each blob stays: the record that
    /// names it is in the index.
    pub fn put_written(&self, record: Record) -> Result<()> {
        let guard = self.lock()?;
        for b in record.blobs() {
            let d = Digest::parse(b)?;
            if !self.has_blob(&d) {
                return Err(Error::Store(format!(
                    "the blob {b} of {} is not in {}: an `rmi` or a prune of another \
                     image that shares it removed it after this command found or wrote \
                     it, so no record is written. Run the command again",
                    record.name(),
                    self.root.join(BLOBS).display()
                )));
            }
        }
        self.put_record_locked(record, &guard)
    }

    /// TODO/image.md T-2104: keep the unpacked bytes that `inspect` measured
    /// in each record of the manifest `manifest_digest`. A reader calls it,
    /// so a failure is the reader's to ignore; a record that a writer
    /// removed in between stays removed.
    pub fn set_unpacked(&self, manifest_digest: &str, bytes: u64) -> Result<()> {
        let _guard = self.lock()?;
        let mut index = self.read_index()?;
        let mut changed = false;
        for r in index
            .images
            .iter_mut()
            .filter(|r| r.manifest_digest == manifest_digest && r.unpacked_bytes != Some(bytes))
        {
            r.unpacked_bytes = Some(bytes);
            changed = true;
        }
        if changed {
            self.write_index(&index)?;
        }
        Ok(())
    }

    /// The write of [`Store::put_record`], under the index lock `_guard`.
    /// TODO/cli.md T-2263 (QA-B46-05): the platform in its normal form,
    /// and the replacement by [`same_record`], so a load of an image that a
    /// pull wrote (or the reverse) replaces its record and adds none.
    /// Where the record that it replaces names the same manifest, a record
    /// that knows only its manifest (a load) keeps the digest of the index
    /// (`RepoDigests` stays true), and a platform with no variant keeps
    /// the variant of the index (`linux/arm` of a config, `v7` of a pull).
    fn put_record_locked(&self, mut record: Record, _guard: &Lock) -> Result<()> {
        record.platform = normal_platform(&record.platform);
        let mut index = self.read_index()?;
        index.podvm_store = INDEX_VERSION;
        let same =
            |r: &&Record| same_record(r, &record) && r.manifest_digest == record.manifest_digest;
        if let Some(old) = index.images.iter().find(same).cloned() {
            if record.digest == record.manifest_digest {
                record.digest = old.digest;
                record.digest_media_type = old.digest_media_type;
            }
            if crate::platform::Platform::parse(&record.platform).is_ok_and(|p| p.variant.is_none())
            {
                record.platform = normal_platform(&old.platform);
            }
        }
        index.images.retain(|r| !same_record(r, &record));
        index.images.push(record);
        self.write_index(&index)
    }

    /// `podvm tag <src> <dst>`. The destination points at the same manifest
    /// digest; nothing is fetched and no blob is copied.
    pub fn tag(&self, src: &str, dst: &str) -> Result<Record> {
        let source = self.find_one(src)?;
        let target = Reference::parse(dst)?;
        if target.digest.is_some() {
            return Err(Error::Usage(format!(
                "{dst:?} names a digest. A tag is a name podvm assigns, and a \
                 digest is one the content assigns; the second cannot be set"
            )));
        }
        let record = Record {
            repository: target.canonical_repository(),
            tag: target.tag.clone(),
            pulled_at: clock::now(),
            ..source
        };
        self.put_record(record.clone())?;
        Ok(record)
    }

    /// `podvm rmi`. Removes the records a reference names and then every blob
    /// no surviving record reaches.
    ///
    /// ⛔ Refuses while a container holds the image, and says which.
    pub fn remove(&self, want: &str) -> Result<Removed> {
        let doomed = self.find(want)?;
        if doomed.is_empty() {
            return Err(Error::NoSuchImage(want.to_string()));
        }
        // ⛔ Invariant I4: the `in_use` check is inside `delete`, under the
        // index lock, and never here. This function used to make it and it was
        // stale by the time `delete` acted on it.
        self.delete(&doomed, Held::Refuse)
    }

    /// `podvm image prune`. Without `all`, only untagged records; with it,
    /// every record no container holds.
    pub fn prune(&self, all: bool) -> Result<Removed> {
        let doomed = self.prune_candidates(all)?;
        // ⛔ Invariant I4: what is held is decided under the lock, by `delete`,
        // and `Held::Skip` is what makes a held image a named skip here where
        // `rmi` refuses outright.
        self.delete(&doomed, Held::Skip)
    }

    /// The records `prune` would consider, before any hold or reference
    /// check. One home for the untagged/`all` filter, so the CLI's
    /// record-gate (TODO/image.md T-1322) and `prune` cannot disagree
    /// about the candidate set.
    pub fn prune_candidates(&self, all: bool) -> Result<Vec<Record>> {
        let mut doomed = Vec::new();
        for r in self.list()? {
            if !all && r.tag.is_some() {
                continue;
            }
            doomed.push(r);
        }
        Ok(doomed)
    }

    /// Delete records with the hold check under the index lock.
    ///
    /// ⛔ INVARIANT I4 lives here: `in_use` is decided under the same lock
    /// that guards the unlinks below, so a `hold` cannot be taken between
    /// the answer and the act. What this does NOT see is container
    /// records: `create` takes no hold, so a created container's
    /// reference is invisible to the lock. Callers that delete on behalf
    /// of a verb (TODO/image.md T-1322) gate records first with
    /// `podvm_supervise::referencing` and pass only the unreferenced
    /// remainder here; the hold check below stays the last word on
    /// running payloads either way.
    pub fn delete(&self, doomed: &[Record], on_held: Held) -> Result<Removed> {
        let _guard = self.lock()?;
        // ⛔ INVARIANT I4. Inside the lock, so a `hold` cannot be taken between
        // this answer and the unlinks below: `Store::hold` takes the same lock.
        let mut skipped = Vec::new();
        let mut kept = Vec::new();
        let before = self.read_index()?;
        for r in doomed {
            // TODO/cli.md T-2087 (OR-B40-01): a name of an image that another
            // record keeps goes as docker's untag does: the hold of a
            // container is on the image, and that stays. TODO/cli.md T-2261
            // (QA-B45-03): the image is the manifest of one platform. The
            // other platform of the tag has the digest of the index too, and
            // is not another name of this image.
            let other_name = before.images.iter().any(|o| {
                o.manifest_digest == r.manifest_digest && !doomed.iter().any(|d| same_record(d, o))
            });
            if !other_name && self.in_use(r)? {
                match on_held {
                    Held::Refuse => {
                        // OR-B40-01: the exit table gives 1 (cli-error) for
                        // an image that a container uses.
                        return Err(Error::Usage(format!(
                            "{} is in use by a running container and was not removed: \
                             remove the container first, or give the image another \
                             name and remove this one (TODO/image.md T-0204)",
                            r.name()
                        )));
                    }
                    Held::Skip => {
                        skipped.push(r.name());
                        continue;
                    }
                }
            }
            kept.push(r.clone());
        }
        let doomed: &[Record] = &kept;
        let mut index = self.read_index()?;
        // TODO/cli.md T-2261 (QA-B45-03): by the whole identity of a
        // record, so the other platform of the tag stays.
        index
            .images
            .retain(|r| !doomed.iter().any(|d| same_record(d, r)));

        // ⭐ Reachability over what SURVIVES, not over what was deleted. A blob
        // several tags share is kept while any of them remains, and computing
        // the doomed set instead would delete it with the first.
        let mut keep: Vec<String> = Vec::new();
        for r in &index.images {
            keep.extend(r.blobs().into_iter().map(str::to_string));
        }
        let mut freed_bytes = 0u64;
        let mut freed = Vec::new();
        for r in doomed {
            for b in r.blobs() {
                if keep.iter().any(|k| k == b) || freed.iter().any(|f| f == b) {
                    continue;
                }
                let d = Digest::parse(b)?;
                let path = self.blob_path(&d);
                // ⛔ One gate per action: every unlink this crate performs is
                // resolved against the store root first.
                let resolved = contain::within(&self.root, &path)?;
                if let Ok(meta) = std::fs::metadata(&resolved) {
                    freed_bytes += meta.len();
                }
                match std::fs::remove_file(&resolved) {
                    Ok(()) => freed.push(b.to_string()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => freed.push(b.to_string()),
                    Err(e) => return Err(Error::io(resolved.display().to_string(), e)),
                }
            }
            // TODO/cli.md T-2087 (OR-B40-01): the locks are keyed by the
            // image, not by the name. Where a surviving record names the same
            // image, they stay: the untag of a second name removed the lock
            // that a running container held, and the image then read as not
            // in use.
            if index
                .images
                .iter()
                .any(|o| o.digest == r.digest || o.manifest_digest == r.manifest_digest)
            {
                continue;
            }
            let lock = self.image_lock_path(r)?;
            if lock.exists() {
                let resolved = contain::within(&self.root, &lock)?;
                let _ = std::fs::remove_file(resolved);
            }
            // ⛔ The fill lock belongs to a copy that writes a cache, not to a
            // payload, and this removal does not wait for it (`hold_fill`). Its
            // file goes with the image so nothing of a removed image stays.
            let fill = self.image_fill_lock_path(r)?;
            if fill.exists() {
                let resolved = contain::within(&self.root, &fill)?;
                let _ = std::fs::remove_file(resolved);
            }
            // ⭐ The extraction lock goes with the image, as the payload lock
            // does: an extraction of this digest that starts after the removal
            // would otherwise wait on a file of an image that is gone.
            let extract = self.image_extract_lock_path(r)?;
            if extract.exists() {
                let resolved = contain::within(&self.root, &extract)?;
                let _ = std::fs::remove_file(resolved);
            }
        }
        self.write_index(&index)?;
        Ok(Removed {
            untagged: untagged_names(doomed, &index.images),
            deleted: freed,
            freed_bytes,
            skipped,
        })
    }
}
