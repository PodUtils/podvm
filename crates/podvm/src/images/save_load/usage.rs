//! The usages of `podvm save`, `load` and `import` (TODO/image.md T-1320).

pub const SAVE_USAGE: &str = "\
usage: podvm save [--output FILE] [--platform P] <image>

  -o, --output F  write the tarball to F instead of stdout. `-o -` is
                  stdout (docker writes a file with the name `-`).
  --platform P    the record of platform P (OS/ARCH[/VARIANT]) where the
                  image has more than one (TODO/image.md T-1841).

  Write one image as an OCI-layout tarball: oci-layout, index.json and
  the blobs the record names, each verified on the way out. The tarball
  goes to stdout (or F); human chatter to stderr, so the stream composes.
  `podvm load` reads it back with every blob verified on the way in
  (TODO/image.md T-1320). One image for each tarball, where docker save
  takes more. `docker load` refuses this tarball: it is not docker's
  archive (no manifest.json; TODO/cli.md T-2260).

  With -o, the tarball is written to a new file beside F and renamed to F
  at the end, so a failed save leaves no part of a tarball at F; a device
  or a pipe at F is written directly (TODO/cli.md T-2261). The rename
  replaces the file at F: F gets mode 0600 (as docker gives), a hard
  link to the old F keeps the old bytes, and a symbolic link at F becomes
  a regular file (the target of the link stays as it was). SIGTERM,
  SIGHUP and SIGINT remove the new file; SIGKILL leaves it beside F, as
  .podvm-save-RANDOM.partial (TODO/cli.md T-2263).

  With no -o, stdout must be open for writing: a stdout that was closed
  when podvm started is refused (`stdout is closed; give -o FILE`), and a
  write that stdout refuses fails the save.

  Exit codes:
    0    the tarball is written
    1    the image is not in the store, a blob of it is missing or
         damaged, or the output (F or stdout) cannot be written or is
         closed
    125  the store cannot be read, or a flag is not valid
";

pub const LOAD_USAGE: &str = "\
usage: podvm load [--input FILE]

  -i, --input F   read the tarball from F instead of stdin.

  Read an OCI-layout tarball `podvm save` wrote: every blob is hashed
  against its descriptor before it is committed, and the record is
  registered under the tarball's own ref-name annotation. A tarball whose
  bytes changed in transit is refused the way a bad pull is
  (TODO/image.md T-1320), and a refused tarball leaves no blob in the
  store: the blobs that the load added go again (TODO/cli.md T-2261).
  One image for each tarball, and only the OCI
  layout: the archive of `docker save` (manifest.json, repositories) is
  refused by its first entry that is not of the layout. A tool that
  converts the formats (skopeo copy docker-archive:... oci-archive:...)
  or a registry moves such an image (TODO/cli.md T-2260).

  Exit codes:
    0    the image is loaded
    1    the tarball cannot be read, or it is refused
    125  the store cannot be read or written, or a flag is not valid
";

pub const IMPORT_USAGE: &str = "\
usage: podvm import <rootfs.tar> [REPOSITORY[:TAG]]

  Build a runnable record from a plain rootfs tar: the tar becomes the
  image's only layer, and the config and manifest are synthesized around
  its digest. A compressed file is refused by name, because the record's
  media type promises a plain tar. Unnamed imports are recorded as
  `imported:latest` through `Reference::parse`'s own central default
  (TODO/image.md T-1320).
";
