# bd-praxis checkpoint · 2026-12-16

**Development branch.** Track revisions, attempts and evidence for a goal.

Read [src/verification.rs](src/verification.rs) and [tests/ledger.rs](tests/ledger.rs) for the current contract. Use `./scripts/check` for formatting, type checks, Clippy, tests, Rustdoc and the example. The ecosystem [verification record](../baby-dragon/HANDOFF.md) distinguishes exercised paths from pending work.

Use [Task::progress](src/verification.rs) to query current step evidence. A later confirmation can settle an active zero-exit failed check exactly once. Superseded attempts stay historical. The 13 tests including Rustdoc cover recovery, invalidation and independent evidence. The packet-level consumer lives in bd-context.

Use `Task::evidence_gap` to distinguish the highest-priority unresolved check from the next planned step. The ledger test covers ties, retries, skips and reopening.

**Next investigation.** Introduce a typed operation adapter alongside the existing shell Step. Test serialized compatibility and invalidation before adding parallel dependencies or durable storage.

Weft evaluates executable and file_exact on one regular file descriptor. The ledger continues to distinguish missing evidence from successful execution.
