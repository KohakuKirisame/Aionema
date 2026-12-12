//! A separately identified child can converse locally without a provider, lease or platform sender.
use super::*;
use aionema_life::LifeId;
use aionema_runtime::store::branches::{
    BranchIdentity, BranchPreview, BranchSpec, BranchTurn, BranchView,
};

/// Recheck the login after reading the request, and keep account revocation ordered
/// with the native transaction. The native store checks ownership and scope again.
async fn access<T: Send + 'static>(
    app: App,
    who: EditorIdentity,
    room: String,
    operation: impl FnOnce(&mut Ledger, &BranchIdentity, &Scope) -> Result<T, HostError>
    + Send
    + 'static,
) -> Result<T, HostError> {
    blocking(move || {
        let mut db = app.ledger()?;
        let scope = resolve(&db, &room)?;
        if scope.platform != "console" {
            return Err(HostError::Forbidden);
        }
        app.settings()?
            .with_branch_operator(&who, |identity| operation(&mut db, identity, &scope))
    })
    .await
}

async fn list(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route(room): Route<String>,
) -> Result<Json<Value>, HostError> {
    access(app, who, room, |db, who, scope| {
        let before = db.snapshot()?;
        let sources = db.branch_candidates(who, scope, &WallClock)?;
        let branches = db.branches(who, scope, &WallClock)?;
        if before.revision() != db.snapshot()?.revision() {
            return Err(StoreError::Stale.into());
        }
        Ok(Json(json!({
            "parent": before.birth().life_id, "revision": before.revision(),
            "sources": sources, "branches": branches
        })))
    })
    .await
}

async fn preview(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route(room): Route<String>,
    Json(spec): Json<BranchSpec>,
) -> Result<Json<BranchPreview>, HostError> {
    access(app, who, room, move |db, who, scope| {
        Ok(Json(db.preview_branch(who, scope, &spec, &WallClock)?))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirm {
    name: String,
    items: Vec<String>,
    receipt: String,
}

async fn create(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route(room): Route<String>,
    Json(input): Json<Confirm>,
) -> Result<Json<BranchView>, HostError> {
    access(app, who, room, move |db, who, scope| {
        let spec = BranchSpec {
            name: input.name,
            items: input.items,
        };
        Ok(Json(db.create_branch(
            who,
            scope,
            &spec,
            &input.receipt,
            &WallClock,
        )?))
    })
    .await
}

async fn detail(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route((room, life)): Route<(String, LifeId)>,
) -> Result<Json<BranchView>, HostError> {
    access(app, who, room, move |db, who, scope| {
        Ok(Json(db.branch(who, scope, life, &WallClock)?))
    })
    .await
}

async fn media(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route((room, life, digest)): Route<(String, LifeId, String)>,
) -> Result<Response, HostError> {
    access(app, who, room, move |db, who, scope| {
        let (mime, bytes) = db
            .branch_media(who, scope, life, &digest, &WallClock)?
            .ok_or(HostError::NotFound)?;
        Ok(([(header::CONTENT_TYPE, mime)], Body::from(bytes)).into_response())
    })
    .await
}

async fn message(
    State(app): State<App>,
    Extension(who): Extension<EditorIdentity>,
    Route((room, life)): Route<(String, LifeId)>,
    Json(turn): Json<BranchTurn>,
) -> Result<Json<BranchView>, HostError> {
    access(app, who, room, move |db, who, scope| {
        Ok(Json(db.branch_turn(
            who,
            scope,
            life,
            &turn,
            &WallClock,
            &mut LocalChat,
        )?))
    })
    .await
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route("/api/rooms/{room}/branches", get(list).post(create))
        .route("/api/rooms/{room}/branches/preview", post(preview))
        .route("/api/rooms/{room}/branches/{life}", get(detail))
        .route(
            "/api/rooms/{room}/branches/{life}/media/{digest}",
            get(media),
        )
        .route("/api/rooms/{room}/branches/{life}/messages", post(message))
        .layer(DefaultBodyLimit::max(128 * 1024))
}
