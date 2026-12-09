#!/bin/sh
# TODO/gate.md T-2288 (PodUtils/podvm#801): which layer refuses pivot_root
# in the confined container of .github/workflows/colab.yml.
#
# It tries the pivot sequence of pod-enter (ns_root.rs: the mount tree
# private, a bind of the new root on itself, chdir, pivot_root(".", "."))
# and some variants, each in its own mount namespace. It prints one line
# for each variant:
#   pivot-probe VARIANT: ok
#   pivot-probe VARIANT: ERRNO TEXT
# It never fails: the exit code is always 0. Each variant has a time limit.
# Tools: sh, util-linux (unshare, mount, pivot_root), coreutils (timeout).
# How to read the lines:
#   seccomp-reach   pivot_root of a path that does not exist. The kernel
#                   looks up the path before any LSM hook, so ENOENT means
#                   that seccomp let the call through; EPERM means seccomp.
#   bind-dot        the sequence of pod-enter, new root = a bind mount.
#   bind-dot-pid    the same in a new PID namespace.
#   tmpfs-dot       the new root is a fresh tmpfs.
#   bind-putold     pivot_root NEW NEW/old (the classic form).
#   shared-dot      the tree stays shared: the kernel gives EINVAL.
#   mount-only      the mounts of the sequence with no pivot_root: EPERM
#                   here puts the refusal in the mount, not in pivot_root.
base=$(mktemp -d /tmp/pivot-probe.XXXXXX) || { echo "pivot-probe: no temporary directory"; exit 0; }
trap 'rm -rf "$base"' EXIT

# probe VARIANT SCRIPT [unshare flags]: run SCRIPT (sh) in a new mount
# namespace; print the last line of its stderr as the errno text.
probe() {
  name=$1 script=$2
  shift 2
  err="$base/$name.err"
  if timeout 20 unshare -m "$@" sh -c "$script" >/dev/null 2>"$err"; then
    echo "pivot-probe $name: ok"
    return
  fi
  rc=$?
  line=$(tail -n 1 "$err" 2>/dev/null)
  case $line in
    *"Operation not permitted"*) code=EPERM ;;
    *"Permission denied"*) code=EACCES ;;
    *"Invalid argument"*) code=EINVAL ;;
    *"No such file"*) code=ENOENT ;;
    *"Device or resource busy"*) code=EBUSY ;;
    *) code="rc=$rc" ;;
  esac
  echo "pivot-probe $name: $code ${line:-no output}"
}

# A fresh directory for each variant (a new mount namespace each time).
new() { mkdir -p "$base/$1"; }
new bd; new bp; new tf; new sh; new mo; new bpid

probe seccomp-reach "pivot_root /nonexistent-a /nonexistent-a"
probe bind-dot "mount --make-rprivate / && mount --bind $base/bd $base/bd && cd $base/bd && pivot_root . ."
probe bind-dot-pid "mount --make-rprivate / && mount --bind $base/bpid $base/bpid && cd $base/bpid && pivot_root . ." --pid --fork
probe tmpfs-dot "mount --make-rprivate / && mount -t tmpfs tmpfs $base/tf && cd $base/tf && pivot_root . ."
probe bind-putold "mount --make-rprivate / && mount --bind $base/bp $base/bp && mkdir $base/bp/old && pivot_root $base/bp $base/bp/old"
probe shared-dot "mount --make-rshared / && mount --bind $base/sh $base/sh && cd $base/sh && pivot_root . ."
probe mount-only "mount --make-rprivate / && mount --bind $base/mo $base/mo && cd $base/mo"
exit 0
