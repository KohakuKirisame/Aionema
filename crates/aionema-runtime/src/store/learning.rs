//! Versioned operator controls for the ordinary per-room learning catalog.
use super::*;
use aionema_life::Scope;
pub use aionema_memory::learning::{CategorySettings, LearningSettings, RoomLearningSettings};

pub(super) const OPERATION: &str = "learning_settings";

impl Snapshot {
    pub fn learning_settings(&self, scope: &Scope) -> Result<RoomLearningSettings> {
        if self.subject.grant(scope).is_none() {
            return Err(Error::Scope.into());
        }
        Ok(self
            .subject
            .library
            .room_settings(scope)
            .cloned()
            .unwrap_or_else(|| RoomLearningSettings {
                scope: scope.clone(),
                version: 0,
                settings: LearningSettings::default(),
                operator: None,
                updated_at: None,
            }))
    }
}

impl Subject {
    pub(crate) fn learning_version(&self, scope: &Scope) -> i64 {
        self.library
            .room_settings(scope)
            .map_or(0, |row| row.version)
    }
}

impl Ledger {
    pub fn set_learning_settings(
        &mut self,
        who: &editor::EditorIdentity,
        scope: &Scope,
        expected_version: i64,
        settings: LearningSettings,
        clock: &impl Clock,
    ) -> Result<RoomLearningSettings> {
        self.change(clock, OPERATION, |tx, state, at| {
            state.active()?;
            let old = state.learning_settings(scope)?;
            editor::daily_operator(tx, state, who, scope, at)?;
            if old.version != expected_version {
                return Err(StoreError::Stale);
            }
            if old.settings == settings {
                return Ok((old, false));
            }
            let row = RoomLearningSettings {
                scope: scope.clone(),
                version: old.version.checked_add(1).ok_or(StoreError::Stale)?,
                settings,
                operator: Some(who.operator.clone()),
                updated_at: Some(at),
            };
            state.subject.library.set_room_settings(row.clone());
            state.cancel_room_outbox(scope, at);
            Ok((row, true))
        })
    }
}

#[cfg(test)]
mod tests;
