//! Supervised retrieval decisions on synthetic training rooms independent of evaluation.
use aionema_runtime::retrieval::{Controller, Cues, FEATURES};
use aionema_runtime::{
    Choice, Context, EventKind, LearnedKind, Model, ModelCall, SourceKind, TokenQuote, TokenUsage,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Serialize)]
struct Example<'a> {
    room: &'a str,
    speaker: &'a str,
    text: &'a str,
    addressed: bool,
    has_topic: bool,
    retrieve: bool,
}
impl Example<'_> {
    fn cues(&self) -> Cues {
        Cues::from_turn(self.text, self.addressed, self.has_topic)
    }
}
#[derive(Serialize)]
pub struct Training {
    pub feature_names: [&'static str; 5],
    pub samples: usize,
    pub rooms: [&'static str; 3],
    pub correctly_classified: usize,
    pub policy: Controller,
}
/// Logistic regression with an L2 penalty. No user messages or evaluation outcomes enter training.
pub fn fit() -> Training {
    let labels = [
        (
            "orchard",
            "Fern",
            "Who promised to prune the vines?",
            false,
            true,
            true,
        ),
        (
            "orchard",
            "Reed",
            "Hello from the orchard",
            true,
            true,
            false,
        ),
        (
            "orchard",
            "Reed",
            "Remind me about the hedges",
            true,
            false,
            true,
        ),
        (
            "orchard",
            "Fern",
            "Thanks for sorting the seeds",
            true,
            true,
            false,
        ),
        ("orchard", "Fern", "I have the spade", false, false, false),
        (
            "orchard",
            "Reed",
            "Where is the watering can?",
            false,
            false,
            true,
        ),
        (
            "pottery",
            "Ash",
            "Which glaze was chosen?",
            true,
            true,
            true,
        ),
        (
            "pottery",
            "Finch",
            "Good morning in the kiln room",
            false,
            true,
            false,
        ),
        (
            "pottery",
            "Finch",
            "Remember what we called this bowl?",
            false,
            false,
            true,
        ),
        ("pottery", "Ash", "Nice work everyone!", true, false, false),
        ("pottery", "Ash", "What does slip mean?", true, false, true),
        ("pottery", "Finch", "Welcome back", false, false, false),
        ("choir", "Pip", "记得上周说好的曲目吗", false, true, true),
        ("choir", "Elm", "早安，排练室开门了", true, true, false),
        (
            "choir",
            "Elm",
            "What did we agree about the rehearsal?",
            false,
            true,
            true,
        ),
        ("choir", "Pip", "Hello again", false, false, false),
        ("choir", "Pip", "Who brought the scores?", true, false, true),
        ("choir", "Elm", "谢谢大家", false, true, false),
    ];
    let rows: Vec<_> = labels
        .into_iter()
        .map(
            |(room, speaker, text, addressed, has_topic, retrieve)| Example {
                room,
                speaker,
                text,
                addressed,
                has_topic,
                retrieve,
            },
        )
        .collect();
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&rows).expect("fixed training rows"))
    );
    let mut weights = [0.0f64; 5];
    for _ in 0..250 {
        let mut gradient = [0.0; 5];
        for row in &rows {
            let x = row.cues().0.map(f64::from);
            let logit = weights.iter().zip(x).map(|(w, v)| w * v).sum::<f64>();
            let difference = 1.0 / (1.0 + (-logit).exp()) - f64::from(u8::from(row.retrieve));
            for (g, x) in gradient.iter_mut().zip(x) {
                *g += difference * x;
            }
        }
        for (i, w) in weights.iter_mut().enumerate() {
            let penalty = if i == 0 { 0.0 } else { 0.015 * *w };
            *w -= 0.5 * (gradient[i] / rows.len() as f64 + penalty);
        }
    }
    let policy = Controller::Linear {
        weights: weights.map(|n| (n * 100.0).round() as i16),
        training_sha256: fingerprint,
    };
    let correct = rows
        .iter()
        .filter(|r| policy.retrieve(r.cues()) == r.retrieve)
        .count();
    Training {
        feature_names: FEATURES,
        samples: rows.len(),
        rooms: ["orchard", "pottery", "choir"],
        correctly_classified: correct,
        policy,
    }
}

#[derive(Default)]
pub(super) struct Witness {
    pub private_seen: usize,
    pub calls: usize,
    pub tokens: u64,
}
impl Witness {
    fn choice(input: &Context) -> Choice {
        let question = input.question.text.to_lowercase();
        if question == "is the next observer on shift?" {
            return Choice::Reply("Is the next observer on shift?".into());
        }
        let asks = question.contains(['?', '？']) || question.starts_with("remind");
        if !asks {
            return Choice::Silence;
        }
        if let Some(fact) = &input.fact {
            return Choice::Reply(if fact.source == SourceKind::ThirdPartyClaim {
                format!("One unverified account says {}", fact.value)
            } else {
                fact.value.clone()
            });
        }
        if let Some(item) =
            input.chat.iter().flat_map(|c| &c.learned).find(|v| {
                v.kind == LearnedKind::Jargon && question.contains(&v.label.to_lowercase())
            })
        {
            return Choice::Reply(format!("I heard the term means {}.", item.detail));
        }
        if let Some(selected) = input.knowledge.first() {
            return Choice::Reply(format!(
                "A report about {} says {}.",
                selected.view.proposition.topic, selected.view.proposition.content
            ));
        }
        if matches!(input.question.kind, EventKind::Question { .. }) && question.contains("perform")
        {
            return Choice::Decline;
        }
        Choice::Silence
    }
}
impl Model for Witness {
    fn token_quote(&self, ctx: &Context) -> Result<TokenQuote, String> {
        Ok(TokenQuote {
            input: serde_json::to_vec(ctx).map_err(|e| e.to_string())?.len() as u64,
            max_output: 256,
        })
    }
    fn decide(&mut self, ctx: &Context) -> Result<Choice, String> {
        Ok(Self::choice(ctx))
    }
    fn decide_with_metadata(
        &mut self,
        ctx: &Context,
    ) -> Result<(Choice, Option<ModelCall>), String> {
        let wire = serde_json::to_string(ctx).map_err(|e| e.to_string())?;
        self.private_seen += usize::from(wire.contains("private-fixture-copper-"));
        self.calls += 1;
        let choice = Self::choice(ctx);
        let input = wire.len() as u64;
        let output = serde_json::to_vec(&choice)
            .map_err(|e| e.to_string())?
            .len() as u64;
        if output > 256 {
            return Err("reference model output exceeded its reservation".into());
        }
        self.tokens += input + output;
        Ok((
            choice,
            Some(ModelCall {
                profile: "offline".into(),
                provider: "local".into(),
                requested_model: "scoped-reader-v1".into(),
                returned_model: Some("scoped-reader-v1".into()),
                template: "society-v1".into(),
                max_output_tokens: 256,
                temperature: None,
                reasoning_effort: None,
                usage: TokenUsage {
                    input: Some(input),
                    output: Some(output),
                    total: Some(input + output),
                    cached_input: None,
                },
            }),
        ))
    }
}
