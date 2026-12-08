# Measurements

A reported measurement needs a tracked script.
Keep each script in experiments with a unique number.
Do not reuse a number when replacing a script.

Print the question, pinned inputs, host, tool versions, UTC time, and scope.
Resolve inputs explicitly. Do not depend on the caller's current directory.
For Windows job inputs, the wrapper enters /work before the caller runs.
State any required binary or licensed image path as an argument.

Use exit 0 for a match, 1 for a tested mismatch, and 2 when the proof
could not run. Preserve the process status without a pipeline.
A missing observation is not a denial or a zero.
Save negative results with the same conditions as successful results.

Store proof under experiments/results. Keep original measured values.
State any private-path substitution.
Remove owned scratch only after its result is saved.
Do not remove the saved result.

Use an independent observer when the subject's report is insufficient.
For example, inspect the emulator arguments to prove KVM selection.
Check whether the observer changes the operation.
Use a positive control and a failure control where the instrument can
otherwise pass without reaching its subject.

A cost of a rung comes from a trial record of `pod-trial` (podcrates,
T-2162). `podvm-trial run MANIFEST DIR` of `crates/podvm-measure` runs each
case and writes the evidence. Then it checks the evidence again from the
files. `podvm-trial check MANIFEST DIR` checks saved evidence. Both exit 0
when the check holds, 1 when the check refuses the evidence or a cell
failed, and 2 when the step could not run. A document that gives a cost of
a rung names the SHA-256 of the summary that the check held.
`experiments/519-trial-rung.sh` is the first such measurement.

A result applies to its host and conditions.
It does not establish a universal capability or performance value.
A historical result remains historical after a new build.
Do not repeat a proof without a changed input or an unresolved condition.

[references.md](references.md) owns study of another source tree.
[history.md](history.md) owns superseded explanations.
