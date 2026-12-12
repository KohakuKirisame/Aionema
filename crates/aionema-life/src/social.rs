//! Directional relationships and predictions grounded in observed interactions.
use crate::{LifeId, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Actor {
    Life {
        id: LifeId,
    },
    Member {
        platform: String,
        account: String,
        id: String,
    },
}
impl Actor {
    pub fn member(scope: &Scope, id: &str) -> Self {
        Self::Member {
            platform: scope.platform.clone(),
            account: scope.account.clone(),
            id: id.into(),
        }
    }
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub trust: i16,
    pub affinity: i16,
    pub familiarity: i16,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Encounter {
    pub scope: Scope,
    pub from: Actor,
    pub to: Actor,
    pub evidence: Vec<String>,
    pub change: Change,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Relationship {
    pub from: Actor,
    pub to: Actor,
    pub scores: Change,
    pub evidence: Vec<String>,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Relationships(Vec<Encounter>);

impl Relationships {
    pub fn record(&mut self, edge: Encounter) {
        if edge.from != edge.to && !edge.evidence.is_empty() && !self.0.contains(&edge) {
            self.0.push(edge);
        }
    }
    pub fn scoped(&self, scope: &Scope) -> Vec<Relationship> {
        let mut rows: Vec<Relationship> = Vec::new();
        for edge in self.0.iter().filter(|e| e.scope == *scope) {
            let i = rows
                .iter()
                .position(|v| v.from == edge.from && v.to == edge.to)
                .unwrap_or_else(|| {
                    rows.push(Relationship {
                        from: edge.from.clone(),
                        to: edge.to.clone(),
                        scores: Change::default(),
                        evidence: Vec::new(),
                    });
                    rows.len() - 1
                });
            let row = &mut rows[i];
            row.scores.trust = row
                .scores
                .trust
                .saturating_add(edge.change.trust)
                .clamp(-100, 100);
            row.scores.affinity = row
                .scores
                .affinity
                .saturating_add(edge.change.affinity)
                .clamp(-100, 100);
            row.scores.familiarity = row
                .scores
                .familiarity
                .saturating_add(edge.change.familiarity)
                .clamp(0, 100);
            for id in &edge.evidence {
                if !row.evidence.contains(id) {
                    row.evidence.push(id.clone());
                }
            }
        }
        rows
    }
    pub fn erase(&mut self, ids: &BTreeSet<String>) {
        self.0
            .retain(|e| !e.evidence.iter().any(|id| ids.contains(id)));
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    Text,
    Image,
    Delivery,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub evidence: String,
    pub at: i64,
    pub supported: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    pub id: String,
    pub scope: Scope,
    pub actor: Actor,
    pub basis: String,
    pub expected: Signal,
    pub made_at: i64,
    pub expires_at: i64,
    pub outcome: Option<Outcome>,
}
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Predictions(Vec<Prediction>);
impl Predictions {
    pub fn scoped<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a Prediction> {
        self.0.iter().filter(move |v| v.scope == *scope)
    }
    pub fn propose(&mut self, p: Prediction) {
        if p.expires_at > p.made_at && p.outcome.is_none() && !self.0.iter().any(|v| v.id == p.id) {
            self.0.push(p);
        }
    }
    pub fn observe(&mut self, scope: &Scope, actor: &Actor, id: &str, observed: Signal, at: i64) {
        for p in &mut self.0 {
            if p.scope == *scope
                && p.actor == *actor
                && p.expected != Signal::Delivery
                && p.basis != id
                && p.outcome.is_none()
                && p.made_at <= at
                && at < p.expires_at
            {
                p.outcome = Some(Outcome {
                    evidence: id.into(),
                    at,
                    supported: p.expected == observed,
                });
            }
        }
    }
    /// Drop predictions about a retired response while retaining forecasts
    /// grounded in the author's independent observation.
    pub fn retire_deliveries(&mut self, requests: &BTreeSet<String>) {
        self.0
            .retain(|p| p.expected != Signal::Delivery || !requests.contains(&p.basis));
    }
    pub fn receipt(&mut self, request: &str, at: i64, delivered: bool) {
        if let Some(p) = self.0.iter_mut().find(|p| {
            p.basis == request
                && p.expected == Signal::Delivery
                && p.outcome.is_none()
                && at < p.expires_at
        }) {
            p.outcome = Some(Outcome {
                evidence: request.into(),
                at,
                supported: delivered,
            });
        }
    }
    pub fn erase(&mut self, ids: &BTreeSet<String>) {
        self.0.retain(|p| {
            !ids.contains(&p.basis)
                && !p
                    .outcome
                    .as_ref()
                    .is_some_and(|v| ids.contains(&v.evidence))
        });
    }
}
