//! An explicitly requested, stateless research probe for an installed frozen core.
use super::*;
use aionema_life::{
    LifeId,
    ethos::{
        Candidate,
        assets::{LoadedCore, load_preencoded},
    },
};
use aionema_runtime::ethos::{EventInput, Mode, Request as ReplayRequest, replay};
use std::collections::BTreeMap;
use tokio::sync::Semaphore;

const BODY_LIMIT: usize = 256 * 1024;
const MAX_FRAMES: usize = 8;

pub(super) enum Backend {
    Unconfigured,
    Invalid,
    Ready {
        core: Box<LoadedCore>,
        slot: Semaphore,
    },
}
impl Backend {
    pub(super) fn configured(shadow: bool) -> Self {
        let Some(path) = std::env::var_os("AIONEMA_ETHOS_BUNDLE").filter(|_| !shadow) else {
            return Self::Unconfigured;
        };
        match load_preencoded(Path::new(&path)) {
            Ok(core) => Self::Ready {
                core: Box::new(core),
                slot: Semaphore::new(1),
            },
            Err(err) => {
                eprintln!("Ethos research probe disabled: {err}");
                Self::Invalid
            }
        }
    }
    pub(super) fn status(&self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::Invalid => "invalid",
            Self::Ready { .. } => "ready",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    events: Vec<EventInput>,
    #[serde(default)]
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Probe {
    life: LifeId,
    scope: Scope,
    experiment: String,
    sample: Sample,
}

#[derive(PartialEq, Eq)]
struct Binding {
    life: LifeId,
    scope: Scope,
    branch: String,
    experiment: String,
    checkpoint: i64,
}

fn authorized(
    app: &App,
    room: &str,
    token: &str,
    who: &EditorIdentity,
) -> Result<Binding, HostError> {
    let op = app.settings()?.session(token)?;
    if op.name != who.operator || app.shadow {
        return Err(HostError::Forbidden);
    }
    let mut db = app.ledger()?;
    let scope = resolve(&db, room)?;
    let session = db
        .editor_status(who, &scope, &WallClock)?
        .ok_or(HostError::Forbidden)?;
    if who.expected_branch.as_deref() != Some(&session.branch) {
        return Err(HostError::Forbidden);
    }
    let snapshot = db.snapshot()?;
    if snapshot.is_shadow() {
        return Err(HostError::Forbidden);
    }
    Ok(Binding {
        life: snapshot.birth().life_id,
        scope,
        branch: session.branch,
        experiment: session.experiment,
        checkpoint: session.checkpoint,
    })
}

fn failure(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"error":message}))).into_response()
}

fn run(
    app: App,
    room: String,
    token: String,
    who: EditorIdentity,
    x: Probe,
) -> Result<Response, HostError> {
    let basis = authorized(&app, &room, &token, &who)?;
    if x.life != basis.life || x.scope != basis.scope || x.experiment != basis.experiment {
        return Err(HostError::Forbidden);
    }
    let Backend::Ready { core, slot } = app.ethos.as_ref() else {
        return Ok(failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "当前部署的神经探针不可用。",
        ));
    };
    let Ok(_permit) = slot.try_acquire() else {
        return Ok(failure(
            StatusCode::TOO_MANY_REQUESTS,
            "本机探针正在计算，请稍后重试。",
        ));
    };
    let result = compute(core, &basis, x.sample);
    // Reopen both stores at the result boundary: erasure, expiry, logout and branch closure
    // must discard a finished result, even if the request was authorized when it started.
    if authorized(&app, &room, &token, &who)? != basis {
        return Err(HostError::Forbidden);
    }
    result
}

fn compute(core: &LoadedCore, basis: &Binding, sample: Sample) -> Result<Response, HostError> {
    let Sample { events, candidates } = sample;
    if !(1..=MAX_FRAMES).contains(&events.len()) {
        return Err(HostError::Bad("每个样本须包含 1 至 8 个事件。"));
    }
    if events
        .iter()
        .any(|e| e.mode == Mode::SelfReflection || e.caps[1] != 0.0 || e.evidence.is_some())
    {
        return Err(HostError::Bad(
            "网页探针仅接受 active、idle 或 padding 事件，身份写入上限须为零，证据引用须留空。",
        ));
    }
    // Preserve only public action type IDs for labeling scores after the pure replay.
    let action_types: BTreeMap<_, Vec<_>> = events
        .iter()
        .map(|e| {
            (
                e.sequence,
                e.candidates
                    .as_deref()
                    .unwrap_or(&candidates)
                    .iter()
                    .map(|c| (c.type_id, c.valid))
                    .collect(),
            )
        })
        .collect();
    let last = events.last().expect("nonempty trace").sequence;
    let input = ReplayRequest {
        life: basis.life,
        scope: basis.scope.clone(),
        branch: basis.branch.clone(),
        initial_state: None,
        candidates,
        events,
    };
    let result = match replay(core, input, None) {
        Ok(v) => v,
        Err(err) => {
            return Ok(failure(
                StatusCode::BAD_REQUEST,
                &format!("样本未通过推理检查：{err}"),
            ));
        }
    };
    let ranks:Vec<_>=result.ranks.iter().map(|r|json!({
        "sequence":r.sequence,"candidate_index":r.best,"type_id":action_types[&r.sequence][r.best].0,
        "near_tie":r.near_tie,"margin":r.margin
    })).collect();
    let mut scores = Vec::new();
    if let Some(heads) = &result.heads {
        let types = &action_types[&last];
        let mut valid: Vec<_> = types
            .iter()
            .enumerate()
            .filter(|(_, t)| t.1)
            .map(|(i, _)| i)
            .collect();
        valid.sort_by(|&a, &b| {
            heads.scores[b]
                .total_cmp(&heads.scores[a])
                .then_with(|| a.cmp(&b))
        });
        for i in valid {
            scores.push(json!({"candidate_index":i,"type_id":types[i].0,"score":heads.scores[i]}));
        }
    }
    let s = &result.checkpoint.state;
    let mut sha = Sha256::new();
    for v in
        s.f.iter()
            .chain(&s.a)
            .chain(&s.p)
            .chain(&s.i)
            .chain(&s.plastic)
    {
        sha.update(v.to_le_bytes());
    }
    Ok(Json(json!({"life":basis.life,"scope":basis.scope,"branch":basis.branch,"experiment":basis.experiment,
        "model_id":result.model.model_id,"model_sha256":result.model.model_sha256,
        "state_sha256":format!("{:x}",sha.finalize()),
        "checkpoint_sha256":result.checkpoint.checksum,"events":result.checkpoint.event_count,
        "ranks":ranks,"final_ranking":scores})).into_response())
}

async fn probe(
    State(app): State<App>,
    Route(room): Route<String>,
    Extension(who): Extension<EditorIdentity>,
    headers: HeaderMap,
    Json(x): Json<Probe>,
) -> Result<Response, HostError> {
    let token = cookie(&headers).ok_or(HostError::Unauthorized)?.to_owned();
    blocking(move || run(app, room, token, who, x)).await
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route("/api/rooms/{room}/research/ethos", post(probe))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}
