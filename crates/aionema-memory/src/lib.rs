//! Scoped, versioned statements with their original evidence.

use aionema_life::Scope;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Observation,
    SelfReport,
    ThirdPartyClaim,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    pub scope: Scope,
    pub key: String,
    pub value: String,
    pub event: String,
    pub speaker: String,
    pub source: SourceKind,
    pub valid_from: Option<i64>,
    pub recorded_at: i64,
    pub version: u64,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MemoryError {
    #[error("the referenced version is no longer current")]
    Conflict,
    #[error("a correction requires the original speaker in the same scope")]
    WrongSpeaker,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    versions: Vec<Fact>,
}

impl Memory {
    pub fn current(&self, scope: &Scope, key: &str) -> Option<&Fact> {
        self.versions
            .iter()
            .rev()
            .find(|f| f.scope == *scope && f.key == key)
    }

    /// The caller authenticates the speaker and supplies the host recording time.
    /// The owner assigns the revision after checking the referenced evidence.
    pub fn record(&mut self, mut fact: Fact, replaces: Option<&str>) -> Result<(), MemoryError> {
        let current = self.current(&fact.scope, &fact.key);
        if current.map(|f| f.event.as_str()) != replaces {
            return Err(MemoryError::Conflict);
        }
        if current.is_some_and(|f| f.speaker != fact.speaker) {
            return Err(MemoryError::WrongSpeaker);
        }
        fact.version = current.map_or(1, |f| f.version + 1);
        self.versions.push(fact);
        Ok(())
    }
}
