//! The usages of `podvm save`, `load` and `import` (TODO/image.md T-1320).

pub const SAVE_USAGE: &str = "\
usage: podvm save [--output FILE] [--platform P] <image>

  -o, --output F  write the tarball to F instead of stdout.
  --platform P    the record of platform P (OS/ARCH[/VARIANT]) where the
                  image has more than one (TODO/image.md T-1841).

  Write one image as an OCI-layout tarball: oci-layout, index.json and
  the blobs the record names, each verified on the way out. The tarball
  goes to stdout (or F); human chatter to stderr, so the stream composes.
  `podvm load` reads it back with every blob verified on the way in
  (TODO/image.md T-1320). One image for each tarball, where docker save
  takes more. `docker load` refuses this tarball: it is not docker's
  archive (no manifest.json; TODO/cli.md T-2260).
";

pub const LOAD_USAGE: &str = "\
usage: podvm load [--input FILE]

  -i, --input F   read the tarball from F instead of stdin.

  Read an OCI-layout tarball `podvm save` wrote: every blob is hashed
  against its descriptor before it is committed, and the record is
  registered under the tarball's own ref-name annotation. A tarball whose
  bytes changed in transit is refused the way a bad pull is
  (TODO/image.md T-1320). One image for each tarball, and only the OCI
  layout: the archive of `docker save` (manifest.json, repositories) is
  refused by its first entry that is not of the layout. A tool that
  converts the formats (skopeo copy docker-archive:... oci-archive:...)
  or a registry moves such an image (TODO/cli.md T-2260).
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
