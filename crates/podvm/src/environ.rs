//! The environment variables that a user sets to change what podvm does
//! (TODO/cli.md T-2001 OP-01). `podvm man` prints [`USER`] as its ENVIRONMENT
//! section, and the same table gives the facts of `man --json`, `--roff` and
//! `--llms`.
//!
//! ⛔ Each `PODVM_*` name that a source reads has exactly one home: [`USER`]
//! (a user sets it), [`INTERNAL`] (podvm sets it for its own processes) or
//! [`DEV`] (a test, a measure, a build or a developer tool uses it). The unit
//! test scans the sources, so a new name with no home fails it.

/// One variable that a user sets.
pub struct Var {
    pub name: &'static str,
    /// The values that the code takes, or a dash where any value works.
    pub values: &'static str,
    pub effect: &'static str,
}

/// A group of [`USER`] rows.
pub struct Group {
    pub name: &'static str,
    pub vars: &'static [Var],
}

const fn v(name: &'static str, values: &'static str, effect: &'static str) -> Var {
    Var {
        name,
        values,
        effect,
    }
}

/// Each variable that a user sets, in groups.
pub const USER: &[Group] = &[
    Group {
        name: "Store, images and registries",
        vars: &[
            v(
                "PODVM_STORE",
                "a directory",
                "Names the store of images and containers. A relative path is made absolute \
                 against the working directory when podvm starts. With no value, podvm uses the \
                 XDG data directory, then $HOME/.local/share/podvm (with $HOME unset, the home \
                 of the user's entry in /etc/passwd). With neither, each command that needs \
                 the store exits 125 with one line. The flag --store sets it too.",
            ),
            v(
                "PODVM_CONFIG",
                "a file",
                "Names the file of insecure registries, one host for each line, with # comments. \
                 With no value, podvm reads $XDG_CONFIG_HOME/podvm/registries.conf.",
            ),
            v(
                "PODVM_INSECURE_REGISTRIES",
                "hosts",
                "Lists registries that podvm reaches without TLS verification, as docker's \
                 --insecure-registry does.",
            ),
            v(
                "PODVM_DEFAULT_PLATFORM",
                "os/arch[/variant]",
                "Sets the platform of an image when no --platform flag is present. \
                 DOCKER_DEFAULT_PLATFORM has the same effect, and this variable wins.",
            ),
            v(
                "PODVM_SPARE_TREE",
                "0",
                "0 turns off the spare tree and the deferred removal of a container tree. Any \
                 other value, or no value, leaves them on.",
            ),
            v(
                "PODVM_PULL_PHASES",
                "any value",
                "Makes podvm pull print the time of its phases on stderr.",
            ),
        ],
    },
    Group {
        name: "Launch of a foreground run",
        vars: &[
            v(
                "PODVM_USERNS",
                "0",
                "0 stops a foreground run of a caller that is not uid 0 from opening the user, \
                 PID and UTS namespace of podvm (call C21 of docs/decisions.md). A run that has a \
                 volume (-v, --tmpfs or --read-only) then gets the userland loader family. A run \
                 with no volume gets the namespace rung of pod-enter, which opens a user and a \
                 mount namespace itself. Any other value leaves the entry on. The --verbose \
                 banner then shows mode=namespace beside probe rows of the host.",
            ),
            v(
                "PODVM_USERNS_RANGE",
                "0, 1 or START:COUNT",
                "0 stops the user namespace of a run of a caller that is not uid 0 from mapping \
                 the subordinate id range of the caller (/etc/subuid and /etc/subgid); it then \
                 maps one id, the caller's. By default a run maps the range where newuidmap, \
                 newgidmap and a range for the caller exist, also for run -d, create and start, \
                 so that -u UID and the image's USER drop for real. A range of any size serves; a \
                 uid or gid above it keeps the caller's access. In a user namespace that a runtime \
                 made (an incus container), the range must lie inside the ids of its own map, and \
                 the map must hold uid 0 and gid 0. A caller with a range that podvm does not use \
                 gets the reason in one line, with -u UID or --verbose. Any other value leaves it \
                 on. For uid 0 the range is off by default (the ids of the host); 1 asks for the \
                 line of root in /etc/subuid and /etc/subgid, and START:COUNT names the range \
                 (START 1 or more). A foreground run of uid 0 then maps 0 START COUNT, so the \
                 payload is host uid START, not host root, and each verb of the store (rm, ps, \
                 pull, images and others) runs in that range too. HOME and the store must be \
                 directories that uid START can reach (PODVM_STORE); else one line says why and \
                 the run keeps the ids of the host. run -d, create and start of uid 0 with the \
                 value stop with exit 125. Where pivot_root gives EPERM (Docker's default \
                 seccomp profile), such a run still exits 125: pod-enter moves the root mount \
                 in place of the pivot only for a range of its own plan, which podvm does not \
                 give yet. That move has an accepted risk: on Linux 6.8 and later the payload \
                 can list the mounts of the host with listmount and statmount, and they stay \
                 busy until the run ends (T-2318, limits.md).",
            ),
            v(
                "PODVM_PROC",
                "require",
                "require stops a run, run -d or create of the namespace rung with one line and \
                 exit 125 where the host refuses a fresh proc and gives the payload no /proc in \
                 its place (an AppArmor profile that refuses each proc mount with EACCES). \
                 Without it, such a run goes on with no /proc and one line that names the \
                 cause. Any other value leaves the run going on.",
            ),
            v(
                "PODVM_MODE",
                "memfd, fuse, tmpfs, rundir, cache",
                "Forces the launch rung of a foreground run. A refusal names the rung when the \
                 host does not allow it. Detached run, create, exec and the machine tier refuse \
                 a value.",
            ),
            v(
                "PODVM_CACHE",
                "1, true",
                "Lets a foreground run use the cache rung. Any other value leaves it out.",
            ),
            v(
                "PODVM_PCACHE",
                "0",
                "0 turns off the translation cache of qemu-user for a foreign image. Where \
                 podvm's qemu-user serves the run (podvm's own binfmt_misc registration, \
                 --podvm-tier=emulate), podvm gives the payload the directory \
                 <store>/pcache/QEMU-CPU/IMAGE at /.podvm-pcache and sets QEMU_PCACHE to it, so \
                 a qemu-user with the cache keeps its translations across processes and runs. \
                 A stock qemu-user ignores it. A QEMU_PCACHE of -e or of the image wins, and \
                 --podvm-volume-base turns it off. Any other value leaves it on.",
            ),
            v(
                "PODVM_EMULATOR",
                "qemu, r64m, arm64emu-user",
                "Names the emulator of a foreign image (T-2126). With no value, a \
                 registration of the host with flag F serves it first. Then, for a \
                 linux/amd64 image on an arm64 host, a static r64m serves it where podvm can \
                 register it in a user namespace: r64m built an x86_64 workload 2.42 times as \
                 fast as qemu-x86_64 (experiment 511, arm.yml run 47461084560). Else a static \
                 qemu-user serves it where a binfmt_misc registration or the emulate tier can \
                 run it, else arm64chroot of arm64emu-user serves a foreground run of a \
                 linux/arm64, linux/arm or linux/386 image on an x86_64 host, with no namespace \
                 and no syscall user dispatch. podvm takes r64m and arm64chroot from PATH, else \
                 the static ones of podos pinned by SHA-256, which it fetches once into its \
                 store. qemu takes qemu-user only. r64m takes r64m only, for a linux/amd64 \
                 image on an arm64 host (a user namespace is needed). arm64emu-user runs each \
                 image that it serves through arm64chroot. An emulator that podvm cannot \
                 find or fetch, or that does not serve the image on this host, exits 125 with \
                 one line. Another value exits 125.",
            ),
            v(
                "PODVM_RUNSC",
                "a program",
                "Names the runsc program of the gVisor tier. With no value, podvm uses runsc on \
                 PATH, else the pinned gVisor of its store, which it fetches once.",
            ),
            v(
                "PODVM_RUNSC_ARGS",
                "flags with spaces between them",
                "Adds flags of runsc after the flags of the tier and before the verb. Each word \
                 must be a flag (-name or --name). A flag of the same name wins over the flag of \
                 the tier.",
            ),
            v(
                "PODVM_UNKERNEL",
                "a program",
                "Names the unkernel-oci runner of --podvm-tier=unkernel. With no value, podvm \
                 uses unkernel-oci on PATH.",
            ),
            v(
                "PODVM_UNKERNEL_ASLR",
                "0, off, 1, on",
                "Sets guest ASLR in the VM of --podvm-tier=unkernel. With no value, 0 or off, the \
                 VM turns it off, so that its JIT reuses the code of each process in the next \
                 one. 1 or on keeps it on. A VM of the other setting is a second VM.",
            ),
            v(
                "PODVM_UNKERNEL_KWCACHE",
                "0, off, 1, on, build, big",
                "Sets the cache sizes of the JIT in the VM of --podvm-tier=unkernel. With no value, \
                 1, on or build, the kernel boots with kw.cache=build (16 MiB for each vCPU), so \
                 that a build keeps more of its code compiled. big takes 32 MiB. 0 or off keeps \
                 the default sizes of the kernel. A VM of another setting is a second VM.",
            ),
        ],
    },
    Group {
        name: "Diagnosis",
        vars: &[
            v(
                "PODVM_DEBUG",
                "any value",
                "Makes run say on stderr whether its probe ran now or came from the probe cache.",
            ),
            v(
                "PODVM_INTERPOSE_DEBUG",
                "1, or any value but 0",
                "Turns on the per-call notes of the interposer in a payload. Set it with -e. A \
                 refusal of the interposer prints without it.",
            ),
            v(
                "PODVM_EXCLUDE_PATH",
                "path prefixes with : between them",
                "Adds prefixes that the interposer does not rewrite to the built-in list. Set it \
                 with -e.",
            ),
        ],
    },
    Group {
        name: "Machine tier and emulator",
        vars: &[
            v(
                "PODVM_MACHINE_ACCEL",
                "kvm, tcg",
                "Selects the accelerator of a guest (call C16). With no value, a guest runs under \
                 KVM where /dev/kvm opens and under TCG elsewhere. kvm with a closed /dev/kvm \
                 exits 125 and boots nothing. For a Windows install, only tcg allows TCG.",
            ),
            v(
                "PODVM_MACHINE_STATE",
                "0, 1, pipe",
                "Controls the saved state of a guest that boots the init of an image \
                 (--podvm-init=image, T-2008). With no value or 1, the first run of an image \
                 saves the state of its guest in the store, and each later run starts from it. \
                 0 boots each guest. pipe saves and loads through a pipe of cat. Another value \
                 exits 125. Each run of one state shares the machine-id, the boot id and what \
                 a service made at its start (call C27). On the root disk of an image whose init is \
                 systemd, the guest of a state, and each run that a state does not serve, have \
                 systemd as PID 1 of the guest (T-1994); PODVM_MACHINE_ROOT=initramfs keeps the \
                 state of the initramfs, with the init in a PID namespace.",
            ),
            v(
                "PODVM_MACHINE_ROOT",
                "disk, initramfs",
                "Selects the root of a guest (T-1994). With no value, an x86_64 guest with the \
                 pinned kernel boots from a read-only disk of its image, which podvm builds once \
                 for each image digest in the store, and each other guest and --podvm-engine \
                 keep the image in the initramfs. initramfs keeps the image in the initramfs. \
                 disk refuses a guest that cannot have the disk. Another value exits 125.",
            ),
            v(
                "PODVM_MACHINE_KERNEL",
                "a file",
                "Names a kernel for an x86_64 guest in place of the podos kernel pvm-guest and \
                 the Alpine kernel (T-2197). The first use is recorded, and a change of the \
                 file is refused. podvm reads the drivers that the kernel builds in from \
                 PODVM_MACHINE_KERNEL_CONFIG, else from the podos manifest \
                 (TARGET-artifact.json) beside the kernel that names its SHA-256 (T-2269). \
                 With built-in 9p, -v is a 9p mount; with ext4, the virtio disk and overlay, \
                 the root disk and --storage-opt size= work; with each module of the engine \
                 built in, --podvm-engine works; without a virtio console, -t, run -d, \
                 --podvm-channel and --podvm-sealed exit 125. podvm goes into an x86_64 \
                 guest on an x86_64 host. \
                 Where podvm cannot read the drivers, -v is a copy, and the root disk, \
                 --storage-opt size=, --podvm-engine and the saved states exit 125 or are \
                 not used, each with the cause.",
            ),
            v(
                "PODVM_MACHINE_KERNEL_CONFIG",
                "a file",
                "Names the kernel config (the .config of the build) of the kernel of \
                 PODVM_MACHINE_KERNEL or of PODVM_MACHINE_KERNEL_<ARCH> (T-2269). It has \
                 priority over a podos manifest beside the kernel. A driver of =y is built in; \
                 a driver of =m is not there, as podvm has no module file of that kernel. A \
                 file that is a symbolic link or not a regular file, is over 4 MiB, is not \
                 UTF-8, has no CONFIG_ line or is of another architecture than the guest \
                 exits 125 with one line. Set with no kernel variable, it gives one line \
                 and podvm does not read it. Each step of the guest probes its \
                 drivers again, so a wrong config gives one line in the guest.",
            ),
            v(
                "PODVM_MACHINE_IMAGE_KERNEL",
                "0, 1, a release",
                "Boots the kernel of the image in place of the pinned kernel (T-1994). 1 takes the \
                 one kernel of the image (/boot/vmlinuz-RELEASE or \
                 /usr/lib/modules/RELEASE/vmlinuz), and a release takes that kernel. The guest \
                 boots on the root disk of the image with the modules of \
                 /lib/modules/RELEASE of the image. A driver that the run needs and the kernel \
                 lacks exits 125 by name before the boot. A saved state does not serve it, and \
                 PODVM_MACHINE_KERNEL, PODVM_MACHINE_ROOT=initramfs, --podvm-engine and an \
                 arm64 guest exit 125. With no value or 0, the guest boots the pinned kernel.",
            ),
            v(
                "PODVM_MACHINE_KERNEL_ARM64",
                "a file",
                "Names the kernel of a linux/arm64 guest in place of the podos kernel \
                 tcg-arm64 (T-2197).",
            ),
            v(
                "PODVM_MACHINE_KERNEL_RISCV64",
                "a file",
                "Names the kernel of a linux/riscv64 guest (an uncompressed Image) in place of \
                 the podos kernel tcg-riscv64 (T-2197).",
            ),
            v(
                "PODVM_MACHINE_KERNEL_LOONG64",
                "a file",
                "Names the kernel of a linux/loong64 guest in place of the podos kernel \
                 tcg-loongarch64 (T-2197).",
            ),
            v(
                "PODVM_MACHINE_KERNEL_PPC64LE",
                "a file",
                "Names the kernel of a linux/ppc64le guest (pseries) in place of the podos \
                 kernel tcg-ppc64le (T-2197).",
            ),
            v(
                "PODVM_MACHINE_KERNEL_S390X",
                "a file",
                "Names the kernel of a linux/s390x guest in place of the podos kernel \
                 tcg-s390x (T-2197).",
            ),
            v(
                "PODVM_MACHINE_QBOOT",
                "a file",
                "Names the qboot image of a guest under PVM (a /dev/kvm of kvm_pvm, T-2112). \
                 With no value, podvm looks in PODVM_QEMU_SHARE, beside the emulator and in \
                 /usr/share/qemu. Under PVM a guest never boots SeaBIOS: with no qboot, or \
                 with the Alpine kernel, which is not a PVM guest, the run exits 125. machine \
                 ssh takes the same qboot (T-2122).",
            ),
            v(
                "PODVM_PVM_KERNEL",
                "a file",
                "Names the PVM host kernel of --podvm-tier=pvm (T-2112), with \
                 PODVM_PVM_MODULES. The first use is recorded, and a change of the file is \
                 refused. With neither variable, the kernel of the image with kvm_pvm boots.",
            ),
            v(
                "PODVM_PVM_MODULES",
                "a directory",
                "Names the modules of the kernel of PODVM_PVM_KERNEL: the directory of one \
                 release with modules.dep, or a root with one lib/modules/RELEASE (an unpacked \
                 linux-image-*-podos-pvm package). One variable without the other exits 125.",
            ),
            v(
                "PODVM_MACHINE_SSH_LOG",
                "an ssh LogLevel, such as DEBUG1",
                "Puts the diagnosis of the ssh client of a machine on stderr.",
            ),
            v(
                "PODVM_QEMU",
                "a program",
                "Names the qemu-system-x86_64 program of each machine tier (a Linux guest, \
                 machine ssh, a Windows or DOS guest, and doctor). With no value, podvm uses \
                 the copy of QEMU in the store (it fetches the copy), then PATH where the \
                 fetch fails, and prints one line that names the choice. The value \
                 OCI:PATH of pod-enter is a different use.",
            ),
            v(
                "PODVM_QEMU_IMG",
                "a program",
                "Names the qemu-img program, with the same search as PODVM_QEMU.",
            ),
            v(
                "PODVM_QEMU_SHARE",
                "a directory",
                "Names the directory of the firmware and option ROMs of the emulator.",
            ),
            v(
                "PODVM_OVMF_CODE",
                "a file",
                "Names the UEFI code image of a Windows guest.",
            ),
            v(
                "PODVM_OVMF_VARS",
                "a file",
                "Names the UEFI variable store of a Windows guest.",
            ),
            v(
                "PODVM_INIT_BOOT_TIMEOUT",
                "1 to 3600",
                "Sets the bound in seconds of the boot of --podvm-init=image: on the incus tier, \
                 the namespace rung, the runsc tier and the machine tier, podvm asks systemctl \
                 is-system-running again while it gives offline, unknown, initializing or \
                 starting, until this bound. On the machine tier with systemd as PID 1 of the \
                 guest, the bound starts at the start of the init and holds the start of the \
                 unit of the run too (T-1994). With no value, 180. Another value is an error \
                 with exit 125.",
            ),
            v(
                "PODVM_INCUS_SOCKET",
                "a socket path",
                "Names the socket of incusd for the incus tier. With no value, podvm uses \
                 $INCUS_DIR/unix.socket, then the socket of the system daemon.",
            ),
        ],
    },
    windows::GROUP,
];

mod homes;
mod windows;
#[cfg_attr(not(test), allow(unused_imports))] // read by the unit test only
pub use homes::{DEV, INTERNAL};

/// The ENVIRONMENT section of the text manual.
pub fn section() -> String {
    let mut out = String::from(
        "ENVIRONMENT\n\
         A variable changes a run only when it is in the environment of podvm. \
         podvm sets other PODVM_* variables for its own processes; do not set them.\n\n\
         A payload that loads the interposer of podvm (a dynamic program of the userland \
         rung, or of a rung with a root) has LD_PRELOAD and PODVM_* variables in its \
         environment, and on the userland rung LD_LIBRARY_PATH and the paths of the \
         store as well (PODVM_MAPS): the interposer reads them in each process of the \
         payload, and a child that the payload starts keeps them, so podvm does not \
         remove them. A payload that the interposer declines (a static or a Go \
         program) gets none of them (TODO/cli.md T-2250).\n\n",
    );
    for g in USER {
        out.push_str(&format!("  {}\n", g.name));
        for var in g.vars {
            out.push_str(&format!(
                "    {} ({})\n      {}\n",
                var.name, var.values, var.effect
            ));
        }
        out.push('\n');
    }
    out
}

/// The same table as the typed facts of `pod-manual`.
pub fn facts() -> pod_manual::facts::Facts {
    use pod_manual::facts::{Facts, Var as Fact, VarGroup};
    Facts {
        variables: USER
            .iter()
            .map(|g| VarGroup {
                name: g.name.to_string(),
                vars: g
                    .vars
                    .iter()
                    .map(|var| {
                        Fact::reads(
                            &[var.name],
                            &format!("Values: {}. {}", var.values, var.effect),
                        )
                    })
                    .collect(),
            })
            .collect(),
        ..Facts::default()
    }
}

#[cfg(test)]
mod tests;
