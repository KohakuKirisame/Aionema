//! Speak through the authenticated bridge, including its delivery receipts.
use super::*;

const A: &str = "speaker-private-alpha";
const B: &str = "speaker-private-beta";
const C: &str = "speaker-private-gamma";

fn group(host: &Host, name: &str) -> String {
    host.post(
        "/api/rooms",
        json!({"platform":"bridge","account":"north","conversation":name}),
    )
    .error_for_status()
    .unwrap()
    .json::<Value>()
    .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn turn(host: &Host, room: &str, id: &str, speaker: &str, display: &str, text: &str) -> String {
    let response = host.bridge(
        "/gateway/messages",
        json!({"room":room,"id":id,"speaker":speaker,"display":display,"text":text,"addressed":true}),
    );
    assert_eq!(response["status"], "uncertain", "{text}");
    let reply = response["action"]["text"].as_str().unwrap();
    assert!(!reply.contains("speaker-private-"), "{text} → {reply}");
    let receipt = format!("delivered-{id}");
    let ack = host.bridge(
        "/gateway/receipts",
        json!({"room":room,"id":id,"receipt":receipt}),
    );
    assert_eq!(ack["status"]["delivered"], receipt);
    reply.to_owned()
}

#[test]
fn self_recall_uses_the_authenticated_speaker_even_for_identical_names() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    let room = group(&host, "observatory");
    for (id, speaker, message) in [
        ("a1", A, "我答应周末带蓝色星图"),
        ("a2", A, "我喜欢读书"),
        ("a3", A, "我的口头禅是到点收星"),
        ("b1", B, "我答应周末带红色星图"),
        ("b2", B, "我喜欢画画"),
        ("b3", B, "我的口头禅是一起看月亮"),
    ] {
        turn(&host, &room, id, speaker, "小星", message);
    }
    drop(host);
    let host = Host::start(dir.path());
    for (id, question, first, second) in [
        ("promise", "你记得我答应过什么？", "蓝色星图", "红色星图"),
        ("profile", "我喜欢什么？", "读书", "画画"),
        ("phrase", "我的口头禅是什么？", "到点收星", "一起看月亮"),
    ] {
        for (speaker, wanted, other) in [(A, first, second), (B, second, first)] {
            let reply = turn(
                &host,
                &room,
                &format!("{id}-{speaker}"),
                speaker,
                "小星",
                question,
            );
            assert!(
                reply.contains(wanted) && !reply.contains(other),
                "{question} → {reply}"
            );
        }
    }
    for (id, question) in [
        ("which", "小星答应过什么？"),
        ("which-profile", "小星喜欢什么？"),
        ("which-phrase", "小星的口头禅是什么？"),
    ] {
        let reply = turn(&host, &room, id, C, "小林", question);
        assert!(
            reply.contains("同名") && reply.contains("哪一位"),
            "{question} → {reply}"
        );
        assert!(!reply.contains("星图") && !reply.contains("画画") && !reply.contains("读书"));
    }
    let missing = turn(&host, &room, "no-promise", C, "小林", "我答应过什么？");
    assert!(
        missing.contains("没有你的相关记录") && !missing.contains("星图"),
        "{missing}"
    );
    turn(&host, &room, "c1", C, "小林", "我喜欢骑车");
    let named = turn(&host, &room, "ask-c", A, "小星", "小林喜欢什么？");
    assert!(
        named.contains("小林") && named.contains("骑车") && !named.contains("读书"),
        "{named}"
    );
}

#[test]
fn named_recall_is_room_local_and_never_substitutes_another_person_or_category() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    let room = group(&host, "north");
    let other_room = group(&host, "south");
    turn(
        &host,
        &other_room,
        "elsewhere",
        C,
        "Rae",
        "I promised to bring a compass",
    );
    for (id, speaker, display, text) in [
        ("a1", A, "Mira", "I promised to bring the blue chart"),
        ("a2", A, "Mira", "I like reading"),
        ("a3", A, "Mira", "My catchphrase is clear skies"),
        ("b1", B, "Eli", "I promised to bring the red chart"),
        ("b2", B, "Eli", "I like drawing"),
        ("b3", B, "Eli", "My catchphrase is see you soon"),
        ("c1", C, "Rae", "I like snow"),
    ] {
        turn(&host, &room, id, speaker, display, text);
    }
    for (id, speaker, name, question, expected) in [
        ("own", A, "Mira", "What did I promise?", "blue chart"),
        ("own-like", A, "Mira", "What do I like?", "reading"),
        (
            "own-phrase",
            A,
            "Mira",
            "What is my catchphrase?",
            "clear skies",
        ),
        ("named", C, "Rae", "What did Mira promise?", "blue chart"),
        ("named-like", C, "Rae", "What does Mira like?", "reading"),
        (
            "named-phrase",
            C,
            "Rae",
            "What is Mira's catchphrase?",
            "clear skies",
        ),
    ] {
        let reply = turn(&host, &room, id, speaker, name, question);
        assert!(reply.contains(expected), "{question} → {reply}");
        assert!(
            reply.contains(if speaker == A { "You" } else { "Mira" }),
            "{reply}"
        );
        assert!(
            !reply.contains("red chart") && !reply.contains("drawing") && !reply.contains("soon")
        );
    }
    for (id, speaker, name, question) in [
        ("none", C, "Rae", "What did I promise?"),
        ("none-phrase", C, "Rae", "What is my catchphrase?"),
        ("other", B, "Eli", "What did Rae promise?"),
    ] {
        let reply = turn(&host, &room, id, speaker, name, question);
        assert!(
            reply.contains("don't have a matching record"),
            "{question} → {reply}"
        );
        assert!(!reply.contains("compass") && !reply.contains("chart") && !reply.contains("snow"));
    }
    let unknown = turn(&host, &room, "missing", B, "Eli", "What did Iris promise?");
    assert!(
        unknown.contains("display name") && !unknown.contains("chart"),
        "{unknown}"
    );
    turn(&host, &room, "rename", B, "Mira", "Hello");
    let ambiguous = turn(&host, &room, "which", C, "Rae", "What did Mira promise?");
    assert!(
        ambiguous.contains("share that name") && !ambiguous.contains("chart"),
        "{ambiguous}"
    );
}

#[test]
fn general_questions_can_still_quote_the_room_without_guessing_an_identity() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    let room = group(&host, "club");
    turn(
        &host,
        &room,
        "first",
        A,
        "Mira",
        "I promised to bring the map",
    );
    let who = turn(
        &host,
        &room,
        "ask",
        C,
        "Rae",
        "Who promised to bring the map?",
    );
    assert!(
        who.contains("Mira") && who.contains("bring the map"),
        "{who}"
    );
    let same_name = turn(
        &host,
        &room,
        "second",
        B,
        "Mira",
        "Who promised to bring the map?",
    );
    assert!(
        same_name.contains("bring the map") && !same_name.contains("Mira"),
        "{same_name}"
    );
    let shared = turn(&host, &room, "shared", C, "Rae", "群里谁答应过什么？");
    assert!(
        shared.contains("bring the map") && !shared.contains("Mira"),
        "{shared}"
    );
    let other = group(&host, "other");
    turn(&host, &other, "first", A, A, "我会带望远镜");
    let hidden = turn(&host, &other, "ask", B, "小林", "群里谁答应过什么？");
    assert!(
        hidden.contains("望远镜") && !hidden.contains("bring the map"),
        "{hidden}"
    );
    turn(&host, &other, "term", A, A, "潮灯是指值夜结束的信号");
    let phrase = turn(&host, &other, "define", B, "小林", "潮灯是什么意思？");
    assert!(phrase.contains("值夜结束的信号"), "{phrase}");
}
