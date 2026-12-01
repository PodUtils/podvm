# Operator procedure

[PROGRESS](TODO/PROGRESS.md) gives the current work order.
[RESUME](TODO/RESUME.md) gives the cold start.
[INDEX](TODO/INDEX.md) gives each acceptance command and status.
[The decisions](docs/decisions.md) give each ruling of the owner and the open questions.

## Cloud or Linux session

Use [Hosted sessions](docs/hosted-sessions.md) for Claude Code, Codex, and
Gemini / Antigravity Cloud. `AGENTS.md`, section 8, gives the lead's start procedure.

```sh
sh scripts/cloud-setup.sh
. ./scripts/cloud-env.sh
cargo build --release -p podvm-gate -p podvm-release
./target/x86_64-unknown-linux-musl/release/podvm-gate
```

`cloud-setup.sh` prints the initial host report.
When a task needs the product build, run
`./target/x86_64-unknown-linux-musl/release/podvm-dev build`.
Check it with `./target/x86_64-unknown-linux-musl/release/podvm-dev status`.
Run the checks of `AGENTS.md`, section 12, before commit.
Read each exit code. A skipped check does not prove its subject.

## Windows session (parked)

The Windows lane on wsl-toolkit is parked. It stays correct for
wsl-toolkit 9.
[Container procedures](docs/containers.md) describe the base, artifact
return, and job collection.

## Decisions and input

The operator controls credentials, remote publication, and changes to
shared host resources. The operator accepts the terms of each guest image
(`docs/decisions.md`, "Windows media"). Existing session authorization
remains valid. Task entries carry accepted choices. Do not ask for a choice
that an entry settles.

KVM is free (`AGENTS.md`, section 2, gives the guest rules).
Check whether `/dev/kvm` opens on the current host before a KVM proof.
`kvm.yml` (T-1682) runs the KVM leg of the Linux guest on a hosted runner.

The KVM proof of the Windows guest (`experiments/392-kvm-guest.sh`) runs
only on the Windows host of the parked lane: it needs the `py` launcher
and a local licensed image, and elsewhere it exits 2.

```powershell
py scripts/windows/kvm-guest.py --accept-host-risk --binary .dev/artifacts/podvm --image IMAGE.vhdx
```

The image stays outside the repository. The proof validates its pinned digest.
The script reports a missing input as exit 2.
Without `--accept-host-risk`, the driver refuses with exit 2.
[Limits](docs/limits.md#parked-windows-lane) gives the host hazard, the
watchdog and the other guards.

## Check a result

Read the script, its conditions, and its result together.
A historical result proves that revision under those conditions.
A status of done applies to the entry's acceptance clauses.
[Current limits](docs/limits.md) name unproved or restricted behavior.
