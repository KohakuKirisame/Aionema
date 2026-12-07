//! A native envelope for inherited, attributed material from an offline source.
use crate::learning::Kind;
use aionema_life::{Scope, persona::Persona};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Active,
    Protected,
    Frozen,
    Inactive,
    Deleted,
    /// A source message whose receipt must be verified by an operator.
    PendingReview,
}
impl Status {
    pub fn available(self) -> bool {
        matches!(self, Self::Active | Self::Protected)
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub key: String,
    pub category: String,
    pub title: String,
    pub text: String,
    pub projection: Option<Kind>,
    pub status: Status,
    pub source_time_ms: Option<i64>,
    pub actor: Option<String>,
    pub parents: Vec<String>,
    pub metadata: Value,
    pub image: Option<String>,
    pub persona: Option<Persona>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub mapped_actor: Option<String>,
    pub scope: Scope,
    pub item: Material,
}
