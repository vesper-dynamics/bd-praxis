//! In-memory task ledger. Only the focused step is eligible for submission.
//! A shell status advances execution. Proof is separate and tied to one receipt.
//!
//! The host owns execution. This crate accepts observations and statuses
//! from that host and never runs a command, chooses a model or opens a file.
//!
//! ```
//! use bd_praxis::{Check,Task,Step,State,Verdict};
//! let step = Step { title:"Check".into(), command:"pwd".into(), verify:"Confirm directory".into(), check:Check::ExitZero };
//! let mut task = Task::new("Inspect the workspace",vec![step])?;
//! task.record("pwd -P".into(),0)?;
//! assert_eq!(task.state(), State::AwaitingVerification);
//! task.attest(1,Verdict::Confirmed("Correct directory".into()))?;
//! assert_eq!(task.state(), State::Verified);
//! # Ok::<(), &'static str>(())
//! ```
#![deny(missing_docs)]

mod verification;

mod model;
mod revision;

pub use model::{Check, FileCheck, Receipt, State, Step, Verdict};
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
    pub fn normalize(&mut self) -> Result<(), &'static str> {
        fn forbidden(c: char) -> bool {
            c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        }
        if self.title.trim().is_empty() || self.title.len() > 200 {
            return Err("step title must be 1–200 bytes");
        }
        if self.title.chars().any(forbidden) {
            return Err("step title contains control characters");
        }
        if self.verify.trim().is_empty() || self.verify.len() > 512 {
            return Err("step verification must be 1–512 bytes");
        }
        if self.verify.chars().any(forbidden) {
            return Err("step verification contains control characters");
        }
        if self.command.contains('\r') {
            self.command = self.command.replace("\r\n", "\n");
        }
        if self.command.trim().is_empty() || self.command.len() > 4096 {
            return Err("step command must be 1–4096 bytes");
        }
        if self
            .command
            .chars()
            .any(|c| !matches!(c, '\n' | '\t') && forbidden(c))
        {
            return Err("step command contains forbidden control characters");
        }
        if self.command.split('\n').count() > 32 {
            return Err("step command exceeds 32 lines");
        }
        let check_str = |s: &str, max: usize, err: &'static str| {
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
                check_str(path, 512, "invalid check path")?;
            }
            Check::FileExact {
                path,
                text,
                executable,
            } => {
                check_str(path, 512, "invalid check path")?;
                if text.len() > 4096
                    || (*executable && text.is_empty())
                    || text
                        .chars()
                        .any(|c| !matches!(c, '\n' | '\t') && forbidden(c))
                {
                    return Err("invalid exact file contents");
                }
            }
            Check::FileContains { path, text } => {
                check_str(path, 512, "invalid check path")?;
                check_str(text, 512, "invalid check text")?;
            }
            Check::EnvSet { name } => {
                if name.is_empty()
                    || name.len() > 128
                    || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                    || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err("invalid check variable name");
                }
            }
        }
        Ok(())
    }
}

fn validate(steps: &mut [Step]) -> Result<(), &'static str> {
    if steps.is_empty() || steps.len() > 32 {
        return Err("expected 1–32 steps");
    }
    steps.iter_mut().try_for_each(Step::normalize)
}

impl Task {
    /// Validate a goal and initial steps before making a task available.
    pub fn new(goal: &str, mut steps: Vec<Step>) -> Result<Self, &'static str> {
        validate(&mut steps)?;
        if goal.trim().is_empty() || goal.len() > 4096 {
            return Err("invalid goal");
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
    pub fn add_finding(&mut self, note: &str) -> Result<(), &'static str> {
        if note.trim().is_empty() || note.len() > 256 || self.findings.len() >= 32 {
            return Err("finding must be 1–256 bytes, maximum 32");
        }
        self.findings.push(note.into());
        Ok(())
    }
    /// Recorded observations in insertion order.
    pub fn findings(&self) -> &[String] {
        &self.findings
    }

    /// Whether this step has been explicitly left unresolved.
    pub fn skipped(&self, index: usize) -> bool {
        matches!(self.completed.get(index), Some(None))
    }

    /// Stable display label for a zero-based step. Use `skipped` for logic.
    pub fn outcome(&self, index: usize) -> &'static str {
        match self.progress(index) {
            Some(StepProgress::Verified) => "verified",
            Some(StepProgress::ExitZeroOnly) => "ok",
            Some(StepProgress::Contradicted) => "contradicted",
            Some(StepProgress::Inconclusive) => "inconclusive",
            Some(StepProgress::Executed) => "executed",
            Some(StepProgress::Failed) => "failed",
            Some(StepProgress::Skipped) => "skipped",
            _ => "pending",
        }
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
    /// Count of current steps that passed a declarative or manual check vs exit-0 only.
    pub fn summary_counts(&self) -> (usize, usize) {
        let mut verified = 0;
        let mut exit_only = 0;
        for id in self.completed.iter().flatten() {
            match self.receipts[id.0].verdict {
                Verdict::Confirmed(_) => verified += 1,
                Verdict::ExitZero => exit_only += 1,
                _ => {}
            }
        }
        (verified, exit_only)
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
    pub fn constrain(&mut self, rule: &str) -> Result<(), &'static str> {
        if rule.trim().is_empty() || rule.len() > 512 || self.constraints.len() >= 16 {
            return Err("invalid constraint or limit reached");
        }
        self.constraints.push(rule.into());
        self.revision += 1;
        Ok(())
    }

    /// Suspend or resume staging without discarding evidence.
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Advance without proof. A skipped step prevents verification.
    pub fn skip(&mut self) -> Result<(), &'static str> {
        self.ready()?;
        self.prior = None;
        self.active_failure = None;
        self.completed.push(None);
        self.current += 1;
        Ok(())
    }

    /// Reject a paused or exhausted plan before presenting the next step.
    pub fn ready(&self) -> Result<&Step, &'static str> {
        if self.paused {
            return Err("plan paused");
        }
        if self.receipts.len() >= 256 {
            return Err("receipt limit reached");
        }
        self.focus().ok_or("no pending step")
    }

    /// Called only on return from a human-submitted, staged command. Preserve
    /// edits exactly. A retry creates a new receipt, never overwrites a failure.
    pub fn record(&mut self, actual: String, exit: u8) -> Result<(), &'static str> {
        self.record_checked(actual, exit, Verdict::Unverified, None)
    }

    /// Record a submitted command together with an automatic host check result.
    /// A failed check keeps the step focused even when the process exited 0.
    pub fn record_checked(
        &mut self,
        actual: String,
        exit: u8,
        verdict: Verdict,
        file_check: Option<FileCheck>,
    ) -> Result<(), &'static str> {
        let intended = self.ready()?.clone();
        if actual.trim().is_empty() || actual.len() > 65536 {
            return Err("invalid submission");
        }
        if exit != 0 && matches!(verdict, Verdict::Confirmed(_) | Verdict::ExitZero) {
            return Err("failed execution cannot have a successful verdict");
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
            submitted: actual,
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
