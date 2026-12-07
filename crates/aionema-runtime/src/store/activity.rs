//! Active-time heartbeats, internal goals and lifecycle transitions.

use super::*;
use aionema_life::Scope;
use aionema_life::motivation::{Goal, GoalState};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ActivityState {
    pub(super) active_ms: u64,
    pub(super) lease_elapsed_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeTime {
    pub wall_ms: i64,
    pub active_ms: u64,
    pub logical: i64,
}

impl Lifecycle {
    pub(super) fn operation(self) -> &'static str {
        match self {
            Self::Staged => "stage",
            Self::Active => "activate",
            Self::Resting => "rest",
            Self::Sleeping => "sleep",
            Self::Suspended => "suspend",
            Self::Archived => "archive",
            Self::Terminated => "terminate",
        }
    }
}

impl Snapshot {
    pub fn time(&self) -> LifeTime {
        LifeTime {
            wall_ms: self.committed_at,
            active_ms: self.activity.active_ms,
            logical: self.revision,
        }
    }
    pub fn goals<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a Goal> {
        self.subject.motivation.scoped(scope)
    }
}

/// An idle tick can remain quiet, act on the subject's preferences, or rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleChoice {
    Quiet,
    Explore,
    Rest,
    Sleep,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IdleResult {
    pub choice: IdleChoice,
    pub opened_goal: Option<u64>,
    pub active_ms: u64,
}

impl Ledger {
    /// Account only monotonic time witnessed by the current lease. A new
    /// process gets a new lease and cannot manufacture activity while offline.
    fn account_span(state: &mut Snapshot, lease: &Lease, clock: &impl Clock) -> Result<bool> {
        let elapsed = clock
            .monotonic_ms()
            .checked_sub(lease.started_monotonic)
            .ok_or(Error::Clock)?;
        let delta = elapsed
            .checked_sub(state.activity.lease_elapsed_ms)
            .ok_or(Error::Clock)?;
        state.activity.active_ms = state
            .activity
            .active_ms
            .checked_add(delta)
            .ok_or(Error::Clock)?;
        state.activity.lease_elapsed_ms = elapsed;
        Ok(delta > 0)
    }

    pub fn heartbeat(&mut self, lease: &Lease, clock: &impl Clock) -> Result<u64> {
        self.change(clock, "heartbeat", |tx, state, at| {
            Self::permit(tx, state, lease, at)?;
            let changed = Self::account_span(state, lease, clock)?;
            Ok((state.activity.active_ms, changed))
        })
    }

    pub fn idle(
        &mut self,
        lease: &Lease,
        scope: &Scope,
        choice: IdleChoice,
        clock: &impl Clock,
    ) -> Result<IdleResult> {
        self.change(clock, "idle", |tx, state, at| {
            Self::permit(tx, state, lease, at)?;
            if state.subject.grant(scope).is_none() {
                return Err(Error::Scope.into());
            }
            let elapsed = Self::account_span(state, lease, clock)?;
            let started = clock.monotonic_ms();
            if let Some(a) = &mut state.attention {
                a.start_background(at)?;
            }
            let mut opened_goal = None;
            let changed = match choice {
                IdleChoice::Quiet => false,
                IdleChoice::Rest => Self::move_life(tx, state, Lifecycle::Resting, at)?,
                IdleChoice::Sleep => Self::move_life(tx, state, Lifecycle::Sleeping, at)?,
                IdleChoice::Explore => {
                    let mut traits = state.character().in_scope(scope);
                    traits.sort_by_key(|t| std::cmp::Reverse(t.score));
                    opened_goal = traits.iter().find_map(|t| {
                        state
                            .subject
                            .motivation
                            .consider(t, state.activity.active_ms)
                    });
                    opened_goal.is_some()
                }
            };
            if let Some(a) = &mut state.attention {
                a.finish_background(at, clock.monotonic_ms().saturating_sub(started));
            }
            Ok((
                IdleResult {
                    choice,
                    opened_goal,
                    active_ms: state.activity.active_ms,
                },
                changed || elapsed || state.attention.is_some(),
            ))
        })
    }

    /// Local autonomous policy for a timer wake. Without an eligible interest,
    /// the tick is quiet. Only the domain owner can open the proposed goal.
    pub fn wake(&mut self, lease: &Lease, scope: &Scope, clock: &impl Clock) -> Result<IdleResult> {
        let snapshot = self.snapshot()?;
        snapshot.active()?;
        let interested = snapshot.character().in_scope(scope).iter().any(|t| {
            t.score > 0
                && t.key.dimension != aionema_life::character::Dimension::Affect
                && !snapshot.goals(scope).any(|g| {
                    g.interest == t.key.target
                        && (g.state == GoalState::Active || g.evidence == t.evidence)
                })
        });
        self.idle(
            lease,
            scope,
            if interested {
                IdleChoice::Explore
            } else {
                IdleChoice::Quiet
            },
            clock,
        )
    }

    pub fn finish_goal(
        &mut self,
        lease: &Lease,
        scope: &Scope,
        id: u64,
        outcome: GoalState,
        clock: &impl Clock,
    ) -> Result<bool> {
        self.change(clock, "goal", |tx, state, at| {
            Self::permit(tx, state, lease, at)?;
            if state.subject.grant(scope).is_none() {
                return Err(Error::Scope.into());
            }
            let changed = state.subject.motivation.finish(scope, id, outcome);
            Ok((changed, changed))
        })
    }
}
