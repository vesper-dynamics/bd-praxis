//! Stable public plan and receipt vocabulary. Serde field names are also
//! the wire contract for projection into a bounded local model context.
use serde::{Deserialize, Serialize};

/// Closed, read-only local assertion evaluated automatically by the host.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Check {
    /// No extra host assertion beyond exit status 0.
    #[default]
    ExitZero,
    /// Target path exists and is a directory (final component not a symlink).
    Dir {
        /// Absolute, `~`-prefixed, `$VAR`, or relative path.
        path: String,
    },
    /// Shell working directory matches the resolved path.
    Cwd {
        /// Absolute, `~`-prefixed, `$VAR`, or relative path.
        path: String,
    },
    /// Regular file exists and is non-empty.
    File {
        /// Absolute, `~`-prefixed, `$VAR`, or relative path.
        path: String,
    },
    /// A nonempty regular file with the owner's execute bit set.
    Executable {
        /// File resolved by the host with the same rules as File.
        path: String,
    },
    /// Exact UTF-8 bytes including any final newline.
    FileExact {
        /// File resolved by the host with the same rules as File.
        path: String,
        /// Expected contents, at most 4096 bytes.
        text: String,
        /// Additionally require a nonempty file and owner execute permission.
        #[serde(default)]
        executable: bool,
    },
    /// Regular UTF-8 file (up to 64 KiB) contains the expected substring.
    FileContains {
        /// Absolute, `~`-prefixed, `$VAR`, or relative path.
        path: String,
        /// Expected substring inside the file.
        text: String,
    },
    /// Named shell variable is set and non-empty.
    EnvSet {
        /// Simple ASCII shell variable name.
        name: String,
    },
}

impl Check {
    /// True when no extra host assertion is attached beyond exit status 0.
    pub fn is_exit_zero(&self) -> bool {
        matches!(self, Self::ExitZero)
    }
}

/// A proposed operation and its observable acceptance criterion.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Short label for review.
    pub title: String,
    /// Intended shell text. A human may edit it before submission.
    pub command: String,
    /// Human-readable description of what the step checks.
    pub verify: String,
    /// Optional read-only assertion evaluated automatically on exit 0.
    #[serde(default, skip_serializing_if = "Check::is_exit_zero")]
    pub check: Check,
}

/// An attempted operation. Its identity and submitted text survive retries.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Receipt {
    /// One-based attempt number within this task.
    pub execution: usize,
    /// Plan revision at submission.
    pub revision: usize,
    /// Zero-based position in the plan.
    pub step: usize,
    /// Step as presented for review.
    pub intended: Step,
    /// Actual shell input after all human edits.
    pub submitted: String,
    /// Brush exit status.
    pub exit: u8,
    /// Latest explicit conclusion concerning this attempt.
    pub verdict: Verdict,
    /// The latest filesystem check is narrower than the step's full acceptance test.
    /// Keep its outcome without leaking a resolved path or expected text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_check: Option<FileCheck>,
}

/// What the host observed when a submitted command returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Process exit status.
    pub exit: u8,
    /// Result of an automatic host check.
    pub verdict: Verdict,
    /// Filesystem comparison behind the verdict, if any.
    pub file_check: Option<FileCheck>,
}

impl Outcome {
    /// An exit status without any check. It proves nothing by itself.
    pub const fn exited(exit: u8) -> Self {
        Self {
            exit,
            verdict: Verdict::Unverified,
            file_check: None,
        }
    }
}

/// Current steps counted by the strength of their proof.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProofCounts {
    /// Steps confirmed by a declarative or manual check.
    pub verified: usize,
    /// Steps whose only check was exit status 0.
    pub exit_only: usize,
}

/// Result of a local comparison scoped to one receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum FileCheck {
    /// Text matched the requested value.
    Matched,
    /// Text differed from the requested value.
    Different,
    /// Could not read or compare the file.
    Unavailable,
    /// A directory was observed.
    DirectoryPresent,
    /// The target was not a directory.
    NotDirectory,
    /// Directory metadata was unavailable.
    DirectoryUnavailable,
}

/// Evidence judgment, independent of process success.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Verdict {
    /// No conclusion yet.
    Unverified,
    /// Exited 0 with no additional declarative check.
    ExitZero,
    /// A host check or human confirmed the criterion.
    Confirmed(String),
    /// An observation or host check contradicted the criterion.
    Contradicted(String),
    /// Evidence does not settle the criterion.
    Inconclusive(String),
}

/// Current task lifecycle, derived from the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// A step is available.
    Ready,
    /// Staging is suspended.
    Paused,
    /// The focused step failed or its automatic check failed.
    Failed,
    /// No step remains, but at least one step was skipped or reopened.
    AwaitingVerification,
    /// All current steps succeeded, with at least one exit-0-only step.
    Completed,
    /// All current steps have confirmed successful checks.
    Verified,
}

impl State {
    /// Stable name used in bounded model context.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Paused => "Paused",
            Self::Failed => "Failed",
            Self::AwaitingVerification => "AwaitingVerification",
            Self::Completed => "Completed",
            Self::Verified => "Verified",
        }
    }
}

#[test]
fn state_names_are_a_wire_contract() {
    use State::*;
    for state in [
        Ready,
        Paused,
        Failed,
        AwaitingVerification,
        Completed,
        Verified,
    ] {
        assert_eq!(state.as_str(), format!("{state:?}"));
    }
}
