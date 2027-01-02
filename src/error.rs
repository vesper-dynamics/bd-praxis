//! Why a ledger operation was refused.
use std::fmt;

/// A refused ledger operation. The task is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A step title outside 1–200 bytes.
    InvalidTitle,
    /// A step title with control or direction characters.
    TitleControls,
    /// A step verification outside 1–512 bytes.
    InvalidVerification,
    /// A step verification with control or direction characters.
    VerificationControls,
    /// A step command outside 1–4096 bytes.
    InvalidCommand,
    /// A step command with control or direction characters other than newline and tab.
    CommandControls,
    /// A step command longer than 32 lines.
    TooManyLines,
    /// A check path that is empty, oversized or contains control characters.
    InvalidCheckPath,
    /// Exact contents that are oversized, contain control characters, or are empty for an executable.
    InvalidExactContents,
    /// Expected text that is empty, oversized or contains control characters.
    InvalidCheckText,
    /// A check name that is not a simple ASCII shell variable.
    InvalidVariableName,
    /// A plan or revision without steps, or with more than 32.
    InvalidStepCount,
    /// The task would exceed 128 steps.
    StepLimit,
    /// A goal that is empty or exceeds 4096 bytes.
    InvalidGoal,
    /// A finding outside 1–256 bytes, or more than 32 of them.
    InvalidFinding,
    /// A constraint outside 1–512 bytes, or more than 16 of them.
    InvalidConstraint,
    /// The plan is paused.
    Paused,
    /// The task already holds 256 receipts.
    ReceiptLimit,
    /// Every step has been executed or skipped.
    NoPendingStep,
    /// Submitted text that is empty or exceeds 65536 bytes.
    InvalidSubmission,
    /// A nonzero exit reported together with a successful verdict.
    ContradictoryOutcome,
    /// No revision can currently be undone.
    NothingToUndo,
    /// The step has not been executed or skipped.
    NotReopenable,
    /// No execution has this number.
    UnknownExecution,
    /// The execution is not the current attempt and cannot be checked.
    Superseded,
    /// A failed execution cannot receive a filesystem check.
    CheckAfterFailure,
    /// The execution belongs to a step that was reopened or retried.
    Reopened,
    /// An attestation without a judgment.
    MissingVerdict,
    /// An attestation whose note is empty or exceeds 512 bytes.
    InvalidObservation,
    /// A failed execution cannot be confirmed.
    ConfirmAfterFailure,
}

impl Error {
    /// A short message for the user.
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidTitle => "step title must be 1–200 bytes",
            Self::TitleControls => "step title contains control characters",
            Self::InvalidVerification => "step verification must be 1–512 bytes",
            Self::VerificationControls => "step verification contains control characters",
            Self::InvalidCommand => "step command must be 1–4096 bytes",
            Self::CommandControls => "step command contains forbidden control characters",
            Self::TooManyLines => "step command exceeds 32 lines",
            Self::InvalidCheckPath => "invalid check path",
            Self::InvalidExactContents => "invalid exact file contents",
            Self::InvalidCheckText => "invalid check text",
            Self::InvalidVariableName => "invalid check variable name",
            Self::InvalidStepCount => "expected 1–32 steps",
            Self::StepLimit => "task step limit reached",
            Self::InvalidGoal => "invalid goal",
            Self::InvalidFinding => "finding must be 1–256 bytes, maximum 32",
            Self::InvalidConstraint => "invalid constraint or limit reached",
            Self::Paused => "plan paused",
            Self::ReceiptLimit => "receipt limit reached",
            Self::NoPendingStep => "no pending step",
            Self::InvalidSubmission => "invalid submission",
            Self::ContradictoryOutcome => "failed execution cannot have a successful verdict",
            Self::NothingToUndo => "no reversible plan revision",
            Self::NotReopenable => "choose an already executed or skipped step",
            Self::UnknownExecution => "unknown execution",
            Self::Superseded => "execution belongs to an earlier attempt",
            Self::CheckAfterFailure => "cannot verify a failed execution",
            Self::Reopened => "execution belongs to a reopened step",
            Self::MissingVerdict => "missing verdict",
            Self::InvalidObservation => "an observation is required",
            Self::ConfirmAfterFailure => "cannot confirm failed execution",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}
