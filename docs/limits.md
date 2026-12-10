# Current limits

This page records constraints and unproved behavior.
A historical success applies to its captured revision and conditions.
Read [PROGRESS](../TODO/PROGRESS.md) for current verification.

## Host and payload

- A chroot changes paths. It does not provide process or network isolation.
- The namespace rung opens the parts that `podvm man`, ISOLATION, names
  for each shape of a run (T-2053). `podvm probe` states the parts of a
  foreground `run` of its caller, of an image with a `/proc` (T-2070).
- A word of the payload (the command, its arguments, an `-e` value) that
  is not UTF-8 reaches the payload as its bytes on each rung of this host
  (T-2087). The machine, pvm, incus, runsc and unkernel tiers and a
  Windows guest hand the payload on as JSON text: they refuse such a word
  with exit 125 and one line that names the tier. The entry with no
  chroot and a forced rung (`PODVM_MODE`) resolve the program as a UTF-8
  path: they refuse a program name that is not UTF-8 (126 and 125). podvm
  refuses a flag, a value or the image name that is not UTF-8 with exit
  125 and one line that names its position.
- The payload of `run`, `start`, `restart` and `exec` gets the umask
  0022, as docker's, whatever the caller's umask is (T-2180). A file
  that podvm makes on the host for such a verb (`--report`) takes the
  same umask. The machine
  tier gives the umask of the guest.
- A host can refuse `pivot_root` on the namespace rung with EPERM. The
  known cause is a container under Docker's default seccomp profile: it
  has no entry for `pivot_root`, so it refuses the call even with
  `--cap-add SYS_ADMIN` (`colab.yml` run 48283782347). `--security-opt
  seccomp=PROFILE`, with a profile that allows `pivot_root`, lifts it. The
  Colab runtime of PodUtils/podvm#798 allowed the call.
  A payload of host uid 0 then exits 125 with `a payload of uid 0 needs the
  pivot and the lock of the namespace rung, and the namespace rung refused
  at pivot_root into the root (EPERM (1)); it does not run on the chroot
  rung`. This is by design: pod-enter refuses the chroot fallback for such a
  payload, because a uid 0 payload on a plain chroot can leave the tree
  (podcrates T-1637; T-2105, T-2106). To run there, run the payload as a
  user with no root (`--user 1000`, or the user of the image), or use
  another rung such as `--podvm-tier=machine`. podvm asks pod-enter for a
  better path (COORD-325, podvm#809).
- A userland entry retains the host root and shared host resources.
- On the userland rung the payload runs with the caller's uid, not
  uid 0: an image that names no user prints `uid=1000 gid=0(root)` for
  `id` there, where docker gives `uid=0(root)` (T-2261, QA-B45-07). The
  namespace rung gives uid 0 of its user namespace.
- Where `podvm-init` is PID 1 of the run, the payload is not PID 1. A
  signal that the payload has no handler for (`kill -s USR1`) then takes
  its default action and can end the run, where docker's PID 1 ignores it
  (T-2261, QA-B45-16).
- A static x86_64 payload on a host that denies chroot runs on the
  native-static rung (T-1652): Syscall User Dispatch (Linux 5.11) gives
  each of its system calls to podvm, which resolves each path in the
  image with `openat2(RESOLVE_IN_ROOT)`. `/proc`, `/sys` and `/dev` are
  the host's, and `/proc/self/exe` names the guest program. Threads,
  `fork`, `vfork` and `execve` keep the rung; an `execve` of a dynamic
  program maps the image's interpreter beside it (T-1731), and podvm
  drops its own interposer from `LD_PRELOAD` there. A static child of a dynamic program on the
  loader family enters the same rung through podvm (T-1724). A volume
  (`-v HOST:GUEST`) is a host directory descriptor of the handler: a path
  under GUEST resolves in HOST with `RESOLVE_IN_ROOT` there, so `..` stays
  in the volume; `:ro` and `--read-only` are refused on the rung (T-1724). Where the kernel refuses the `prctl`, the payload
  refuses at 125, because its absolute paths would resolve on the host
  (T-1648). Under `--unsafe-host-paths` it runs from a staged memfd with
  the host root. It then reads its own exe as the staged memfd path, so a
  self-locating runtime cannot resolve itself there.
- No rung rewrites the `syscall` instructions of a payload into a call
  through page 0 (zpoline, lazypoline, Secpoline, K23, LKL's
  `liblkl-zpoline.so`). `cap_mmap_addr()` asks for `CAP_SYS_RAWIO` in the
  initial user namespace for an address under `vm.mmap_min_addr` (Linux
  v6.18 `security/commoncap.c`, lines 1459 to 1471), and root of a user
  namespace does not have it (T-2163). A kernel with
  `kernel.syscall_user_dispatch=0` refuses each new arm of Syscall User
  Dispatch: the native-static rung and the syscall tier then exit 125, also
  in a child (T-1648, T-2160).
- A userland grandchild that execs a dynamic ELF or a `#!` script enters
  through the image's own loader or interpreter, resolved inside the
  rootfs (T-1646). `fexecve`, `execveat` with flags, `system()` and
  `popen()` take the same route (T-1703). A `memfd` enters through
  `/proc/self/fd/N`, so the started program keeps that descriptor. A
  child ELF of another machine or class (also i386) fails its exec with
  `ENOEXEC` and one line.
- A Unix socket path takes the path table (T-1710), also through `-v`. A
  socket whose host path is longer than 108 bytes binds as
  `/proc/self/fd/N/NAME`; the process that bound it reads its guest name
  back, and another process reads that kernel name.
- A raw call through libc's `syscall()` takes the path table, so libuv's
  `statx` resolves inside the rootfs (T-1697). A raw call with a path that
  the table cannot map, and `io_uring_setup`, answer `ENOSYS`. A program
  that issues the `syscall` instruction itself (a static program, Go,
  liburing) passes the interposer (T-1652).
- `--tmpfs GUEST:size=N` is a tmpfs in memory of N bytes on the
  namespace rung, for `run`, `run -d` and `create` (T-1968). A write past
  N fails with `ENOSPC`, `exec` sees the mount of the run, and `inspect`
  (`.Tmpfs`) and `--report` name it as memory. The chroot rung, the
  userland rung, a rung that `PODVM_MODE` forces, the init of the image
  and the syscall tier (other than its `/tmp`) refuse it by name with
  125. podvm never gives a directory with no limit in its place. A
  `--tmpfs` with no `size=` (or `size=0`) is a tmpfs mount on the namespace
  rung too, of half the memory of the machine (the default of the kernel),
  so `/proc/mounts` and `df` name a tmpfs (T-1952). It stays a directory of
  a foreground run where the run enters another rung, where `ro` marks it,
  and where a volume is under or over it; that directory is
  `STORE/tmpfs/run-RANDOM/N`, one for each run, and `/proc/mounts` names
  the filesystem of the store there. A `--tmpfs` at the guest path of a
  `-v`, or at a file of the image, is refused by its flag with 125. The
  option `mode=M` (octal, up to 7777) is the mode of that directory, and
  the mode of the root of a mount with `size=` (OR-B38-16, T-2070). A
  mount with no `mode=` has the mode 1777 of the kernel. The cap of `/tmp`
  on the syscall tier has the mode 1777 only, and refuses each other mode
  by name.
- With `-it`, the pty of `run` and `exec` is the controlling terminal of
  the payload, and the payload leads a session of its own, as in docker
  (T-2171, `Fds::ctty` of pod-enter): measured on the namespace rung of
  root and of a user, with `exec` into a `run -d`, and on the userland
  rung of a host with no user namespace. A job-control shell then has
  `/dev/tty`, Ctrl-C goes to its foreground job, and Ctrl-Z stops that
  job. With `-t` and no `-i`, the pty is the controlling terminal of no
  process: an interactive shell turns job control off, and Ctrl-C of the
  caller's terminal reaches the process group of podvm and the payload.
  A run with the init of the image gives its command a pty of its own
  (below). `-i` with `-t` needs a terminal on stdin, as in docker: with a
  pipe or a file there, `run` and `exec` print "the input device is not a
  TTY" and exit 1 before any pull or start (T-2070, decision C35). Give
  `-i` with no `-t` to pipe input, or put a pty in front (`script -qec`).
- On the namespace rung a volume (`-v HOST:GUEST`) is a bind mount:
  `/proc/mounts` lists it, and `/proc/self/mountinfo` names the host path
  (T-1920). On the userland rung a volume, `--tmpfs` and `--read-only` are
  a path rewrite of the loader family, not a mount (T-1653); on the
  namespace rung `--read-only` is a mount (T-2108, below). A run with
  one of them takes that family also where chroot works (T-1761). A write
  lands in HOST. A static program or a raw `syscall` instruction sees
  the image path, and `/proc/mounts` does not list the volume. Where the
  loader family cannot take the payload (a static program, a foreign
  image), podvm prints why and refuses the volume on the chroot rung; it
  refuses one on the memfd family too. A working directory or a first program in a volume resolves
  through the same table, to the file of the volume.
- The mounts of the namespace rung (T-2105). A foreground `run` of a user
  with no root, `exec` into it, `run -d`, `create` and `start` with an
  overlay volume, and each verb of uid 0 of a user namespace of one id run
  the payload in a user namespace under the one that made the mounts: a
  remount of a volume, of `/proc` or of a sized tmpfs, and an unmount, fail
  with `EPERM`. `run -d`, `create` and `start` of a user with no root and
  with no overlay volume and no `--read-only` (T-2108), each verb of root, and a foreground run with the
  subordinate range (T-1911) do not: there the payload can remount a `:ro`
  volume writable and change the host file. On each path the rung enters
  the tree with `chroot`, and a payload of uid 0 can leave it and open host
  files with the rights of its ids. `--podvm-confine` holds against both
  (Landlock).
- `-v HOST:GUEST:overlay` (T-2101) holds on the namespace rung only, also
  with `run -d`, `create` and `start`: HOST, a directory, is the read-only
  lower layer of an overlayfs mount on GUEST, in a user namespace
  (`userxattr`, Linux 5.11). Each write, `chmod`, `unlink` and `rename`
  goes to the upper layer in `<store>/trees/<id>/overlay/<n>/`, beside the
  rootfs, and a whiteout there hides a removed file of HOST; `rm`, and the
  end of `run --rm`, remove it with the tree, and a stop and a `start` keep
  it, as docker keeps the layer of a container. pid 2 of a foreground run
  mounts it; the launcher of a detached run enters a user and a mount
  namespace of its own and mounts it there before the entry of pod-enter,
  whose `Plan::volumes` (podcrates `v0.85.0`) has no overlay. A lower file whose owner the
  user namespace does not map (a file of root on a host where the caller
  has no root, or of another user) can be read, and a write, `chmod` or
  `rename` of it fails with `EOVERFLOW` ("Value too large for data type",
  os error 75) at the copy-up, in the payload and not at the start of the
  run (T-2108, OR-B42-05). podvm does not walk the lower tree at the start
  and does not refuse such a tree, because a lower tree that the payload
  only reads (a copy of `/usr`) is a normal use; a file of the caller maps
  and copies up. To change such a file, copy it into a lower tree that the
  caller owns. No other volume may be at, over or under
  GUEST, and GUEST may not be at or under `/tmp`, `/dev`, `/proc` or
  `/sys`, where the rung mounts its own file systems after the volumes.
  HOST and the store must not hold each other. The userland rung (the path
  table cannot hold a copy-up layer), the native-static rung, the syscall
  and emulate tiers, the machine, incus and runsc tiers,
  `--podvm-init=image`, a foreground run of uid 0 and `PODVM_USERNS=0`
  refuse it by name at 125, never with a writable fallback. An `exec` that
  does not join the running unit refuses it too. `system info --format
  '{{json .VolumeOverlay}}'` gives `{"held":B,"rungs":["namespace"]}`.
  Under `--podvm-confine`, a `write=` and an `exec=` rule of GUEST hold on
  the merged view (experiment 485).
- podvm writes no file of its own into a volume (T-2072). A volume over a
  path that podvm completes (`/etc`, `/etc/ssl`, `/dev`) hides the
  fixups there: with `-v DIR:/etc` the payload gets no `hosts`,
  `hostname` or `resolv.conf` of podvm, where docker binds its own over
  the volume, and with `-v DIR:/dev` no device node. `--verbose` names
  each fixup that a volume covers.
- On the userland rung, `:ro` and `--read-only` are a read-only layer of
  the same interposer (T-1655): a write through libc under a read-only guest path fails with
  `EROFS`, and `/dev` stays writable. The layer reads a host path of a
  volume or of the rootfs (`PODVM_MAPS` names them) by its guest path, and
  the path that a link reaches, so such a write fails the same way
  (T-2040). A host path of the rootfs resolves its links from the
  rootfs, and `..` stops there (T-2045). A raw `syscall` instruction passes
  the layer. Each entry with no interposer table refuses both by name.
- `--read-only` on the namespace rung (T-2108): where the probe selects
  the namespace rung and podvm owns the mount namespace of the entry (pid
  2 of a foreground run of a user with no root; a foreground run of uid 0,
  which opens a mount namespace of its own; the launcher of `run -d`,
  `create` and `start`, as for an overlay volume), the root is a bind of
  the tree remounted read-only. A write to it fails with `EROFS`, also by a
  raw `syscall` instruction. `/tmp` (the tmpfs of the rung), each
  `--tmpfs`, each volume with its own mode, and `/dev` of the tree stay
  writable. Docker differs at `/tmp`: with `--read-only` it gives a
  read-only `/tmp` where no `--tmpfs /tmp` is given. On the paths that
  T-2105 locks (a foreground run of a user with no root and `exec` into
  it, `run -d`, `create` and `start` of such a user, and each verb of uid
  0 of a user namespace of one id), a remount of `/` writable fails with
  `EPERM`, also in a mount namespace of the payload. Each verb of root
  stays open: its payload can remount `/` writable and write the tree of
  its container, which `rm` removes (experiment 490). An `exec` that does
  not join the running unit refuses by name; an `exec` that joins makes
  the same read-only root in a mount namespace of its own first, so that
  an entry of pod-enter after a refused join (uid 0 of a user namespace
  of one id) lands on it too, with no `--tmpfs` of the run. The root of
  `/` in `/proc/self/mountinfo` names the host path of the tree. Each other
  run (`PODVM_USERNS=0` of a user with no root, a forced launch rung,
  `--podvm-init=image`, the syscall and emulate tiers, a host where the
  probe selects another rung) keeps the read-only layer of the
  interposer, with its limits (the item above). The cost is within the
  noise of the host (experiment 490, an estimate).
- `--podvm-volume-base DIR` on the loader family (T-1972): at the start,
  each volume under DIR must open under it as a directory with no
  symbolic link (else exit 125 and one line). At each path call of libc
  in such a volume, the interposer opens the volume and the rest of the
  path under DIR again with `openat2(RESOLVE_BENEATH |
  RESOLVE_NO_SYMLINKS)`, and the call takes that descriptor
  (`/proc/self/fd/N`) until it returns. Before that, the walk of T-1725
  resolves each link of the path in guest names, also a link that the
  host makes in the volume after the start: an absolute target names a
  place of the image or of a volume, not of the host (T-2040). So a link
  that the host makes between the walk and the call gives the call
  `ELOOP` and one line, and no link gives a file out of DIR. No descriptor stays open between two calls. An exec
  route, `dlopen`, `glob`, the `ftw` family, `openat2` and `mount` of the
  payload, and a socket address get the check only: the same opens, then
  the host path, so a link that the host makes in the short time between
  the check and the call still moves them. A raw `syscall` instruction
  passes the interposer, as above.
- Interposition covers cooperative library calls, without a security boundary.
- The embedded interposer pair is x86_64 and aarch64, and each of those two binaries embeds the objects of its own machine (T-1721). Other payload architectures need another execution path.
- A foreign architecture needs qemu-user. podvm takes, in this order: a
  `binfmt_misc` registration of the host with the flag `F`; the kernel of
  the host, for a 386 image on an amd64 host whose kernel runs 32-bit
  programs (podvm executes a probe program of 96 bytes to know it); a
  registration of a static qemu-user in a user namespace of podvm (Linux
  6.7 or later; the host's registrations do not change): pid 2 of a
  foreground `run` of a caller that is not root registers it in podvm's
  own user namespace, and the namespace rung registers it in the user
  namespace of the run for `run -d`, `create` and `start`, and for root of
  the host; a registration of the host with no `F`, whose interpreter
  podvm copies into the container's tree; the emulate tier, for a
  foreground `run`; else a refusal that names each step. One line on
  stderr names the step that serves the run. The qemu-user is
  `qemu-ARCH-static` or `qemu-ARCH` of `PATH`, else the static qemu-user
  11.1.3 of PodUtils/podos that `pod-services` pins by SHA-256,
  fetched once into `<store>/tools/qemu-user/`.
- A run whose qemu-user the namespace rung registers shows its
  `binfmt_misc` instance read-only on `/proc/sys/fs/binfmt_misc` of the
  tree. That mount holds the registration after the pivot, so the tree
  needs a proc: with no proc, the run stops with one line before the
  payload starts (T-2219).
- A pidfd addresses a direct child. The launcher, and podvm for a foreground
  run, is the child subreaper of the payload's tree and kills each
  descendant at the end (T-1708); a process that reparents above it stays
  out of reach. In the PID namespace of a foreground run of a user with no
  root, podvm is no subreaper: PID 1 of the namespace reaps each orphan at
  once, and the end of the run kills each process of the namespace.
- podvm waits for each process that it starts, except the processes that
  outlive the verb by design: the launcher of `run -d` and `start`, the
  fill of a spare tree, and PID 1 of the namespace of a foreground run
  while that fill runs. The init or the subreaper of the caller reaps
  them; an init that reaps late shows them as zombies until then.
- A denied terminal operation produces a named refusal.
- Host CA completion changes payload trust data and can be disabled.
- `--network none` and `--network bridge` are refused with 125: the
  namespace rung opens no network namespace of its own, so a payload there
  shares the network of the host and has no way to run with no network
  (QA-B44-02; T-2113, PodUtils/podvm#714). The machine tier with
  `--podvm-net none` has no network.
- `--network broker` (T-1665) holds a payload to an egress broker of the
  run: on the syscall tier the handler refuses each `connect` but the
  broker's, and on the machine tier the guest network is restricted
  (`restrict=on`) to a forward to the broker, with `ipv6=off` where the
  QEMU takes it (one line names a QEMU that does not; T-2113). Each other
  rung refuses it. A payload that ignores the proxy variables is refused,
  not served through the broker.
- `isolation_grade` (T-2113, PodUtils/podvm#714) is in `podvm probe
  --json` (the rung that a run with no tier flag enters, and
  `tiers.machine.isolation_grade` for each NIC), in `--report` and in
  `podvm inspect` (`IsolationGrade`). Each host rung is
  `cooperative_only`: the namespace rung opens no network and no IPC
  namespace and has no seccomp filter yet (asked of pod-enter), and
  runsc runs rootless with the network of the host (gVisor refuses
  `--network=sandbox` with `--rootless`). A guest of the machine tier has
  the grade of its accelerator (`hardware_vm` under hardware KVM,
  `emulated_vm` under TCG) only with `--podvm-net none` or `--network
  broker`; with the default NIC it reaches the addresses of the host
  (T-2283) and is `cooperative_only`.
- `--podvm-tier=syscall` (T-1657) runs an x86_64 program of the image
  on the native-static rung (a dynamic one with the image's interpreter,
  T-1731), and the handler also answers `uname` with the
  release `6.1.0-podvm-syscall`, gives `/tmp` as a directory of the run
  with a cap (`--tmpfs /tmp:size=`, 256 MiB by default; a write over it
  fails with `ENOSPC`), and names guest paths in the links of
  `/proc/self`. The entries of other processes in `/proc` are the
  host's. The cap counts the writes of a descriptor opened under `/tmp`;
  a write through `mmap`, `sendfile`, `splice` or `copy_file_range`, and a
  rename into `/tmp`, are not counted. `run -d` and `create` keep the
  tier (T-1935): the `/tmp` of a container is the `/tmp` of its own tree,
  with the same cap, and `rm` removes it; `exec` in such a container
  enters the tier, and `inspect --format '{{.Tier}}'` gives `syscall`.
  The tier sees each raw `syscall` instruction of a dynamic program (Rust's
  `rustix`, Go), which the loader family does not. The handler shares the payload's address space, so
  the tier is a compatibility layer, not a boundary.
  A `-v` of one file is a volume of one file (T-2001): the file opens with
  no `O_DIRECTORY`, and a call on its parent reaches the host file in its
  host directory. A path under it is `ENOTDIR`, and `unlink` or `rename`
  of it is `EBUSY`, as of a bound file; `:ro` refuses a write. The entry
  of the tier lays the strings of `argv` and of the environment in one
  block in rising order, as the kernel does, so that libuv can take
  `argv[0]` to the end of the last argument as the room of the process
  title: `npm` and `npx` of `node:22-slim` run on the tier. A listing of
  `/` does not name a volume whose guest path the image lacks.
- `--podvm-tier=runsc` (T-1729) needs a host that grants user
  namespaces; otherwise it refuses by name. It runs the `runsc` of
  `PODVM_RUNSC`, else of `PATH` (with its `gvisor-bin/` sidecars), else
  the pinned gVisor of the store, which podvm fetches once (T-2009). A
  fetch that fails refuses by name. It serves a foreground `run`
  only, with no terminal, and no `--timeout`,
  `--tmpfs`, `--network broker` or `--podvm-confine`. `--user` takes a
  name or a number of the image, as runc resolves it, and the command gets
  the supplementary groups that the image gives that user (T-2280). With
  no `--user` and no `--podvm-init=image`, the command runs as uid 0 also
  where the image has a `USER`: the files of the tree keep the owners of
  the extraction there, so another uid could not write the files that the
  image gives it. The network is the host's. Where podvm runs as root, `runsc` keeps a mounted `null-netns`
  in `<store>/runsc/state`; unmount it before you remove the store. With
  `--podvm-init=image` the tier runs the init of the image as PID 1 of the
  sandbox (T-2007; [the init of an image](#the-init-of-an-image)). The
  init is root of the sandbox; the command runs as `--user`, else as the
  `USER` of the image (T-2280).
- `--podvm-tier=unkernel` needs `unkernel-oci` (`PODVM_UNKERNEL` or
  `PATH`; `tools/unkernel-oci/` with its `node_modules`). It
  runs a linux/arm64 image only (the default platform of the tier) in
  unkernel, a Linux kernel in WebAssembly with a JIT for aarch64, in a warm
  VM of the user that stays for the next run. `--podvm-mem` (256 MiB or
  more) and `--podvm-cpus` give the shape of the VM; a VM of another shape
  is a second daemon. Guest ASLR is off by default (`PODVM_UNKERNEL_ASLR`,
  T-2120): the JIT then reuses the code of each process of a build in the
  next one, 6 to 40 % of the time of a C build. It changes guest addresses
  only; `PODVM_UNKERNEL_ASLR=1` keeps it on, in a second daemon. The
  kernel is the bundle of the podos release `podos-20261204-30d303b`
  (ABI 5): at the first run, podvm fetches `unkernel.wasm`, `alpine.erofs`
  and `distros.json` (16 MiB) into one directory under
  `<store>/tools/podos-unkernel/` through `pod_release::tool` (T-2210),
  each file pinned by its SHA-256 and its length. The directory gets its
  name only after the last file passed its check. A file of another hash or
  length, a break after the tries, or a refusal of the host stops the run
  with one line and exit 125; a break keeps the partial file, so that the
  next run resumes it. `UNKERNEL_KERNEL_WASM` names another kernel, and
  podvm then fetches nothing. The VM boots with `kw.cache=build`
  (`PODVM_UNKERNEL_KWCACHE`, T-2120): 16 MiB of JIT caches for each vCPU, so
  that a build keeps more of its code compiled; `0` or `off` keeps the
  default sizes, `big` takes 32 MiB, and a VM of another setting is a second
  daemon. The runner runs on the static Node.js 26.14.0 of
  PodUtils/static-pkgs: at the first run, podvm fetches its archive (44 MiB,
  the pin of `pod-services` `static-pkgs-node`) into `<store>/tools/node/`,
  with the same refusals and exit 125; `UNKERNEL_NODE` names another node,
  and podvm then fetches nothing. An image with no `/bin/sh` runs: busybox
  `nsenter --root` of the VM starts the payload, with the environment of the
  image and `-e` only. SIGTERM, SIGHUP, the user signals, SIGALRM, SIGPWR,
  and SIGINT and SIGQUIT of `kill` to podvm go to the payload, and the exit
  code is the payload's. It serves
  a foreground `run` only, with no terminal,
  a numeric `--user`, and no `--timeout`, `--tmpfs`, `--network broker`,
  `--podvm-confine` or `--podvm-init`. A `-v` directory is a 9p mount; a
  `-v` file is a copy of at most 2 MiB. The root of the container is a
  9p share, and its server makes no FIFO and no socket node
  (PodUtils/podos#18). Thus `/tmp` is a tmpfs of the VM (mode 1777, at
  most half of the memory of the VM) where the image's `/tmp` is absent or
  empty, no `-v` names `/tmp` and no `--read-only` is given (T-2256): `mkfifo` and the jobserver of
  `make` work there. Where the image has files in `/tmp`, podvm keeps them
  as docker does: `/tmp` stays on 9p, one line says so, and a FIFO there
  fails ("Not supported"). A FIFO or a socket node in another directory
  of the root, or in a `-v` directory (also 9p), fails too.
  `--read-only` makes the root read-only, as docker does (T-2258): the
  runner mounts the volumes, then remounts the root read-only and checks
  it with a write before the payload starts. A write to the root, `/tmp`
  included, fails with `EROFS`; a `-v` directory stays writable unless it
  has `:ro`, and `/dev` and `/dev/shm` stay writable. Where the VM does not
  make the root read-only, the run ends with one line and exit 125, and the
  payload does not run.
  The ladder never selects the tier.
- Each container has its own rootfs (T-1709): `run` and `create` copy
  the extracted image into `<store>/trees/<id>/`, and completion and the
  payload write only in that copy. A write in one container is not read
  by another container or by a later run. The copy is a `FICLONE` of each
  file where the store's filesystem supports it (XFS, btrfs), else a
  kernel copy of the bytes. The cost on the cloud host (experiment 430):
  alpine 3.20, 7.4 MiB, 12 to 114 ms by copy on ext4 and 5 ms by
  `FICLONE` on XFS; golang 1.24.7-bookworm, 814 MiB, 2.3 to 7.9 s by copy
  (two runs, the second on a loaded host) and 0.8 s by `FICLONE`. A copy uses the disk of the image again, a clone
  does not. `rm` and `--rm` remove the copy. The copy keeps no extended
  attribute, no time of a directory and no hard link inside the image.
  The image's own tree is the source. `exec` with an image reference,
  `cp` with an image reference, `extract`, and the machine and incus
  tiers use the image's own tree.
- The spare tree (T-1781): after a run takes its tree, a detached `podvm
  tree-prefill` fills the next tree of the same image beside the image's
  own tree, at the lowest CPU priority and in the idle I/O class, and the
  next run of the image takes it with one rename. The tree of a `--rm`
  run goes aside with one rename, and the same helper removes it after
  podvm's exit. golang 1.24, 811 MiB, on the cloud host (experiment
  448): a median `run --rm golang true` of 181 ms with the spare, 8.5 s
  without. The helper gets the store and the digest of the image on a pipe,
  so `ps` of another user shows no path of the store (T-2054, item 5). A spare uses the disk of one more tree for each image that
  ran; `rmi` and `image prune` remove it with the extraction.
  `PODVM_SPARE_TREE=0` turns the spare and the deferred removal off. podvm
  never writes the image's own tree after the extraction, so a spare
  stays its copy; a tool that edits that tree in place sets
  `PODVM_SPARE_TREE=0`, or a run takes a spare filled before the edit.
- The host name (T-1908): `--hostname NAME` (`-h NAME` in `run` and
  `create`, as in docker; T-2070) names a UTS namespace of the
  run where podvm can open one (uid 0, or the user namespace of a
  foreground run, T-1909). Elsewhere the handler of the native-static
  rung and the interposer of the loader family answer `uname` and
  `gethostname` with NAME, and a raw `uname` of a dynamic program and
  `/proc/sys/kernel/hostname` give the host's name. `/etc/hostname`,
  `HOSTNAME` and `/etc/hosts` hold NAME on each entry. An entry with none
  of these, the machine tier and the incus tier refuse the flag with exit
  125. podvm writes `/etc/hostname` only with `--hostname` (T-2260,
  QA-B44-04): with no flag, the file of the image stays as it is, and a
  tree whose image has none has none, where docker writes the short id
  of the container there. With no flag, the payload sees the name of the
  host (T-2061), and podvm does not write that name into the tree, as
  `commit` and `export` would keep it.
- The namespace rung of an unprivileged caller (T-1909): a foreground
  `run` opens a user, a PID and a UTS namespace where a trial of the
  entry works, and the payload is uid 0 of that namespace. `run -d` and
  `create` enter the namespace rung through pod-enter's own user
  namespace (T-1912), with a PID namespace of pod-enter (T-1930) and a
  UTS namespace only with `--hostname`. A foreground `run` of uid 0, or
  with `PODVM_USERNS=0`, also takes the PID namespace of pod-enter, with
  `podvm-init` as PID 1 (T-2054). Where the setup of the rung fails at the
  entry, pod-enter falls back to chroot only for a payload that is not
  uid 0, and that run has no PID namespace; a payload of uid 0 is refused
  with the cause (podcrates `v0.87.0`, T-2128). An image with no `/tmp`
  runs on the rung (pod-enter makes the directory); an image whose `/tmp`
  is a link or a file is refused. No entry of the rung makes a network or an
  IPC namespace.
- The `/proc` of the namespace rung (T-2285): pod-enter mounts a fresh
  proc on the `/proc` of the image. A host can refuse each fresh proc
  (the AppArmor profile of a Google Colab runtime gives `EACCES`). The
  bind of the host's `/proc` replaces it at `EPERM` and at `EACCES` for an
  entry with no PID namespace; an entry with a PID namespace never binds
  (podcrates `v0.92.0`, PodUtils/podvm#806). Before the entry, `run`, `run -d` and `create` mount a fresh
  proc in a child with the namespaces of the entry. Where the payload
  would get no `/proc`, the run goes on with one line that names the errno
  and the cause (PodUtils/podvm#798: "behaviour unchanged, plus the
  explicit line"); `PODVM_PROC=require` stops it with that line and exit
  125. A foreground run of an unprivileged caller with
  its own user namespace (T-1909) tried its proc already. Measured on a
  host that permits procfs only; the refusal follows from the code, not a
  run on a refusing host (-).
  `exec` and `cp` join the namespaces of a running payload that differ
  from the caller's (T-1910).
- The capability sets of a payload (PodUtils/podvm#751 ask 3, podcrates
  `v0.90.0` `Plan::caps`). pod-enter sets them in its child after the
  root change and before the exec, on each rung: docker's default set
  (`CapBnd` `00000000a80425fb`), or the set of `--cap-add`, `--cap-drop`
  and `--privileged`, as docker's `TweakCapabilities` makes it. A
  payload of uid 0 holds the set in `CapPrm` and `CapEff`; a payload of
  another uid holds none. `run -d` keeps the flags in its record, and
  `exec` gets the set of the run, as in docker. An unknown name is
  refused with 125. Where podvm holds no `CAP_SETPCAP` (a caller with no
  root and no user namespace of podvm), the bounding set cannot change:
  a run with no flag keeps the sets of the caller, and a run with a flag
  also gets `no_new_privs`, so that no exec gives the payload a
  capability out of the set. `--privileged` gives the capabilities only,
  not docker's devices and no change of seccomp or AppArmor. The machine,
  pvm, incus and unkernel tiers and `--podvm-init=image` refuse each of
  the three flags by name; the runsc tier writes the set into
  `process.capabilities`. A step of the completion keeps the sets of
  podvm.
- The subordinate id range (T-1911). For a user with no root, where
  `newuidmap`, `newgidmap` and a range of the caller in `/etc/subuid` and
  `/etc/subgid` exist, the user namespace of a foreground `run` and of the
  launcher of `run -d`, `create` and `start` maps the caller to 0 and the
  range from 1, as rootless podman does. `PODVM_USERNS_RANGE=0` turns it
  off, except for the outer process of `run -d --podvm-init=image`: that
  process keeps the range, because the units of the init need the
  subordinate ids. There `-u UID` (and the image's `USER`) drops for real in a payload
  that loads the interposer: a write of a file of root fails, and a file
  that the payload makes in a volume belongs to host uid `START+UID-1`
  (uid 1234 with the range `100000:65536` is host uid 101233). The caller
  cannot remove such a file of a volume on the host; `podvm` removes such
  files of its own store (`rm`, `--rm`, the trash), and `exec` and `cp`
  run in a namespace with the range where they need it. With no range, or
  with `PODVM_USERNS_RANGE=0`, `-u UID` other than 0 runs in a user
  namespace that maps one id, the caller's, and the payload keeps the
  caller's access (one line says so). A range of any size serves: a uid
  or a gid above the range keeps the caller's access, as with no range. In
  a user namespace that a runtime made (an incus container with the map
  `0 1000000 65536`), the range must lie inside the ids of that map, and
  the map must hold uid 0 and gid 0, so that the setuid tools get root.
  Where the caller has a range that podvm does not use, the line
  of `-u UID`, and the `--verbose` line of a run, give the reason. A
  payload that loads no interposer (a static program) runs as the ids of
  `-u` where the range holds them: pod-enter changes it to them (T-2316).
  Where no range holds them, or on a rung other than the namespace rung,
  `-u` refuses it with exit 125 (T-1757), and the `start` of a container
  of such a payload refuses with exit 125 where its range does not hold
  the ids. Not covered: a static payload under the image's `USER` with no
  range (the map of one id); a run with an overlay volume or `--read-only` (the map of one id);
  a container that a run with the range left, started again with
  `PODVM_USERNS_RANGE=0` (a directory of a subordinate id shows as 65534
  and can refuse the payload). A host root needs no range: `-u UID` drops
  for real in each verb.
- The subordinate id range of a host root (T-2286). By default a caller
  that is uid 0 runs its payload with the ids of the host: the payload is
  host uid 0. `PODVM_USERNS_RANGE=1` takes the line `root:START:COUNT` of
  `/etc/subuid` and `/etc/subgid` (the two lines must name the same
  range), and `PODVM_USERNS_RANGE=START:COUNT` names the range. A run on
  the namespace rung of pod-enter (a foreground `run`, `run -d`,
  `create`, `start` and `restart`) then gives the range to the plan of
  pod-enter (`Plan::userns_range`, podcrates `v0.92.0`): pod-enter makes
  the user namespace of the payload with the map `0 START COUNT` and nests
  its lock in it (T-2279). podvm itself stays host root, with the store
  and the `HOME` of host root; it opens no namespace of its own. The
  banner, `--report`, `probe` and `inspect` say `ownership: mapped (0 ->
  START, COUNT ids)`. Host uid 0 is not in the map: the payload is host
  uid START, `-u UID` (UID under COUNT) is host uid START+UID, a file that
  it makes in a volume belongs to that id, and it cannot signal a process
  of host root (EPERM). The host reads `/proc/PID/uid_map` of the payload
  as `0 START COUNT`; the payload reads its own map as `0 0 COUNT` (the
  nested lock). A `-u` or a `USER` of the image outside the range stops
  the run with one line and exit 125. `run -d` and `create` write the
  range into the record, so `start` and `restart` take it with no value.
  Before the entry podvm gives the tree of the container to the range: an
  id X of the image under START and under COUNT becomes host id START+X
  (a setuid bit stays). So `podvm export` and `podvm commit` of such a
  container (not measured), and a copy out of it, see the host ids
  START+X. A copy into such a container gives its files to the range too;
  a copy through a join of the mounts of a running run (T-2170) and a copy
  onto a volume keep the owner of host root, which the payload sees as
  65534. A volume of host root shows as 65534 in the payload. `rm`, `ps`,
  `pull`, `images` and the other verbs of the store are verbs of host root
  as before. `exec` of host root into a running run with the range stops
  with one line and exit 125: pod-enter keeps the ids of the caller at a
  join, and host uid 0 is not in the maps of the run (Not covered: a
  change of the ids after the join, a step of pod-enter). The range needs
  a payload of pod-enter on the namespace rung: the loader family, a
  forced rung and the init of the image keep the ids of the host, with one
  line.
- The moved root of a range of host root (T-2318, PodUtils/podvm#809 ask
  2). Where `pivot_root` gives `EPERM` (the default seccomp profile of
  Docker), a run of host root with `PODVM_USERNS_RANGE` enters the
  namespace rung: pod-enter (podcrates `v0.93.0`) moves the root mount
  onto `/` in place of the pivot for a range of its plan (T-2286).
  Measured on a cloud host (Linux 6.18, a seccomp filter that gives
  `EPERM` to `pivot_root`, `alpine:3.20`): with `PODVM_USERNS_RANGE=1000000:65536`
  the run exits 0 as uid 0 and with `-u 1234`, and a file on a volume
  belongs to host uid 1000000 and 1001234; the binary before this change
  exits 125. The move has an accepted risk: it is not the isolation of a
  pivot. The old tree of the host stays in the mount namespace of the
  payload, under its root. On Linux 6.8 and later the payload can list the
  mounts of the host (paths, types and sources; no file content) with
  `listmount` and `statmount`, and each mount of the host stays busy until
  the run ends. pod-enter gives podvm no outcome of the move. The banner
  adds the line `moved root: ...` where the probe row `pivot_root(2) bogus
  paths` gets `EPERM` for a run with the range of host root.
- What podvm hands to the payload of an entry with a root (T-2054): a
  payload that loads the interposer gets descriptor 17 (the ownership
  memo, a file of the store), `LD_PRELOAD=/.podvm/interpose.so`,
  `PODVM_MEMO_FD`, `PODVM_MEMO_ID` and `PODVM_GUEST_EXE`, because the
  interposer reads them in each process. A payload that the interposer
  declines (a static or a Go program) gets none of these. On the
  userland rung a payload that loads the interposer also gets
  `LD_LIBRARY_PATH`, `PODVM_MAPS` and `PODVM_LIB_PATH` (paths of the
  store), `PODVM_GUEST_EXE` and `PODVM_DISPATCH_SELF`, for the same
  reason: a child of the payload keeps them, so podvm does not remove
  them (T-2250, QA-B43-14).
  `PODVM_ACTIVE_MODE` names the rung in each payload. The descriptors 1
  and 2 of a `run -d` payload are the log of the container, a file of the
  store. `/proc/self/mountinfo` names the path of the root in the store,
  as the kernel records the bind of the root.
- The confine layer on the userland rung (T-1902): musl reads
  `/etc/resolv.conf`, `/etc/hosts` and `/etc/services` with raw system
  calls on the host path. Where the spec lets the payload read the guest
  path, the layer also gives read on the host file.
- The paths of the confine layer on the userland rung are host paths
  through the table (T-2014): a rule on a guest path that holds the guest
  path of a volume gives the same access to the host path of each volume
  under it, as Landlock holds a mount under the path of a rule on the
  namespace rung (`read=/` reads `/sc` of `-v S:/sc`). The guest paths
  are read lexically, as the interposer matches them: a link of the image
  on the path of the rule is not followed.
- Two limits of Landlock under the confine layer (T-1984, T-1985, call
  C25): Landlock checks the program that `execve` names, not one that the
  dynamic loader runs (`ld.so PROGRAM`), and it governs no change of mode,
  owner or times (`chmod`, `chown`, `utimes`). Where podvm sees the call,
  it answers `EACCES` itself: an exec of the loader (each name and link
  of the file `ld-*.so*`, `ld.so*`, `ld64.so*`) takes the `exec=` rule of
  each argument that the loader can take as its program, and a program
  name with no `/` is denied, as glibc's loader searches such a name as a
  library; a change of mode, owner or times of a file (the target of a
  link, a descriptor) needs a `write=` path. The kernel opens each
  interpreter of a `#!` script for execution, so `exec=` holds for it on
  each rung; on the native-static rung and the syscall tier, where each
  program runs through podvm, the handler reads the `#!` line (up to 4
  levels, as the kernel) and checks each interpreter, and the program of a
  dynamic loader on that line (T-2015). Where each rule holds:

  | Rung or tier | `exec=` through the loader | The interpreter of a `#!` script | Mode, owner, times |
  | --- | --- | --- | --- |
  | namespace and chroot rungs | no (Landlock only) | Landlock; a loader on the `#!` line runs its program | no: give the volume `:ro` |
  | loader family of the userland rung | the interposer; a raw system call passes | the interposer and Landlock | the interposer; a raw system call passes |
  | native-static rung | the handler | the handler | the handler |
  | syscall tier | the handler | the handler | the handler |
  | emulate tier | - | - | - |

  The interposer and the handler are not a boundary (T-1657). The cost,
  only where the run has the layer: a change of mode, owner or times
  opens its path with `O_PATH` and reads one link, about 2.5 microseconds
  for each call on the loader family and 1.9 on the syscall tier (an
  estimate: one run of 200000 calls of `chmod` from perl on the cloud
  host, 2026-11-20); an exec of the loader resolves each argument that
  it can run.

Forced FUSE mode enters through a rung-complete read-only server; its live
entry arm and the permitted-tmpfs entry arm prove automatically where a
host grants the device and the mount, and refuse naming them where it
does not. The embedded-rootfs format is the `save` OCI-layout tarball,
verified per blob on `load`. `load` accepts an OCI archive whose manifest
repeats the descriptor of a layer, and keeps the order of the layers (T-2098).

⛔ **Live FUSE and tmpfs entry are a limit of the measured host, not pending work.**
The prover exists: `experiments/358-ladder-rungs.sh` drives both entry arms
and asserts payload word, bytes, and cleanup wherever the host grants
`/dev/fuse` and `mount(2)`. The Windows base of the parked lane granted
neither, measured at the node, at `mount(2)`, and inside a user namespace.
A cloud session has not run the prover; its result is -. No task clears
the limit, so none owns it. T-1003 in [packaging](../TODO/packaging.md)
stays `done`: everything it claimed to deliver is delivered and its
`Prove` exits 0.

`--format` reads a part of Go's templates (T-2087), through the crate
`pod-gotmpl` of podcrates: fields (`.`, `.A.B`), strings, integers,
`true` and `false`, `( )`, `|`, `range`, `if` and `with` with `else`
(`else if`, `else with`) and `end`, and the functions `json`, `index`,
`join`, `upper`, `lower`, `len`, `println` and `printf` (the verbs `%s`,
`%d`, `%v`, `%q` and `%%`, with flags, a width and a precision). A value
is empty as in Go:
`false`, a zero, `""`, an empty list or map, and a null. `ps` and
`images` also take the `table` prefix (a header and columns aligned as
docker aligns them) and `json` alone. podvm refuses a variable (`$`),
`define`, `template`, `block`, `break`, `continue`, `nil` and each other
function (`eq`, `and`, `not`) by name, with exit 1. podvm refuses another
verb of `printf` with one line that names it, with exit 1. A template
has at most 64 KiB, 16 levels of blocks and `( )`, and 16 MiB of output.
A letter that is not ASCII in an action is refused. `index` of a key
that a map does not have gives an empty string, as docker gives for a
label. A key that a map does not have in `.A.B` is refused with the keys
that it has, where docker prints `<no value>`.

`podvm save` writes one image as a tar of an OCI image layout:
`oci-layout`, `index.json` with one manifest (its
`org.opencontainers.image.ref.name` is the name of the image, for example
`mirror.gcr.io/library/alpine:3.20`), and `blobs/sha256/`. It takes one
image for each tar. `podvm load` reads only this format, with one image
for each tar (T-2260, QA-B44-03). `docker save` writes the docker-archive
format (`manifest.json` and `repositories`, beside an OCI layout from
docker 25), and `load` refuses it with one line that names the first
entry that is not of the layout; `docker load` refuses the tar of `podvm
save`, as it has no `manifest.json`. A tool that converts the two
formats moves an image across: `skopeo copy docker-archive:d.tar
oci-archive:p.tar:NAME:TAG` for `podvm load`, and `skopeo copy
oci-archive:p.tar docker-archive:d.tar:NAME:TAG` for `docker load` (not
run on the cloud host: it has no skopeo). A registry is the other path:
`docker push`, then `podvm pull`.

`save` exits 1 where its output (the file of `-o` or stdout) cannot be
written, the image is not in the store, or a blob of the image is
missing or damaged; 125 stays for a store that cannot be read and for a
flag (T-2261, QA-B45-04). `save -o F` writes a new file beside F and
renames it to F at the end, as `docker save -o` does, so a failed save
leaves no part of a tarball; the file has mode 0600, as docker's. The
rename replaces the file at F: a hard link to the old F keeps the old
bytes, and a symbolic link at F becomes a regular file, as with `docker
save -o`; the target of the link does not change (T-2263, QA-B46-10). A
device or a pipe at F is written directly. A SIGTERM, a SIGHUP or a
SIGINT while `save -o` writes removes its new file, and the signal ends
podvm (the shell reads 128 + the signal). A SIGKILL cannot be caught: the
file `.podvm-save-RANDOM.partial` (mode 0600) stays beside F, and the
caller removes it (T-2263, QA-B46-02). `save -o -` writes to stdout;
`docker save -o -` writes a file with the name `-` (T-2263, QA-B46-11).
`save` with no `-o` refuses a stdout that was closed when podvm started
(`>&-`) with exit 1, as the runtime puts `/dev/null` there and the
tarball would go nowhere; a write that stdout refuses (a stdout that is
open for reading only gives EBADF) fails the save with exit 1 and one
line. `cp CTR:PATH -` refuses a closed stdout with exit 1 too, and a
write that stdout refuses fails it with 125, as each failed write of its
stream (T-2263, QA-B46-01). A tar that `load` refuses
leaves no blob in the store: each blob that the load added goes, and
each blob that was there before stays (T-2261, QA-B45-08).

The store keeps one record for each platform of a tag. `rmi TAG` and
`rmi REPO@DIGEST` (the digest of the index) remove each platform;
`rmi ID` removes the record of that image ID only, and the tag stays on
the other platforms (T-2261, QA-B45-03). Each blob that no remaining
record reaches goes at once. docker with the containerd store has one ID
for each tag (the index) and untags all its platforms; docker's classic
store keeps one platform for each tag. `verify TAG` sweeps each record of
the tag and prints the provenance of its last pull once; a line names the
platform where the tag has more than one record.

The store writes a platform in one normal form: `arm64` with no variant
is `arm64/v8`, as the OCI image index gives it, and `aarch64` is
`arm64`. An `arm` with no variant stays with none, as `v6` and `v7` are
two platforms. One name of one image is one record: a `load` of an image
that a pull wrote (or a pull of an image that a load wrote) replaces its
record and adds none. The record keeps the digest of the index of the
pull and the variant of the index (T-2263, QA-B46-05). A store of an
older podvm can hold such an image twice (`linux/arm64` and
`linux/arm64/v8`). `images` and each reference show it once, `rmi`
removes both records, and the next write of the name replaces both. The
index is not changed by a read.

An extraction (`run`, `create`, `extract`) hashes each layer blob while
it reads it, and compares the digest before a byte of the layer goes into
the tree. A layer blob that changed in the store refuses the run with
one line that names the image, the blob, the expected digest and the
computed one, and exit 125, also where the change breaks the compressed
stream first. No part of the tree stays (T-2263, QA-B46-12).

`inspect NAME` takes an image or a container. A name that is neither
gives `no such image or container: NAME` and exit 1; docker says `No
such object`. With `--format`, the line of each operand goes out when it
resolves, so the output lines and the error lines of a list keep the
order of the operands (T-2263, QA-B46-09).

A SIGKILL of the foreground podvm of `run --rm` (`timeout -s KILL 2 podvm
run --rm ...`) stops podvm before the cleanup of `--rm`, and the kernel
ends the payload with the PID namespace of the run (T-2260, QA-B44-06).
The record of the container, its directory `containers/ID` and its tree
`trees/ID` stay until the next command of podvm, which removes them (`ps
-a` does). The memo of the staging (`staging/memo-PID-N.tmp`) stays until
the first command 10 s or more after the kill, or until `container
prune`, which removes it at once (T-2063). Measured as uid 1000 on
0.2.0-beta.42, 2026-12-05.

`inspect` of a container gives docker's `.Mounts`, `.HostConfig.Binds`
and `.HostConfig.Tmpfs` from the list of mounts in its record (T-2108).
`.Mounts` has one object for each `-v`, with `Type` `bind`, `Mode` the
options of `-v` as given, and `Propagation` `rprivate`. A `--tmpfs` is in
`.HostConfig.Tmpfs` only, as docker gives it. podvm refuses a named volume
and `--mount`, so `.Mounts` has no `volume` and no `tmpfs` object. The
keys of a JSON object are in the order of their names, not in docker's
order. A record of an older podvm has no list: `inspect` reads its mounts
from the env of the record, which holds only the mounts of the namespace
rung. A guest of the machine tier keeps no list, and its `.Mounts` is
empty.

`inspect` of a container gives docker's `.Path`, `.Args`, `.Config.User`,
`.Config.Tty` and `.Config.Hostname` (T-2261, QA-B45-13). With no
`--hostname`, the payload sees the name of the host, and
`.Config.Hostname` gives that name, not docker's short container id
(T-2061). A record of an older podvm gives an empty `.Config.User`, a
false `.Config.Tty`, and `.Path` and `.Args` from its argv. `inspect` of
an image gives a dash (null in JSON) for a `.Config.User`,
`.Config.StopSignal` or `.Config.ExposedPorts` that the image omits;
docker gives an empty string or `map[]` (T-1417).

## SSH

The source build produces separate `node`, `operator`, `proxy`, and `shell` executables.
The remote CLI needs compatible helpers beside podvm, or on PATH named `podvm-ssh-node`, `podvm-ssh-operator` and `podvm-ssh-proxy` (T-1821): a plain `node` on PATH is Node.js, and podvm does not run it.
Each release target carries the helper archive (T-1405 in
[podssh](../TODO/podssh.md)).

The relay legs carry a 10 s bound on each connection, pings on each
socket, and a 10 s write bound on the server of each session; a stalled
peer ends its session or its socket loud instead of wedging the node. Node redial pairing is
proven on the loopback fake relay (T-1406). Pairing against a live relay
is `pod-relay`'s, in PodUtils/podcrates. The earlier T-1403 acceptance proves
concurrent sessions under its tested conditions.

The passwd shim compiles from retained source on a glibc-dynamic lane
and serves the restricted host to exit 42; no workspace or release
build links it. T-1401 records that proof (`experiments/382-restricted-sshd.sh`).

The server session does not provide a real pty.
It supplies its own line discipline under ForceCommand.
The server configuration controls exec and subsystem requests.

## Guests

`run --podvm-tier=machine IMAGE CMD` boots a disposable guest from the
image and gives the command's exit code (T-1656). The guest
runs under KVM where `/dev/kvm` opens and under TCG elsewhere;
`PODVM_MACHINE_ACCEL=kvm` asks for KVM and refuses by name without it.
The guest kernel comes from a podos release, pinned by SHA-256 and length
in `pod-services` (T-2197; podcrates `v0.88.0` pins
`kernels-20261202-656c3b3`): `pvm-guest` (Linux 7.3.6, a bzImage) for an
x86_64 guest under KVM, PVM and TCG, and `tcg-ARCH` (Linux 7.3.7) for each
other architecture. arm64 under KVM also boots `tcg-arm64`, because the
release has no `native-arm64` pin yet (COORD-295, #742). podvm fetches the
kernel once into `store/machine/podos/` and hashes it again at each run; a
damaged file is fetched again with one line. Bytes from the release that
are not the pin exit 125 with one line. Each podos kernel has each driver
of a guest built in and no module support, so the guest loads no module.
Where the release cannot be read (no route, a refusing proxy, a status),
an x86_64 or arm64 guest boots the pinned `vmlinuz-virt` of Alpine 3.22.6,
the second path, with one line; another guest exits 125.
`--podvm-engine` boots the Alpine kernel, whose engine modules podvm
pins: `pvm-guest` of `kernels-20261202-656c3b3` has no `ip6table_nat`.
The guest is linux/amd64, linux/arm64, linux/riscv64, linux/loong64,
linux/ppc64le or linux/s390x; an image of each other architecture is
refused by name with exit 125 before the boot (T-1889). The image needs
`/bin/sh`.
The root of an x86_64 guest with the podos or the Alpine kernel is a read-only ext4
disk of the image (T-1994). podvm writes the disk once for each image
digest into `store/machine/root-DIGEST-v2.img`, with no tool of the
host. The disk keeps the owners and the modes of the image, hard links,
symbolic links, FIFOs, `security.capability`, `user.*` attributes and
POSIX ACLs. A capability that the extraction set on the tree goes to the
disk as v2, so that the kernel of the guest takes it for its own root
(T-1999). A run waits for the build of another run under a lock. A run
uses a disk only where its trailer, its size and its superblock agree and
where the file is the one of the last check (its inode, size and times),
else podvm hashes the disk; a disk whose SHA-256 is not the one of its
trailer is built again. The root of the guest is an overlay of podvm's
files, the disk and an upper layer on a tmpfs, so a write goes to the
memory of the guest and never to the disk. The initramfs holds only
podvm and its modules, so the memory of the guest does not grow with the
image. `PODVM_MACHINE_ROOT=initramfs` selects the root of earlier
releases, the image in the initramfs; `--podvm-engine` keeps that root
by default, because the overlay2 driver of an engine refuses a directory
on overlayfs. A guest whose root disk does not mount ends the run with
125 and the reason before the command. With no
`--podvm-net none` and no `--podvm-sealed`, the guest has QEMU's
user-mode network. Where the QEMU accepts `host-loopback=off` of
`-netdev user` (the QEMU of podos `podos-20261208-22f8048` and later),
podvm sets it, and the guest does not reach the host's loopback at
10.0.2.2; with another QEMU it does, and `--verbose` and `podvm doctor`
say so (T-2296). The addresses of the host stay reachable (COORD-321).
A proxy variable on `127.0.0.1`, `localhost` or `::1` becomes
`10.0.2.101:PORT` in the guest, a forward to that port of the host's
loopback with each QEMU. `-v HOST:GUEST[:ro]` is a 9p mount of the host directory (T-1723): a write
in the guest lands there with the host user's ownership, and `:ro` refuses a
write with EROFS. `-v HOST:GUEST:mapped` (also `mapped,ro`, T-2103) is a
9p share with `security_model=mapped-xattr,fmode=0644,dmode=0755` and
`access=client`: a user of the image writes as its own uid, the guest owner
and mode live in `user.virtfs.*` attributes of the host files, and the
host user owns each file (0644, a directory 0755) and removes it with no
root. HOST must be on a file system with user attributes, and a saved
state does not serve the mode. The 9p modules come from the pinned
modloop. A kernel of `PODVM_MACHINE_KERNEL` gives a 9p mount where its
config builds 9p in: podvm reads the config from
`PODVM_MACHINE_KERNEL_CONFIG`, else from the podos manifest
(`TARGET-artifact.json`) beside the kernel that names its SHA-256
(T-2269). Where podvm cannot read the config, or the config does not
build 9p in, a volume is a copy, and the run says why (a `:mapped`
volume refuses). Each volume has a mode (T-2290): `9p`, `9p-mapped` or
`copy`, with `,ro` after it for a read-only one. `--report` lists them in
`machine.volumes` (`destination`, `mode`; absent with no `-v`), and
`inspect` of a detached machine gives them as `PodvmMode` in each entry of
`.Mounts` (a key that docker has not). The mode and the line on stderr
come from one decision. stderr comes back on its own
serial port. stdin reaches the guest where it is a pipe or a file (at
most 64 MiB, read before the boot). With `-t` the command runs on a terminal
of a virtio console with the size of the host terminal, stdin goes there
live, and stdout and stderr share it, as under docker (T-1723); a change of
the size during the run does not reach the guest. `create` with the
machine tier reports the profile and exits 125; `exec NAME` enters a
running guest of `run -d` (T-1750), and `exec --podvm-tier=machine`
with no such guest exits 125. `stop NAME` of such a guest gives the
command SIGTERM through its keeper, as `docker stop`; the exit code of the
command ends the record (`ps`, `inspect`, `wait`). A command that runs on
10 s after the SIGTERM is killed with its guest, and the record has the
exit code 137 (T-1994). `exec -t` of a Linux guest gives the command a
pty of the guest, with the window of the host terminal at the start; a
later change of the window does not reach the guest. `exec -i` gives the
command the stdin of podvm to its end. `exec -t` of a Windows guest exits
125 (T-2043). A guest of
`run -d` with podvm in it has two Unix sockets of mode 0600 in the
directory of the box (T-2198), which `inspect` gives: `.PodLink.Socket`
is a plain stream to port 22 (`.PodLink.Port`) in the guest, and on
`.PodLink.PortSocket` the first line names the port and podvm answers
`ok` or `error: WHY`. A stream that does not open gives one line
`podvm: WHY` on the plain socket. A stopped box removes both sockets.
A `--platform linux/arm64` guest runs under TCG on an x86_64 host, and
has no `-t`, 9p volume or podvm in the guest (T-1890).
A guest of linux/riscv64 (`qemu-system-riscv64 -M virt`, console
`ttyS0`), linux/loong64 (`qemu-system-loongarch64 -M virt`, `ttyS0`),
linux/ppc64le (`qemu-system-ppc64 -M pseries`, `hvc0`) or linux/s390x
(`qemu-system-s390x -M s390-ccw-virtio`, `ttysclp0`, virtio devices on
the `ccw` bus) runs under TCG with the same limits as an arm64 guest.
`PODVM_MACHINE_KERNEL_ARM64`, `_RISCV64`, `_LOONG64`, `_PPC64LE` and
`_S390X` name a kernel file in place of the podos kernel. The emulator of
a foreign guest is the static emulator of PodUtils/podos in the store
(the store copy wins over PATH, T-2284); the one on PATH serves only where
the fetch fails and its version is at least the minimum of the
architecture (7.1 for arm64, 11.1 for loong64, any for the others), and
the run prints one line that names it. podvm fetches the static emulator
(QEMU 11.1.3, `podos-qemu-system`, and `qemu-system-aarch64` of
`podos-qemu`) with the firmware of the guest (OpenSBI, SLOF,
`s390-ccw.img`, `efi-virtio.rom`) into `store/machine/qemu/`, each archive
pinned by SHA-256 (T-2121). Where neither serves, the run exits 125 with
the name of the package.

The QEMU of an x86_64 guest (the Linux machine tier, `machine ssh`, a
Windows or DOS guest, the firmware search of PVM, and `podvm doctor`)
comes from one rule (T-2284): the program of `PODVM_QEMU`; else the static
QEMU of podos in the store, which podvm fetches where it is not there;
else the program on PATH, only where the fetch fails, with one line that
names it. `PODVM_QEMU_SHARE` defaults to the data of that program: the
share of the store, the `../share/qemu` beside the program, or
`/usr/share/qemu`. `PODVM_QEMU=OCI:PATH` of pod-enter is a different use. Under TCG an arm64 guest
has `-cpu max,pauth=off,sve=off,sme=off` (QEMU before 7.1 has no SME and
refuses `sme`: the line drops `,sme=off`) and a riscv64 guest `-cpu rv64`
(the `max` of QEMU 8.2 has Zkr, and the Alpine 6.12 kernel then stops
with an illegal instruction). Measured with QEMU 8.2.2 on the cloud host
(experiment 498, medians of 3 runs): an arm64 run of a small C compile,
500 spawns and a microbenchmark took 93.7 s with `max` and 19.8 s with
this CPU; the boot to `/init` took 19.5 s and 2.2 s. A program that needs
PAC outside the hint space, SVE or SME gets SIGILL in such a guest. A
kernel with `virtio_console` as a module (the riscv64 kernel of Alpine)
has no second port: stderr of the command goes to stdout. QEMU before 9.1
boots only an ELF `vmlinux` of loong64; the `vmlinuz` of Alpine is an EFI
image. Experiment 499 ran arm64, riscv64, ppc64le and s390x with the
Alpine 6.12.120 kernels. Experiment 506 (2026-12-04, TCG) ran each of the
six architectures with its podos kernel and the static QEMU 11.1.3 of the
store: `uname -m` of the guest, its stderr apart and exit 3 back, no
emulator left. A loong64 guest boots `tcg-loongarch64-vmlinux` on the
device tree. The kernels of `kernels-20261202-656c3b3` and
`podos-20261203-ac8389b` have no driver of the PCI host of `-M virt`
(`CONFIG_PCI_HOST_GENERIC` is not set): the guest has no NIC, no 9p device
and no balloon, and its stderr is the second UART of the machine. The
kernels of `podos-20261204-36fdae2` and `podos-20261204-30d303b` (the pin
of `pod-services` since podcrates `v0.90.0`, T-2276; its
`tcg-loongarch64-config` sets the driver) have that driver: the guest
finds its NIC, 9p device, balloon and virtio console, and podvm gives
stderr a virtio port where the kernel is not an old pin (1 MiB of stderr took
2.1 s over the UART and 0.2 s over the virtio port, measured
2026-12-04). A kernel of `PODVM_MACHINE_KERNEL_LOONG64` keeps the UART. A
`-v` volume of each foreign guest is a copy: podvm mounts a 9p share from
inside the guest, and podvm runs in a guest of the host architecture
only. The
stderr of an x86_64 guest of `pvm-guest` is a virtio port: the 8250 driver
of that kernel writes the byte 0xff to each legacy UART at boot.
`/dev/kvm` of `kvm_pvm` (PVM) is the same node as the node of hardware
KVM. podvm reads `/sys/module`: under PVM the `--verbose` notice says PVM,
the report of `--report` has `machine.grade` `pvm_vm`, and `probe --json`
has `tiers.machine.kvm_backend` `pvm` and `grade` `pvm_vm`; never
`hardware_vm`. Where `/sys/module` names no `kvm_intel`, `kvm_amd` or
`kvm_pvm`, the grade is `unknown_vm`. A guest under PVM never boots
SeaBIOS, which resets it: podvm passes `-bios qboot.rom` from
`PODVM_MACHINE_QBOOT`, `PODVM_QEMU_SHARE`, the data beside the emulator or
`/usr/share/qemu`, and refuses with 125 where there is none. The pinned
kernel is not a PVM guest kernel, so under PVM a run needs
`PODVM_MACHINE_KERNEL` (a PVM guest kernel), else it exits 125 by name
(T-2112). No PVM host ran this code; unit tests over a fake `/sys` prove
the choice.

`run --podvm-tier=pvm IMAGE CMD` (T-2112) gives the payload a `/dev/kvm`
of `kvm_pvm` on a host with no `/dev/kvm` and no root. podvm boots a PVM
host kernel in a guest under QEMU TCG (`-M pc`, `-cpu max`, and `no5lvl
pti=off` on the kernel command line). Before the payload, `podvm
guest-pvm` in the guest loads `kvm_pvm` and the modules that its
`modules.dep` names first (`irqbypass`, `kvm`), checks that `/dev/kvm`
makes a VM and that `/sys/module/kvm_pvm` is there, and prints a marker
with the nonce of the run. A guest that gives no marker exits 125 with the
error of the loader, and a run that ends with no marker never exits 0.
`PODVM_PVM_KERNEL` and `PODVM_PVM_MODULES` name the kernel and its
modules (an unpacked `linux-image-*-podos-pvm` package of a PodUtils/podos
kernels release); with neither, the kernel of the image with `kvm_pvm`
boots. podvm fetches neither. These limits hold:

- The grade of the run is `emulated_vm`: the emulator process is the
  boundary between the payload and the host, as on each TCG guest. The
  report of `--report` has `machine.grade` `emulated_vm` and
  `machine.guest_kvm` `kvm_pvm`. A guest that the payload starts on that
  `/dev/kvm` is a PVM guest, `pvm_vm`, never `hardware_vm`.
- That inner boundary is fit for trusted code only. Neither `virt-pvm/linux`
  `pvm-612` (the cocoonstack 6.12.33 kernel) nor `kholia/linux` `pvm-730`
  (the podos 7.3.6 kernel) clears the CPU buffers or flushes the L1D cache on the PVM
  guest entry, which VMX does (found by grep, not confirmed with the PVM
  authors; PodUtils/podvm#715). The podos 7.3.6 `pvm-host` kernel sets
  `CONFIG_MITIGATION_TSA` and `CONFIG_MITIGATION_VMSCAPE`, and whether
  they cover the PVM entry and exit is open; the cocoonstack 6.12.33
  kernel sets neither. `pvm-730` lacks later `virt-pvm` fixes, two of
  them for a host oops that a guest controls (`virt-pvm/linux#37`).
  PodUtils/podos `kernels/linux/PVM-SECURITY.md` holds these questions.
- CVE-2026-53359 ("Januscape") is a use-after-free in the shadow MMU of
  KVM x86 that a guest can cause, and PVM uses the shadow MMU. The commit
  `81ccda30b4e8` ("KVM: x86: Fix shadow paging use-after-free due to
  unexpected role") fixes it. The head of the branch `pvm-730` holds it;
  whether the commit that podos pins holds it is open (COORD-283, #728).
  The cocoonstack 6.12.33 kernel is older than the fix. Use only a PVM
  kernel whose source holds the fix.
- `pti=off` turns off the isolation of the page tables of the guest
  kernel, because `kvm_pvm` does not load with it on. The payload is root
  in the guest, so it guards no boundary of the payload.
- The tier runs TCG only: `PODVM_MACHINE_ACCEL=kvm` exits 125. The image
  root stays in the initramfs: `PODVM_MACHINE_ROOT=disk`, `--storage-opt
  size=` and `--podvm-engine` exit 125, a `-v` volume is a copy, and no
  state is saved. The image is linux/amd64.
- Not measured on this tier: `run -d`, `exec`, `-t`, `--podvm-channel`,
  `--podvm-sealed`, `--podvm-init=image` and the network of the guest
  (the PVM host kernel must have its NIC built in). An outside proof of
  concept measured its own version of this tier on one host on 2026-12-02
  (cocoonstack 6.12.33 kernel, medians of three runs): against the same
  work in the TCG guest, a PVM guest took 50 times as long for `getppid`,
  12 times for `fork` and `exec`, and 2.7 times for a CPU loop, because
  TCG has no PCID. This port has not booted on a host yet.
The RAM of a guest is anonymous private memory (`memory-backend-ram`,
`share=off`), which QEMU advises for transparent huge pages (T-2110;
measured by the operator under nested KVM: a first touch of 4.5 to 5.0 us
against 37 to 55 us with a shared memfd). Each guest has a virtio balloon
with free-page reporting (`--podvm-balloon off` removes it; each other
tier refuses the flag by name). A
podos kernel has the driver built in. With the Alpine kernel podvm loads
its module `virtio_balloon` from the modloop, which it fetches once into
the store; with another kernel the balloon works only where the kernel has
the driver. A guest from a saved
state has the balloon too (T-2123): the device is part of the shape of
the state, so the save and the load have the same line. Measured under TCG (experiment 500): a guest of 2G
filled and freed 1000 MiB of a tmpfs; the resident set of QEMU went from
1,259 MiB to 291 MiB within 8 s with the balloon, and stayed at 1,257 MiB
without it; 1,192 MiB of the 1,257 MiB were transparent huge pages.
`PODVM_MACHINE_IMAGE_KERNEL=1` boots the one kernel of the image in place
of the pinned kernel, and `PODVM_MACHINE_IMAGE_KERNEL=RELEASE` the kernel
of that release (T-1994): `/boot/vmlinuz-RELEASE` or
`/usr/lib/modules/RELEASE/vmlinuz`, a bzImage of x86. The guest boots on
the root disk of the image with podvm's own initramfs, not with the initrd
of the image; podvm takes the modules of the run out of
`/lib/modules/RELEASE` of the image, with each module that its
`modules.dep` names, and decompresses `.ko.gz`, `.ko.xz` and `.ko.zst` on
the host. The image needs `modules.dep` (`depmod`). Each run needs
virtio_pci, virtio_blk, ext4 and overlay; a NIC needs virtio_net, a `-v`
needs 9pnet_virtio and 9p, and `-t`, `run -d`, `--podvm-channel` and
`--podvm-sealed` need virtio_console. The serial console (8250 with
`SERIAL_8250_CONSOLE`), `DEVTMPFS` and `BLK_DEV_INITRD` must be built in. A
driver that is not a module, not in `modules.builtin` and not `=y` in the
config of the release exits 125 before the boot with one line that names
it. Without a config and `modules.builtin`, only the boot tells: a module
that the kernel does not load ends the run with 125 and its line. A
kernel with no serial console gives the host no marker; that case is not
measured. A saved state does not serve this route, so each run boots.
`PODVM_MACHINE_KERNEL`, `PODVM_MACHINE_ROOT=initramfs`, `--podvm-engine`
and an arm64 guest exit 125. Measured under TCG with a kernel of Debian 13
on the Arch Linux image (experiment 491): a run with systemd as PID 1 and
a 9p volume took 28.8 s with the build of the root disk. KVM and nested
KVM are not measured.
The machine tier needs `qemu-system-x86_64` on the host; `podvm doctor`
checks it. Where the host has none, `run --podvm-tier=machine`, `podvm
windows` and `run windows:NAME` fetch a pinned static QEMU 11.1.3 and its
firmware into the store (T-1875); `podvm machine ssh` looks on PATH only.
`podvm doctor` reads `PODVM_QEMU`, the store and PATH. A host with no QEMU
yet and a store pin for it gives the state `fetchable` and exit 0, not a
refusal; `podvm doctor --fetch` fetches the QEMU, its firmware and the guest
kernel into the store first, and a later run finds them there. A host with
no QEMU and no pin, or a failed fetch, gives `refused` and exit 1
(T-2291, PodUtils/podvm#804). `skip` never moves the exit code.
`podvm box` and the `box` lines of `podvm doctor` count the store QEMU in
the same way: where `/dev/kvm` opens and a pin exists, a new box takes
`machine/kvm` and fetches the QEMU before the guest starts; a failed
fetch is named in the line of the box, which then takes the next rung or
is refused by its trust or profile (T-2317). `podvm run` with no tier
flag never takes the machine tier, so the `selected:` line of `podvm
doctor` does not change. `--podvm-mem` sizes the virtual machine, as QEMU's `-m` does,
and the guest kernel keeps a part of it: `MemTotal` is 85 % of 256M,
92 % of 512M and 95 % of 1G (T-1849). The least value is 256M: a guest
of 256M booted, a guest of 64M ended before the payload, and 128M is not
measured. A smaller value is refused with 125, and the line names the
minimum (T-2100).
`podvm machine ssh` and `podvm windows` boot a guest
([architecture](architecture.md)).

The init of each guest mounts cgroup2 at `/sys/fs/cgroup`, and
`podvm guest-net --load` brings `lo` up in each guest that carries podvm
(T-1780). These flags of the machine tier change the
guest; each other tier refuses them, except as the incus paragraph below
states:

- `--podvm-net none` boots the guest with `-nic none`, so `lo` is its
  only link (T-1751). It refuses `--network broker`.
- `--podvm-channel HOST_SOCKET:127.0.0.1:PORT` gives the guest one
  `virtio-serial` port on a chardev socket in a directory of mode 0700.
  In the guest, a connection to the loopback port reaches a new
  connection to `HOST_SOCKET` on the host (T-1751, T-1778).
- `--podvm-sealed` takes the run as a tar bundle on stdin: a file
  `.podvm-run.json` with `argv`, `env` and `workdir`, and the files of
  the guest (T-1751). An empty, missing or null `argv` runs the command
  of the image, as a run with no command does, and a missing `workdir`
  keeps the directory of the image (#517). The root entry `./` that
  `tar -C DIR -cf X .` writes changes nothing in the guest, and a
  directory member over a directory of the image, or over a link of the
  image to a directory, keeps the one of the image (T-1954). A member
  with `..` or a leading `/` is refused with 125 before the boot. A
  bundle that does not unpack in the guest ends the run at once with 125
  and the reason. The bundle reaches the guest
  through the one `virtio-serial` port only. The guest has no NIC, no 9p
  volume and no stdin file. A command, `-e`, `-w`, `-v`, `-t` and `--network broker`
  are refused. Experiment 445 finds no value of the bundle in a host
  process or a host file, during and after the run.
- `--podvm-engine` loads the modules of a container engine (a bridge,
  `veth`, netfilter, overlayfs) from the pinned modloop at the boot
  (T-1780). Docker 27.5.1 then runs with overlay2 on cgroup2 and a
  bridge network (experiment 447). The modules load only with the flag,
  because they add time to each boot. podvm adds no `iptables`: the
  image of the engine brings it.
- `--storage-opt size=N` (64m to 16T) gives the guest a disposable
  ext4 disk of N bytes (T-1968). podvm writes the empty file system into
  a sparse file in the directory of the run, with no tool of the host,
  and refuses the run where the host has less than N bytes free. The
  guest loads the ext4, virtio disk and overlay modules of the pinned
  modloop, and the disk is the upper layer of the overlay of its root,
  in place of the tmpfs (T-1994). A write to the root or to
  the working directory past the size gets ENOSPC. A `-v` volume is a 9p
  mount of a host directory, and the disk does not bound it. A guest
  that cannot mount its disk ends the run with 125 before the command.
  The run boots and does not use a saved state, and the disk goes at the
  end of the run. An arm64 guest refuses the flag. A kernel of
  `PODVM_MACHINE_KERNEL` refuses it where its config does not build ext4,
  the virtio disk and overlay in, or where podvm cannot read its config
  (T-2269), with the cause.
- `--disk SRC:GUEST[:ro]` attaches a persistent ext4 data disk (T-2110).
  `podvm disk create NAME|PATH --size N` writes the disk with no tool of
  the host; `podvm disk ls` and `podvm disk rm NAME` list and remove the
  disks of the store. `podvm guest-root` mounts each disk by its serial at
  GUEST before the init of the run or of the image (systemd), so a file
  that the guest writes there is on the disk for the next run. `:ro`
  mounts a snapshot read-only: a write gets EROFS, and the file does not
  change. A run holds a lock of each disk: one writer, or readers only. A
  second run that breaks this rule, a file that is no ext4 disk of the
  caller, and a guest with its root in the initramfs (`--podvm-engine`,
  `PODVM_MACHINE_ROOT=initramfs`, a foreign guest) exit 125 with one
  line. The data reaches the disk at the `sync` of the end of the run;
  `stop --sync` with `FIFREEZE`, a qcow2 disk and the incus tier are not
  done yet.

The guest does not honour `--podvm-confine`, `--user`, `--hostname`, `--add-host`,
`--read-only`, `--tmpfs`, `--ulimit`, `--security-opt`, `--cap-add`,
`--cap-drop`, `--privileged` or `--label`, so the machine tier refuses each by name with exit 125,
before the boot (T-1808). With `--podvm-init=image` the guest honours
`--user`: the command runs as `--user`, else as the `USER` of the image,
with the supplementary groups that the image gives that user. podvm
resolves the user in the files of the image before the boot; a user or a
group that the image does not have refuses with docker's words and exit
125 (T-2294). With podvm's own init the command runs as root. `exec` into
a guest of `run -d` runs as `--user` of `exec`, else as the user of the
run, and `--user 0` gets the groups of root in the image. A user that the
guest does not have ends `exec` with docker's words and exit 126
(T-2302).

`run --podvm-tier=emulate IMAGE CMD` runs the command under a static
qemu-user of `PATH` (`qemu-ARCH-static`, else `qemu-ARCH`), else the
pinned qemu-user of PodUtils/podos in the store (T-2118), and the
emulator itself runs on the native-static rung (T-1651). So each path of
the guest resolves in the image: a path absent from the image is ENOENT
and never a file of the host, an absolute link stays in the image, and an
exec of the guest enters the emulator again. An image of another
architecture runs the same way, with `--platform`. The cost is that of
qemu's TCG (`go version` of the golang image: about 50 s, with the
extraction). `exec` and `create` refuse the tier.

`run --podvm-tier=incus IMAGE CMD` runs the command in a disposable
instance of an incusd that answers on its socket (`PODVM_INCUS_SOCKET`, or
`INCUS_DIR/unix.socket`), and gives its stdout, stderr and exit code
(T-1718, [incus](incus.md)). podvm imports its extracted image with the
owners that the image intended, and is the init of the instance. The
command is not PID 1, except with `--podvm-init=image`. `run -d` and `create` keep the instance, and `ps`,
`start`, `stop`, `rm`, `logs` and `exec` with the tier act on it; incusd
keeps its state, and podvm keeps no record of it (T-1722). `logs -f`
follows the log, and `logs --limit-bytes N` writes its first N bytes;
podvm reads the log file in pieces of 64 KiB from the offset that it
wrote last, so a log of any size is read (T-2046). `inspect` gives the state, and `tier = incus` in
`$store/config` selects the tier with no flag where an incusd answers;
`-v` is a disk device of the instance (T-1722), and `--podvm-mem` and `--podvm-qemu-arg` are refused by
name, and the instance has no network
under route A. `--podvm-net none` masks each NIC of the profile, and
`--podvm-channel HOST_SOCKET:127.0.0.1:PORT` mounts the host socket in the
instance, where podvm's init relays each connection to the loopback port
to that socket; it is not an incus `proxy` device (T-1779, [incus](incus.md)).
A run where no incusd answers exits 125 and names the
socket. The image carries podvm as the init of the instance (T-1722).
`run -d` and `create` with `--podvm-init=image` start the init of the
image (systemd) as PID 1 of the instance, and the command runs by the exec
API after `systemctl is-system-running` gives `running` or `degraded`
(T-1993, [incus](incus.md)). That instance takes 231,072 ids with its own
id map, `/dev/fuse` and an empty machine-id (T-1996), and the import of an
image streams the unified tarball into incusd with no file between
(T-1997). The tarball carries `security.capability` and `user.*` records
of the image (T-1999). The instance does not honour `--podvm-confine`, `--user`, `--hostname`, `--add-host`,
`--read-only`, `--tmpfs`, `--ulimit`, `--security-opt`, `--cap-add`,
`--cap-drop`, `--privileged`, `--label`, `--timeout`, `-t`, `--device` or `--ports`, so the incus tier
refuses each by name with exit 125 (T-1854). With `--podvm-init=image`
the instance honours `--user`: podvm in the instance resolves `--user`,
else the `USER` of the image, in the files of the instance when the
command starts, and the command runs with those ids and the
supplementary groups of the image. A user that the image does not have
ends the start with docker's words and exit 125, and the instance goes
(T-2295). With podvm's own init the command runs as root. Where the image
and `-e` give no `HOME`, the command gets the home of its user in the
`/etc/passwd` of the instance, as in docker. `exec` runs as `--user` of
`exec`, else as the user of the run, with the home of that user where no
`HOME` is given; `--user 0` gets the groups of root in the image, and a
user that the instance does not have ends `exec` with docker's words and
exit 126 (T-2302).

A session can start a KVM guest where `/dev/kvm` exists, with a timeout,
and no emulator may stay after the run ([decisions](decisions.md), 2026-11-09).
Check for usable KVM on this host. The machine tier uses TCG when KVM
is unavailable and no accelerator is required.
`kvm.yml` (T-1682) runs the KVM leg on a hosted runner.

A ValidationOS or DOS guest has no network (a mailbox run with `-nic none`).
A desktop guest (`windows:11`, `10`, `2025`) has a user-mode NIC (T-1865).
It reaches the loopback of the host at 10.0.2.2, as the Linux guest does
([decisions](decisions.md), C36). `run -d -p [IP:]HOST:GUEST windows:NAME`
forwards a port of the host, on 127.0.0.1 where no address is written;
`podvm port NAME` prints the forwards, `podvm windows rdp NAME` waits for
the X.224 Connection Confirm of RDP on the forward of 3389, and `podvm
windows creds NAME` prints the user `podvm` and the password (T-1869).
`--podvm-net none` keeps the NIC for `-p` and sets `restrict=on`: the
guest reaches no address. The user-mode network of QEMU gives no ICMP
echo to the internet, so `ping` in the guest fails where `curl` works
(the behaviour of QEMU; experiment 470 measures it on `kvm.yml`). The
door of the Windows guest refuses by name each flag of `run` that it does
not honour (`-e`, `-w`, `-v`, `--user` and the rest; T-1870), exit 125.
`podvm pull windows:NAME` fetches and verifies the pinned medium
([decisions](decisions.md), "Windows media"). The operator can give an own
disk image with `windows fetch --url`.
T-1112 records the TCG, KVM, and DOS proofs separately. An earlier KVM
success does not establish current reliability.
[The earlier text](history/limits-before-2026-11-24.md) says that the Windows guest has no network.

## The init of an image

`run --podvm-init=image IMAGE CMD` boots `/sbin/init` of the image
(systemd) as PID 1 and runs the command after `systemctl
is-system-running` gives `running` or `degraded` (180 s at most,
`PODVM_INIT_BOOT_TIMEOUT` sets 1 to 3600 s; `offline` and `unknown` are
not final; else 125 with the state and the last lines of the console of
the init). The end of the command ends the init: SIGRTMIN+4, 10 s, then SIGKILL (T-2002, call
C26). Experiment 465 measures each line below as uid 1000.

- The namespace rung holds it for a foreground `run` of a caller that is
  not uid 0, where the host gives two things. The first is the
  subordinate id range of the caller (`newuidmap`, `newgidmap`,
  `/etc/subuid`, `/etc/subgid`): a unit with `User=mysql` then runs as
  the uid of mysql, and its files belong to that uid (a subordinate id
  on the host). The second is a delegated cgroup2 subtree: a directory at
  or above the cgroup of podvm that the caller can write. systemd as PID 1
  ends without one ("Failed to create /init.scope control group"). Where
  the caller has none and a user manager of systemd answers on the user
  bus, podvm asks it for a scope with `Delegate=yes` (`busctl` of the
  host, T-2004, experiment 466); the init of the image then gets no
  controller of cgroup2.
- `run -d` and `create` with no tier take the namespace rung only, for a
  caller that is not uid 0 (T-2002, experiment 465, clause 10). The
  supervisor of the init is PID 1 of a PID namespace of its own, under a
  child of the launcher in a user namespace with the range; `run -d`
  returns when the boot is complete, and a boot
  that fails ends it with 125 and the line of the failure, with no record
  left. `exec` joins the namespaces of the init: it sees the units and
  the bus, runs as the user of `-u` with the groups of the image, and
  with `-t` gets a pty of the init. `stop` gives the command SIGTERM;
  when the command ends, the init gets its power off (SIGRTMIN+4, 10 s),
  and the end of the supervisor ends each process of the PID namespace.
  `start` and `restart` boot the init again, from a cgroup that the
  caller can write. Where the host lacks a part, the verb refuses by
  name: no other route keeps an init for a container that stays, except
  `--podvm-tier=incus`. A `-v` at or under `/tmp` lands on the tmpfs
  that the init gets on `/tmp`. An `exec` with no `-t` has the
  descriptors of the caller, and a terminal among them has no name in
  the image. A command of `exec` runs in the cgroup of the run where
  the host lets the caller move a process there, else in the cgroup of
  the caller. A `rm -f`, a `kill` or the bound of `stop` ends the
  supervisor with SIGKILL, and each process of the run with it; the init
  then gets no power off.
- A run with the init on the namespace rung, in the foreground or as a
  container that stays, refuses `--podvm-confine`, `--ulimit`,
  `--security-opt no-new-privileges` and `--device` by name with 125
  (T-2017), and `--cap-add`, `--cap-drop` and `--privileged`
  (PodUtils/podvm#751): the supervisor of the init starts the init and the command
  with no entry of pod-enter. The runsc tier and the machine tier are not
  measured for these flags.
- With `-t`, the command of a run with the init on the namespace rung
  gets a pty of the devpts instance of the init, as the leader of a
  session of its own: `tty` names `/dev/pts/N`, and job control works.
  podvm relays the terminal of the run to that pty, with its window size
  (looked at each 250 ms). In a guest of the machine tier the terminal
  is `/dev/hvc0`, as with podvm's init.
- The init is PID 1 of a PID namespace, not of the host. It has a mount,
  a cgroup, an IPC and a UTS namespace of its own and the network of the
  host. `/sys` is read-only, `/dev` is a tmpfs with the nodes `null`,
  `zero`, `full`, `random`, `urandom` and `tty` of the host and a devpts
  instance, and the capabilities CAP_NET_ADMIN, CAP_SYS_MODULE,
  CAP_SYS_RAWIO and CAP_SYS_TIME are out of the bounding set, as they
  hold nothing in a user namespace.
- Where the host lacks a part (no range, no delegated cgroup, a caller
  that is uid 0) and has user namespaces, the run takes the runsc tier and names the part on
  stderr (T-2007). The init is PID 1 of a sandbox: gVisor's kernel gives
  it a cgroup2 tree and each uid, and the code of the image runs on the
  CPU of the host. The owners of the image go onto the files in the
  sandbox. Each write of the root goes to an overlay that ends with the
  run; a volume is a bind mount. `systemd-sysctl.service` is masked, as
  the sandbox takes no sysctl. `uname -r` names gVisor, and a program
  that needs a call that gVisor lacks fails there. The tier takes no
  `-t`, `--timeout` or `--tmpfs`: such a run goes to the guest. The
  tier runs gVisor's `runsc` of `PODVM_RUNSC`, else of PATH, else the
  pinned gVisor `20261102.0` of the store: podvm fetches it once
  (75,332,313 bytes for x86_64) and checks each file by its SHA-256
  before each run (T-2009). A failed fetch stops the tier with exit 125
  and one line. On the cloud host a run with MariaDB and
  PostgreSQL takes 10 s on this tier, as on the namespace rung, and 46 s
  in the guest under TCG.
- Where the host has no user namespace (the userland rung), or the fetch
  of gVisor fails,
  the run takes the machine tier
  and names the part on stderr. On the root disk of the image (T-1994),
  where `/sbin/init` of the image is systemd, systemd is PID 1 of the
  guest itself: in a run that the saved state below serves (call C27),
  in the guest that podvm boots to save the state, and in each other
  run. podvm writes the unit `podvm-run.service` into the root,
  masks the getty units of the console and `systemd-firstboot.service`,
  and turns the status of the boot off. The unit waits until
  `systemctl is-system-running` gives `running` or `degraded`, then runs
  the command in its cgroup, and the exit code comes back on the serial
  line. One bound from the start of the init (`PODVM_INIT_BOOT_TIMEOUT`,
  180 s by default) ends a run whose unit does not start or whose init
  does not get ready, with one line and exit 125 before the command.
  With an init that is not systemd and with
  `PODVM_MACHINE_ROOT=initramfs`, the init is PID 1 of a PID namespace of the
  guest, with real root and each controller of cgroup2 (T-2002), and a
  saved state keeps its root in the initramfs.
  The guest has the limits of "Guests" above; a volume is a 9p mount, and the
  network is QEMU's user-mode network. Under TCG on the cloud host a run
  of `true` takes 24 s to 27 s with four vCPUs, and QEMU holds 2.6 GB of
  memory for an image of 584 MB; the namespace rung takes 3 s.
- The machine tier saves the state of a guest that booted the init of an
  image, and each later run of the image starts from that state
  (T-2008). Before it starts the payload or channel relay, the first run
  boots the guest and saves its state in the store
  (`machine/state-DIGEST-KEY.vm`, as large as the memory the guest uses).
  It then gives the guest its command, and
  a later run loads the state and gives its command, its environment,
  its volumes, the time of the host and a seed for the random pool of the
  guest. With `--podvm-channel`, the state has a channel device. Each run
  supplies its own host socket and guest port. The guest sets the run's
  `--pids-limit` before it starts the payload (T-2094). A state is used
  only with the same image digest, podvm, QEMU
  (its file and its version), CPU (under KVM also the kernel of the
  host), guest kernel, memory, vCPUs and arguments of the emulator; each
  other run saves a state of its own, and the store keeps the two that
  were used last for an image. Requests with `-t`, `run -d`,
  `--podvm-engine`, `--podvm-sealed`, `--network broker`, more than four
  volumes, more than 64 KiB of stdin, an arm64 guest or a kernel from
  `PODVM_MACHINE_KERNEL` or `PODVM_MACHINE_IMAGE_KERNEL` use a fresh boot, with systemd as PID 1 of the
  guest on the root disk where the image has it (T-1994). On the root
  disk the state holds the memory of the guest with its upper layer (a
  tmpfs); the disk stays out of the state, and its SHA-256 (from its
  trailer) is a part of the fingerprint, so the state of one disk never
  loads with another. Each run of one state has the machine-id,
  the boot id, the monotonic clock and the service processes of the
  save: a secret that a service made at its start (a session key, the
  state of a random generator in its memory) is the same in each run.
  With `--verbose` the console of the boot is not shown for such a run.
  A SIGTERM or another forwarded signal during the save of a state ends the
  run at once with one line and leaves no partial state file (T-2048,
  experiment 480).
  A state that does not load, or whose guest does not take the command,
  gives a boot with one line on stderr, and podvm removes that state.
  After three such failures in a row podvm tries no state of that shape
  for a day (the marker `state-DIGEST-KEY.bad` holds the count and the
  last reason; remove it to try again). podvm checks the length of a
  state file, not its bytes. `PODVM_MACHINE_STATE=0` boots each guest;
  `pipe` saves and loads through a pipe of `cat`, which podvm also takes
  by itself where QEMU has no `file:` transport (before QEMU 8.2).
  `rmi` removes no state and no base archive of an image. Measured under
  TCG on the cloud host with MariaDB and PostgreSQL of Debian 12 under
  systemd (experiment 468): the first output of the command comes 1.3 s to
  1.6 s after the start of a run from a state, and 19 s to 20 s after the
  start of a run that boots; the state is 1,539 MiB, the save takes 2 s,
  and QEMU holds 2.3 GiB in place of 3.7 GiB. KVM is not measured.
- The userland rung itself boots no init: its PID 1 is the PID 1 of the
  host, `setresuid` to another uid gives EPERM (T-0711), and the kernel
  gives a PID namespace only with a user namespace or CAP_SYS_ADMIN. Its
  route is the guest. Experiment 467 measured User-Mode Linux in its
  seccomp mode on a host that denies `ptrace` and each namespace: 15 s
  for a run with systemd as PID 1. T-2005 plans it as a tier; it waits
  for the UML kernel and its launcher in a crate of podcrates
  (podcrates@T-975), as podvm carries no kernel.
- When the command ends, the init gets SIGRTMIN+4 and 10 s for the stop of
  its units. Where nothing of the run can stay (each volume read-only;
  on the namespace rung also `--rm`), it gets SIGKILL at once (T-2010).
  `PODVM_RUNSC_ARGS` gives more flags of `runsc`, each a flag, after the
  flags of the tier; a flag that breaks the tier is the caller's.
  Experiment 468 has the times of each route.
- `run -d`, `create` and `exec` with the init hold on the incus tier;
  `run -d` and `exec` also on the machine tier, with systemd as PID 1 of
  the guest (T-1994). `create` with the init holds on the incus tier only
  (T-1993). On the namespace rung, the command of `--user NAME` gets the
  primary group of the user and each group of `/etc/group` of the image
  that lists the name; `tty` in a command of `-t` names no device. The
  runsc, machine, pvm and incus tiers run the command as `--user`, else as
  the `USER` of the image, with the same groups (T-2280, T-2294, T-2295).

## Network lab

`podvm lab scenarios` lists 27 scenarios of `pod-netlab` (checked at
podcrates `v0.85.0`); sand-net listed 39 (TODO/net.md T-1847). These 12 are absent,
as each needs a knob of issue 180 (`--vpn`, `--killswitch`, `--vpn-down`,
`--uplink warp`, `--cfrs-pod`) and a WireGuard server, a live uplink or
`podnet pod`, so none is an offline lab (podcrates@T-348): `vpn-full`,
`vpn-split`, `vpn-v6-only`, `vpn-udp-blocked`, `vpn-bypass-policy`,
`vpn-leak`, `vpn-killswitch`, `warp-uplink`, `warp-v6-only`,
`warp-no-udp`, `warp-443-only` and `corp-proxy-pod`. The differences that
stay, each with its reason in the README of `pod-netlab`: `--loss` stops
at 20 % (past it a TCP probe gives no verdict in its time limit);
`--nat64` alone has no DNS64 (`--dns64` is a flag of its own, and
`nat64-dns64` sets both); the knob sets of `symmetric-nat`, `pmtu-ok`,
`pmtu-blackhole`, `cgnat`, `cgnat-dnat`, `nat64-dns64`, `nat64-web`,
`locked-443` and `corp-proxy` come from the names of the scenarios, as no
source of sand-net's values exists (podcrates@T-586). `--icmp allow` is a
word for `pass`.

## Parked Windows lane

The Windows lane on wsl-toolkit is parked since 2026-11-06
([decisions](decisions.md)). These limits apply to that lane only.

Nested KVM in the Windows base can stop the Windows host. On 2026-09-30 a
KVM proof left an emulator that SIGKILL did not remove, and the host then
failed. The KVM proof driver requires `--accept-host-risk`, and refuses
beside another emulator or below 6144 MiB available. With `--unattended`
it starts the proof detached and holds a T-1609 watchdog on its session.
It refuses unless the watchdog answers a probe first.

`/dev/kvm` in the base is `crw-rw---- root kvm`, set by hand because the
node shipped as `crw------- root root` and the guest account is uid 1000.
That mode is per boot: the base's own
`/usr/lib/tmpfiles.d/static-nodes-permissions.conf` replays
`z /dev/kvm 0666 - kvm -` on every boot. After a reboot, reapply the mode
or run the guest as root.

A Windows base probe can report usable without cgroup delegation.
On the recorded host, engine memory and CPU limits are accepted but not enforced.
Read the current `base status --probe` result before a resource-limit claim.
The delegation is absent from the host's WSL configuration, and the
toolkit does not install it. `base ensure --repair` reports the condition
and does not repair it (T-1610). No task owns it, because only a change
to the host clears it.

⚠ **`podvm` does not need cgroup delegation; it uses a delegated subtree where the host gives one.**
`--memory` (`-m`), `--cpus` and `--pids-limit` hold on the incus tier, as
the keys `limits.memory`, `limits.cpu` (or `limits.cpu.allowance`) and
`limits.processes` of the instance ([machine](../TODO/machine.md) T-1897),
and for `run` and `run -d` of the native tiers where the host delegates a
cgroup v2 subtree to the caller: podvm makes one leaf `podvm-ID` for the
run, writes `memory.max`, `cpu.max` and `pids.max`, and names an OOM kill
([cli](../TODO/cli.md) T-1747). Each other case (no delegation, a cgroup
v1 host, `create`, the machine tier) refuses each of them with exit 125
and a named reason, instead of an accepted flag that does nothing.
`podvm probe --json` gives the same decision in the key `cgroup`
(T-2115): `delegated` is the directory where a run makes its leaf, or
null; `controllers` lists the controllers of the three limits that a leaf
there gets (a limit whose controller is not in the list refuses with exit
125); `why` is null, or one word of `no-mount`, `cgroup-v1`,
`no-membership`, `no-write`, `missing-controllers`, `root`,
`holds-process`, `other-owner` and `controllers-refused`; `reason` is the
line that `run` prints. The probe writes no controller: it makes and
removes one test cgroup, and opens `cgroup.subtree_control` for write.
`podvm update --podvm-tier=incus` changes the three limits of a running
incus container (T-2093; [the incus tier](incus.md#change-live-resource-limits-t-2093));
`update` has no other tier.
`--ulimit nproc=` and `--ulimit as=` hold on each tier, also for
`run -d`. The hazard is the engine underneath podvm, which
accepts those limits silently; [RULES](../TODO/RULES.md) section 8 says an
option accepted by an engine does not prove enforcement.
