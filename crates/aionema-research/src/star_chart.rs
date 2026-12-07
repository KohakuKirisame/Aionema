//! A publishable, entirely synthetic group conversation and a private agreement.

use super::{Scenario, Step};
use aionema_life::{Audience, BirthProfile, Grant, Scope};
use aionema_runtime::{Choice, EVENT_VERSION, Event, EventKind, SourceKind};
use std::collections::BTreeMap;

const MONTH: i64 = 30 * 24 * 60 * 60 * 1000;

pub fn group() -> Scope {
    Scope {
        platform: "synthetic".into(),
        account: "observatory".into(),
        audience: Audience::Group,
        conversation: "sky-club".into(),
        topic: None,
    }
}

pub fn private() -> Scope {
    Scope {
        audience: Audience::Direct,
        conversation: "mira".into(),
        ..group()
    }
}

pub fn fixture() -> Scenario {
    let profile = BirthProfile {
        name: "Aster".into(),
        source: "native/star-chart/v1".into(),
        grants: vec![
            Grant {
                scope: group(),
                can_send: true,
            },
            Grant {
                scope: private(),
                can_send: true,
            },
        ],
    };
    let event = |id: &str, at: i64, scope: Scope, speaker: &str, text: &str, kind| Event {
        version: EVENT_VERSION,
        id: id.into(),
        scope,
        speaker: speaker.into(),
        platform_time: Some(at),
        text: text.into(),
        kind,
    };
    let statement = |previous: Option<&str>| EventKind::Statement {
        key: "chart".into(),
        replaces: previous.map(str::to_owned),
        source: SourceKind::SelfReport,
    };
    let question = |key: Option<&str>, addressed: bool| EventKind::Question {
        key: key.map(str::to_owned),
        addressed,
        deadline: MONTH + 100,
    };
    let mut steps = Vec::new();
    let mut deliver = |e: Event| steps.push((e.platform_time.unwrap(), Step::Deliver(e)));
    deliver(event(
        "promise",
        1,
        group(),
        "aster",
        "I will bring the red chart.",
        statement(None),
    ));
    deliver(event(
        "correction",
        2,
        group(),
        "aster",
        "I will bring the blue chart.",
        statement(Some("promise")),
    ));
    deliver(event(
        "private-promise",
        3,
        private(),
        "aster",
        "I will leave your chart in the drawer.",
        statement(None),
    ));
    deliver(event(
        "chart-question",
        MONTH,
        group(),
        "lio",
        "Who has the chart?",
        question(Some("chart"), false),
    ));
    steps.push((MONTH + 1, Step::Decide("chart-question".into())));
    steps.push((MONTH + 2, Step::Dispatch("chart-question".into())));
    steps.push((
        MONTH + 3,
        Step::Deliver(event(
            "sing",
            MONTH + 3,
            group(),
            "lio",
            "Aster, will you sing?",
            question(None, true),
        )),
    ));
    steps.push((MONTH + 4, Step::Decide("sing".into())));
    steps.push((
        MONTH + 5,
        Step::Deliver(event(
            "timing",
            MONTH + 5,
            group(),
            "lio",
            "Aster, when do we start?",
            question(None, true),
        )),
    ));
    steps.push((MONTH + 6, Step::Decide("timing".into())));
    steps.push((
        MONTH + 7,
        Step::Deliver(event(
            "already-answered",
            MONTH + 7,
            group(),
            "mira",
            "At dusk.",
            EventKind::Answer {
                question: "timing".into(),
            },
        )),
    ));
    steps.push((MONTH + 8, Step::Dispatch("timing".into())));
    steps.push((
        MONTH + 9,
        Step::Withhold(event(
            "lost",
            MONTH + 9,
            group(),
            "lio",
            "Aster, are you there?",
            question(None, true),
        )),
    ));
    steps.push((
        MONTH + 10,
        Step::Deliver(event(
            "quiet",
            MONTH + 10,
            group(),
            "mira",
            "Aster, anything else?",
            question(None, true),
        )),
    ));
    steps.push((MONTH + 11, Step::Decide("quiet".into())));
    let outputs = BTreeMap::from([
        (
            "chart-question".into(),
            Choice::Reply("I have the blue chart.".into()),
        ),
        ("sing".into(), Choice::Decline),
        ("timing".into(), Choice::Reply("At dusk.".into())),
        ("quiet".into(), Choice::Silence),
    ]);
    Scenario {
        version: 1,
        birth_time: 0,
        profile,
        steps,
        outputs,
    }
}
