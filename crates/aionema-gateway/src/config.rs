//! Local operator credentials and model configuration, outside the subject archive.

use crate::HostError;
use aionema_life::Scope;
use aionema_runtime::provider::{ApiModel, Profiles};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct Settings {
    conn: Connection,
}
#[derive(Clone, Debug, Serialize)]
pub struct Operator {
    pub name: String,
    pub owner: bool,
}

fn secret() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
fn digest(s: &str) -> Vec<u8> {
    Sha256::digest(s.as_bytes()).to_vec()
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub fn private_dir(path: &Path) -> Result<(), HostError> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    Ok(())
}

impl Settings {
    pub fn path(data: &Path) -> PathBuf {
        data.join("console.db")
    }
    pub fn open(path: &Path) -> Result<Self, HostError> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys=ON;
          CREATE TABLE IF NOT EXISTS operators (name TEXT PRIMARY KEY, digest BLOB NOT NULL UNIQUE, owner INTEGER NOT NULL);
          CREATE TABLE IF NOT EXISTS sessions (digest BLOB PRIMARY KEY, name TEXT NOT NULL REFERENCES operators(name) ON DELETE CASCADE, expires INTEGER NOT NULL);
          CREATE TABLE IF NOT EXISTS profiles (name TEXT PRIMARY KEY, config TEXT NOT NULL, secret TEXT);
          CREATE TABLE IF NOT EXISTS room_models (room TEXT PRIMARY KEY, name TEXT NOT NULL REFERENCES profiles(name));
        ")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(Self { conn })
    }

    /// Issue the initial deployment credential once. The service stores only its digest.
    pub fn bootstrap(&mut self, provided: Option<&str>) -> Result<Option<String>, HostError> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM operators)", [], |r| {
            r.get::<_, bool>(0)
        })? {
            return Ok(None);
        }
        let token = provided.map(str::to_owned).unwrap_or_else(secret);
        if token.len() < 24 {
            return Err(HostError::Bad(
                "administrator tokens need at least 24 characters",
            ));
        }
        tx.execute(
            "INSERT INTO operators VALUES ('deployer',?1,1)",
            [digest(&token)],
        )?;
        tx.commit()?;
        Ok(if provided.is_none() {
            Some(token)
        } else {
            None
        })
    }
    pub fn add_admin(&self, name: &str) -> Result<String, HostError> {
        if name.trim().is_empty() || name.len() > 96 {
            return Err(HostError::Bad("invalid administrator name"));
        }
        let token = secret();
        self.conn.execute(
            "INSERT INTO operators VALUES(?1,?2,0)",
            params![name, digest(&token)],
        )?;
        Ok(token)
    }
    pub fn revoke_admin(
        &mut self,
        name: &str,
        ledger: &mut aionema_runtime::store::Ledger,
    ) -> Result<bool, HostError> {
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM operators WHERE name=?1 AND owner=0)",
            [name],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(false);
        }
        let mut query = tx.prepare("SELECT lower(hex(digest)) FROM sessions WHERE name=?1")?;
        let logins = query
            .query_map([name], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(query);
        for login in logins {
            ledger.disable_editor(
                &aionema_runtime::store::editor::EditorIdentity {
                    operator: name.into(),
                    login,
                    expected_branch: None,
                },
                None,
            )?;
        }
        ledger.revoke_research_operator(name)?;
        tx.execute("DELETE FROM operators WHERE name=?1", [name])?;
        tx.commit()?;
        Ok(true)
    }
    pub fn login(&mut self, token: &str) -> Result<(String, Operator), HostError> {
        let tx = self.conn.transaction()?;
        let op = tx
            .query_row(
                "SELECT name,owner FROM operators WHERE digest=?1",
                [digest(token)],
                |r| {
                    Ok(Operator {
                        name: r.get(0)?,
                        owner: r.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or(HostError::Unauthorized)?;
        let session = secret();
        tx.execute("DELETE FROM sessions WHERE expires<=?1", [now()])?;
        tx.execute(
            "INSERT INTO sessions VALUES(?1,?2,?3)",
            params![digest(&session), op.name, now() + 43_200_000],
        )?;
        tx.commit()?;
        Ok((session, op))
    }
    pub fn session(&self, token: &str) -> Result<Operator, HostError> {
        self.conn.query_row("SELECT o.name,o.owner FROM sessions s JOIN operators o ON s.name=o.name WHERE s.digest=?1 AND s.expires>?2",
            params![digest(token),now()],|r|Ok(Operator{name:r.get(0)?,owner:r.get(1)?})).optional()?.ok_or(HostError::Unauthorized)
    }
    pub fn logout(&self, token: &str) -> Result<(), HostError> {
        self.conn
            .execute("DELETE FROM sessions WHERE digest=?1", [digest(token)])?;
        Ok(())
    }
    pub fn profiles(&self) -> Result<Value, HostError> {
        let mut q = self.conn.prepare("SELECT room,name FROM room_models")?;
        let active = q
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<std::collections::BTreeMap<_, _>>>()?;
        let mut stmt = self
            .conn
            .prepare("SELECT name,config FROM profiles ORDER BY name")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut items = Vec::new();
        for row in rows {
            let (name, s) = row?;
            let config: Value = serde_json::from_str(&s)?;
            items.push(json!({"name":name,"provider":config["provider"],"model":config["model"],"base_url":config["base_url"],"reasoning":config["reasoning"]}));
        }
        Ok(json!({"by_room":active,"items":items}))
    }

    pub fn save_profile(
        &self,
        name: &str,
        mut config: Value,
        key: Option<String>,
    ) -> Result<(), HostError> {
        if name.trim().is_empty() || name.len() > 80 {
            return Err(HostError::Bad("invalid profile name"));
        }
        let fields = config
            .as_object_mut()
            .ok_or(HostError::Bad("expected model profile"))?;
        if fields.contains_key("api_key_env") {
            return Err(HostError::Bad(
                "environment variable access is managed by the deployer",
            ));
        }
        let has_key = key.as_ref().is_some_and(|s| !s.is_empty());
        if has_key {
            fields.insert("api_key_env".into(), json!("AIONEMA_PROFILE_SECRET"));
        }
        let profiles: Profiles = serde_json::from_value(json!({"providers":{name:&config}}))
            .map_err(|_| HostError::Bad("invalid model profile"))?;
        // Validation builds the transport. It makes no network request and never
        // reuses another profile's secret when its endpoint or model is changed.
        profiles
            .connect_with(name, vec![], |_| key.clone())
            .map_err(|_| HostError::Bad("check the model, API base and credential"))?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM room_models WHERE name=?1", [name])?;
        tx.execute("INSERT INTO profiles VALUES (?1,?2,?3) ON CONFLICT(name) DO UPDATE SET config=excluded.config,secret=excluded.secret",
            params![name,serde_json::to_string(&config)?,key.filter(|k|!k.is_empty())])?;
        tx.commit()?;
        Ok(())
    }
    pub fn select(&self, room: &str, name: Option<&str>) -> Result<(), HostError> {
        if let Some(name) = name {
            if !self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM profiles WHERE name=?1)",
                [name],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(HostError::Bad("unknown profile"));
            }
            self.conn.execute("INSERT INTO room_models VALUES(?1,?2) ON CONFLICT(room) DO UPDATE SET name=excluded.name",params![room,name])?;
        } else {
            self.conn
                .execute("DELETE FROM room_models WHERE room=?1", [room])?;
        }
        Ok(())
    }
    pub fn model(&self, scope: &Scope) -> Result<Option<ApiModel>, HostError> {
        let row: Option<(String, String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT p.name,p.config,p.secret FROM profiles p JOIN room_models s ON p.name=s.name WHERE s.room=?1",
                [crate::room_id(scope)],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((name, encoded, key)) = row else {
            return Ok(None);
        };
        let config: Value = serde_json::from_str(&encoded)?;
        let profiles: Profiles = serde_json::from_value(json!({"providers":{&name:config}}))?;
        Ok(Some(
            profiles
                .connect_with(&name, vec![scope.clone()], |_| key)
                .map_err(|_| HostError::Bad("invalid selected model profile"))?,
        ))
    }
}
