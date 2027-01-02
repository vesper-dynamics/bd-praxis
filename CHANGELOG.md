# Change history

## 0.6.0 · Unreleased

One entry point for each ledger operation, zero-based steps throughout and typed failures. Messages, state names and serialized receipts are unchanged. There are no compatibility aliases.

| 0.5 | 0.6 |
| --- | --- |
| `&'static str` errors | `Error`, with the same text from `message()` |
| `reopen(number)`, one-based | `reopen(step)`, zero-based like every other step position |
| `record(text, exit)` | `record(text, Outcome::exited(exit))` |
| `record_checked(text, exit, verdict, file_check)` | `record(text, Outcome { exit, verdict, file_check })` |
| `file_result(check)` for the latest execution; `file_result_for` | `file_result(execution, check)` |
| `execution(n)` returning `Result` | `execution(n)` returning `Option` |
| `current(&receipt)`, `skipped(step)` | `is_current(&receipt)`, `is_skipped(step)` |
| `outcome(step)` | `progress(step)` with `StepProgress::label` |
| `summary_counts()` returning a tuple | `proof_counts()` returning `ProofCounts` |
| `pause(true)`, `pause(false)` | `pause()`, `resume()` |
| `format!("{:?}", state)` | `State::as_str` |

`reopen` keeps its signature, so check each caller's numbering by hand.

## 0.5.0 · 2026-12-16 · unreleased

Derived from the tracked Weft source at `9ec77472c43c595b4a873b20128f6551098765f3`. Earlier history remains in the original repository.

Task owns the goal, constraints, active suffix and execution ledger. The host supplies commands and results. current_receipt looks up the successful attempt for a step. unresolved includes pending, skipped and unconfirmed work. Exit zero alone never yields Verified.

Expose typed step progress, reject contradictory exit claims and reconcile later verification of a zero-exit attempt.

Expose the most urgent current evidence gap without changing execution focus or reviving superseded attempts.

Added executable and file_exact assertions. Existing file and file_contains checks keep their meaning.
