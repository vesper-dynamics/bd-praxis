//! Verification refers to one execution, never whichever step now has the
//! same position. A local comparison can reopen a claim but cannot confirm it.
use super::{Error, FileCheck, Receipt, ReceiptIndex, Step, Task, Verdict};

/// Current evidence for one step, independent of display text and prior revisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepProgress {
    /// No current execution. A planned command is still an intention.
    Proposed,
    /// The user chose to leave this step open.
    Skipped,
    /// The current command failed.
    Failed,
    /// The command returned successfully without a judgment.
    Executed,
    /// Exit status was the only check.
    ExitZeroOnly,
    /// Independent evidence confirmed the intended result.
    Verified,
    /// A check or observation contradicted the intended result.
    Contradicted,
    /// The evidence was insufficient to decide.
    Inconclusive,
}

impl StepProgress {
    /// Short display label. Match the variants for logic.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Proposed => "pending",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
            Self::Executed => "executed",
            Self::ExitZeroOnly => "ok",
            Self::Verified => "verified",
            Self::Contradicted => "contradicted",
            Self::Inconclusive => "inconclusive",
        }
    }
}

/// The highest-priority open evidence question among attempted or skipped
/// steps. This view cannot authorize a submission or change the task focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceGap {
    /// Zero-based step in the current plan.
    pub step: usize,
    /// Current evidence state, excluding proposed and verified steps.
    pub status: StepProgress,
    /// One-based current execution number, absent for a skipped step.
    pub execution: Option<usize>,
}

impl Task {
    /// Prioritize failed commands, contradictions, inconclusive checks,
    /// unverified successes and skips, in that order. Break ties in plan
    /// order. Recompute from the current ledger after every revision.
    pub fn evidence_gap(&self) -> Option<EvidenceGap> {
        use StepProgress::*;
        (0..self.steps.len())
            .filter_map(|step| {
                let status = self.progress(step)?;
                let priority = match status {
                    Failed => 0,
                    Contradicted => 1,
                    Inconclusive => 2,
                    Executed | ExitZeroOnly => 3,
                    Skipped => 4,
                    Proposed | Verified => return None,
                };
                let execution = self.attempt(step).map(|r| r.execution);
                Some((
                    priority,
                    EvidenceGap {
                        step,
                        status,
                        execution,
                    },
                ))
            })
            .min_by_key(|(priority, _)| *priority)
            .map(|(_, gap)| gap)
    }

    fn attempt(&self, step: usize) -> Option<&Receipt> {
        self.active_failure
            .map(|id| &self.receipts[id.0])
            .filter(|r| r.step == step)
            .or_else(|| self.current_receipt(step))
    }

    /// Project a zero-based step without exposing commands or observation text.
    /// An active failed attempt takes precedence over a pending plan position.
    pub fn progress(&self, step: usize) -> Option<StepProgress> {
        self.steps.get(step)?;
        if self.is_skipped(step) {
            return Some(StepProgress::Skipped);
        }
        let Some(receipt) = self.attempt(step) else {
            return Some(StepProgress::Proposed);
        };
        if receipt.exit != 0 {
            return Some(StepProgress::Failed);
        }
        Some(match receipt.verdict {
            Verdict::Confirmed(_) => StepProgress::Verified,
            Verdict::ExitZero => StepProgress::ExitZeroOnly,
            Verdict::Unverified => StepProgress::Executed,
            Verdict::Contradicted(_) => StepProgress::Contradicted,
            Verdict::Inconclusive(_) => StepProgress::Inconclusive,
        })
    }

    /// Current proof for one zero-based step, excluding failed, skipped
    /// and superseded attempts. A receipt may still need confirmation.
    pub fn current_receipt(&self, step: usize) -> Option<&Receipt> {
        let id = (*self.completed.get(step)?)?;
        self.receipts.get(id.0)
    }

    /// Return every unresolved step in plan order. Includes pending and
    /// skipped work as well as unconfirmed successful executions.
    pub fn unresolved(&self) -> impl Iterator<Item = (usize, &Step)> {
        self.steps.iter().enumerate().filter(|(index, _)| {
            !self
                .current_receipt(*index)
                .is_some_and(|receipt| matches!(receipt.verdict, Verdict::Confirmed(_)))
        })
    }

    /// Look up a one-based execution number, including historical attempts.
    pub fn execution(&self, number: usize) -> Option<&Receipt> {
        self.receipts.get(number.checked_sub(1)?)
    }

    /// Check whether a receipt from this task represents current work.
    pub fn is_current(&self, r: &Receipt) -> bool {
        if self.execution(r.execution) != Some(r) {
            return false;
        }
        if r.exit != 0 || self.active_failure.map(ReceiptIndex::number) == Some(r.execution) {
            // Several failed retries can share a step and a plan revision.
            // Only the last attempt is the active failure.
            return self.active_failure.map(ReceiptIndex::number) == Some(r.execution);
        }
        self.completed
            .get(r.step)
            .copied()
            .flatten()
            .map(ReceiptIndex::number)
            == Some(r.execution)
    }

    /// Only a current, successful execution may receive a filesystem result.
    pub fn check_target(&self, number: usize) -> Result<&Receipt, Error> {
        let r = self.execution(number).ok_or(Error::UnknownExecution)?;
        if !self.is_current(r) {
            return Err(Error::Superseded);
        }
        if r.exit != 0 {
            return Err(Error::CheckAfterFailure);
        }
        Ok(r)
    }

    /// Record a narrow check for one current execution. Contradicting a previous confirmation reopens it.
    pub fn file_result(&mut self, number: usize, check: FileCheck) -> Result<(), Error> {
        self.check_target(number)?;
        let r = &mut self.receipts[number - 1];
        r.file_check = Some(check);
        if !matches!(check, FileCheck::Matched | FileCheck::DirectoryPresent)
            && matches!(r.verdict, Verdict::Confirmed(_) | Verdict::ExitZero)
        {
            r.verdict = Verdict::Inconclusive("later filesystem check needs review".into());
        }
        Ok(())
    }

    /// A direct human observation is allowed. Model prose never calls this API.
    pub fn attest(&mut self, execution: usize, verdict: Verdict) -> Result<(), Error> {
        let r = self.execution(execution).ok_or(Error::UnknownExecution)?;
        if !self.is_current(r) {
            return Err(Error::Reopened);
        }
        let note = match &verdict {
            Verdict::Unverified | Verdict::ExitZero => return Err(Error::MissingVerdict),
            Verdict::Confirmed(s) | Verdict::Contradicted(s) | Verdict::Inconclusive(s) => s,
        };
        if note.trim().is_empty() || note.len() > 512 {
            return Err(Error::InvalidObservation);
        }
        if r.exit != 0 && matches!(verdict, Verdict::Confirmed(_)) {
            return Err(Error::ConfirmAfterFailure);
        }
        // A later independent check can settle a zero-exit attempt whose
        // automatic check failed. Advance once, without running it again.
        if self.active_failure.map(ReceiptIndex::number) == Some(execution)
            && matches!(verdict, Verdict::Confirmed(_))
        {
            self.completed.push(self.active_failure.take());
            self.current += 1;
            self.prior = None;
        }
        self.receipts[execution - 1].verdict = verdict;
        Ok(())
    }
}
