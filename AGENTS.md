# Working on bd-praxis

Track revisions, attempts and evidence for a goal.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [src/verification.rs](src/verification.rs) and [tests/ledger.rs](tests/ledger.rs); [ownership](docs/architecture.md).

**Rules here**

- Steps use zero-based indices. Executions use one-based numbers within one task.
- A superseded attempt stays in history and cannot verify reopened work.
- A model cannot attest evidence.

**Focused check** `cargo test --locked --test ledger`
