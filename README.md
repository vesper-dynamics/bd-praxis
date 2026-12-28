# bd-praxis

<img align="right" src="assets/repo-mark.svg" alt="Task ledger and verification checks" width="96" height="96">

Track revisions, attempts and evidence for a goal.

Part of the [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon) Rust project family.

Task owns the goal, constraints, active suffix and execution ledger. The host supplies commands and results. current_receipt looks up the successful attempt for a step. unresolved includes pending, skipped and unconfirmed work. Exit zero alone never yields Verified.

Use `Task::evidence_gap()` to identify a current failure or missing proof even when later commands succeeded. This read-only query leaves the plan cursor alone.

## Try it

Use Rust 1.100.1 on Linux. Keep local dependencies in sibling directories. Direct siblings — None. Each sibling has its own lockfile and lists its dependencies in turn. The [project guide](https://github.com/vesper-dynamics/baby-dragon/blob/main/README.md) can print the complete checkout set.

```sh
cargo run --locked --example basic
cargo test --locked --all-features
./scripts/check
```

Read the [working example](examples/basic.rs), [architecture](docs/architecture.md) or [current checkpoint](HANDOFF.md). Run `cargo doc --locked --no-deps --all-features` for the public API.

## Contract

Steps use zero-based indices. Executions use one-based numbers within one task. A superseded attempt stays in history and cannot verify reopened work. A model cannot attest evidence.

### File evidence

A file check requires a nonempty regular file. The executable check also
requires the owner execute bit. For known contents use file_exact with path
and text (up to 4096 UTF-8 bytes, including any final newline). Set executable
to true to require both properties on the same file. Hosts check after a
successful submission and never run the file to test it. Permissions alone
cannot establish interpreter availability or successful execution.
