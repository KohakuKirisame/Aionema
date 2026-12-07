//! Native identity, birth provenance and the subject's conversation boundaries.

pub mod character;
pub mod motivation;
pub mod persona;
pub mod social;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LifeId(Uuid);

impl std::fmt::Display for LifeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Group,
    Direct,
}

/// An exact authorization boundary. A private conversation stays distinct even
/// when its platform uses the same identifier for a group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scope {
    pub platform: String,
    pub account: String,
    pub audience: Audience,
    pub conversation: String,
    pub topic: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub scope: Scope,
    pub can_send: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BirthProfile {
    pub name: String,
    pub source: String,
    pub grants: Vec<Grant>,
}

/// The first entry in the life ledger. Times are Unix milliseconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Birth {
    pub version: u16,
    pub life_id: LifeId,
    pub at: i64,
    pub profile: BirthProfile,
}

impl Birth {
    pub fn register(profile: BirthProfile, at: i64) -> Result<Self, &'static str> {
        if profile.name.trim().is_empty() || profile.source.trim().is_empty() {
            return Err("birth requires a name and a source");
        }
        for (index, grant) in profile.grants.iter().enumerate() {
            let scope = &grant.scope;
            if [&scope.platform, &scope.account, &scope.conversation]
                .iter()
                .any(|value| value.trim().is_empty())
                || scope.topic.as_ref().is_some_and(|s| s.trim().is_empty())
            {
                return Err("incomplete conversation scope");
            }
            if profile.grants[..index].iter().any(|g| g.scope == *scope) {
                return Err("duplicate conversation grant");
            }
        }
        Ok(Self {
            version: 1,
            life_id: LifeId(Uuid::new_v4()),
            at,
            profile,
        })
    }
}
