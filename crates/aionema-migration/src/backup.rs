//! Inspect a WebUI archive without restoring an installation or opening its credentials and plugins.
use super::*;
use crate::{bundle::string, portable_zip::Archive};

const PARTS: [&str; 4] = ["config", "data", "plugins", "logs"];
pub(super) fn scan(mut archive: Archive<'_>, hash: String, manifest: &Value) -> Result<Intake> {
    if manifest["format_version"] != 1 {
        return Err(bad("unsupported WebUI backup version"));
    }
    let included: Vec<String> = serde_json::from_value(manifest["included"].clone())
        .map_err(|_| bad("invalid backup parts"))?;
    let mut parts: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for p in &included {
        if !PARTS.contains(&p.as_str()) || parts.insert(p.clone(), (0, 0)).is_some() {
            return Err(bad("invalid or duplicate backup part"));
        }
    }
    let mut out = Intake::new(hash, "maibot-data-archive", 1);
    let mut keys = BTreeSet::new();
    let mut skipped = BTreeMap::<String, usize>::new();
    for (name, size) in archive.members.clone() {
        if name == "manifest.json" {
            continue;
        }
        let (part, relative) = name
            .split_once('/')
            .ok_or_else(|| bad("unexpected top-level backup file"))?;
        let stats = parts
            .get_mut(part)
            .ok_or_else(|| bad("undeclared backup part"))?;
        stats.0 += 1;
        stats.1 += size;
        let kind = if name == "config/bot_config.toml" {
            Some("persona")
        } else if part == "data" && relative.ends_with(".amembundle") {
            Some("bundle")
        } else {
            None
        };
        let Some(kind) = kind else {
            let group = match part {
                "plugins" => "plugins",
                "logs" => "logs",
                "config" => "other_config",
                _ if relative.ends_with(".db")
                    || relative.ends_with(".sqlite")
                    || relative.ends_with("-wal") =>
                {
                    "database_or_journal"
                }
                _ => "other_data",
            };
            *skipped.entry(group.into()).or_default() += 1;
            continue;
        };
        let bytes = archive.read(
            &name,
            if kind == "persona" {
                32 * 1024 * 1024
            } else {
                crate::portable_zip::MAX_MEMBER
            },
        )?;
        let child = if kind == "bundle" {
            let mut nested = Archive::open(&bytes)?;
            let child_manifest: Value =
                serde_json::from_slice(&nested.read("manifest.json", 2 * 1024 * 1024)?)?;
            if child_manifest["format"] != "a-memorix-memory-bundle" {
                return Err(bad("nested file is not a memory bundle"));
            }
            drop(nested);
            crate::bundle::scan(&bytes, sha(&bytes))?
        } else {
            crate::inspect("bot_config.toml", &bytes)?
        };
        for mut e in child.entries {
            if !keys.insert(e.item.key.clone()) {
                return Err(bad(
                    "overlapping backup inputs; inspect the constituent files separately",
                ));
            }
            if e.item.metadata.is_null() {
                e.item.metadata = json!({});
            }
            e.item.metadata["backup_member"] = json!({"path":name,"sha256":child.source.sha256});
            out.entries.push(e);
        }
        out.images.extend(child.images);
        out.source.notes.extend(child.source.notes);
        out.source.components.push(name);
    }
    for (p, (count, bytes)) in &parts {
        if manifest["parts"][p]["file_count"].as_u64() != Some(*count)
            || manifest["parts"][p]["total_bytes"].as_u64() != Some(*bytes)
        {
            return Err(bad("backup part sizes disagree with manifest"));
        }
    }
    for (part, n) in skipped {
        out.note("inventory_only", &format!("{part} ({n})"));
    }
    out.source.manifest = json!({"maibot_version":string(manifest,"maibot_version"),"included":included,"inventory":parts,"created_at":manifest["created_at"]});
    Ok(out)
}
