# Working on bd-praxis

Track revisions, attempts and evidence for a goal.

1. Check `git status -sb`, recent commits and [HANDOFF.md](HANDOFF.md). Preserve local work.
2. Start in [src/verification.rs](src/verification.rs) and [tests/ledger.rs](tests/ledger.rs). Read [ownership](docs/architecture.md) when the change touches another subsystem. Keep requests narrow and examples synthetic.
3. Steps use zero-based indices. Executions use one-based numbers within one task. A superseded attempt stays in history and cannot verify reopened work. A model cannot attest evidence.
4. Keep modules focused. Use a `//!` ownership header, Rustdoc for public APIs, blank lines between decisions and comments explaining constraints or unusual behavior. Format with Rustfmt.
5. Run `./scripts/check`. Check callers for changed behavior and document any missed coverage. Never collect credentials, personal logs or session material as test data.
6. Review the staged diff. Include `Agent:` and `Requested-by:` trailers on each commit. Keep commits local unless publishing is explicitly requested.

Next design question — Introduce a typed operation adapter alongside the existing shell Step. Test serialized compatibility and invalidation before adding parallel dependencies or durable storage.
