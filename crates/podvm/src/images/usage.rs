//! The usage text of `podvm inspect`.

pub const INSPECT_USAGE: &str = "\
usage: podvm inspect [--format T] [--verbose] [--podvm-tier incus] <image> [image...]

  Fields: .Id .Digest .RepoTags .RepoDigests .Architecture .Os .Created
          .Platform .Size .UnpackedBytes .Store .Layers .RootfsPath .Extracted
          .Exec.Mode .Exec.Shares
          .Config.Env .Config.Cmd .Config.Entrypoint .Config.WorkingDir
          .Config.User .Config.Labels .Config.ExposedPorts
          .Config.StopSignal .Config

  note: a field has docker's type. A list, a map, a number and a boolean
    are those in `{{json .X}}`, and `{{.X}}` prints them as Go does:
    `[a b]`, `map[k:v]`, a dash for null. `--format` reads the fields
    that plain `inspect` prints (T-2060), and `.` is that document. The
    language is that of `podvm images --help`, with no `table`.

  note: .Size is the compressed bytes in the store. .UnpackedBytes is the sum
    of the sizes of the regular files of the layers after whiteouts and
    replacements, each inode once: the bytes of the unpacked root file
    system. `pull`, `load` and `import` keep it in the record; `inspect`
    measures an older record from its layers. Null (a dash in a template)
    where podvm cannot tell; `--verbose` says why on stderr (T-2104).

  note: .Config.* is what the image DECLARES, read through the stored
    config digest with docker's key names and null where the image omits
    a field. It sits beside what podvm applied; the two are never
    merged silently (TODO/cli.md T-1417). docker prints an empty string
    or map[] for an omitted .Config.User, .Config.StopSignal and
    .Config.ExposedPorts; podvm prints a dash, so that an empty value and
    an omitted one stay apart (T-2261).

  note: inspect checks the config blob against its digest, as run does.
    A blob that is gone or that holds other bytes gives one line and exit
    125; `podvm verify` names each blob, and `images` marks the image on
    stderr (T-2261).

  note: .RootfsPath is where the rootfs WOULD be. .Extracted says whether it is
    there; `podvm extract` is what puts it there.

  refused: .Exec.* is what `podvm exec` against this image WOULD be, not a property
    of the image. It is a fresh chroot re-entry sharing only the filesystem
    (TODO/enter.md T-0505), and a caller reads it rather than assuming
    docker's namespace entry.

  A container: .Id .Name .Image .State .Status .Pid .ExitCode .Created
    .Path .Args .StartedAt .FinishedAt .Rung .Tier .Labels .Command
    .Config (with .Config.Env .Config.Cmd .Config.Entrypoint .Config.Image
    .Config.WorkingDir .Config.Labels .Config.User .Config.Tty
    .Config.Hostname), and docker's .State.Status
    .State.Running .State.ExitCode .State.Pid .State.StartedAt
    .State.FinishedAt .Mounts (each -v; [] for none) .HostConfig.Binds
    .HostConfig.Tmpfs (T-2108), .HostConfig.Memory (bytes) and
    .HostConfig.NanoCpus of a guest of the machine tier, null for a
    container (T-2309). .State alone is the word (created, running,
    exited, dead); the JSON gives State as docker's object, with null for
    an exit code that does not exist yet. .Name has docker's leading /
    (ps --format {{.Names}} has none). .Config.Entrypoint is the
    --entrypoint or the image's, .Config.Cmd the command or the image's
    Cmd, as docker splits them; null where there is none (T-2260).
    .Path is the first word of the entrypoint and the command, .Args the
    rest ([] for none). .Config.User is the -u value as given, else the
    image's User, else the empty string. .Config.Tty is -t. .Config.Hostname
    is the --hostname of the run; with none, the payload sees the name of
    the host, and inspect gives that name, not docker's short container id
    (T-2261). A container of an older podvm gives docker's empty values.
    The template function printf is not read (refused by name).

  An instance of the incus tier: .Id .Name .Image .State .State.Status
    .State.Running .State.ExitCode .Status .Running .ExitCode .Created
    .Cmd .EnteredRung .CpuSeconds .PeakMemoryBytes .OomKills
    .RootDiskBytes .RootDiskLimitBytes. A stopped instance gives the usage
    that its init wrote at the end of its command; the root disk (the bytes
    in use and the quota) is a value of a running instance only. A dash is
    a value that is not known, and --verbose says why.

  Without --format, one JSON array, as docker prints.
";
