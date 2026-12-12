//! Exercise ordinary evidence assembly before any chat model is called.
use super::*;
use aionema_life::{Audience, Grant};
use aionema_memory::reflection::{IndexEntry, SourceVersion};

struct Time(i64);
impl Clock for Time {
    fn now(&self) -> i64 {
        self.0
    }
}
fn scope() -> Scope {
    Scope {
        platform: "bridge".into(),
        account: "test".into(),
        audience: Audience::Group,
        conversation: "observatory".into(),
        topic: None,
    }
}
fn subject() -> Subject {
    Subject::born(
        BirthProfile {
            name: "Aster".into(),
            source: "synthetic".into(),
            grants: vec![Grant {
                scope: scope(),
                can_send: true,
            }],
        },
        &Time(0),
        Gate::Relevant,
    )
    .unwrap()
}
fn say(s: &mut Subject, id: &str, speaker: &str, name: &str, text: &str, reply: Option<&str>) {
    let now = s.trace.len() as i64 + 1;
    s.observe(
        Event {
            version: EVENT_VERSION,
            id: id.into(),
            speaker: speaker.into(),
            scope: scope(),
            platform_time: None,
            text: text.into(),
            kind: EventKind::Message {
                display: name.into(),
                addressed: true,
                media: None,
                deadline: i64::MAX,
                reply_to: reply.map(|event| ReplyRef {
                    event: Some(event.into()),
                    to_subject: false,
                    platform_message: event.into(),
                }),
            },
        },
        &Time(now),
    )
    .unwrap();
}

#[test]
fn the_speaker_filter_precedes_the_history_and_catalog_budgets() {
    let mut s = subject();
    say(
        &mut s,
        "first",
        "a",
        "Sam",
        "I promised to bring the blue chart",
        None,
    );
    for n in 0..15 {
        say(
            &mut s,
            &format!("new-{n}"),
            "b",
            "Sam",
            &format!("I promised to bring map {n}"),
            None,
        );
    }
    say(
        &mut s,
        "self",
        "a",
        "Sam",
        "What did I promise?",
        Some("new-12"),
    );
    let view = s.context("self", 100).chat.unwrap();
    assert_eq!(view.recall_target, Some(RecallTarget::SelfSpeaker));
    assert_eq!(view.history.len(), 12);
    assert!(view.history.iter().all(|l| l.speaker == "b"));
    assert_eq!(view.learned.len(), 1);
    assert_eq!(view.learned[0].evidence, ["first"]);
    assert_eq!(view.referenced.unwrap().speaker, "b");

    say(&mut s, "unclear", "c", "Rae", "What did Sam promise?", None);
    let ambiguous = s.context("unclear", 100);
    assert!(ambiguous.knowledge.is_empty() && ambiguous.consolidated.is_empty());
    let chat = ambiguous.chat.unwrap();
    assert_eq!(chat.recall_target, Some(RecallTarget::Ambiguous));
    assert!(chat.learned.is_empty());
    say(
        &mut s,
        "quoted",
        "c",
        "Rae",
        "What did Sam promise?",
        Some("first"),
    );
    let quoted = s.context("quoted", 100).chat.unwrap();
    assert!(matches!(quoted.recall_target,Some(RecallTarget::Named{speaker,..}) if speaker=="a"));
    assert_eq!(quoted.learned[0].evidence, ["first"]);

    say(
        &mut s,
        "invalid-quote",
        "c",
        "Rae",
        "What did Sam promise?",
        Some("missing"),
    );
    let missing = s.context("invalid-quote", 100).chat.unwrap();
    assert_eq!(missing.recall_target, Some(RecallTarget::Ambiguous));
    assert!(missing.learned.is_empty());
}

#[test]
fn reflected_profiles_cannot_override_a_name_collision_or_other_speaker() {
    let mut s = subject();
    for (id, speaker, text) in [
        ("profile-a", "a", "我喜欢读书"),
        ("profile-b", "b", "我喜欢画画"),
    ] {
        say(&mut s, id, speaker, "小星", text, None);
    }
    let people = s.learned(&scope());
    let row = IndexEntry {
        job: "synthetic".into(),
        scope: scope(),
        items: people.iter().map(|p| p.id.clone()).collect(),
        sources: people
            .iter()
            .map(|p| SourceVersion {
                item: p.id.clone(),
                version: p.version,
                evidence: p.evidence.clone(),
            })
            .collect(),
    };
    s.extracts.push(row);
    let q = "小星喜欢什么？";
    assert_eq!(s.recall_extracts(&scope(), q).len(), 2);
    say(&mut s, "vague", "c", "小林", q, None);
    let vague = s.context("vague", 100);
    assert!(vague.consolidated.is_empty());
    assert!(vague.chat.unwrap().learned.is_empty());
    say(&mut s, "reply", "c", "小林", q, Some("profile-b"));
    let reply = s.context("reply", 100);
    assert_eq!(reply.consolidated.len(), 1);
    assert_eq!(reply.consolidated[0].speaker, "b");
    assert_eq!(reply.chat.unwrap().learned, reply.consolidated);

    say(&mut s, "self", "a", "小星", "我喜欢什么", None);
    let own = s.context("self", 100);
    assert_eq!(own.chat.unwrap().learned[0].detail, "我喜欢读书");
    assert_eq!(s.learned(&scope()).len(), 2);
}
