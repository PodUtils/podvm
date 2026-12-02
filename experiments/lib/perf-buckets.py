#!/usr/bin/env python3
# SPDX-License-Identifier: 0BSD
"""Sort the samples of a system-wide `perf record` into buckets.

Used by experiments/501-riscv-build-profile.sh. The script runs `perf
report` with `--stdio -n -t TAB` and gives the text files to this program.
This program reads text only; it does not run perf.

Subcommands:

  qemu-dso PID_DSO
      Print the short name of the qemu-user binary in the report (the
      dso of a sample whose name holds `qemu-` or `-binfmt`), or nothing.

  buckets --pid-dso F [--qemu-sym F] [--kernel-sym F] [--children F]
      Print the buckets of one recording. The input F of --pid-dso is
      `--no-children --sort pid,dso`, of --qemu-sym `--no-children --sort
      sym --dsos QEMU`, of --kernel-sym `--no-children --sort sym --dsos
      [kernel.kallsyms]`, of --children `--children --sort sym`.

A sample belongs to an emulated process when its process has at least
one sample in the qemu binary. In such a process, a user-mode sample
outside the qemu binary and outside [vdso] is in the code buffer of TCG:
the translated guest code (qemu-user maps no other executable code).

The symbol rules are an estimate: they sort qemu's own functions by the
prefix of the name. The bucket "qemu other" and its list of top symbols
show what the rules did not sort.

Exit 0: the buckets are printed. Exit 2: an input is absent or has no
samples (one line names the cause).
"""

import argparse
import re
import sys

KERNEL_DSO = "[kernel.kallsyms]"
QEMU_DSO_RE = re.compile(r"qemu-|-binfmt")

# (bucket, regular expression on the symbol name without its suffix of
# gcc: `.isra.0`, `.cold`, `.constprop.0`). The first match wins.
QEMU_RULES = (
    (
        "qemu TB lookup and dispatch",
        r"^(cpu_exec|cpu_exec_loop|cpu_exec_setjmp|cpu_exec_longjmp_cleanup|"
        r"cpu_exec_enter|cpu_exec_exit|cpu_exec_start|cpu_exec_end|"
        r"cpu_exec_step_atomic|cpu_loop|cpu_tb_exec|cpu_loop_exit.*|"
        r"tb_lookup.*|tb_htable_.*|tb_jmp_.*|tb_add_jump|tb_set_jmp.*|qht_.*|"
        r"helper_lookup_tb_ptr|helper_exit_atomic|tb_cmp|curr_cflags|"
        r"cpu_get_tb_cpu_state|riscv_get_tb_cpu_state|cpu_handle_.*|tb_find|"
        r"cpu_restore_state.*|riscv_cpu_do_interrupt|riscv_cpu_exec_interrupt|"
        r"tb_hash.*)$",
    ),
    (
        "qemu translation (tb_gen_code and below)",
        r"^(tb_gen_code|setjmp_gen_code|gen_intermediate_code|riscv_translate_code|"
        r"translator_|riscv_tr_|decode_|trans_|gen_|tcg_|liveness_pass|la_|"
        r"reachable_code_pass|fold_|finish_folding|finish_bb|finish_ebb|temp_|"
        r"reg_alloc|tb_link_page|tb_page_|tb_invalidate|tb_phys_invalidate|"
        r"do_tb_phys_invalidate|tb_remove|page_collection|tb_flush|do_tb_flush|"
        r"tcg$|expand_|init_ts_info|copy_propagate|plugin_gen_|"
        r"get_page_addr_code|translate_|ex_insn|opcode_at|"
        r"tb_record|tb_alloc|tcg_tb_alloc|cpu_ldub_code|cpu_lduw_code|"
        r"cpu_ldl_code|translator_ld|set_jmp_reset_offset|"
        r"set_jmp_insn_offset|patch_reloc|process_op_defs|remove_ops|"
        r"do_constant_folding)",
    ),
    (
        "qemu helpers called from translated code",
        r"^(helper_|cpu_ld|cpu_st|probe_access|do_ld|do_st|.*_mmu$|"
        r"atomic_mmu_lookup|cpu_atomic_|riscv_raise_exception|"
        r"riscv_csrr|riscv_csrrw|riscv_csr_|riscv_cpu_get_fcsr|"
        r"riscv_cpu_set_rounding_mode)",
    ),
    (
        "qemu softfloat",
        r"(^float|^parts|softfloat|^round_canonical|^pick_nan|^frac|"
        r"^uint64_to|^int64_to|^int32_to|^uint32_to|^bfloat|^propagate_nan|"
        r"^return_nan|^normalize|^shift128|^mul64To128|^estimate|"
        r"float(16|32|64|x80|128)_)",
    ),
    (
        "qemu mmap and page emulation",
        r"^(page_|pageflags_|interval_tree_|target_mmap|target_munmap|"
        r"target_mprotect|target_mremap|target_madvise|target_msync|mmap_|"
        r"do_brk|target_set_brk|page_unprotect|mmap_find_vma|do_munmap|"
        r"handle_sigsegv|host_signal_handler|cpu_signal_handler|"
        r"adjust_signal_pc|pgb_|g2h|h2g|tlb_)",
    ),
    (
        "qemu syscall layer (do_syscall and below)",
        r"^(do_syscall|safe_syscall|safe_|do_openat|do_guest_openat|"
        r"lock_user|unlock_user|host_to_target_|target_to_host_|do_fork|"
        r"do_futex|copy_from_user|copy_to_user|do_execv|do_getdents|"
        r"do_newfstatat|do_statx|fd_trans_|print_syscall|do_sigaction|"
        r"do_sigprocmask|process_pending_signals|handle_pending_signal|"
        r"setup_rt_frame|do_rt_sigreturn|queue_signal|is_proc_myself|"
        r"do_ioctl|do_prctl|do_readlinkat|do_wait|do_select|do_ppoll|"
        r"get_errno|host_to_target_errno|target_to_host_errno|"
        r"block_signals|signal_init|qemu_get_thread_id|sys_|do_sendrecvmsg|"
        r"do_socket|do_accept|do_pipe|do_clone|do_exit|preexit_cleanup|"
        r"open_self_|do_sigsuspend|do_sigaltstack|qemu_strace)",
    ),
    (
        "qemu exec and ELF load, start-up",
        r"^(main$|load_elf|loader_exec|probe_guest_base|init_guest|"
        r"qemu_init|module_call_init|cpu_create|object_|type_|"
        r"cpu_init|riscv_cpu_|qemu_plugin_load|elf_core|setup_arg_pages|"
        r"create_elf_tables|load_symbols|syminfo|bsd_|init_thread|"
        r"target_cpu_copy_regs|tcg_exec_realizefn|cpu_list_add|"
        r"qdev_|device_|qemu_add_opts|cpu_model|accel_|prepare_binprm|"
        r"loader_build_argptr|memcpy_to_target|copy_elf_strings|"
        r"get_elf_hwcap|zero_bss|elf_|probe_guest|tcg_init|tcg_region|"
        r"tcg_context_init|tcg_prologue_init|cpu_exec_realizefn|"
        r"qemu_cpu_|module_|_start$|__libc_start|__libc_setup_tls|"
        r"__libc_init|_dl_relocate_static_pie|_dl_non_dynamic_init|"
        r"init_cpu_features|init_cacheinfo|intel_check_word|handle_intel|"
        r"handle_amd|handle_zhaoxin|get_common_cache_info|get_common_indices|"
        r"update_active|cpu_features|riscv_translate_init|"
        r"tcg_register_|qemu_add_|object_class_|type_init)",
    ),
    (
        "qemu other: libc, glib, locks",
        r"^(__mem|mem|__str|str|malloc|_int_malloc|_int_free|free$|cfree|"
        r"calloc|realloc|__libc|__GI_|_IO_|g_|__lll_|pthread_|qemu_mutex|"
        r"qemu_cond|qemu_lockcnt|qemu_spin|rcu_|call_rcu|qemu_thread|"
        r"__pthread|__futex|tcache|unlink_chunk|malloc_consolidate|"
        r"sysmalloc|__default_morecore|_dl_|__tls|__x86|__memmove|__memset|"
        r"__memcpy|__memcmp|bsearch|qsort|msort|__getpid|__clock_gettime|"
        r"clock_gettime|__vdso|qemu_get_|qemu_set_|qemu_clock|qemu_event|"
        r"__sigsetjmp|siglongjmp|__longjmp|_longjmp|longjmp|__sigjmp|"
        r"__printf|printf|vfprintf|__vfprintf|snprintf|__vsnprintf|"
        r"_itoa|__strchrnul|__libc_write|__write|__read|__open|__close)",
    ),
)
QEMU_RULES = tuple((name, re.compile(rule)) for name, rule in QEMU_RULES)
QEMU_OTHER = "qemu other: unsorted"

# Functions whose inclusive share ("children") is shown: (mark, name,
# label). The mark is `.` for user mode and `k` for the kernel, as perf
# prints it, since qemu and the kernel each have a load_elf_binary.
CHILDREN_KEYS = (
    (".", "tb_gen_code", "qemu: tb_gen_code (translation, inclusive)"),
    (".", "translator_loop", "qemu: translator_loop (front end, inclusive)"),
    (".", "tcg_gen_code", "qemu: tcg_gen_code (back end, inclusive)"),
    (".", "tcg_optimize", "qemu: tcg_optimize (inclusive)"),
    (".", "cpu_exec", "qemu: cpu_exec (all guest execution, inclusive)"),
    (".", "cpu_exec_loop", "qemu: cpu_exec_loop (inclusive)"),
    (".", "cpu_loop", "qemu: cpu_loop (guest execution and syscalls, inclusive)"),
    (".", "helper_lookup_tb_ptr", "qemu: helper_lookup_tb_ptr (inclusive)"),
    (".", "tb_htable_lookup", "qemu: tb_htable_lookup (inclusive)"),
    (".", "do_syscall", "qemu: do_syscall (syscall layer, inclusive)"),
    (".", "target_mmap", "qemu: target_mmap (inclusive)"),
    (".", "page_set_flags", "qemu: page_set_flags (inclusive)"),
    (".", "loader_exec", "qemu: loader_exec (ELF load, inclusive)"),
    (".", "main", "qemu or native: main (inclusive)"),
    ("k", "load_elf_binary", "kernel: load_elf_binary (exec of an ELF, inclusive)"),
    ("k", "bprm_execve", "kernel: bprm_execve (exec, inclusive)"),
    ("k", "do_exit", "kernel: do_exit (process exit, inclusive)"),
    ("k", "kernel_clone", "kernel: kernel_clone (fork, clone, inclusive)"),
    ("k", "asm_exc_page_fault", "kernel: asm_exc_page_fault (page faults, inclusive)"),
    ("k", "entry_SYSCALL_64", "kernel: entry_SYSCALL_64 (all syscalls, inclusive)"),
    ("k", "do_syscall_64", "kernel: do_syscall_64 (all syscalls, inclusive)"),
    ("k", "__x64_sys_mmap", "kernel: __x64_sys_mmap (inclusive)"),
    ("k", "__x64_sys_munmap", "kernel: __x64_sys_munmap (inclusive)"),
    ("k", "__x64_sys_mprotect", "kernel: __x64_sys_mprotect (inclusive)"),
    ("k", "ksys_read", "kernel: ksys_read (inclusive)"),
    ("k", "ksys_write", "kernel: ksys_write (inclusive)"),
    ("k", "do_sys_openat2", "kernel: do_sys_openat2 (inclusive)"),
    (".", "_dl_start", "native: _dl_start (dynamic loader, inclusive)"),
    (".", "_dl_relocate_object", "native: _dl_relocate_object (inclusive)"),
)


def fail(message):
    print(f"perf-buckets: {message}", file=sys.stderr)
    sys.exit(2)


def read_report(path):
    """Return (columns, rows) of one `perf report -t TAB -n` text."""
    try:
        with open(path, "rb") as handle:
            raw = handle.read(256 * 1024 * 1024)
    except OSError as err:
        fail(f"cannot read {path}: {err.strerror}")
    text = raw.decode("utf-8", errors="replace")
    columns = None
    rows = []
    for line in text.split("\n"):
        if line.startswith("#"):
            body = line[1:].strip()
            if body.startswith(("Overhead", "Children")) and "\t" in line:
                columns = [c.strip() for c in line[1:].split("\t")]
            continue
        if not line.strip() or columns is None:
            continue
        fields = [f.strip() for f in line.split("\t")]
        if len(fields) < len(columns):
            continue
        rows.append(dict(zip(columns, fields)))
    if columns is None:
        fail(f"{path} has no header line of perf report")
    return columns, rows


def samples(row):
    try:
        return int(row.get("Samples", "0") or "0")
    except ValueError:
        return 0


def percent(row, key):
    value = row.get(key, "").rstrip("%")
    try:
        return float(value)
    except ValueError:
        return 0.0


def symbol(row):
    """Strip the `[.] ` or `[k] ` mark of a symbol."""
    sym = row.get("Symbol", "")
    if len(sym) > 4 and sym[0] == "[" and sym[2] == "]":
        return sym[4:].strip()
    return sym


def mark(row):
    """Return the mark of a symbol: `.` (user mode), `k` (kernel) or ``."""
    sym = row.get("Symbol", "")
    if len(sym) > 4 and sym[0] == "[" and sym[2] == "]":
        return sym[1]
    return ""


def base_name(sym):
    """Strip a suffix of gcc (`.isra.0`, `.cold`, `.constprop.0`)."""
    if sym.startswith("0x"):
        return sym
    return sym.split(".", 1)[0] or sym


def is_qemu(dso):
    return bool(QEMU_DSO_RE.search(dso))


def split_pid(field):
    pid, _, comm = field.partition(":")
    return pid.strip(), comm.strip()


def cmd_qemu_dso(args):
    _, rows = read_report(args.pid_dso)
    names = {}
    for row in rows:
        dso = row.get("Shared Object", "")
        if is_qemu(dso):
            names[dso] = names.get(dso, 0) + samples(row)
    if names:
        print(max(names, key=names.get))
    return 0


def line(name, count, busy, total):
    pb = 100.0 * count / busy if busy else 0.0
    pt = 100.0 * count / total if total else 0.0
    return f"  {name:<58} {count:>9} {pb:6.2f}% {pt:6.2f}%"


def cmd_buckets(args):
    _, rows = read_report(args.pid_dso)
    qemu_pids = set()
    for row in rows:
        if is_qemu(row.get("Shared Object", "")):
            qemu_pids.add(split_pid(row.get("Pid:Command", ""))[0])
    buckets = {}
    guest_comms = {}
    native_dsos = {}
    total = 0
    idle = 0
    qemu_binary = 0
    for row in rows:
        count = samples(row)
        total += count
        pid, comm = split_pid(row.get("Pid:Command", ""))
        dso = row.get("Shared Object", "")
        if pid == "0":
            idle += count
            continue
        if pid in qemu_pids:
            guest_comms[comm] = guest_comms.get(comm, 0) + count
            if is_qemu(dso):
                qemu_binary += count
                continue
            if dso == KERNEL_DSO:
                name = "host kernel, in emulated processes"
            elif dso == "[vdso]":
                name = "other: [vdso] of emulated processes"
            else:
                name = "translated guest code (TCG code buffer)"
        else:
            if dso == KERNEL_DSO:
                name = "host kernel, in native processes"
            elif re.match(r"ld-linux|ld-[0-9.]*so|ld64", dso):
                name = "native: dynamic loader (ld.so)"
            else:
                name = "native: user code"
                native_dsos[dso] = native_dsos.get(dso, 0) + count
        buckets[name] = buckets.get(name, 0) + count
    if total == 0:
        fail(f"{args.pid_dso} has no samples")
    busy = total - idle

    qemu_parts = {}
    qemu_other = {}
    if qemu_binary and args.qemu_sym:
        _, qrows = read_report(args.qemu_sym)
        for row in qrows:
            sym = symbol(row)
            name_only = base_name(sym)
            count = samples(row)
            for name, rule in QEMU_RULES:
                if rule.search(name_only):
                    qemu_parts[name] = qemu_parts.get(name, 0) + count
                    break
            else:
                qemu_parts[QEMU_OTHER] = qemu_parts.get(QEMU_OTHER, 0) + count
                qemu_other[sym] = qemu_other.get(sym, 0) + count
        sorted_samples = sum(qemu_parts.values())
        if sorted_samples != qemu_binary:
            qemu_parts["qemu: samples the symbol report did not hold"] = (
                qemu_binary - sorted_samples
            )
    elif qemu_binary:
        qemu_parts["qemu binary (no symbol report)"] = qemu_binary
    unsymbolised = sum(
        count for sym, count in qemu_other.items() if sym.startswith("0x")
    )

    print("buckets (samples, % of non-idle samples, % of all samples)")
    print(line("all samples", total, total, total))
    print(line("idle CPU (pid 0)", idle, total, total))
    print(line("non-idle samples (the base of the first column)", busy, busy, total))
    order = (
        "translated guest code (TCG code buffer)",
        "host kernel, in emulated processes",
        "other: [vdso] of emulated processes",
        "native: user code",
        "native: dynamic loader (ld.so)",
        "host kernel, in native processes",
    )
    for name in order:
        if name in buckets:
            print(line(name, buckets[name], busy, total))
    if qemu_binary:
        print(line("qemu binary, all functions", qemu_binary, busy, total))
        for name, _ in sorted(qemu_parts.items(), key=lambda kv: -kv[1]):
            print(line("  " + name, qemu_parts[name], busy, total))
    if unsymbolised:
        print(
            f"  NOTE: {unsymbolised} qemu samples have no symbol name: the "
            "debug symbols of qemu were not found"
        )

    if guest_comms:
        print("emulated processes by command (top 12)")
        for comm, count in sorted(guest_comms.items(), key=lambda kv: -kv[1])[:12]:
            print(line(comm, count, busy, total))
    if native_dsos:
        print("native user code by dso (top 12)")
        for dso, count in sorted(native_dsos.items(), key=lambda kv: -kv[1])[:12]:
            print(line(dso, count, busy, total))
    if qemu_other:
        print("qemu other: top 15 symbols that no rule sorted")
        for sym, count in sorted(qemu_other.items(), key=lambda kv: -kv[1])[:15]:
            print(line(sym[:58], count, busy, total))
    if qemu_binary and args.qemu_sym:
        print("qemu binary: top 25 symbols")
        top = sorted(qrows, key=lambda r: -samples(r))[:25]
        for row in top:
            print(line(symbol(row)[:58], samples(row), busy, total))
    if args.kernel_sym:
        _, krows = read_report(args.kernel_sym)
        print("host kernel, all processes: top 25 symbols")
        for row in sorted(krows, key=lambda r: -samples(r))[:25]:
            print(line(symbol(row)[:58], samples(row), busy, total))
    if args.children:
        _, crows = read_report(args.children)
        found = {}
        for row in crows:
            key = (mark(row), base_name(symbol(row)))
            found[key] = max(found.get(key, 0.0), percent(row, "Children"))
        print("inclusive share of all samples (from the call chains; - is under the limit)")
        for want, key, label in CHILDREN_KEYS:
            value = found.get((want, key))
            shown = f"{value:6.2f}%" if value is not None else "      -"
            print(f"  {label:<66} {shown}")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    one = sub.add_parser("qemu-dso")
    one.add_argument("pid_dso")
    two = sub.add_parser("buckets")
    two.add_argument("--pid-dso", required=True)
    two.add_argument("--qemu-sym")
    two.add_argument("--kernel-sym")
    two.add_argument("--children")
    args = parser.parse_args()
    if args.command == "qemu-dso":
        return cmd_qemu_dso(args)
    return cmd_buckets(args)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except BrokenPipeError:
        sys.exit(1)
    except KeyboardInterrupt:
        sys.exit(130)
