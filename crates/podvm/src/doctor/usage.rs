//! The usage text of `podvm doctor` (TODO/cli.md T-1337, T-2273, T-2291).

pub const DOCTOR_USAGE: &str = "\
usage: podvm doctor [--strict] [--json] [--fetch] [store_exec]

  Check what this machine can run and say how to fix what it cannot:
  the machine legs with one fix line per missing piece, the disk free
  against the file-size ceiling, and whether a memfd executes
  (memfd_exec, TODO/enter.md T-1688). kvm or tun missing alone is a
  note, not a failure: that is the TCG profile, not a refusal
  (TODO/machine.md T-1301, T-1306).

  The scope group checks each capability of the widened scope (the
  native-static rung, the syscall tier, openat2, Landlock, user-mode
  networking, the emulate and incus tiers, the proxy, the space of the
  store, the downloaded assets): ok, MISSING with a fix line, or cannot
  be fixed on this host (TODO/cli.md T-1667).

  The rung group gives one row for each rung of podvm (namespace,
  supervise, chroot, userland, native-static, runsc, machine-kvm,
  machine-tcg, pvm, incus): yes, no with the reason and a fix, or
  not_tested where the probe cannot check the context of a launch. The
  line `selected:` names the rung that a default `podvm run` enters on
  this host, as `system info` does. A row is a prediction of this
  process's context; a run checks again (TODO/cli.md T-2273).

  The lines `box TRUST, kernel KERNEL, [no] emulation:` name the rung
  that a new `podvm box` takes with each trust and each profile
  (--kernel shared or own, --allow-emulation), its isolation grade and
  the flags of `podvm run -d` that enter it, or the refusal: exit 79 of
  podvm box with each stronger rung and its reason, or exit 80 with
  each rung that the profile admits and its reason. The JSON key `box`
  has one object for each line, with `trust`, `kernel_policy`,
  `allow_emulation`, `rung`, `grade`, `flags`, `refusal` and `exit`.
  podvm box reads the same ladder: the rows above give the facts of
  incus and runsc (TODO/cli.md T-2307, T-2312).

  The line `box config:` names the configuration of a box in the
  current directory: the .podvm.toml, its extends chain, the user's
  config.toml and its [caps]. The JSON key `config` gives user,
  user_present, project, extends, caps (max_cpus_milli, max_memory),
  values (each key with its value and its source: the file, the file
  and [profile.NAME], or default), setup (the commands, the timeout and
  runs_without_flag) and error: the line of a refusal, as podvm box
  gives it, else null (TODO/cli.md T-2274).

  The last line, `machine profile:`, has three states, and the JSON key
  `machine_state` gives the same word (TODO/cli.md T-2291):
    available   a QEMU of the run is there: PODVM_QEMU, the store copy or
                PATH. Profile `full` (KVM) or `tcg`. Exit 0.
    fetchable   no QEMU is there yet and the store pins one for this host:
                the first run of the machine tier fetches it. The line
                reads `available after a fetch (...)`; doctor does not
                test the network. The legs that need the QEMU print
                `skip`, and the rung rows of the machine tier read
                not_tested. Exit 0.
    refused     the host cannot run QEMU: no QEMU on PATH and no pin for
                this host, a fetch that failed, or another leg of the
                tier fails. The line names the missing pieces. Exit 1.
  A line that starts with `skip` is a check that did not run: it never
  moves the exit code. Only a line that starts with `fail` (exit 1) and,
  under --strict, `MISSING` moves it; `note`, `cannot` and `ok` never do.

  --fetch      fetch the pinned QEMU with its firmware and the guest
               kernel into the store first (the fetch of a run, bounded by
               its retries and its checks of size and sha256; it prints
               one line on stderr for each step and each failure), then
               check again. A fetch that fails makes the profile
               `refused` with the cause, so the exit code is 1. A piece
               that is in the store stays there: a later run of the
               machine tier finds it and does not fetch it again, so
               those pieces need no network at that run.
  --strict     exit 1 on a MISSING of the scope group as well.
  --json       print one JSON document on stdout, from the same table as
               the text, with the keys schema (1), selected, box,
               config, rungs, assets, checks, fixes, unmeasured, machine_profile,
               machine_state and exit. box has one object for each trust
               (trust, rung, grade, flags, refusal). Each rung and asset
               has rung or asset, available
               (true, false or not_tested), reason, fix and evidence.
               Other lines go to stderr. The exit code is the code of
               the text mode.
  store_exec   print one row: whether files created under the store
               execute (`yes` or `no` with the detail). A `noexec`
               store refuses the first run before pulling (TODO/image.md
               T-1418), and this row is how a caller checks that first.

  exits 0 every check holds, 1 a check fails with its fix, 2 a
  required leg was never measured, 125 a flag error or a --json document
  that could not be written to stdout. A rung row never moves the code.
";
