# bd-praxis · handoff

Updated 2027-01-02.

## True now

- Tracks goals, steps, attempts and evidence, independent of any interface.
- A later confirmation can settle a failed check exactly once; superseded
  attempts stay in history.
- Every step position is zero-based, including `reopen`. Refusals are typed.
- `Task::evidence_gap` names the most urgent unresolved check.

## Broken or untested

- Steps are shell-shaped only. Nothing is stored between runs.

## Next

- Add a typed operation adapter beside the shell step. Test serialized
  compatibility and invalidation before parallel dependencies or storage.
