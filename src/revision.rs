//! One reversible pending suffix. Reopening retires dependent proof without
//! changing the historical receipts or pretending to undo shell effects.
use super::{PriorWork, Step, Task, validate};

impl Task {
    /// Replace the pending suffix only after validating all new steps.
    pub fn revise(&mut self, mut next: Vec<Step>) -> Result<(), &'static str> {
        validate(&mut next)?;
        if self.current + next.len() > 128 {
            return Err("task step limit reached");
        }
        self.prior = Some(PriorWork {
            steps: self.steps.split_off(self.current),
            failure: self.active_failure.take(),
        });
        self.steps.extend(next);
        self.revision += 1;
        Ok(())
    }

    /// The single pending suffix that undo can currently restore.
    pub fn previous_work(&self) -> Option<&[Step]> {
        self.prior.as_ref().map(|old| old.steps.as_slice())
    }

    /// Restore the last replaced suffix only. Rules, notes, pause state and
    /// confirmation decisions made since the revision remain authoritative.
    pub fn undo_revision(&mut self) -> Result<(), &'static str> {
        let prior = self.prior.take().ok_or("no reversible plan revision")?;
        self.steps.truncate(self.current);
        self.steps.extend(prior.steps);
        self.active_failure = prior.failure;
        self.revision += 1;
        Ok(())
    }

    /// Reopen a skipped or completed step and its dependents. Shell effects
    /// cannot be rolled back. Keep old receipts for audit, but remove their
    /// authority to verify any reopened step.
    pub fn reopen(&mut self, number: usize) -> Result<(), &'static str> {
        if number == 0 || number > self.current {
            return Err("choose an already executed or skipped step");
        }
        self.prior = None;
        self.active_failure = None;
        self.current = number - 1;
        self.completed.truncate(self.current);
        self.revision += 1;
        Ok(())
    }

    /// Append one valid step and retire any outstanding revision undo.
    pub fn append(&mut self, mut step: Step) -> Result<(), &'static str> {
        step.normalize()?;
        if self.steps.len() >= 128 {
            return Err("task step limit reached");
        }
        self.prior = None;
        self.steps.push(step);
        Ok(())
    }
}
