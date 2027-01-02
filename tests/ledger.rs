//! Exercise the public ledger without an editor, provider or JSON serializer.
use bd_praxis::{Check, Error, FileCheck, Outcome, ProofCounts, State, Step, Task, Verdict};

fn step() -> Step {
    Step {
        title: "Check".into(),
        command: "echo intended".into(),
        verify: "Inspect output".into(),
        check: Check::ExitZero,
    }
}

#[test]
fn status_does_not_substitute_for_evidence() {
    let mut task = Task::new("demo", vec![step()]).unwrap();
    task.record("echo changed".into(), Outcome::exited(0))
        .unwrap();
    assert_eq!(task.receipts()[0].submitted, "echo changed");
    assert_eq!(task.state(), State::AwaitingVerification);
    assert!(
        task.attest(2, Verdict::Confirmed("different execution".into()))
            .is_err()
    );
    task.attest(1, Verdict::Confirmed("reviewer verified the output".into()))
        .unwrap();
    assert_eq!(task.state(), State::Verified);
}

#[test]
fn failed_execution_survives_revision() {
    let mut task = Task::new("demo", vec![step()]).unwrap();
    task.constrain("stay local").unwrap();
    task.record("false".into(), Outcome::exited(1)).unwrap();
    assert_eq!(task.state(), State::Failed);
    task.pause();
    assert!(task.skip().is_err());
    task.revise(vec![step()]).unwrap();
    assert_eq!(task.state(), State::Paused);
    task.resume();
    task.skip().unwrap();
    assert_eq!(task.constraints(), ["stay local"]);
    assert_eq!(task.receipts()[0].exit, 1);
    assert_eq!(task.state(), State::AwaitingVerification);
}

#[test]
fn a_reopened_step_cannot_borrow_proof_from_an_old_execution() {
    let mut t = Task::new("artifact", vec![step()]).unwrap();
    t.append(step()).unwrap();
    t.skip().unwrap();
    t.record("true".into(), Outcome::exited(0)).unwrap();
    t.file_result(1, FileCheck::Matched).unwrap();
    assert_eq!(t.receipts()[0].file_check, Some(FileCheck::Matched));
    t.attest(1, Verdict::Confirmed("reviewed".into())).unwrap();
    assert_eq!(t.state(), State::AwaitingVerification);
    assert!(t.reopen(2).is_err());
    assert!(t.reopen(usize::MAX).is_err());
    t.reopen(0).unwrap();
    assert_eq!(t.index(), 0);
    assert!(!t.is_current(&t.receipts()[0]));
    assert!(t.file_result(1, FileCheck::Matched).is_err());
    assert_eq!(t.state(), State::Ready);
    assert!(t.attest(1, Verdict::Confirmed("stale".into())).is_err());
    for id in 2..=3 {
        t.record("true".into(), Outcome::exited(0)).unwrap();
        t.attest(id, Verdict::Confirmed("new observation".into()))
            .unwrap();
    }
    assert_eq!(t.state(), State::Verified);
    t.file_result(3, FileCheck::Different).unwrap();
    assert_eq!(t.state(), State::AwaitingVerification);
}

#[test]
fn earlier_artifact_checks_are_bound_to_a_single_live_execution() {
    let mut t = Task::new("artifacts", vec![step(), step()]).unwrap();
    t.record("create directory".into(), Outcome::exited(0))
        .unwrap();
    t.record("create file".into(), Outcome::exited(0)).unwrap();
    t.file_result(2, FileCheck::Matched).unwrap();
    t.file_result(1, FileCheck::DirectoryPresent).unwrap();
    assert_eq!(t.execution(2).unwrap().file_check, Some(FileCheck::Matched));
    assert_eq!(t.state(), State::AwaitingVerification);
    for id in 1..=2 {
        t.attest(id, Verdict::Confirmed("observed".into())).unwrap();
    }
    assert_eq!(t.state(), State::Verified);
    t.file_result(1, FileCheck::DirectoryUnavailable).unwrap();
    assert_eq!(t.state(), State::AwaitingVerification);
    assert_eq!(t.progress(1).unwrap().label(), "verified");
    t.reopen(0).unwrap();
    for stale in [0, 1, 2, 3, usize::MAX] {
        assert!(t.file_result(stale, FileCheck::Matched).is_err());
    }
}

#[test]
fn consecutive_failures_do_not_share_current_status_or_accept_verification() {
    let mut t = Task::new("try", vec![step()]).unwrap();
    t.record("false".into(), Outcome::exited(1)).unwrap();
    t.record("false".into(), Outcome::exited(1)).unwrap();
    assert!(!t.is_current(t.execution(1).unwrap()));
    assert!(t.is_current(t.execution(2).unwrap()));
    assert!(t.check_target(2).is_err());
    t.record("true".into(), Outcome::exited(0)).unwrap();
    assert!(t.check_target(3).is_ok());
    assert!(!t.is_current(t.execution(2).unwrap()));
}

#[test]
fn undo_restores_prior_focus_and_failure_without_erasing_human_decisions() {
    let mut t = Task::new("demo", vec![step(), step()]).unwrap();
    t.record("ok".into(), Outcome::exited(0)).unwrap();
    t.record("failed".into(), Outcome::exited(7)).unwrap();
    t.constrain("first rule").unwrap();
    assert_eq!(t.state(), State::Failed);
    let mut changed = step();
    changed.command = "replacement".into();
    t.revise(vec![changed]).unwrap();
    assert_eq!(t.state(), State::Ready);
    assert!(!t.is_current(t.execution(2).unwrap()));
    assert!(t.revise(vec![]).is_err());
    assert_eq!(t.previous_work().unwrap(), [step()]);
    t.pause();
    t.add_finding("remember").unwrap();
    t.attest(1, Verdict::Confirmed("checked".into())).unwrap();
    t.constrain("second rule").unwrap();
    t.undo_revision().unwrap();
    assert_eq!(t.state(), State::Paused);
    t.resume();
    assert_eq!(t.state(), State::Failed);
    assert!(t.is_current(t.execution(2).unwrap()));
    assert_eq!(t.focus(), Some(&step()));
    assert_eq!(t.index(), 1);
    assert_eq!(t.progress(0).unwrap().label(), "verified");
    assert_eq!(t.findings(), ["remember"]);
    assert_eq!(t.constraints(), ["first rule", "second rule"]);
    assert!(t.undo_revision().is_err());
}

#[test]
fn undo_never_rewinds_new_work_or_a_changed_step_list() {
    for action in 0..5 {
        let mut t = Task::new("demo", vec![step(), step()]).unwrap();
        t.record("ok".into(), Outcome::exited(0)).unwrap();
        t.revise(vec![step()]).unwrap();
        match action {
            0 => t.record("failed".into(), Outcome::exited(1)).unwrap(),
            1 => t.record("true".into(), Outcome::exited(0)).unwrap(),
            2 => t.skip().unwrap(),
            3 => t.reopen(0).unwrap(),
            _ => t.append(step()).unwrap(),
        }
        assert!(t.undo_revision().is_err());
    }
}

#[test]
fn multiline_step_fields_obey_distinct_rules() {
    let mut s = step();
    s.command = "cat <<'END'\r\n\ttext\r\nEND".into();
    let mut t = Task::new("demo", vec![s.clone()]).unwrap();
    assert_eq!(t.ready().unwrap().command, "cat <<'END'\n\ttext\nEND");
    for bad in ["\0", "\x1b", "\u{202e}", "\u{2067}", "\r"] {
        s.command = format!("a{bad}b");
        assert_eq!(t.revise(vec![s.clone()]), Err(Error::CommandControls));
    }
    s.command = "a\n".repeat(32);
    assert_eq!(t.append(s), Err(Error::TooManyLines));
    let mut s = step();
    s.title.push('\n');
    assert_eq!(t.append(s), Err(Error::TitleControls));
    let mut s = step();
    s.verify.push('\t');
    assert_eq!(t.append(s), Err(Error::VerificationControls));
    assert_eq!(t.steps().len(), 1);
}

#[test]
fn automatic_checks_advance_on_pass_and_hold_focus_on_contradiction() {
    let mut s1 = step();
    s1.check = Check::Dir {
        path: "~/demo".into(),
    };
    let s2 = step();
    let mut t = Task::new("auto", vec![s1, s2]).unwrap();
    t.record(
        "mkdir -p ~/demo".into(),
        Outcome {
            exit: 0,
            verdict: Verdict::Contradicted("directory not found".into()),
            file_check: Some(FileCheck::DirectoryUnavailable),
        },
    )
    .unwrap();
    assert_eq!(t.state(), State::Failed);
    assert_eq!(t.index(), 0);
    t.record(
        "mkdir -p ~/demo".into(),
        Outcome {
            exit: 0,
            verdict: Verdict::Confirmed("verified dir".into()),
            file_check: Some(FileCheck::DirectoryPresent),
        },
    )
    .unwrap();
    assert_eq!(t.state(), State::Ready);
    assert_eq!(t.index(), 1);
    t.record(
        "echo done".into(),
        Outcome {
            exit: 0,
            verdict: Verdict::ExitZero,
            file_check: None,
        },
    )
    .unwrap();
    assert_eq!(t.state(), State::Completed);
    assert_eq!(
        t.proof_counts(),
        ProofCounts {
            verified: 1,
            exit_only: 1
        }
    );
    assert_eq!(t.progress(0).unwrap().label(), "verified");
    assert_eq!(t.progress(1).unwrap().label(), "ok");

    let mut bad = step();
    bad.check = Check::EnvSet {
        name: "1BAD".into(),
    };
    assert_eq!(t.append(bad), Err(Error::InvalidVariableName));
}

#[test]
fn proof_queries_track_reopened_work_and_reject_modified_receipts() {
    let mut task = Task::new("inspect", vec![step(), step()]).unwrap();
    task.record("test".into(), Outcome::exited(0)).unwrap();
    task.attest(1, Verdict::Confirmed("observed".into()))
        .unwrap();

    let mut altered = task.current_receipt(0).unwrap().clone();
    altered.submitted = "another operation".into();
    assert!(!task.is_current(&altered));
    task.skip().unwrap();
    assert_eq!(task.unresolved().count(), 1);

    task.reopen(0).unwrap();
    assert!(task.current_receipt(0).is_none());
    assert_eq!(task.unresolved().count(), 2);
}

#[test]
fn progress_distinguishes_an_offer_recovery_and_stale_proof() {
    use bd_praxis::StepProgress::*;
    let mut task = Task::new("inspect", vec![step(), step()]).unwrap();
    assert_eq!(task.progress(0), Some(Proposed));
    assert_eq!(task.progress(2), None);
    assert!(
        task.record(
            "false".into(),
            Outcome {
                exit: 1,
                verdict: Verdict::ExitZero,
                file_check: None
            }
        )
        .is_err()
    );
    assert!(task.receipts().is_empty());
    task.record("false".into(), Outcome::exited(1)).unwrap();
    assert_eq!(task.progress(0), Some(Failed));
    task.record(
        "create".into(),
        Outcome {
            exit: 0,
            verdict: Verdict::Contradicted("absent".into()),
            file_check: Some(FileCheck::Different),
        },
    )
    .unwrap();
    assert!(task.attest(1, Verdict::Inconclusive("old".into())).is_err());
    assert_eq!(task.progress(0), Some(Contradicted));
    task.file_result(2, FileCheck::Matched).unwrap();
    assert_eq!(task.index(), 0);
    task.attest(2, Verdict::Confirmed("observed".into()))
        .unwrap();
    assert_eq!(task.progress(0), Some(Verified));
    assert_eq!(task.index(), 1);
    task.record(
        "ok".into(),
        Outcome {
            exit: 0,
            verdict: Verdict::ExitZero,
            file_check: None,
        },
    )
    .unwrap();
    assert_eq!(task.progress(1), Some(ExitZeroOnly));
    task.file_result(3, FileCheck::Unavailable).unwrap();
    assert_eq!(task.progress(1), Some(Inconclusive));
    assert_eq!(task.state(), State::AwaitingVerification);
    task.reopen(0).unwrap();
    assert_eq!(task.progress(0), Some(Proposed));
    assert_eq!(task.progress(1), Some(Proposed));
}

#[test]
fn evidence_priority_tracks_retries_without_changing_the_plan() {
    use bd_praxis::{EvidenceGap, StepProgress::*};
    let mut t = Task::new("audit", vec![step(), step(), step(), step()]).unwrap();
    assert_eq!(t.evidence_gap(), None);
    t.skip().unwrap();
    assert_eq!(
        t.evidence_gap(),
        Some(EvidenceGap {
            step: 0,
            status: Skipped,
            execution: None
        })
    );
    t.record("ok".into(), Outcome::exited(0)).unwrap();
    t.record("ok".into(), Outcome::exited(0)).unwrap();
    assert_eq!(t.evidence_gap().unwrap().step, 1);
    t.attest(2, Verdict::Contradicted("mismatch".into()))
        .unwrap();
    assert_eq!(t.evidence_gap().unwrap().step, 2);
    t.record("false".into(), Outcome::exited(1)).unwrap();
    t.record("false".into(), Outcome::exited(1)).unwrap();
    assert_eq!(
        t.evidence_gap(),
        Some(EvidenceGap {
            step: 3,
            status: Failed,
            execution: Some(4)
        })
    );
    assert_eq!(t.index(), 3);
    t.reopen(1).unwrap();
    assert_eq!(t.evidence_gap().unwrap().status, Skipped);
    t.reopen(0).unwrap();
    assert_eq!(t.evidence_gap(), None);
}
