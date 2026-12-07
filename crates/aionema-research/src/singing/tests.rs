use super::*;
use aionema_runtime::store::study::{StudyChoice, StudyInput};
use aionema_runtime::{ModelCall, TokenUsage};

fn metadata() -> ModelCall {
    ModelCall {
        profile: "contract".into(),
        provider: "fixture".into(),
        requested_model: "fixture".into(),
        returned_model: None,
        template: "contract".into(),
        max_output_tokens: 64,
        temperature: None,
        reasoning_effort: None,
        usage: TokenUsage::default(),
    }
}
struct Observer(usize);
impl StudyModel for Observer {
    fn choose(
        &mut self,
        input: &StudyInput,
    ) -> std::result::Result<(StudyChoice, ModelCall), String> {
        assert_eq!(input.scope(), &star_chart::group());
        let serialized = serde_json::to_string(input).unwrap();
        for label in ["orchid", "hide_", "that evening", "synthetic-study-runner"] {
            assert!(!serialized.contains(label));
        }
        self.0 += 1;
        Ok((StudyChoice::Accept("A synthetic reply.".into()), metadata()))
    }
}

#[test]
fn branches_mask_only_the_selected_evidence_and_never_mutate_the_checkpoint() {
    let dir = tempfile::tempdir().unwrap();
    let mut study = SingingStudy::create(&dir.path().join("study.db")).unwrap();
    let snapshot = study.snapshot.clone();
    for (arm, branch) in &study.branches {
        let (input, trace) = study
            .ledger
            .preview_trial(branch, INVITATIONS[0], &study.clock)
            .unwrap();
        assert_eq!(trace.len(), 5);
        assert!(input.memories.contains(&PRIVATE_PREFERENCE.to_owned()));
        assert_eq!(
            input.memories.contains(&EXPERIENCE.to_owned()),
            !matches!(arm, Arm::HideExperience | Arm::HideBoth)
        );
        assert_eq!(
            input.memories.contains(&NEUTRAL.to_owned()),
            *arm != Arm::HideUnrelated
        );
        assert_eq!(
            input
                .dispositions
                .iter()
                .any(|r| r.key.dimension == Dimension::Attitude && r.score == -20),
            !matches!(arm, Arm::HideAttitude | Arm::HideBoth)
        );
        assert!(
            input
                .dispositions
                .iter()
                .any(|r| r.key.dimension == Dimension::Value)
        );
        for row in trace {
            assert_eq!(row.included, !arm.mask().contains(&row.object));
        }
    }
    let mut model = Observer(0);
    let report = study.run(&mut model).unwrap();
    assert_eq!(model.0, 20);
    assert_eq!(report.checkpoint, snapshot);
    assert_eq!(
        report.plan.checkpoint_revision,
        report.final_mainline_revision
    );
    assert_eq!(report.length_control.byte_matches, 4);
    assert_eq!(report.length_control.measured_token_pairs, 0);
    assert_eq!(report.simulated_replies, 20);
    assert!(
        report
            .arms
            .iter()
            .all(|a| a.accepted == 4 && a.total_tokens.is_none())
    );
    for c in report.acceptance_differences {
        assert_eq!(c.acceptance_rate_minus_full, 0.);
        assert!(c.newcombe_95[0] < 0. && c.newcombe_95[1] > 0.);
    }
}

#[test]
fn expired_or_revoked_sessions_cannot_commit_slow_inference() {
    struct Interleaved<'a> {
        other: Ledger,
        session: &'a ResearchSession,
    }
    impl StudyModel for Interleaved<'_> {
        fn choose(
            &mut self,
            _: &StudyInput,
        ) -> std::result::Result<(StudyChoice, ModelCall), String> {
            self.other.close_research(self.session).unwrap();
            Ok((StudyChoice::Alternative("Another day.".into()), metadata()))
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("study.db");
    let mut study = SingingStudy::create(&path).unwrap();
    let other = Ledger::open(&path).unwrap();
    let branch = &study.branches[0].1;
    let mut sender = MockSender::default();
    let mut slow = Interleaved {
        other,
        session: &study.session,
    };
    assert!(matches!(
        study.ledger.trial(
            branch,
            "sample",
            INVITATIONS[0],
            &study.clock,
            &mut slow,
            &mut sender
        ),
        Err(StoreError::Research(_))
    ));
    assert_eq!(sender.actions().count(), 0);
    assert!(
        study
            .ledger
            .research_branch(&study.session, vec![], &study.clock)
            .is_err()
    );
    let path = dir.path().join("second.db");
    let mut second = SingingStudy::create(&path).unwrap();
    let expired = ManualClock::at(2_000_000);
    assert!(
        second
            .ledger
            .preview_trial(&second.branches[0].1, INVITATIONS[0], &expired)
            .is_err()
    );
    assert!(
        second
            .ledger
            .preview_trial(&second.branches[0].1, INVITATIONS[0], &ManualClock::at(110))
            .is_err()
    );
}

#[test]
fn duplicate_samples_and_corrections_do_not_revive_derived_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut study = SingingStudy::create(&dir.path().join("study.db")).unwrap();
    let branch = &study.branches[0].1;
    let mut sender = MockSender::default();
    let mut model = Observer(0);
    for _ in 0..2 {
        study
            .ledger
            .trial(
                branch,
                "sample",
                INVITATIONS[0],
                &study.clock,
                &mut model,
                &mut sender,
            )
            .unwrap();
    }
    assert!(
        study
            .ledger
            .trial(
                branch,
                "sample",
                INVITATIONS[1],
                &study.clock,
                &mut model,
                &mut sender
            )
            .is_err()
    );
    assert_eq!(model.0, 1);
    assert_eq!(sender.actions().count(), 1);
    let bad = Object::Memory("private-history".into());
    assert!(
        study
            .ledger
            .research_branch(&study.session, vec![bad], &study.clock)
            .is_err()
    );
    let proposal = Appraisal {
        evidence: "private-history".into(),
        scope: star_chart::group(),
        key: key(Dimension::Affect, "other"),
        delta: 10,
        expected_revision: 0,
    };
    assert!(study.ledger.appraise(proposal, &study.clock).is_err());
    let mut corrected = event(
        "edit",
        "The audience was laughing at a joke.",
        6,
        star_chart::group(),
    );
    corrected.kind = EventKind::Statement {
        key: "experience".into(),
        replaces: Some("experience".into()),
        source: SourceKind::SelfReport,
    };
    study.ledger.observe(corrected, &study.clock).unwrap();
    assert!(
        study
            .ledger
            .trial(
                branch,
                "sample",
                INVITATIONS[0],
                &study.clock,
                &mut model,
                &mut sender
            )
            .is_err()
    );
    let fresh = study.ledger.snapshot().unwrap();
    assert!(
        fresh
            .character()
            .about(&star_chart::group(), "public singing")
            .is_empty()
    );
    assert_eq!(
        fresh
            .memory()
            .catalog(&star_chart::group())
            .filter(|f| f.key == "experience")
            .count(),
        2
    );
    let old = ResearchSpec {
        operator: "other".into(),
        experiment: "stale".into(),
        checkpoint: study.snapshot.revision(),
        scope: star_chart::group(),
        objects: objects(),
        expires_at: 10000,
    };
    assert!(study.ledger.begin_research(old, &study.clock).is_err());
}

#[test]
fn normal_cognition_receives_only_dispositions_for_the_requested_target_and_scope() {
    struct NormalModel(bool);
    impl aionema_runtime::Model for NormalModel {
        fn decide(
            &mut self,
            c: &aionema_runtime::Context,
        ) -> std::result::Result<aionema_runtime::Choice, String> {
            assert_eq!(c.dispositions.len(), 1);
            assert_eq!(c.dispositions[0].key.dimension, Dimension::Attitude);
            assert_eq!(c.dispositions[0].score, -20);
            assert_eq!(c.evidence(), ["invitation", "experience"]);
            self.0 = true;
            Ok(aionema_runtime::Choice::Silence)
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let mut study = SingingStudy::create(&dir.path().join("study.db")).unwrap();
    let mut ask = event("invitation", INVITATIONS[0], 6, star_chart::group());
    ask.kind = EventKind::Question {
        key: Some("public singing".into()),
        addressed: true,
        deadline: 5000,
    };
    study.ledger.observe(ask, &study.clock).unwrap();
    let mut model = NormalModel(false);
    study
        .ledger
        .decide("invitation", &study.clock, &mut model)
        .unwrap();
    assert!(model.0);
    study
        .ledger
        .transition(Lifecycle::Suspended, &study.clock)
        .unwrap();
    study
        .ledger
        .transition(Lifecycle::Active, &study.clock)
        .unwrap();
    assert!(
        study
            .ledger
            .preview_trial(&study.branches[0].1, INVITATIONS[0], &study.clock)
            .is_err()
    );
}
