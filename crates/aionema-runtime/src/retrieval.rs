//! An optional, local controller for reading long-term evidence. It proposes
//! retrieval only. The subject retains its values, action choices and scope checks.
use crate::{Event, EventKind, Subject};
use serde::{Deserialize, Serialize};

pub const FEATURES: [&str; 5] = [
    "bias",
    "addressed",
    "has_topic",
    "recall_language",
    "social_language",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Cues(pub [i16; 5]);
impl Cues {
    pub fn from_turn(text: &str, addressed: bool, has_topic: bool) -> Self {
        let q = text.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| q.contains(w));
        let recall = has(&[
            "remember",
            "recall",
            "which",
            "where",
            "who",
            "when",
            "what did",
            "what does",
            "remind",
            "记得",
            "记住",
            "哪里",
            "哪个",
            "什么意思",
            "谁",
        ]);
        let social = has(&[
            "hello",
            "thanks",
            "good morning",
            "good night",
            "welcome",
            "nice work",
            "你好",
            "谢谢",
            "早安",
            "晚安",
        ]);
        Self([
            1,
            i16::from(addressed),
            i16::from(has_topic),
            i16::from(recall),
            i16::from(social),
        ])
    }
    pub fn for_event(e: &Event) -> Self {
        let (addressed, topic) = match &e.kind {
            EventKind::Question { addressed, key, .. } => (*addressed, key.is_some()),
            EventKind::Message { addressed, .. } => (*addressed, e.scope.topic.is_some()),
            _ => (false, e.scope.topic.is_some()),
        };
        Self::from_turn(&e.text, addressed, topic)
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "policy", rename_all = "snake_case")]
pub enum Controller {
    Always,
    Table {
        decisions: u16,
        module_sha256: String,
    },
    Linear {
        weights: [i16; 5],
        training_sha256: String,
    },
}
impl Controller {
    pub fn retrieve(&self, cues: Cues) -> bool {
        match self {
            Self::Always => true,
            Self::Table { decisions, .. } => {
                let mask = cues.0[1..]
                    .iter()
                    .enumerate()
                    .fold(0u32, |bits, (i, x)| bits | (u32::from(*x != 0) << i));
                decisions & (1u16 << mask) != 0
            }
            Self::Linear { weights, .. } => {
                weights
                    .iter()
                    .zip(cues.0)
                    .map(|(&w, v)| i64::from(w) * i64::from(v))
                    .sum::<i64>()
                    >= 0
            }
        }
    }
}
impl Subject {
    pub(crate) fn retrieve_for(&self, question: &Event) -> bool {
        self.retrieval
            .as_ref()
            .is_none_or(|p| p.retrieve(Cues::for_event(question)))
    }
}
