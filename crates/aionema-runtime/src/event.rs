//! Version one of the native observation and action contracts.

use aionema_life::{LifeId, Scope};
use aionema_memory::{Fact, SourceKind};
use serde::{Deserialize, Serialize};

pub const EVENT_VERSION: u16 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub version: u16,
    /// Stable within the source stream for this subject, including redeliveries.
    pub id: String,
    pub scope: Scope,
    pub speaker: String,
    pub platform_time: Option<i64>,
    pub text: String,
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum EventKind {
    Statement {
        key: String,
        replaces: Option<String>,
        source: SourceKind,
    },
    Question {
        key: Option<String>,
        addressed: bool,
        deadline: i64,
    },
    Answer {
        question: String,
    },
}

pub trait Clock {
    fn now(&self) -> i64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    MentionsOnly,
    Relevant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    pub question: Event,
    pub fact: Option<Fact>,
}

impl Context {
    pub fn evidence(&self) -> Vec<String> {
        let mut ids = vec![self.question.id.clone()];
        ids.extend(self.fact.iter().map(|f| f.event.clone()));
        ids
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Reply(String),
    Decline,
    Silence,
    Wait,
    Rest,
}

pub trait Model {
    fn decide(&mut self, input: &Context) -> Result<Choice, String>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub life_id: LifeId,
    pub question: String,
    pub scope: Scope,
    pub text: String,
}

impl Action {
    pub fn idempotency_key(&self) -> String {
        format!("{}/{}", self.life_id, self.question)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Receipt {
    Delivered(String),
    Unknown,
}

pub trait Sender {
    fn send(&mut self, action: &Action) -> Receipt;
}

/// In-memory replay accepts only adapters designated for simulation.
pub trait SimulatedSender: Sender {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "stage", content = "detail")]
pub enum Stage {
    Cancelled,
    Dispatching,
    Observed,
    Nominated,
    Gated,
    Expired,
    Answered,
    EvidenceChanged,
    SendDenied,
    Decision { choice: Choice, input_bytes: usize },
    Receipt(Receipt),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trace {
    pub at: i64,
    pub event: String,
    #[serde(flatten)]
    pub stage: Stage,
    /// Identifiers of the exact authorized observations used at this stage.
    pub evidence: Vec<String>,
}
