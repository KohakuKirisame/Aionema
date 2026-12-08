//! Run the installed CLI entry points on the same sealed database inside a directory and ZIP.
use aionema_life::Scope;
use aionema_migration::inspect_file;
use aionema_runtime::{Clock, EventKind, store::Ledger};
use serde_json::{Value, json};
use std::{
    ffi::OsStr,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const FIXTURE: &[u8] = include_bytes!("fixtures/instance-v149.zip");

struct At(i64);
impl Clock for At {
    fn now(&self) -> i64 {
        self.0
    }
}

struct Setup {
    root: tempfile::TempDir,
    custody: PathBuf,
    zip: PathBuf,
    directory: PathBuf,
    declaration: PathBuf,
    mapping: PathBuf,
    routes: Value,
}

impl Setup {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let custody = root.path().join("custody");
        let directory = root.path().join("snapshot");
        let zip = root.path().join("snapshot.zip");
        let declaration = root.path().join("source.json");
        let mapping = root.path().join("mapping.json");
        fs::create_dir(&custody).unwrap();
        fs::create_dir(&directory).unwrap();
        fs::write(&zip, FIXTURE).unwrap();
        zip::ZipArchive::new(Cursor::new(FIXTURE))
            .unwrap()
            .extract(&directory)
            .unwrap();
        let intake = inspect_file(&zip).unwrap();
        let mut routes = json!({});
        for (id, audience, name) in [(1, "group", "Group A"), (3, "direct", "Contact A")] {
            let record = intake
                .entries
                .iter()
                .find(|row| row.item.key == format!("instance/mai_messages/{id}"))
                .unwrap();
            routes[&record.origins[0].key] = json!({
                "source_audience": audience,
                "to": {"platform":"replay", "account":"test", "audience":audience,
                       "conversation":name, "topic":null}
            });
        }
        let setup = Self {
            root,
            custody,
            zip,
            directory,
            declaration,
            mapping,
            routes,
        };
        setup.declare("test deployment", "stable bot", "Test Operator", 10);
        setup.map(&[1, 2], false);
        setup
    }

    fn declare(&self, deployment: &str, source: &str, operator: &str, watermark: u64) {
        write_json(
            &self.declaration,
            &json!({"deployment":deployment, "source_id":source, "operator":operator,
                    "evidence":"Synthetic installation inventory and backup ledger",
                    "watermark":watermark}),
        );
    }

    fn map(&self, selected: &[u64], direct: bool) {
        let mut routes = self.routes.clone();
        if !direct {
            routes
                .as_object_mut()
                .unwrap()
                .retain(|_, route| route["source_audience"] == "group");
        }
        write_json(
            &self.mapping,
            &json!({"name":"Old Observer", "routes":routes,
                "only":selected.iter().map(|id| format!("instance/mai_messages/{id}")).collect::<Vec<_>>()}),
        );
    }

    fn command(&self, source: &Path, receipt: Option<&str>) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aionema-import"));
        command
            .arg(if receipt.is_some() {
                "continuity-apply"
            } else {
                "continuity-plan"
            })
            .arg(&self.custody)
            .arg(source)
            .arg(&self.declaration)
            .arg(&self.mapping);
        command.args(receipt);
        command
    }

    fn plan(&self, source: &Path) -> Value {
        success(self.command(source, None).output().unwrap())
    }

    fn apply(&self, source: &Path, plan: &Value) -> Value {
        success(
            self.command(source, plan["receipt"].as_str())
                .output()
                .unwrap(),
        )
    }

    fn alter_database(&self, sql: &str) {
        let connection = rusqlite::Connection::open(self.directory.join("data/MaiBot.db")).unwrap();
        connection.execute_batch(sql).unwrap();
    }
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

fn success(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn failure(mut command: Command, reason: &str) {
    let output = command.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.contains(reason),
        "expected rejection containing {reason:?}: {stderr}"
    );
}

fn legacy(args: &[&OsStr]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aionema-import"));
    command.args(args);
    command
}

fn decision(report: &Value, id: u64) -> &Value {
    report["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["key"] == format!("instance/mai_messages/{id}"))
        .unwrap()
}

#[test]
fn sealed_artifacts_continue_one_life_and_preserve_receipt_eligibility() {
    let setup = Setup::new();
    let plan = setup.plan(&setup.zip);
    assert!(plan["life"].is_null());
    assert_eq!(plan["new_registration"], true);
    assert_eq!(plan["advance"]["new_scopes"].as_array().unwrap().len(), 1);
    assert_eq!(fs::read_dir(&setup.custody).unwrap().count(), 0);
    assert_eq!(decision(&plan, 1)["decision"], "add");
    assert_eq!(decision(&plan, 2)["decision"], "archive");
    let registered = setup.apply(&setup.zip, &plan);
    let directory = Path::new(registered["data_directory"].as_str().unwrap());
    let ledger = Path::new(registered["ledger"].as_str().unwrap());
    assert_eq!(ledger, directory.join("life.db"));
    assert_eq!(
        directory.file_name().unwrap(),
        registered["source_key"].as_str().unwrap()
    );
    let db = Ledger::open_read_only(ledger).unwrap();
    let snapshot = db.snapshot().unwrap();
    assert!(snapshot.is_shadow());
    let scope: Scope = serde_json::from_value(decision(&plan, 1)["scope"].clone()).unwrap();
    let admitted = decision(&plan, 1)["event"].as_str().unwrap();
    assert!(matches!(
        snapshot.event(admitted).unwrap().kind,
        EventKind::Continued { .. }
    ));
    assert_eq!(snapshot.catalog(&scope).len(), 1);
    assert_eq!(db.archive_reviews(&scope).unwrap().len(), 1);
    assert!(snapshot.grants().iter().all(|grant| !grant.can_send));
    let revision = snapshot.revision();
    drop(db);

    let repeated = setup.plan(&setup.zip);
    assert_eq!(decision(&repeated, 1)["decision"], "duplicate");
    let repeated = setup.apply(&setup.zip, &repeated);
    assert_eq!(repeated["life"], registered["life"]);
    assert_eq!(repeated["replayed"], true);
    let db = Ledger::open_read_only(ledger).unwrap();
    assert_eq!(db.snapshot().unwrap().revision(), revision);
    drop(db);

    let repacked = setup.plan(&setup.directory);
    assert_eq!(
        repacked["advance"]["snapshot_sha256"],
        plan["advance"]["snapshot_sha256"]
    );
    assert_ne!(
        repacked["advance"]["source_sha256"],
        plan["advance"]["source_sha256"]
    );
    assert_eq!(
        setup.apply(&setup.directory, &repacked)["life"],
        registered["life"]
    );

    setup.alter_database(
        "CREATE TEMP TABLE message_copy AS SELECT * FROM mai_messages WHERE id=1;
        UPDATE message_copy SET id=6,message_id='m-6',received_at='2025-03-16 13:16:48.654321';
        INSERT INTO mai_messages SELECT * FROM message_copy;",
    );
    failure(setup.command(&setup.directory, None), "watermark");
    setup.declare("test deployment", "stable bot", "Second Operator", 11);
    setup.map(&[1, 2, 3, 6], true);
    let next = setup.plan(&setup.directory);
    assert_eq!(next["previous_watermark"], 10);
    assert_eq!(next["advance"]["new_scopes"].as_array().unwrap().len(), 1);
    assert_eq!(decision(&next, 6)["decision"], "add");
    assert_eq!(
        setup.apply(&setup.directory, &next)["life"],
        registered["life"]
    );
    let reopened = Ledger::open_read_only(ledger).unwrap();
    let status = reopened.continuity_status().unwrap().unwrap();
    assert_eq!(status.registration.operator, "Test Operator");
    assert_eq!(status.latest.as_ref().unwrap().operator, "Second Operator");
    assert_eq!(status.latest.as_ref().unwrap().watermark, 11);
    let snapshot = reopened.snapshot().unwrap();
    assert_eq!(snapshot.grants().len(), 2);
    assert!(snapshot.grants().iter().all(|grant| !grant.can_send));
    assert_eq!(snapshot.catalog(&scope).len(), 2);

    let source_database = setup.directory.join("data/MaiBot.db");
    let sealed_at_eleven = fs::read(&source_database).unwrap();
    setup.alter_database("UPDATE mai_messages SET received_at=NULL WHERE id=1;");
    setup.declare("test deployment", "stable bot", "Another Operator", 12);
    let conflict = setup.plan(&setup.directory);
    assert_eq!(conflict["blocked"], true);
    assert_eq!(decision(&conflict, 1)["decision"], "conflict");
    failure(
        setup.command(&setup.directory, conflict["receipt"].as_str()),
        "unresolved conflicts",
    );
    assert_eq!(reopened.continuity_status().unwrap().unwrap(), status);
    drop(reopened);
    setup.declare("test deployment", "stable bot", "Test Operator", 10);
    setup.map(&[1, 2], false);
    failure(setup.command(&setup.zip, None), "watermark");

    fs::write(&source_database, sealed_at_eleven).unwrap();
    setup.declare("test deployment", "stable bot", "Second Operator", 11);
    setup.map(&[1, 2, 3, 6], true);
    let retained = setup.plan(&setup.directory);
    let mut native = Ledger::open(ledger).unwrap();
    native
        .erase_evidence(
            snapshot.birth().life_id,
            &scope,
            admitted,
            &At(snapshot.committed_at()),
        )
        .unwrap();
    drop(native);
    failure(
        setup.command(&setup.directory, retained["receipt"].as_str()),
        "stale",
    );
    let erased = setup.plan(&setup.directory);
    assert_eq!(decision(&erased, 1)["decision"], "erased");
    setup.apply(&setup.directory, &erased);
    let native = Ledger::open_read_only(ledger).unwrap();
    assert!(native.snapshot().unwrap().event(admitted).is_none());
}

#[test]
fn concurrent_confirmation_publishes_one_life_and_stale_inputs_do_not_publish() {
    let setup = Setup::new();
    let plan = setup.plan(&setup.zip);
    let receipt = plan["receipt"].as_str().unwrap();
    let (_, digest) = receipt.split_once('.').unwrap();
    failure(
        setup.command(&setup.zip, Some(&format!("0.{digest}"))),
        "expired",
    );

    setup.declare("test deployment", "stable bot", "Mismatching Operator", 10);
    failure(setup.command(&setup.zip, Some(receipt)), "stale");
    setup.declare("test deployment", "stable bot", "Test Operator", 10);
    failure(setup.command(&setup.directory, Some(receipt)), "stale");
    assert_eq!(fs::read_dir(&setup.custody).unwrap().count(), 0);

    let mut command = setup.command(&setup.zip, Some(receipt));
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let first = command.spawn().unwrap();
    let second = command.spawn().unwrap();
    let outputs = [
        first.wait_with_output().unwrap(),
        second.wait_with_output().unwrap(),
    ];
    assert_eq!(
        outputs
            .iter()
            .filter(|output| output.status.success())
            .count(),
        1
    );
    let winner = outputs
        .into_iter()
        .find(|output| output.status.success())
        .unwrap();
    let registered = success(winner);
    let review = setup.plan(&setup.zip);
    assert_eq!(review["life"], registered["life"]);
    assert_eq!(fs::read_dir(&setup.custody).unwrap().count(), 1);
    assert_eq!(
        fs::read_dir(registered["data_directory"].as_str().unwrap())
            .unwrap()
            .count(),
        1
    );

    // Neither identical name nor identical input bytes can auto-merge another deployment.
    setup.declare("other deployment", "stable bot", "Test Operator", 10);
    let independent = setup.plan(&setup.zip);
    assert!(independent["life"].is_null());
    assert_ne!(independent["source_key"], review["source_key"]);
    assert_ne!(
        setup.apply(&setup.zip, &independent)["life"],
        review["life"]
    );
}

#[test]
fn ordinary_file_import_remains_available_but_cannot_bypass_continuity() {
    let setup = Setup::new();
    let intake = setup.plan(&setup.zip);
    let registered = setup.apply(&setup.zip, &intake);
    let ledger = Path::new(registered["ledger"].as_str().unwrap());
    let profile = setup.root.path().join("profile.json");
    let ordinary = setup.root.path().join("ordinary.db");
    let scope = decision(&intake, 1)["scope"].clone();
    write_json(
        &profile,
        &json!({"name":"Native", "source":"test", "grants":[{"scope":scope,"can_send":false}]}),
    );
    let initialized = success(
        legacy(&["init".as_ref(), ordinary.as_os_str(), profile.as_os_str()])
            .output()
            .unwrap(),
    );
    let mut mapping = json!({"life":initialized["life"], "namespace":"legacy import test"});
    let chosen: Value = serde_json::from_slice(&fs::read(&setup.mapping).unwrap()).unwrap();
    mapping["routes"] = chosen["routes"].clone();
    mapping["only"] = chosen["only"].clone();
    write_json(&setup.mapping, &mapping);
    let plan = success(
        legacy(&[
            "plan".as_ref(),
            ordinary.as_os_str(),
            setup.zip.as_os_str(),
            setup.mapping.as_os_str(),
        ])
        .output()
        .unwrap(),
    );
    let receipt = plan["impact"]["receipt"].as_str().unwrap();
    success(
        legacy(&[
            "apply".as_ref(),
            ordinary.as_os_str(),
            setup.zip.as_os_str(),
            setup.mapping.as_os_str(),
            receipt.as_ref(),
        ])
        .output()
        .unwrap(),
    );
    mapping["life"] = registered["life"].clone();
    write_json(&setup.mapping, &mapping);
    failure(
        legacy(&[
            "plan".as_ref(),
            ledger.as_os_str(),
            setup.zip.as_os_str(),
            setup.mapping.as_os_str(),
        ]),
        "continuity shadow",
    );
    failure(
        legacy(&[
            "apply".as_ref(),
            ledger.as_os_str(),
            setup.zip.as_os_str(),
            setup.mapping.as_os_str(),
            receipt.as_ref(),
        ]),
        "continuity shadow",
    );
    let persona = setup.root.path().join("persona.toml");
    fs::copy(setup.directory.join("config/bot_config.toml"), &persona).unwrap();
    setup.map(&[1], false);
    failure(setup.command(&persona, None), "sealed MaiBot instance");
}
