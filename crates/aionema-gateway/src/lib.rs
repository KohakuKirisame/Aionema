//! Hermes · Native chat host, operator console and authenticated adapter ingress.

pub mod config;
pub mod launch;
pub mod web;

use aionema_life::{Audience, BirthProfile, Grant, Scope};
use aionema_runtime::store::{Ledger, Lifecycle, StoreError};
use aionema_runtime::{Action, Choice, Clock, Context, Gate, LearnedKind, Model, Receipt, Sender};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("administrator authentication required")]
    Unauthorized,
    #[error("access denied")]
    Forbidden,
    #[error("{0}")]
    Bad(&'static str),
    #[error("resource not found")]
    NotFound,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("invalid import: {0}")]
    Intake(#[from] aionema_migration::Error),
    #[error("platform service unavailable")]
    Platform,
    #[error("local database error")]
    Database(#[from] rusqlite::Error),
    #[error("invalid configuration data")]
    Json(#[from] serde_json::Error),
    #[error("local file error")]
    Io(#[from] std::io::Error),
}

pub struct WallClock;
impl Clock for WallClock {
    fn now(&self) -> i64 {
        config::now()
    }
}
pub fn default_scope() -> Scope {
    Scope {
        platform: "console".into(),
        account: "local".into(),
        audience: Audience::Group,
        conversation: "工作室".into(),
        topic: None,
    }
}
pub fn room_id(scope: &Scope) -> String {
    aionema_runtime::social::room_key(scope)
}
pub fn life_path(data: &Path) -> PathBuf {
    data.join("life.db")
}

fn existing_console_ledger(path: &Path) -> Result<Ledger, HostError> {
    let read = Ledger::open_read_only(path)?;
    if read.snapshot()?.is_shadow() {
        return Ok(read);
    }
    drop(read);
    Ok(Ledger::open(path)?)
}

pub fn initialize(data: &Path, admin_token: Option<&str>) -> Result<Option<String>, HostError> {
    config::private_dir(data)?;
    let path = life_path(data);
    let mut ledger = if path.exists() {
        existing_console_ledger(&path)?
    } else {
        let profile = BirthProfile {
            name: "Aster".into(),
            source: "native/chat".into(),
            grants: vec![Grant {
                scope: default_scope(),
                can_send: true,
            }],
        };
        match Ledger::create(&path, profile, &WallClock, Gate::Relevant) {
            Ok(v) => v,
            Err(StoreError::Occupied) => existing_console_ledger(&path)?,
            Err(e) => return Err(e.into()),
        }
    };
    let snapshot = ledger.snapshot()?;
    if !snapshot.is_shadow() && snapshot.lifecycle() == Lifecycle::Staged {
        ledger.transition(Lifecycle::Active, &WallClock)?;
    }
    let mut settings = config::Settings::open(&config::Settings::path(data))?;
    if !snapshot.is_shadow() {
        settings.with_registry(&mut ledger, None, |_, _, _| Ok(()))?;
    }
    settings.bootstrap(admin_token)
}

fn attributed(item: &aionema_runtime::Learned, text: String, question: &str) -> String {
    if item.basis == aionema_runtime::LearningBasis::Continued {
        return if question.is_ascii() {
            format!("The earlier instance's record says: {text}")
        } else {
            format!("旧主体的记录里写着：{text}")
        };
    }
    if item.basis == aionema_runtime::LearningBasis::Inherited {
        if question.is_ascii() {
            format!("According to the imported record, {text}")
        } else {
            format!("据导入的资料，{text}")
        }
    } else {
        text
    }
}
pub struct LocalChat;
impl Model for LocalChat {
    fn decide(&mut self, c: &Context) -> Result<Choice, String> {
        let view = c.chat.as_ref().ok_or("expected conversation context")?;
        let text = c.question.text.trim();
        let lower = text.to_lowercase();
        let asking = text.contains(['?', '？'])
            || [
                "什么意思",
                "是什么",
                "说过",
                "记得",
                "表情",
                "口头禅",
                "what",
                "remember",
                "sticker",
            ]
            .iter()
            .any(|key| lower.contains(key));
        if asking {
            if let Some(item) = c.consolidated.first() {
                return Ok(Choice::Reply(attributed(item, item.detail.clone(), text)));
            }
            if (lower.contains("表情") || lower.contains("sticker"))
                && view
                    .learned
                    .iter()
                    .any(|e| e.kind == LearnedKind::Sticker && e.media.is_some())
            {
                let m = view
                    .learned
                    .iter()
                    .filter(|e| e.kind == LearnedKind::Sticker)
                    .find_map(|e| e.media.as_ref())
                    .unwrap();
                return Ok(Choice::Sticker {
                    digest: m.digest.clone(),
                    text: String::new(),
                });
            }
            if let Some(k) = c.knowledge.first() {
                let v = &k.view.proposition;
                let prefix = match k.view.expression {
                    aionema_runtime::social::Decision::Retell if text.is_ascii() => {
                        "I heard this, but haven't verified it. "
                    }
                    aionema_runtime::social::Decision::Retell => "我听过这个说法，还没核实。",
                    _ => "",
                };
                if !view
                    .learned
                    .iter()
                    .any(|e| lower.contains(&e.label.to_lowercase()))
                {
                    return Ok(Choice::Reply(format!(
                        "{prefix}{} · {}",
                        v.topic, v.content
                    )));
                }
            }
            let preferred = if ["口头禅", "catchphrase"].iter().any(|q| lower.contains(q)) {
                Some(LearnedKind::Expression)
            } else if ["记得", "答应", "承诺", "说过", "remember", "promise"]
                .iter()
                .any(|q| lower.contains(q))
            {
                Some(LearnedKind::Memory)
            } else {
                None
            };
            if let Some(item) = view
                .learned
                .iter()
                .find(|e| preferred == Some(e.kind))
                .or_else(|| {
                    view.learned.iter().find(|e| {
                        e.kind != LearnedKind::Sticker && lower.contains(&e.label.to_lowercase())
                    })
                })
                .or_else(|| {
                    view.learned.iter().find(|e| {
                        e.kind == LearnedKind::Memory
                            || (e.kind == LearnedKind::Person && e.speaker == c.question.speaker)
                    })
                })
            {
                let summary = if item.label == item.detail {
                    item.detail.clone()
                } else {
                    format!("{} · {}", item.label, item.detail)
                };
                return Ok(Choice::Reply(attributed(item, summary, text)));
            }
        }
        if view
            .learned
            .iter()
            .any(|e| e.evidence.iter().any(|i| i == &c.question.id))
        {
            return Ok(Choice::Reply("记住了，下次在这个会话里还可以问我。".into()));
        }
        if ["你好", "hello", "hi"].contains(&lower.as_str()) {
            return Ok(Choice::Reply(format!(
                "你好，我是 {}。",
                c.persona
                    .as_ref()
                    .map(|p| p.name.as_str())
                    .unwrap_or("Aster")
            )));
        }
        if asking {
            return Ok(Choice::Reply("这件事我还没有记下来。".into()));
        }
        Ok(Choice::Reply("我在听。".into()))
    }
}

#[derive(Default)]
struct ConsoleSender;
impl Sender for ConsoleSender {
    fn send(&mut self, action: &Action) -> Receipt {
        Receipt::Delivered(format!("console/{}", action.idempotency_key()))
    }
}

#[derive(Serialize)]
pub struct Room {
    pub id: String,
    pub scope: Scope,
    pub can_send: bool,
}
pub fn rooms(ledger: &Ledger) -> Result<Vec<Room>, HostError> {
    Ok(ledger
        .snapshot()?
        .grants()
        .iter()
        .map(|g| Room {
            id: room_id(&g.scope),
            scope: g.scope.clone(),
            can_send: g.can_send,
        })
        .collect())
}
pub fn resolve(ledger: &Ledger, id: &str) -> Result<Scope, HostError> {
    rooms(ledger)?
        .into_iter()
        .find(|r| r.id == id)
        .map(|r| r.scope)
        .ok_or(HostError::NotFound)
}

/// Local-only background maintenance. At most one conversation produces a job per wake.
pub fn maintenance(data: &Path, start: usize) -> Result<(), HostError> {
    let mut db = Ledger::open(life_path(data))?;
    let snapshot = db.snapshot()?;
    if !matches!(
        snapshot.lifecycle(),
        Lifecycle::Active | Lifecycle::Sleeping
    ) {
        return Ok(());
    }
    let grants = snapshot.grants();
    for offset in 0..grants.len() {
        let scope = &grants[(offset + start) % grants.len()].scope;
        if db.consolidate_if_changed(scope, &WallClock)?.is_some() {
            break;
        }
    }
    Ok(())
}
