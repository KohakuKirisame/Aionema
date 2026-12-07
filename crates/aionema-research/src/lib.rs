//! Offline experiments with native observations, a controlled clock and a simulated sender.

pub mod attention;
pub mod reflection;
pub mod singing;
pub mod society;
pub mod star_chart;

use aionema_life::BirthProfile;
use aionema_runtime::{
    Action, Choice, Clock, Context, Error, Event, Gate, Model, Receipt, Sender, Stage, Subject,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default)]
pub struct ManualClock(i64);

impl ManualClock {
    pub fn at(time: i64) -> Self {
        Self(time)
    }
    pub fn advance_to(&mut self, time: i64) -> Result<(), Error> {
        if time < self.0 {
            return Err(Error::Clock);
        }
        self.0 = time;
        Ok(())
    }
}
impl Clock for ManualClock {
    fn monotonic_ms(&self) -> u64 {
        self.0.max(0) as u64
    }
    fn now(&self) -> i64 {
        self.0
    }
}

#[derive(Default)]
pub struct MockSender {
    actions: BTreeMap<String, Action>,
}

impl MockSender {
    pub fn actions(&self) -> impl Iterator<Item = &Action> {
        self.actions.values()
    }
}

impl aionema_runtime::SimulatedSender for MockSender {}

impl Sender for MockSender {
    fn send(&mut self, action: &Action) -> Receipt {
        self.actions
            .entry(action.idempotency_key())
            .or_insert_with(|| action.clone());
        Receipt::Delivered(format!("mock/{}", action.question))
    }
}

pub struct FixedModel<'a>(pub &'a BTreeMap<String, Choice>);
impl Model for FixedModel<'_> {
    fn decide(&mut self, input: &Context) -> Result<Choice, String> {
        self.0
            .get(&input.question.id)
            .cloned()
            .ok_or_else(|| format!("no fixed output for {}", input.question.id))
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Deliver(Event),
    Withhold(Event),
    Decide(String),
    Dispatch(String),
}

#[derive(Clone, Debug, Serialize)]
pub struct Scenario {
    pub version: u16,
    pub birth_time: i64,
    pub profile: BirthProfile,
    pub steps: Vec<(i64, Step)>,
    pub outputs: BTreeMap<String, Choice>,
}

impl Scenario {
    pub fn fingerprint(&self) -> Result<String, Error> {
        Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(self)?)))
    }

    pub fn replay(&self, gate: Gate) -> Result<Replay, Error> {
        self.replay_with_model(gate, &mut FixedModel(&self.outputs))
    }

    /// Replay the same delivered stream with a caller-selected model and a simulated sender.
    pub fn replay_with_model(&self, gate: Gate, model: &mut impl Model) -> Result<Replay, Error> {
        if self.version != 1 {
            return Err(Error::Version(self.version));
        }
        let mut clock = ManualClock::at(self.birth_time);
        let mut subject = Subject::born(self.profile.clone(), &clock, gate)?;
        let mut withheld = Vec::new();
        let mut sender = MockSender::default();
        for (at, step) in &self.steps {
            clock.advance_to(*at)?;
            match step {
                Step::Deliver(e) => {
                    subject.observe(e.clone(), &clock)?;
                }
                Step::Withhold(e) => withheld.push((*at, e.clone())),
                Step::Decide(id) => subject.decide(id, &clock, model)?,
                Step::Dispatch(id) => subject.dispatch(id, &clock, &mut sender)?,
            }
        }
        Ok(Replay {
            subject,
            withheld,
            sender,
        })
    }
}

pub struct Replay {
    pub subject: Subject,
    /// Ground truth available only to the experimenter.
    pub withheld: Vec<(i64, Event)>,
    pub sender: MockSender,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub withheld: usize,
    pub gated: usize,
    pub nominated: usize,
    pub declined: usize,
    pub silent: usize,
    pub expired: usize,
    pub delivered: usize,
    pub model_calls: usize,
    pub model_input_bytes: usize,
}

impl Replay {
    pub fn totals(&self) -> Totals {
        let mut totals = Totals {
            withheld: self.withheld.len(),
            ..Totals::default()
        };
        for trace in self.subject.trace() {
            match &trace.stage {
                Stage::Nominated => totals.nominated += 1,
                Stage::Gated => totals.gated += 1,
                Stage::Expired | Stage::Answered => totals.expired += 1,
                Stage::Receipt(Receipt::Delivered(_)) => totals.delivered += 1,
                Stage::Decision {
                    choice,
                    input_bytes,
                    ..
                } => {
                    totals.model_calls += 1;
                    totals.model_input_bytes += input_bytes;
                    match choice {
                        Choice::Decline => totals.declined += 1,
                        Choice::Silence => totals.silent += 1,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        totals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aionema_runtime::{EVENT_VERSION, EventKind, SourceKind};

    #[test]
    fn native_birth_replays_the_same_observations_and_choices() {
        let scenario = star_chart::fixture();
        assert_eq!(
            scenario.fingerprint().unwrap(),
            "08d41c7b8d7fd50fb1ee5601afc836e145da2478940930708281154b0ef7195a"
        );
        let first = scenario.replay(Gate::Relevant).unwrap();
        let second = scenario.replay(Gate::Relevant).unwrap();
        assert_ne!(
            first.subject.birth().life_id,
            second.subject.birth().life_id
        );
        assert_eq!(first.subject.birth().profile, scenario.profile);
        assert_eq!(first.subject.trace(), second.subject.trace());
        assert_eq!(first.subject.memory(), second.subject.memory());
        assert_eq!(first.totals(), second.totals());
        assert_eq!(first.totals().nominated, 4);
        assert_eq!(first.totals().model_calls, 4);
        assert_eq!(first.totals().declined, 1);
        assert_eq!(first.totals().silent, 1);
        assert_eq!(first.totals().expired, 1);
        assert_eq!(first.totals().delivered, 1);
        assert_eq!(first.withheld[0].1.id, "lost");
        assert!(first.subject.event("lost").is_none());
        let reply = first.sender.actions().next().unwrap();
        assert_eq!(reply.question, "chart-question");
        assert_eq!(reply.scope, star_chart::group());
        let trace = first.subject.trace();
        assert!(trace.iter().any(|t| t.event == "chart-question"
            && matches!(t.stage, Stage::Decision { .. })
            && t.evidence == ["chart-question", "correction"]));
        assert!(trace.iter().any(|t| t.stage == Stage::Answered &&
            t.evidence == ["timing", "already-answered"]));
        for row in trace {
            let trigger = first.subject.event(&row.event).unwrap();
            for id in &row.evidence {
                assert_eq!(first.subject.event(id).unwrap().scope, trigger.scope);
            }
        }
        let mention = scenario.replay(Gate::MentionsOnly).unwrap();
        assert_eq!(mention.totals().gated, 1);
        assert_eq!(mention.totals().delivered, 0);
        assert_eq!(mention.totals().model_calls, 3);
    }

    fn start() -> (Subject, ManualClock, Event) {
        let s = star_chart::fixture();
        let clock = ManualClock::at(5);
        let subject = Subject::born(s.profile, &clock, Gate::Relevant).unwrap();
        let Step::Deliver(e) = s.steps[0].1.clone() else {
            unreachable!()
        };
        (subject, clock, e)
    }

    #[test]
    fn duplicate_or_invalid_input_never_partially_commits() {
        let (mut life, clock, e) = start();
        assert!(life.observe(e.clone(), &clock).unwrap());
        let committed = life.clone();
        assert!(!life.observe(e.clone(), &clock).unwrap());
        let mut bad = e.clone();
        bad.text.push('!');
        assert!(matches!(life.observe(bad, &clock), Err(Error::Conflict)));
        let mut bad = e.clone();
        bad.id = "new".into();
        assert!(matches!(
            life.observe(bad.clone(), &clock),
            Err(Error::Memory(_))
        ));
        bad.kind = EventKind::Statement {
            key: "chart".into(),
            replaces: Some(e.id.clone()),
            source: SourceKind::ThirdPartyClaim,
        };
        bad.speaker = "other".into();
        assert!(matches!(
            life.observe(bad.clone(), &clock),
            Err(Error::Memory(_))
        ));
        bad.version = EVENT_VERSION + 1;
        assert!(matches!(
            life.observe(bad.clone(), &clock),
            Err(Error::Version(_))
        ));
        bad.version = EVENT_VERSION;
        bad.scope.account = "unregistered".into();
        assert!(matches!(life.observe(bad, &clock), Err(Error::Scope)));
        assert_eq!(life, committed);
    }

    #[test]
    fn rechecks_deadline_and_corrected_evidence_before_sending() {
        let (mut life, mut clock, e) = start();
        life.observe(e.clone(), &clock).unwrap();
        let outputs = BTreeMap::from([("ask".into(), Choice::Reply("Red.".into()))]);
        let mut model = FixedModel(&outputs);
        let mut sender = MockSender::default();
        let question = Event {
            id: "ask".into(),
            kind: EventKind::Question {
                key: Some("chart".into()),
                addressed: false,
                deadline: 9,
            },
            ..e.clone()
        };
        life.observe(question, &clock).unwrap();
        life.decide("ask", &clock, &mut model).unwrap();
        let mut expired = life.clone();
        let update = Event {
            id: "edit".into(),
            kind: EventKind::Statement {
                key: "chart".into(),
                replaces: Some(e.id.clone()),
                source: SourceKind::SelfReport,
            },
            ..e
        };
        life.observe(update, &clock).unwrap();
        life.dispatch("ask", &clock, &mut sender).unwrap();
        assert_eq!(life.trace().last().unwrap().stage, Stage::EvidenceChanged);
        clock.advance_to(9).unwrap();
        expired.dispatch("ask", &clock, &mut sender).unwrap();
        assert_eq!(expired.trace().last().unwrap().stage, Stage::Expired);
        assert_eq!(sender.actions().count(), 0);
    }
}

#[cfg(test)]
mod ledger_tests;
