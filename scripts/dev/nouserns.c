/* SPDX-License-Identifier: 0BSD
 *
 * TODO/enter.md T-1935: run a command with no user namespace, as on a host
 * whose AppArmor restricts them (a GitHub-hosted ubuntu-24.04 runner). A
 * seccomp filter answers EPERM to unshare(2) and to clone(2) with
 * CLONE_NEWUSER, and ENOSYS to clone3(2), so that a libc falls back to
 * clone(2). podvm then takes the userland rung.
 *
 * TODO/machine.md T-2126: with --no-sud as the first argument, a second
 * filter answers EINVAL to prctl(PR_SET_SYSCALL_USER_DISPATCH), as on a
 * kernel before 5.11, so that the host also has no emulate tier.
 *
 *   cc -O1 -o nouserns scripts/dev/nouserns.c
 *   setpriv --reuid 1000 --regid 1000 --clear-groups ./nouserns podvm run ...
 *   setpriv --reuid 1000 --regid 1000 --clear-groups ./nouserns --no-sud podvm run ...
 */
#include <stddef.h>
#include <errno.h>
#include <string.h>
#include <unistd.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <linux/filter.h>
#include <linux/seccomp.h>

#define NEWUSER 0x10000000
#define SET_SYSCALL_USER_DISPATCH 59

int main(int argc, char **argv) {
	struct sock_filter f[] = {
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, __NR_unshare, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, __NR_clone3, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | ENOSYS),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, __NR_clone, 0, 4),
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[0])),
		BPF_JUMP(BPF_JMP | BPF_JSET | BPF_K, NEWUSER, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EPERM),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
	};
	struct sock_filter g[] = {
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, __NR_prctl, 0, 3),
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[0])),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SET_SYSCALL_USER_DISPATCH, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EINVAL),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
	};
	struct sock_fprog p = {sizeof f / sizeof f[0], f};
	struct sock_fprog q = {sizeof g / sizeof g[0], g};
	int no_sud = argc > 1 && strcmp(argv[1], "--no-sud") == 0;
	if (no_sud) {
		argv++;
		argc--;
	}
	if (argc < 2)
		return 2;
	if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &p))
		return 99;
	if (no_sud && prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &q))
		return 99;
	execvp(argv[1], argv + 1);
	return 127;
}
