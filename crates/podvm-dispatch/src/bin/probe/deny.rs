//! TODO/enter.md T-2160: a filter of the payload that refuses the arm of
//! Syscall User Dispatch, for the probe's `deny-arm-*` verbs.

unsafe extern "C" {
    fn syscall(n: i64, ...) -> i64;
}

/// A seccomp filter that answers `prctl(PR_SET_SYSCALL_USER_DISPATCH, ...)`
/// with EPERM and allows each other call.
pub fn deny_arm() {
    #[repr(C)]
    struct Insn(u16, u8, u8, u32);
    #[repr(C)]
    struct Prog(u16, *const Insn);
    let f = [
        Insn(0x20, 0, 0, 0),           // ld nr
        Insn(0x15, 0, 3, 157),         // jeq prctl
        Insn(0x20, 0, 0, 16),          // ld args[0]
        Insn(0x15, 0, 1, 59),          // jeq PR_SET_SYSCALL_USER_DISPATCH
        Insn(0x06, 0, 0, 0x0005_0001), // ret ERRNO(EPERM)
        Insn(0x06, 0, 0, 0x7fff_0000), // ret ALLOW
    ];
    let prog = Prog(f.len() as u16, f.as_ptr());
    // SAFETY: PR_SET_NO_NEW_PRIVS, then seccomp(SET_MODE_FILTER) with a
    // program that lives for the call.
    let r = unsafe {
        syscall(157, 38i64, 1i64, 0i64, 0i64, 0i64);
        syscall(317, 1i64, 0i64, &prog as *const Prog)
    };
    if r != 0 {
        println!("SKIP seccomp {r}");
        std::process::exit(0);
    }
}
