//! Administrator controls for automatic learning and catalog use in one granted room.
use super::*;
use aionema_runtime::store::learning::{LearningSettings, RoomLearningSettings};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    version: i64,
    settings: LearningSettings,
}

async fn read(
    State(app): State<App>,
    Route(room): Route<String>,
) -> Result<Json<RoomLearningSettings>, HostError> {
    blocking(move || {
        let db = app.ledger()?;
        let scope = resolve(&db, &room)?;
        Ok(Json(db.snapshot()?.learning_settings(&scope)?))
    })
    .await
}

async fn write(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route(room): Route<String>,
    Json(update): Json<Update>,
) -> Result<Json<RoomLearningSettings>, HostError> {
    blocking(move || {
        let mut db = app.ledger()?;
        let scope = resolve(&db, &room)?;
        app.settings()?
            .with_registry(&mut db, Some(&who), |_, _, db| {
                Ok(Json(db.set_learning_settings(
                    &who,
                    &scope,
                    update.version,
                    update.settings,
                    &WallClock,
                )?))
            })
    })
    .await
}

pub(super) fn routes() -> Router<App> {
    Router::new().route("/api/rooms/{room}/learning-settings", get(read).post(write))
}
