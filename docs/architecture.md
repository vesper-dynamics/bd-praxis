# Praxis ownership

Task owns the goal, constraints, active suffix and execution ledger. The host supplies commands and results. current_receipt looks up the successful attempt for a step. unresolved includes pending, skipped and unconfirmed work. Exit zero alone never yields Verified.

## Evidence over time

`Task::progress` reports a typed, zero-based view. A proposed step has no current execution. A receipt exists only after the host returns the actual submission and exit code. Staging and submission in flight belong to the host. Recorded work can be failed, executed, exit-zero only, contradicted, inconclusive or verified. A skipped step remains unresolved.

A failed automatic check keeps the current step in focus. If the process exited zero, an independent follow-up check and explicit confirmation can advance that attempt once. Later evidence against a completed step removes the completion claim. Reopening invalidates proof for the affected suffix. Use `is_current` before relying on an old receipt.

## Evidence priority

`Task::evidence_gap` checks current attempts in plan order. A failed command comes first, followed by a contradiction, inconclusive evidence, unverified success and skipped work. Ties favor the earliest step. Proposed future work and verified results are excluded. A skipped step has no execution number. Recompute after a retry, verification or revision. The result is advice for review and never a request to rerun anything.

## Invariant

Steps use zero-based indices. Executions use one-based numbers within one task. A superseded attempt stays in history and cannot verify reopened work. A model cannot attest evidence.

## Change one behavior

Start with [src/verification.rs](../src/verification.rs). Reproduce it in [tests/ledger.rs](../tests/ledger.rs) before changing the implementation. Run `cargo run --locked --example basic` for a small working example.

Direct sibling dependencies in the manifest — None. Other packages resolve through Cargo.lock.
