//! Evidence-backed affect, attitudes and values. Scores use signed integer points.

use crate::Scope;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Affect,
    Attitude,
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraitKey {
    pub dimension: Dimension,
    pub target: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraitView {
    pub key: TraitKey,
    pub scope: Scope,
    pub score: i16,
    pub revision: u64,
    pub evidence: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Appraisal {
    pub scope: Scope,
    pub key: TraitKey,
    pub evidence: String,
    pub expected_revision: u64,
    pub delta: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RatedTrait {
    scope: Scope,
    key: TraitKey,
    revision: u64,
    contributions: Vec<(String, i16)>,
}

impl RatedTrait {
    fn view(&self) -> TraitView {
        let score = self
            .contributions
            .iter()
            .fold(0_i16, |score, (_, step)| (score + step).clamp(-100, 100));
        TraitView {
            scope: self.scope.clone(),
            key: self.key.clone(),
            score,
            revision: self.revision,
            evidence: self
                .contributions
                .iter()
                .map(|(id, _)| id.clone())
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    traits: Vec<RatedTrait>,
}

impl Character {
    /// Validate stored contributions before computing a score or applying another appraisal.
    pub fn valid_history(&self, authorized: impl Fn(&Scope, &str) -> bool) -> bool {
        self.traits.iter().all(|t| {
            let mut used = std::collections::BTreeSet::new();
            !t.key.target.trim().is_empty()
                && t.revision < u64::MAX
                && t.revision >= t.contributions.len() as u64
                && t.contributions.iter().all(|(id, step)| {
                    *step != 0
                        && (-20..=20).contains(step)
                        && used.insert(id)
                        && authorized(&t.scope, id)
                })
        })
    }

    pub fn get(&self, scope: &Scope, key: &TraitKey) -> Option<TraitView> {
        self.traits
            .iter()
            .find(|t| t.scope == *scope && t.key == *key)
            .map(RatedTrait::view)
    }

    pub fn in_scope(&self, scope: &Scope) -> Vec<TraitView> {
        self.traits
            .iter()
            .filter(|t| t.scope == *scope && !t.contributions.is_empty())
            .map(RatedTrait::view)
            .collect()
    }

    pub fn about(&self, scope: &Scope, target: &str) -> Vec<TraitView> {
        self.traits
            .iter()
            .filter(|t| t.scope == *scope && t.key.target == target && !t.contributions.is_empty())
            .map(RatedTrait::view)
            .collect()
    }

    /// The host authenticates the evidence. The owner checks revision,
    /// deduplication and the maximum contribution of one experience.
    pub fn appraise(&mut self, proposal: Appraisal) -> Result<(), &'static str> {
        if proposal.key.target.trim().is_empty()
            || proposal.evidence.is_empty()
            || proposal.delta == 0
        {
            return Err("appraisal requires a target, evidence and a nonzero change");
        }
        let current = self
            .traits
            .iter()
            .position(|t| t.scope == proposal.scope && t.key == proposal.key);
        if current.map_or(0, |i| self.traits[i].revision) != proposal.expected_revision {
            return Err("stale character revision");
        }
        let step = proposal.delta.clamp(-20, 20);
        if let Some(index) = current {
            let item = &mut self.traits[index];
            if item
                .contributions
                .iter()
                .any(|(id, _)| *id == proposal.evidence)
            {
                return Err("evidence already contributed to this trait");
            }
            item.contributions.push((proposal.evidence, step));
            item.revision += 1;
        } else {
            self.traits.push(RatedTrait {
                scope: proposal.scope,
                key: proposal.key,
                revision: 1,
                contributions: vec![(proposal.evidence, step)],
            });
        }
        Ok(())
    }

    pub fn erase(&mut self, scope: &Scope, ids: &std::collections::BTreeSet<String>) {
        for id in ids {
            self.withdraw(scope, id);
        }
        self.traits
            .retain(|t| t.scope != *scope || !t.contributions.is_empty());
    }
    pub fn withdraw(&mut self, scope: &Scope, event: &str) {
        for item in self.traits.iter_mut().filter(|t| t.scope == *scope) {
            let previous = item.contributions.len();
            item.contributions.retain(|(id, _)| id != event);
            if previous != item.contributions.len() {
                item.revision += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Audience;

    #[test]
    fn bounded_appraisals_deduplicate_and_recompute_from_valid_evidence() {
        let scope = Scope {
            platform: "fixture".into(),
            account: "one".into(),
            audience: Audience::Group,
            conversation: "room".into(),
            topic: None,
        };
        let key = TraitKey {
            dimension: Dimension::Attitude,
            target: "singing".into(),
        };
        let mut character = Character::default();
        for index in 0..6 {
            character
                .appraise(Appraisal {
                    scope: scope.clone(),
                    key: key.clone(),
                    evidence: format!("e{index}"),
                    expected_revision: index,
                    delta: i16::MIN,
                })
                .unwrap();
            assert_eq!(
                character.get(&scope, &key).unwrap().score,
                (-20 * (index + 1) as i16).max(-100)
            );
        }
        let before = character.clone();
        let mut proposal = Appraisal {
            scope: scope.clone(),
            key: key.clone(),
            evidence: "e0".into(),
            expected_revision: 6,
            delta: 10,
        };
        assert!(character.appraise(proposal.clone()).is_err());
        proposal.evidence = "fresh".into();
        proposal.expected_revision = 5;
        assert!(character.appraise(proposal).is_err());
        assert_eq!(character, before);
        for id in ["e0", "e1"] {
            character.withdraw(&scope, id);
        }
        let result = character.get(&scope, &key).unwrap();
        assert_eq!(
            (result.score, result.revision, result.evidence.len()),
            (-80, 8, 4)
        );
    }
}
