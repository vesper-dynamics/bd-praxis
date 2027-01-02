//! Minimal standalone use of bd-praxis.
use bd_praxis::{Check, Error, Outcome, Step, Task, Verdict};

fn main() -> Result<(), Error> {
    let step = Step {
        title: "Inspect".into(),
        command: "pwd".into(),
        verify: "Confirm the directory".into(),
        check: Check::Cwd {
            path: "/work".into(),
        },
    };
    let mut task = Task::new("Check the workspace", vec![step])?;

    // Simulate a host reporting a result and a separate observation.
    task.record("pwd".into(), Outcome::exited(0))?;
    assert_eq!(task.unresolved().count(), 1);
    task.attest(1, Verdict::Confirmed("Observed /work".into()))?;
    assert_eq!(task.unresolved().count(), 0);
    Ok(())
}
