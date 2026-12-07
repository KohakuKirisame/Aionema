//! Native chat ingestion, scoped media and the operator's read-only catalog.

use super::*;
use crate::{DialogueLine, EventKind, Learned, LearnedKind, MediaRef};
use aionema_life::{Grant, Scope};
use sha2::{Digest, Sha256};
use std::io::Cursor;

pub const MAX_MEDIA: usize = 2 * 1024 * 1024;
pub struct ChatInput {
    pub id: String,
    pub scope: Scope,
    pub speaker: String,
    pub display: String,
    pub text: String,
    pub addressed: bool,
    pub platform_time: Option<i64>,
    pub attachment: Option<Vec<u8>>,
}

pub(super) fn inspect(bytes: &[u8]) -> Result<MediaRef> {
    use image::{ImageFormat, ImageReader, Limits};
    if bytes.is_empty() || bytes.len() > MAX_MEDIA {
        return Err(Error::InvalidEvent.into());
    }
    let format = image::guess_format(bytes).map_err(|_| Error::InvalidEvent)?;
    let mime = match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Gif => "image/gif",
        ImageFormat::WebP => "image/webp",
        _ => return Err(Error::InvalidEvent.into()),
    };
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    reader.decode().map_err(|_| Error::InvalidEvent)?;
    Ok(MediaRef {
        digest: format!("{:x}", Sha256::digest(bytes)),
        mime: mime.into(),
        bytes: bytes.len() as u64,
    })
}

pub(super) fn verify_media(tx: &Transaction<'_>, scope: &Scope, m: &MediaRef) -> Result<()> {
    let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM chat_media WHERE scope=?1 AND digest=?2 AND mime=?3 AND length(data)=?4)",
        params![serde_json::to_string(scope)?,m.digest,m.mime,i64::try_from(m.bytes).map_err(|_|Error::InvalidEvent)?],|r|r.get(0))?;
    if !valid {
        return Err(Error::InvalidEvent.into());
    }
    Ok(())
}

pub(super) fn retire_media(tx: &Transaction<'_>, state: &Snapshot, id: &str) -> Result<()> {
    let Some(event) = state.event(id) else {
        return Ok(());
    };
    let EventKind::Message {
        media: Some(media), ..
    } = &event.kind
    else {
        return Ok(());
    };
    let used = state.subject.events.values().any(|other| {
        other.scope == event.scope
            && other.id != id
            && matches!(&other.kind,EventKind::Message{media:Some(m),..} if m.digest==media.digest)
            && !state.subject.withdrawn(&other.id)
    });
    if !used {
        tx.execute(
            "DELETE FROM chat_media WHERE scope=?1 AND digest=?2",
            params![serde_json::to_string(&event.scope)?, media.digest],
        )?;
    }
    Ok(())
}

impl Snapshot {
    pub fn queued_reply(&self, id: &str) -> bool {
        self.subject.outbox.contains_key(id)
    }
    pub fn grants(&self) -> &[Grant] {
        self.subject.grants()
    }
    pub fn dialogue(&self, scope: &Scope) -> Vec<DialogueLine> {
        self.subject.dialogue_history(scope, None)
    }
    pub fn catalog(&self, scope: &Scope) -> Vec<Learned> {
        let mut rows: Vec<_> = self.subject.learned(scope).into_iter().cloned().collect();
        let mut native = std::collections::BTreeMap::new();
        for f in self.memory().catalog(scope) {
            native.insert(f.key.as_str(), f);
        }
        rows.extend(native.into_values().map(native_fact));
        rows.sort_by(|a, b| b.at.cmp(&a.at).then(a.id.cmp(&b.id)));
        rows
    }
    pub fn item_history(&self, scope: &Scope, id: &str) -> Vec<Learned> {
        if let Some(key) = id.strip_prefix("fact:") {
            return self
                .memory()
                .catalog(scope)
                .filter(|f| f.key == key)
                .map(native_fact)
                .collect();
        }
        self.subject.library.history(scope, id).cloned().collect()
    }
}
fn native_fact(f: &aionema_memory::Fact) -> Learned {
    Learned {
        id: format!("fact:{}", f.key),
        kind: LearnedKind::Memory,
        basis: match f.source {
            crate::SourceKind::ResearchEdit => aionema_memory::learning::Basis::ResearchEdit,
            crate::SourceKind::SelfReport => aionema_memory::learning::Basis::SelfReport,
            crate::SourceKind::Observation => aionema_memory::learning::Basis::Observation,
            crate::SourceKind::ThirdPartyClaim => aionema_memory::learning::Basis::ThirdPartyClaim,
        },
        scope: f.scope.clone(),
        speaker: f.speaker.clone(),
        label: f.key.clone(),
        detail: f.value.clone(),
        version: f.version,
        at: f.recorded_at,
        evidence: vec![f.event.clone()],
        media: None,
    }
}

impl Ledger {
    pub fn grant_chat_scope(&mut self, grant: Grant, clock: &impl Clock) -> Result<()> {
        if [
            &grant.scope.platform,
            &grant.scope.account,
            &grant.scope.conversation,
        ]
        .iter()
        .any(|v| v.trim().is_empty())
            || grant
                .scope
                .topic
                .as_ref()
                .is_some_and(|s| s.trim().is_empty())
        {
            return Err(Error::Scope.into());
        }
        self.change(clock, "grant_chat_scope", |_, s, _| {
            s.active()?;
            let mut grants = s.grants().to_vec();
            if let Some(existing) = grants.iter_mut().find(|g| g.scope == grant.scope) {
                if *existing == grant {
                    return Ok(((), false));
                }
                *existing = grant;
            } else {
                grants.push(grant);
            }
            s.subject.grants = Some(grants);
            Ok(((), true))
        })
    }

    pub fn receive_chat(&mut self, input: ChatInput, clock: &impl Clock) -> Result<bool> {
        if input.text.len() > 16 * 1024
            || input.display.chars().count() > 128
            || input.speaker.len() > 200
            || input.id.len() > 512
        {
            return Err(Error::InvalidEvent.into());
        }
        let media = input.attachment.as_deref().map(inspect).transpose()?;
        self.change(clock, "chat_observe", |tx, s, at| {
            s.active()?;
            if s.subject.grant(&input.scope).is_none() {
                return Err(Error::Scope.into());
            }
            if let (Some(m), Some(bytes)) = (&media, &input.attachment) {
                let inserted = tx.execute(
                    "INSERT OR IGNORE INTO chat_media VALUES (?1,?2,?3,?4)",
                    params![
                        serde_json::to_string(&input.scope)?,
                        m.digest,
                        m.mime,
                        bytes
                    ],
                )?;
                if inserted > 0 {
                    if let Some(a) = &mut s.attention {
                        a.charge_bytes(&input.scope, m.bytes)?;
                    }
                }
            }
            let old = s.event(&input.id);
            let platform_time = input
                .platform_time
                .or_else(|| old.and_then(|e| e.platform_time))
                .or(Some(at));
            let deadline = old
                .and_then(|e| match &e.kind {
                    EventKind::Message { deadline, .. } => Some(*deadline),
                    _ => None,
                })
                .unwrap_or(at.saturating_add(180_000));
            let e = Event {
                version: crate::EVENT_VERSION,
                id: input.id,
                scope: input.scope,
                speaker: input.speaker,
                platform_time,
                text: input.text,
                kind: EventKind::Message {
                    display: input.display,
                    addressed: input.addressed,
                    deadline,
                    media,
                },
            };
            let changed = Self::observe_tx(tx, s, e, at)?;
            Ok((changed, changed))
        })
    }

    pub fn chat_media(&self, scope: &Scope, digest: &str) -> Result<Option<(String, Vec<u8>)>> {
        let s = self.snapshot()?;
        if s.subject.grant(scope).is_none() {
            return Err(Error::Scope.into());
        }
        let row = self
            .connection
            .query_row(
                "SELECT mime,data FROM chat_media WHERE scope=?1 AND digest=?2",
                params![serde_json::to_string(scope)?, digest],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row)
    }
}
