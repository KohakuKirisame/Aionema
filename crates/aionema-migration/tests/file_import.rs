use aionema_life::{Audience, BirthProfile, Grant, Scope};
use aionema_memory::{
    archive::Status,
    learning::{Basis, Kind},
};
use aionema_migration::{
    export_personality, inspect, inspect_file,
    transfer::{self, Mapping, Route},
};
use aionema_runtime::{
    Clock, Gate,
    store::{Ledger, Lifecycle, archive::Decision},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Tick;
impl Clock for Tick {
    fn now(&self) -> i64 {
        1_800_000_000_000
    }
}
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}
fn room(direct: bool) -> Scope {
    Scope {
        platform: "console".into(),
        account: "local".into(),
        audience: if direct {
            Audience::Direct
        } else {
            Audience::Group
        },
        conversation: if direct { "Notebook" } else { "Observatory" }.into(),
        topic: None,
    }
}
fn birth() -> BirthProfile {
    BirthProfile {
        name: "Aster".into(),
        source: "synthetic test".into(),
        grants: [false, true]
            .map(|d| Grant {
                scope: room(d),
                can_send: true,
            })
            .to_vec(),
    }
}
fn route(d: bool) -> Route {
    let scope = room(d);
    Route {
        source_audience: scope.audience.clone(),
        to: scope,
        actors: BTreeMap::new(),
    }
}
fn setup(path: &Path) -> (Ledger, Mapping) {
    let db = Ledger::create(path, birth(), &Tick, Gate::Relevant).unwrap();
    let map = Mapping {
        life: db.snapshot().unwrap().birth().life_id,
        namespace: "synthetic-observatory".into(),
        routes: BTreeMap::from([
            ("chat/stream-notebook".into(), route(true)),
            ("chat/stream-observatory".into(), route(false)),
        ]),
        only: None,
        exclude: BTreeSet::new(),
        birth_persona: None,
    };
    (db, map)
}
fn example() -> Value {
    json!({"format":"maibot.personality","version":1,"profile":{"name":"  Observatory  ","personality":"A weather observer","behavior_style":"Wait for evidence","reply_style":"Brief","group_chat_prompt":"Group forecast","private_chat_prompts":"Private diary"}})
}
fn cli(args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_aionema-import"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn original_exporter_files_preserve_levels_images_and_private_origins() {
    let knowledge = inspect_file(&fixture("knowledge.amembundle")).unwrap();
    assert_eq!(knowledge.source.level.as_deref(), Some("knowledge"));
    assert_eq!(knowledge.entries.len(), 4);
    assert_eq!(
        knowledge
            .source
            .notes
            .iter()
            .filter(|n| n.code == "verified_vectors_unused")
            .count(),
        2
    );
    let full = inspect_file(&fixture("full.amembundle")).unwrap();
    assert_eq!(full.source.version, 1);
    assert!(
        full.entries
            .iter()
            .any(|e| e.item.category == "claim" && e.item.text == "west gate")
    );
    let file = fixture("with-image.amembundle");
    let before = std::fs::read(&file).unwrap();
    let src = inspect_file(&file).unwrap();
    assert_eq!(src.source.version, 2);
    assert_eq!(src.images.len(), 1);
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("life.db");
    let (mut db, mut map) = setup(&path);
    let before_rev = db.snapshot().unwrap().revision();
    let before_journal = db.journal().unwrap().len();
    let plan = transfer::review(&path, &src, &map, &Tick).unwrap();
    assert!(plan.isolated_replay);
    assert!(plan.omitted.is_empty());
    assert_eq!(plan.impact.results.len(), src.entries.len());
    assert_eq!(db.snapshot().unwrap().revision(), before_rev);
    assert_eq!(db.journal().unwrap().len(), before_journal);
    assert!(db.archived_events(&room(false)).unwrap().is_empty());
    assert!(transfer::apply(&path, &src, &map, "incorrect", &Tick).is_err());
    let receipt = &plan.impact.receipt;
    let saved = transfer::apply(&path, &src, &map, receipt, &Tick).unwrap();
    assert!(!saved.impact.replayed);
    let after = db.snapshot().unwrap();
    let catalog = after.catalog(&room(false));
    assert!(catalog.iter().all(|i| i.basis == Basis::Inherited));
    assert!(catalog.iter().any(|i| i.kind == Kind::Person));
    assert!(
        catalog
            .iter()
            .any(|i| i.media.is_some() && i.kind == Kind::Memory)
    );
    assert!(after.dialogue(&room(false)).is_empty());
    let private = after.catalog(&room(true));
    assert_eq!(private.len(), 1);
    let private_id = &private[0].evidence[0];
    assert!(
        db.archive_record(&room(false), private_id)
            .unwrap()
            .is_none()
    );
    assert!(
        db.archive_record(&room(true), private_id)
            .unwrap()
            .is_some()
    );
    let replay = transfer::apply(&path, &src, &map, receipt, &Tick).unwrap();
    assert!(replay.impact.replayed);
    assert_eq!(db.snapshot().unwrap().revision(), after.revision());
    let again = transfer::review(&path, &src, &map, &Tick).unwrap();
    assert!(
        again
            .impact
            .results
            .iter()
            .all(|r| r.decision == Decision::Duplicate)
    );
    let image = plan
        .impact
        .results
        .iter()
        .find(|r| r.category == "image-occurrence")
        .unwrap()
        .event
        .as_deref()
        .unwrap();
    let erased = db
        .erase_evidence(map.life, &room(false), image, &Tick)
        .unwrap();
    assert!(erased.removed_media > 0);
    assert!(db.archive_record(&room(false), image).unwrap().is_none());
    assert!(
        db.snapshot()
            .unwrap()
            .catalog(&room(false))
            .iter()
            .all(|r| r.media.is_none())
    );
    let reviewed = transfer::review(&path, &src, &map, &Tick).unwrap();
    assert_eq!(
        reviewed
            .impact
            .results
            .iter()
            .find(|r| r.category == "image-occurrence")
            .unwrap()
            .decision,
        Decision::Erased
    );
    let mut private_into_group = route(false);
    private_into_group.source_audience = Audience::Direct;
    map.routes
        .insert("chat/stream-notebook".into(), private_into_group);
    let rejected = transfer::prepare(&src, &map).unwrap();
    assert!(
        rejected
            .omitted
            .iter()
            .any(|r| r.reason == "audience_mismatch")
    );
    assert_eq!(std::fs::read(file).unwrap(), before);
}

#[test]
fn personality_round_trip_and_cli_birth_use_confirmed_staging() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("persona.json");
    let b = serde_json::to_string(&example()).unwrap();
    std::fs::write(&file, format!("\x60\x60\x60JSON\n{b}\n\x60\x60\x60")).unwrap();
    let source = cli(&["inspect", file.to_str().unwrap(), "--details"]);
    assert_eq!(source["source"]["format"], "maibot.personality");
    let key = source["objects"][0]["key"].as_str().unwrap();
    let path = tmp.path().join("life.db");
    let profile = tmp.path().join("birth.json");
    std::fs::write(&profile, serde_json::to_vec(&birth()).unwrap()).unwrap();
    let result = cli(&["init", path.to_str().unwrap(), profile.to_str().unwrap()]);
    assert_eq!(result["lifecycle"], "staged");
    assert!(
        !Command::new(env!("CARGO_BIN_EXE_aionema-import"))
            .args(["init", path.to_str().unwrap(), profile.to_str().unwrap()])
            .output()
            .unwrap()
            .status
            .success()
    );
    let map = tmp.path().join("map.json");
    std::fs::write(&map,serde_json::to_vec(&json!({"life":result["life"],"namespace":"sky","routes":{"persona-library":route(false)},"birth_persona":key})).unwrap()).unwrap();
    let args = [
        path.to_str().unwrap(),
        file.to_str().unwrap(),
        map.to_str().unwrap(),
    ];
    let plan = cli(&["plan", args[0], args[1], args[2]]);
    assert_eq!(plan["isolated_replay"], true);
    let confirmed = cli(&[
        "apply",
        args[0],
        args[1],
        args[2],
        plan["impact"]["receipt"].as_str().unwrap(),
    ]);
    let evid = confirmed["impact"]["results"][0]["event"].as_str().unwrap();
    let scope = tmp.path().join("scope.json");
    std::fs::write(&scope, serde_json::to_vec(&room(false)).unwrap()).unwrap();
    let export = cli(&["export-persona", args[0], scope.to_str().unwrap(), evid]);
    assert_eq!(export["profile"]["name"], "Observatory");
    let p = inspect("again.json", &serde_json::to_vec(&export).unwrap())
        .unwrap()
        .entries
        .remove(0)
        .item
        .persona
        .unwrap();
    assert_eq!(
        p.view(&Audience::Group, "").audience_guidance,
        "Group forecast"
    );
    assert!(
        !serde_json::to_string(&p.view(&Audience::Group, ""))
            .unwrap()
            .contains("Private diary")
    );
    assert_eq!(
        p.view(&Audience::Direct, "").audience_guidance,
        "Private diary"
    );
    assert_eq!(export_personality(&p), export);
    let mut wrong = example();
    wrong["profile"]["multiple_probability"] = json!(1.1);
    assert!(inspect("x", &serde_json::to_vec(&wrong).unwrap()).is_err());
    let mut unknown = example();
    unknown["profile"]["other"] = json!(true);
    assert!(inspect("x", &serde_json::to_vec(&unknown).unwrap()).is_err());
}
#[test]
fn unrelated_configuration_is_never_emitted_and_unjudged_slang_is_archival() {
    let config = r#"[personality]
selected_profile="Sky"
personality="current"
behavior_style="quiet"
reply_style="brief"
[[personality.profiles]]
name="Sky"
personality="saved"
behavior_style="quiet"
reply_style="brief"
group_chat_prompt="saved group"
private_chat_prompts="saved direct"
[chat.reply_style]
group_chat_prompt="current group"
private_chat_prompts="current direct"
[service]
api_key="fixture-value-must-stay-out"
"#;
    let a = inspect("bot_config.toml", config.as_bytes()).unwrap();
    assert_eq!(a.entries.len(), 2);
    assert!(
        !a.report(true)
            .to_string()
            .contains("fixture-value-must-stay-out")
    );
    assert_eq!(
        a.entries[0].item.persona.as_ref().unwrap().group_guidance,
        "current group"
    );
    let v = json!({"type":"maibot.jargon.export","version":1,"count":1,"jargons":[{"content":"Moonbell","is_jargon":false,"is_complete":false}]});
    let src = inspect("slang.json", &serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(src.entries[0].item.status, Status::Inactive);
    assert!(src.entries[0].item.metadata["is_jargon"].is_null());
}
#[test]
fn retraction_blocks_an_existing_dependent_in_the_same_batch_and_stale_reviews() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("life.db");
    let (db, mut map) = setup(&path);
    let mut src = inspect_file(&fixture("knowledge.amembundle")).unwrap();
    map.routes.remove("chat/stream-notebook");
    let first = transfer::review(&path, &src, &map, &Tick).unwrap();
    transfer::apply(&path, &src, &map, &first.impact.receipt, &Tick).unwrap();
    let old = transfer::review(&path, &src, &map, &Tick).unwrap();
    src.entries
        .iter_mut()
        .find(|e| e.item.category == "paragraph")
        .unwrap()
        .item
        .status = Status::Deleted;
    assert!(transfer::apply(&path, &src, &map, &old.impact.receipt, &Tick).is_err());
    assert!(db.snapshot().unwrap().catalog(&room(false)).len() == 1);
    let retraction = transfer::review(&path, &src, &map, &Tick).unwrap();
    assert!(
        retraction
            .impact
            .results
            .iter()
            .any(|r| r.decision == Decision::Tombstone)
    );
    assert!(
        !retraction
            .impact
            .results
            .iter()
            .any(|r| r.decision == Decision::Duplicate)
    );
    transfer::apply(&path, &src, &map, &retraction.impact.receipt, &Tick).unwrap();
    assert!(db.snapshot().unwrap().catalog(&room(false)).is_empty());
    assert_eq!(db.snapshot().unwrap().lifecycle(), Lifecycle::Staged);
}

fn zipped(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    use std::io::{Cursor, Write};
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    for (name, data) in members {
        z.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}
#[test]
fn webui_backup_only_reads_the_declared_portable_parts() {
    let config=b"[personality]\nselected_profile='Sky'\npersonality='Observer'\nbehavior_style='Quiet'\nreply_style='Brief'\n[chat.reply_style]\ngroup_chat_prompt='group'\nprivate_chat_prompts='direct'\n[service]\nsecret='private-fixture-never-import'\n".to_vec();
    let bundle = std::fs::read(fixture("knowledge.amembundle")).unwrap();
    let plugin = b"unused-plugin-fixture".to_vec();
    let manifest = json!({"format":"maibot-data-archive","format_version":1,"maibot_version":"1.4.9",
        "included":["config","data","plugins"],"parts":{"config":{"file_count":1,"total_bytes":config.len()},"data":{"file_count":1,"total_bytes":bundle.len()},"plugins":{"file_count":1,"total_bytes":plugin.len()}}});
    let mut members = vec![
        (
            "manifest.json".into(),
            serde_json::to_vec(&manifest).unwrap(),
        ),
        ("config/bot_config.toml".into(), config),
        ("data/observatory.amembundle".into(), bundle),
        ("plugins/synthetic.txt".into(), plugin),
    ];
    let report = aionema_migration::inspect_upload("snapshot.zip", &zipped(&members)).unwrap();
    assert_eq!(report.entries.len(), 5);
    assert_eq!(report.source.components.len(), 2);
    assert!(
        !report
            .report(true)
            .to_string()
            .contains("private-fixture-never-import")
    );
    assert!(
        !report
            .report(true)
            .to_string()
            .contains("unused-plugin-fixture")
    );
    let mut wrong = manifest.clone();
    wrong["parts"]["config"]["file_count"] = json!(2);
    members[0].1 = serde_json::to_vec(&wrong).unwrap();
    assert!(inspect("snapshot.zip", &zipped(&members)).is_err());
}
#[test]
fn mismatched_member_and_semantic_digests_are_rejected() {
    use std::io::{Cursor, Read};
    let bytes = std::fs::read(fixture("knowledge.amembundle")).unwrap();
    let mut bundle = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut members = vec![];
    for i in 0..bundle.len() {
        let mut f = bundle.by_index(i).unwrap();
        let mut data = vec![];
        f.read_to_end(&mut data).unwrap();
        members.push((f.name().to_owned(), data));
    }
    let i = members
        .iter()
        .position(|(name, _)| name == "knowledge.json")
        .unwrap();
    let mut knowledge: Value = serde_json::from_slice(&members[i].1).unwrap();
    knowledge["docs"][0]["passage"] = json!("A different observation.");
    members[i].1 = serde_json::to_vec(&knowledge).unwrap();
    assert!(
        inspect("old.amembundle", &zipped(&members))
            .unwrap_err()
            .to_string()
            .contains("member checksum")
    );
    let hash = aionema_migration::sha(&members[i].1);
    let sum = members
        .iter_mut()
        .find(|(name, _)| name == "checksums.json")
        .unwrap();
    let mut sums: Value = serde_json::from_slice(&sum.1).unwrap();
    sums["files"]["knowledge.json"] = json!(hash);
    sum.1 = serde_json::to_vec(&sums).unwrap();
    assert!(
        inspect("old.amembundle", &zipped(&members))
            .unwrap_err()
            .to_string()
            .contains("semantic content digest")
    );
}
