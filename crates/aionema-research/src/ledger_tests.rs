//! Native storage contracts exercised through the public host API and two connections.

use super::*;
use aionema_runtime::store::{DeliveryStatus, Ledger, Lifecycle, ReceiptLookup, StoreError};
use aionema_runtime::{EventKind, SourceKind};
use std::path::Path;

fn staged(path: &Path) -> Ledger {
    Ledger::create(
        path,
        star_chart::fixture().profile,
        &ManualClock::at(0),
        Gate::Relevant,
    )
    .unwrap()
}

fn question(id: &str) -> Event {
    Event {
        version: 1,
        id: id.into(),
        scope: star_chart::group(),
        speaker: "mira".into(),
        platform_time: Some(1),
        text: "Will you bring it?".into(),
        kind: EventKind::Question {
            key: Some("chart".into()),
            addressed: true,
            deadline: 100,
        },
    }
}

fn queue(store: &mut Ledger, id: &str, clock: &ManualClock) {
    store.observe(question(id), clock).unwrap();
    let outputs = BTreeMap::from([(id.into(), Choice::Reply("Yes.".into()))]);
    store.decide(id, clock, &mut FixedModel(&outputs)).unwrap();
}

#[test]
fn restart_preserves_identity_both_time_axes_and_checkpoints() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("subject");
    let mut store = staged(&path);
    assert!(matches!(
        Ledger::create(
            &path,
            star_chart::fixture().profile,
            &ManualClock::at(0),
            Gate::Relevant
        ),
        Err(StoreError::Occupied)
    ));
    let scenario = star_chart::fixture();
    let Step::Deliver(promise) = &scenario.steps[0].1 else {
        unreachable!()
    };
    assert!(matches!(
        store.observe(promise.clone(), &ManualClock::at(1)),
        Err(StoreError::Inactive)
    ));
    store
        .transition(Lifecycle::Active, &ManualClock::at(1))
        .unwrap();
    store.observe(promise.clone(), &ManualClock::at(2)).unwrap();
    let old = store.checkpoint().unwrap();
    for (recorded, index) in [(7, 1), (8, 2)] {
        let Step::Deliver(e) = &scenario.steps[index].1 else {
            unreachable!()
        };
        store
            .observe(e.clone(), &ManualClock::at(recorded))
            .unwrap();
    }
    let before = store.snapshot().unwrap();
    drop(store);
    let mut reopened = Ledger::open(&path).unwrap();
    assert_eq!(reopened.snapshot().unwrap(), before);
    assert_eq!(reopened.load_checkpoint(old.revision()).unwrap(), Some(old));
    let clock = ManualClock::at(12);
    assert!(!reopened.observe(promise.clone(), &clock).unwrap());
    assert_eq!(reopened.snapshot().unwrap(), before);
    let memory = before.memory();
    for (valid, known, event) in [(1, 8, "promise"), (2, 6, "promise"), (2, 7, "correction")] {
        assert_eq!(
            memory
                .as_of(&star_chart::group(), "chart", valid, known)
                .unwrap()
                .event,
            event
        );
    }
    assert_eq!(memory.catalog(&star_chart::group()).count(), 2);
    assert_eq!(
        memory
            .as_of(&star_chart::private(), "chart", 8, 8)
            .unwrap()
            .event,
        "private-promise"
    );
    let invalid = Event {
        id: "bad-edit".into(),
        kind: EventKind::Statement {
            key: "chart".into(),
            replaces: Some("promise".into()),
            source: SourceKind::SelfReport,
        },
        ..promise.clone()
    };
    assert!(reopened.observe(invalid, &clock).is_err());
    assert_eq!(reopened.snapshot().unwrap(), before);
    assert_eq!(reopened.journal().unwrap().len() as i64, before.revision());
}

#[test]
fn fresh_leases_expiry_and_stop_fence_two_instances() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("subject");
    let mut first = staged(&path);
    let mut second = Ledger::open(path).unwrap();
    let mut clock = ManualClock::at(1);
    first.transition(Lifecycle::Active, &clock).unwrap();
    let lease = first.acquire(6, &clock).unwrap();
    assert!(matches!(second.acquire(10, &clock), Err(StoreError::Lease)));
    queue(&mut first, "first", &clock);
    let mut sender = MockSender::default();
    clock.advance_to(6).unwrap();
    assert!(matches!(
        first.dispatch("first", &lease, &clock, &mut sender),
        Err(StoreError::Lease)
    ));
    assert!(matches!(
        first.dispatch("first", &lease, &ManualClock::at(5), &mut sender),
        Err(StoreError::Core(Error::Clock))
    ));
    let next = second.acquire(20, &clock).unwrap();
    assert!(next.generation() > lease.generation());
    assert!(matches!(
        first.dispatch("first", &lease, &clock, &mut sender),
        Err(StoreError::Lease)
    ));
    assert_eq!(sender.actions().count(), 0);
    second
        .dispatch("first", &next, &clock, &mut sender)
        .unwrap();
    second
        .dispatch("first", &next, &clock, &mut sender)
        .unwrap();
    queue(&mut first, "second", &clock);
    first.transition(Lifecycle::Suspended, &clock).unwrap();
    assert!(matches!(
        second.dispatch("second", &next, &clock, &mut sender),
        Err(StoreError::Inactive)
    ));
    first.transition(Lifecycle::Active, &clock).unwrap();
    assert!(matches!(
        second.dispatch("second", &next, &clock, &mut sender),
        Err(StoreError::Lease)
    ));
    let renewed = first.acquire(30, &clock).unwrap();
    assert_eq!(
        first
            .dispatch("second", &renewed, &clock, &mut sender)
            .unwrap(),
        None
    );
    assert_eq!(sender.actions().count(), 1);
}

#[test]
fn a_slow_model_cannot_commit_across_a_changed_revision() {
    struct Interleaved<'a>(&'a mut Ledger, &'a ManualClock);
    impl Model for Interleaved<'_> {
        fn decide(&mut self, _: &Context) -> Result<Choice, String> {
            self.0.observe(question("other"), self.1).unwrap();
            Ok(Choice::Reply("Old result".into()))
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("subject");
    let mut host = staged(&path);
    let mut other = Ledger::open(path).unwrap();
    let clock = ManualClock::at(1);
    host.transition(Lifecycle::Active, &clock).unwrap();
    host.observe(question("ask"), &clock).unwrap();
    let result = host.decide("ask", &clock, &mut Interleaved(&mut other, &clock));
    assert!(matches!(result, Err(StoreError::Stale)));
    assert!(
        !host
            .snapshot()
            .unwrap()
            .trace()
            .iter()
            .any(|t| matches!(t.stage, Stage::Decision { .. }))
    );
}

#[test]
fn a_crash_in_the_sender_leaves_a_durable_claim_for_reconciliation() {
    struct Adapter {
        keys: Vec<String>,
    }
    impl Sender for Adapter {
        fn send(&mut self, action: &Action) -> Receipt {
            self.keys.push(action.idempotency_key());
            panic!("simulated crash after external handoff");
        }
    }
    impl ReceiptLookup for Adapter {
        fn lookup(&mut self, key: &str) -> Receipt {
            assert_eq!(self.keys, [key]);
            Receipt::Delivered("external/1".into())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("subject");
    let mut store = staged(&path);
    let clock = ManualClock::at(2);
    store.transition(Lifecycle::Active, &clock).unwrap();
    let lease = store.acquire(10, &clock).unwrap();
    queue(&mut store, "ask", &clock);
    let mut adapter = Adapter { keys: Vec::new() };
    let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        store.dispatch("ask", &lease, &clock, &mut adapter).unwrap();
    }));
    assert!(crashed.is_err());
    drop(store);
    let mut reopened = Ledger::open(path).unwrap();
    assert_eq!(
        reopened
            .dispatch("ask", &lease, &clock, &mut adapter)
            .unwrap(),
        Some(DeliveryStatus::Uncertain)
    );
    let confirmed = Some(DeliveryStatus::Delivered("external/1".into()));
    assert_eq!(
        reopened.reconcile("ask", &clock, &mut adapter).unwrap(),
        confirmed
    );
    assert_eq!(
        reopened
            .dispatch("ask", &lease, &clock, &mut adapter)
            .unwrap(),
        confirmed
    );
    assert_eq!(adapter.keys.len(), 1);
}

#[test]
fn the_persisted_outbox_obeys_expiry_at_final_handoff() {
    struct BoundaryClock(std::cell::Cell<i64>);
    impl Clock for BoundaryClock {
        fn now(&self) -> i64 {
            self.0.replace(10)
        }
    }
    struct Counter(usize);
    impl Sender for Counter {
        fn send(&mut self, _: &Action) -> Receipt {
            self.0 += 1;
            Receipt::Delivered("ok".into())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("subject");
    let mut store = staged(&path);
    let clock = ManualClock::at(1);
    store.transition(Lifecycle::Active, &clock).unwrap();
    let lease = store.acquire(10, &clock).unwrap();
    queue(&mut store, "late", &clock);
    queue(&mut store, "ready", &clock);
    drop(store);
    let mut resumed = Ledger::open(path).unwrap();
    let mut calls = Counter(0);
    for _ in 0..2 {
        assert_eq!(
            resumed
                .dispatch("ready", &lease, &clock, &mut calls)
                .unwrap(),
            Some(DeliveryStatus::Delivered("ok".into()))
        );
    }
    assert_eq!(calls.0, 1);
    let boundary = BoundaryClock(std::cell::Cell::new(9));
    assert_eq!(
        resumed
            .dispatch("late", &lease, &boundary, &mut calls)
            .unwrap(),
        Some(DeliveryStatus::Suppressed)
    );
    assert_eq!(calls.0, 1);
}

#[test]
fn an_unknown_effective_date_remains_unknown_after_correction() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = staged(&dir.path().join("subject"));
    let clock = ManualClock::at(7);
    store.transition(Lifecycle::Active, &clock).unwrap();
    let s = star_chart::fixture();
    let Step::Deliver(old) = &s.steps[0].1 else {
        unreachable!()
    };
    let Step::Deliver(mut correction) = s.steps[1].1.clone() else {
        unreachable!()
    };
    correction.platform_time = None;
    store.observe(old.clone(), &clock).unwrap();
    store.observe(correction, &clock).unwrap();
    let snapshot = store.snapshot().unwrap();
    assert!(
        snapshot
            .memory()
            .as_of(&star_chart::group(), "chart", 7, 7)
            .is_none()
    );
    assert_eq!(
        snapshot
            .memory()
            .current(&star_chart::group(), "chart")
            .unwrap()
            .valid_from,
        None
    );
}
