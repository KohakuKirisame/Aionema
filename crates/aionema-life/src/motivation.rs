//! Internal goals generated from the subject's own scoped values and attitudes.

use crate::Scope;
use crate::character::{Dimension, TraitView};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalState {
    Active,
    Completed,
    Abandoned,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub id: u64,
    pub scope: Scope,
    pub interest: String,
    pub evidence: Vec<String>,
    pub opened_active_ms: u64,
    pub state: GoalState,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Motivation {
    #[serde(default)]
    last_id: u64,
    goals: Vec<Goal>,
}

impl Motivation {
    pub fn scoped<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a Goal> {
        self.goals.iter().filter(move |g| g.scope == *scope)
    }

    /// One active internal project per interest. A new source can reopen an
    /// interest after completion. An internal project confers no sending grant.
    pub fn consider(&mut self, source: &TraitView, active_ms: u64) -> Option<u64> {
        if source.score <= 0
            || source.evidence.is_empty()
            || source.key.dimension == Dimension::Affect
            || self.scoped(&source.scope).any(|g| {
                g.interest == source.key.target
                    && (g.state == GoalState::Active || g.evidence == source.evidence)
            })
        {
            return None;
        }
        let id = self
            .last_id
            .max(self.goals.iter().map(|g| g.id).max().unwrap_or(0))
            .checked_add(1)?;
        self.last_id = id;
        self.goals.push(Goal {
            id,
            scope: source.scope.clone(),
            interest: source.key.target.clone(),
            evidence: source.evidence.clone(),
            opened_active_ms: active_ms,
            state: GoalState::Active,
        });
        Some(id)
    }

    pub fn finish(&mut self, scope: &Scope, id: u64, state: GoalState) -> bool {
        let Some(goal) = self
            .goals
            .iter_mut()
            .find(|g| g.id == id && g.scope == *scope && g.state == GoalState::Active)
        else {
            return false;
        };
        if state == GoalState::Active {
            return false;
        }
        goal.state = state;
        true
    }

    pub fn erase(&mut self, scope: &Scope, ids: &std::collections::BTreeSet<String>) {
        self.last_id = self
            .last_id
            .max(self.goals.iter().map(|g| g.id).max().unwrap_or(0));
        self.goals
            .retain(|g| g.scope != *scope || !g.evidence.iter().any(|id| ids.contains(id)));
    }
    pub fn withdraw(&mut self, scope: &Scope, evidence: &str) {
        for goal in self
            .goals
            .iter_mut()
            .filter(|g| g.scope == *scope && g.evidence.iter().any(|id| id == evidence))
        {
            goal.state = GoalState::Abandoned;
        }
    }
}
