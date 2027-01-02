//! In-memory task ledger. Only the focused step is eligible for submission.
//! A shell status advances execution. Proof is separate and tied to one receipt.
//!
//! The host owns execution. This crate accepts observations and statuses
//! from that host and never runs a command, chooses a model or opens a file.
//!
//! ```
//! use bd_praxis::{Check, Outcome, State, Step, Task, Verdict};
//! let step = Step { title:"Check".into(), command:"pwd".into(), verify:"Confirm directory".into(), check:Check::ExitZero };
//! let mut task = Task::new("Inspect the workspace",vec![step])?;
//! task.record("pwd -P".into(), Outcome::exited(0))?;
//! assert_eq!(task.state(), State::AwaitingVerification);
//! task.attest(1,Verdict::Confirmed("Correct directory".into()))?;
//! assert_eq!(task.state(), State::Verified);
//! # Ok::<(), bd_praxis::Error>(())
//! ```
//!
//! [`Step`] positions are zero-based everywhere. Execution numbers are
//! one-based within a task, as [`Receipt::execution`] reports them.
#![deny(missing_docs)]

mod error;
mod model;
mod revision;
mod verification;

pub use error::Error;
pub use model::{Check, FileCheck, Outcome, ProofCounts, Receipt, State, Step, Verdict};
pub use verification::{EvidenceGap, StepProgress};

/// Keep zero-based storage positions separate from one-based execution
/// numbers, including in the revision restored after an undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReceiptIndex(usize);

impl ReceiptIndex {
    fn number(self) -> usize {
        self.0 + 1
    }
}

/// One previous suffix, never a copy of the ledger or the shell. A new
/// execution invalidates undo even if the attempted command failed.
#[derive(Debug)]
struct PriorWork {
    steps: Vec<Step>,
    failure: Option<ReceiptIndex>,
}

/// One goal, its pending work and an append-only execution history.
#[derive(Debug)]
pub struct Task {
    goal: String,
    constraints: Vec<String>,
    findings: Vec<String>,
    revision: usize,
    paused: bool,
    steps: Vec<Step>,
    current: usize,
    receipts: Vec<Receipt>,
    // A skipped operation deliberately has no successful receipt.
    completed: Vec<Option<ReceiptIndex>>,
    active_failure: Option<ReceiptIndex>,
    prior: Option<PriorWork>,
}

impl Step {
    /// Validate one step before staging or installing it. CRLF represents
    /// one line break. A lone carriage return cannot move a terminal cursor.
    pub fn normalize(&mut self) -> Result<(), Error> {
        fn forbidden(c: char) -> bool {
            c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        }
        if self.title.trim().is_empty() || self.title.len() > 200 {
            return Err(Error::InvalidTitle);
        }
        if self.title.chars().any(forbidden) {
            return Err(Error::TitleControls);
        }
        if self.verify.trim().is_empty() || self.verify.len() > 512 {
            return Err(Error::InvalidVerification);
        }
        if self.verify.chars().any(forbidden) {
            return Err(Error::VerificationControls);
        }
        if self.command.contains('\r') {
            self.command = self.command.replace("\r\n", "\n");
        }
        if self.command.trim().is_empty() || self.command.len() > 4096 {
            return Err(Error::InvalidCommand);
        }
        if self
            .command
            .chars()
            .any(|c| !matches!(c, '\n' | '\t') && forbidden(c))
        {
            return Err(Error::CommandControls);
        }
        if self.command.split('\n').count() > 32 {
            return Err(Error::TooManyLines);
        }
        let check_str = |s: &str, max: usize, err: Error| {
            if s.trim().is_empty() || s.len() > max || s.chars().any(forbidden) {
                Err(err)
            } else {
                Ok(())
            }
        };
        match &self.check {
            Check::ExitZero => {}
            Check::Dir { path }
            | Check::Cwd { path }
            | Check::File { path }
            | Check::Executable { path } => {
                check_str(path, 512, Error::InvalidCheckPath)?;
            }
            Check::FileExact {
                path,
                text,
                executable,
            } => {
                check_str(path, 512, Error::InvalidCheckPath)?;
                if text.len() > 4096
                    || (*executable && text.is_empty())
                    || text
                        .chars()
                        .any(|c| !matches!(c, '\n' | '\t') && forbidden(c))
                {
                    return Err(Error::InvalidExactContents);
                }
            }
            Check::FileContains { path, text } => {
                check_str(path, 512, Error::InvalidCheckPath)?;
                check_str(text, 512, Error::InvalidCheckText)?;
            }
            Check::EnvSet { name } => {
                if name.is_empty()
                    || name.len() > 128
                    || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(Error::InvalidVariableName);
                }
            }
        }
        Ok(())
    }
}

fn validate(steps: &mut [Step]) -> Result<(), Error> {
    if steps.is_empty() || steps.len() > 32 {
        return Err(Error::InvalidStepCount);
    }
    steps.iter_mut().try_for_each(Step::normalize)
}

impl Task {
    /// Validate a goal and initial steps before making a task available.
    pub fn new(goal: &str, mut steps: Vec<Step>) -> Result<Self, Error> {
        validate(&mut steps)?;
        if goal.trim().is_empty() || goal.len() > 4096 {
            return Err(Error::InvalidGoal);
        }
        Ok(Self {
            goal: goal.into(),
            constraints: Vec::new(),
            findings: Vec::new(),
            revision: 1,
            paused: false,
            steps,
            current: 0,
            receipts: Vec::new(),
            completed: Vec::new(),
            active_failure: None,
            prior: None,
        })
    }

    /// Original objective. Revising steps leaves it intact.
    pub fn goal(&self) -> &str {
        &self.goal
    }
    /// Human rules in insertion order, retained across revisions.
    pub fn constraints(&self) -> &[String] {
        &self.constraints
    }
    /// Findings are short, human-supplied observations. They survive revisions
    /// but never count as machine proof or authorize an operation.
    pub fn add_finding(&mut self, note: &str) -> Result<(), Error> {
        if note.trim().is_empty() || note.len() > 256 || self.findings.len() >= 32 {
            return Err(Error::InvalidFinding);
        }
        self.findings.push(note.into());
        Ok(())
    }
    /// Recorded observations in insertion order.
    pub fn findings(&self) -> &[String] {
        &self.findings
    }

    /// Whether this step has been explicitly left unresolved.
    pub fn is_skipped(&self, index: usize) -> bool {
        matches!(self.completed.get(index), Some(None))
    }

    /// Current plan, including the completed prefix.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    /// Zero-based focus, or the number of steps when exhausted.
    pub fn index(&self) -> usize {
        self.current
    }
    /// Step under consideration, even while paused.
    pub fn focus(&self) -> Option<&Step> {
        self.steps.get(self.current)
    }
    /// All attempts, including superseded work and failures.
    pub fn receipts(&self) -> &[Receipt] {
        &self.receipts
    }
    /// Count current steps by the strength of their proof.
    pub fn proof_counts(&self) -> ProofCounts {
        let mut counts = ProofCounts::default();
        for id in self.completed.iter().flatten() {
            match self.receipts[id.0].verdict {
                Verdict::Confirmed(_) => counts.verified += 1,
                Verdict::ExitZero => counts.exit_only += 1,
                _ => {}
            }
        }
        counts
    }
    /// Derive readiness or verification from pause, focus and current proof.
    pub fn state(&self) -> State {
        if self.paused {
            return State::Paused;
        }
        if self.focus().is_some() {
            if self.active_failure.is_some() {
                return State::Failed;
            }
            return State::Ready;
        }
        if self.completed.iter().all(|id| {
            id.is_some_and(|i| matches!(self.receipts[i.0].verdict, Verdict::Confirmed(_)))
        }) {
            State::Verified
        } else if self.completed.iter().all(|id| {
            id.is_some_and(|i| {
                matches!(
                    self.receipts[i.0].verdict,
                    Verdict::Confirmed(_) | Verdict::ExitZero
                )
            })
        }) {
            State::Completed
        } else {
            State::AwaitingVerification
        }
    }

    /// Add a bounded rule and advance the revision on success.
    pub fn constrain(&mut self, rule: &str) -> Result<(), Error> {
        if rule.trim().is_empty() || rule.len() > 512 || self.constraints.len() >= 16 {
            return Err(Error::InvalidConstraint);
        }
        self.constraints.push(rule.into());
        self.revision += 1;
        Ok(())
    }

    /// Suspend staging without discarding evidence.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resume staging at the same step.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Advance without proof. A skipped step prevents verification.
    pub fn skip(&mut self) -> Result<(), Error> {
        self.ready()?;
        self.prior = None;
        self.active_failure = None;
        self.completed.push(None);
        self.current += 1;
        Ok(())
    }

    /// Reject a paused or exhausted plan before presenting the next step.
    pub fn ready(&self) -> Result<&Step, Error> {
        if self.paused {
            return Err(Error::Paused);
        }
        if self.receipts.len() >= 256 {
            return Err(Error::ReceiptLimit);
        }
        self.focus().ok_or(Error::NoPendingStep)
    }

    /// Record what the host observed for one human-submitted command. Preserve
    /// edits exactly. A retry creates a new receipt, never overwrites a failure.
    /// A failed check keeps the step focused even when the process exited 0.
    pub fn record(&mut self, submitted: String, outcome: Outcome) -> Result<(), Error> {
        let Outcome {
            exit,
            verdict,
            file_check,
        } = outcome;
        let intended = self.ready()?.clone();
        if submitted.trim().is_empty() || submitted.len() > 65536 {
            return Err(Error::InvalidSubmission);
        }
        if exit != 0 && matches!(verdict, Verdict::Confirmed(_) | Verdict::ExitZero) {
            return Err(Error::ContradictoryOutcome);
        }
        let id = ReceiptIndex(self.receipts.len());
        self.prior = None;
        let failed =
            exit != 0 || matches!(verdict, Verdict::Contradicted(_) | Verdict::Inconclusive(_));
        self.active_failure = failed.then_some(id);
        self.receipts.push(Receipt {
            execution: id.number(),
            revision: self.revision,
            step: self.current,
            intended,
            submitted,
            exit,
            verdict,
            file_check,
        });
        if !failed {
            self.completed.push(Some(id));
            self.current += 1;
        }
        Ok(())
    }
}

#[test]
fn exact_checks_bound_literal_bytes_and_preserve_the_old_file_contract() {
    let mut step = Step {
        title: "Create".into(),
        command: "true".into(),
        verify: "Check bytes".into(),
        check: Check::File {
            path: "tool".into(),
        },
    };
    step.normalize().unwrap();
    for (text, valid) in [
        ("a\n\tb", true),
        ("", false),
        ("\u{202e}", false),
        ("\x1b", false),
        (&"é".repeat(2049), false),
    ] {
        step.check = Check::FileExact {
            path: "tool".into(),
            text: text.into(),
            executable: true,
        };
        assert_eq!(step.normalize().is_ok(), valid);
    }
}
