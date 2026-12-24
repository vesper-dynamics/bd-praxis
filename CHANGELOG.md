# Change history

## 0.5.0-dev · 2026-12-16 · unreleased

Derived from the tracked Weft source at `9ec77472c43c595b4a873b20128f6551098765f3`. Earlier history remains in the original repository.

Task owns the goal, constraints, active suffix and execution ledger. The host supplies commands and results. current_receipt looks up the successful attempt for a step. unresolved includes pending, skipped and unconfirmed work. Exit zero alone never yields Verified.

Expose typed step progress, reject contradictory exit claims and reconcile later verification of a zero-exit attempt.

Expose the most urgent current evidence gap without changing execution focus or reviving superseded attempts.

Added executable and file_exact assertions. Existing file and file_contains checks keep their meaning.
