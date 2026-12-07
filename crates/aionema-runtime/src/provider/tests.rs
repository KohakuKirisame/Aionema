use super::*;
use crate::{EVENT_VERSION, Event, EventKind, SourceKind, Stage, TokenUsage};
use aionema_life::Audience;
use aionema_memory::Fact;
use serde_json::json;

fn profile(provider: &str) -> Profile {
    serde_json::from_value(json!({"provider":provider,"model":"test-model"})).unwrap()
}

#[test]
fn official_endpoints_and_workspace_prefixes_are_preserved() {
    for (provider, expected) in [
        ("openai", "https://api.openai.com/v1/responses"),
        ("deepseek", "https://api.deepseek.com/chat/completions"),
        (
            "gemini",
            "https://generativelanguage.googleapis.com/v1beta/models/test-model:generateContent",
        ),
    ] {
        assert_eq!(profile(provider).endpoint().unwrap().as_str(), expected);
    }
    let mut qwen = profile("qwen");
    assert!(matches!(qwen.endpoint(), Err(ProviderError::Config(_))));
    qwen.base_url = Some("https://example.invalid/compatible-mode/v1/".into());
    assert_eq!(
        qwen.endpoint().unwrap().path(),
        "/compatible-mode/v1/chat/completions"
    );
    let mut g = profile("gemini");
    g.model = "models/test-model".into();
    assert_eq!(
        g.endpoint().unwrap().path(),
        "/v1beta/models/test-model:generateContent"
    );
    g.model = "../other/path".into();
    assert!(g.endpoint().is_err());
    let mut custom = profile("openai_compatible");
    for url in [
        "file:///tmp/test",
        "https://user:pass@example.invalid/v1",
        "https://example.invalid/?key=secret",
        "https://example.invalid/#key",
    ] {
        custom.base_url = Some(url.into());
        assert!(custom.endpoint().is_err());
    }
}

#[test]
fn only_granted_contexts_can_reach_an_http_provider() {
    let group = Scope {
        platform: "synthetic".into(),
        account: "one".into(),
        audience: Audience::Group,
        conversation: "room".into(),
        topic: None,
    };
    let private = Scope {
        audience: Audience::Direct,
        ..group.clone()
    };
    let mut p = profile("openai_compatible");
    p.base_url = Some("http://127.0.0.1:1/v1".into());
    let model = ApiModel::connect("local", p, vec![group.clone()], |_| None).unwrap();
    let mut context = Context {
        question: Event {
            version: EVENT_VERSION,
            id: "ask".into(),
            scope: private.clone(),
            speaker: "mira".into(),
            platform_time: Some(1),
            text: "Who?".into(),
            kind: EventKind::Question {
                key: None,
                addressed: true,
                deadline: 2,
            },
        },
        fact: None,
        dispositions: Vec::new(),
    };
    assert!(matches!(model.infer(&context), Err(ProviderError::Scope)));
    context.question.scope = group;
    context.fact = Some(Fact {
        scope: private,
        key: "private".into(),
        value: "private text".into(),
        event: "ev".into(),
        speaker: "mira".into(),
        source: SourceKind::SelfReport,
        valid_from: Some(1),
        recorded_at: 1,
        version: 1,
    });
    assert!(matches!(model.infer(&context), Err(ProviderError::Scope)));
}

#[test]
fn response_parts_usage_and_legacy_decisions_remain_distinct() {
    let openai = profile("openai");
    let body = json!({"status":"completed","output":[{"type":"message","role":"assistant","content":[
        {"type":"output_text","text":"{\"choice\":"},{"type":"output_text","text":"\"silence\"}"}]}]});
    let (choice, meta) = openai.decode("test", wire::TEMPLATE, &body).unwrap();
    assert_eq!(wire::candidate(&choice).unwrap(), Choice::Silence);
    assert_eq!(meta.usage, TokenUsage::default());
    let mut refusal = body;
    refusal["output"][0]["content"] =
        json!([{"type":"refusal","refusal":"fixture provider refusal"}]);
    assert!(matches!(
        openai.decode("test", wire::TEMPLATE, &refusal),
        Err(ProviderError::Refused)
    ));
    let old = json!({"stage":"decision","detail":{"choice":"decline","input_bytes":16}});
    let parsed: Stage = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), old);
}
