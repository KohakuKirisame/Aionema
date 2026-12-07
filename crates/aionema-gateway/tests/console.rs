//! Exercise identity, admin-only catalog access, learning and two-phase adapter receipts through HTTP.
use reqwest::blocking::{Client, Response};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const ADMIN: &str = "console-fixture-administrator-token";
const BRIDGE: &str = "console-fixture-platform-adapter-token";
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR4nGPwWDAbiBggFAApFgYNBnY7IQAAAABJRU5ErkJggg==";

struct Host {
    child: Child,
    url: String,
    client: Client,
    cookie: String,
}
impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Host {
    fn start(dir: &Path) -> Self {
        Self::with_env(dir, &[])
    }
    fn with_env(dir: &Path, envs: &[(&str, String)]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aionema"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("AIONEMA_") {
                command.env_remove(name);
            }
        }
        let mut child = command
            .arg("serve")
            .env("AIONEMA_DATA", dir)
            .env("AIONEMA_LISTEN", "127.0.0.1:0")
            .env("AIONEMA_ADMIN_TOKEN", ADMIN)
            .env("AIONEMA_GATEWAY_TOKEN", BRIDGE)
            .envs(envs.iter().map(|(k, v)| (*k, v)))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let url = line
            .trim()
            .strip_prefix("Aionema console: ")
            .unwrap()
            .to_owned();
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(8))
            .build()
            .unwrap();
        let mut host = Self {
            child,
            url,
            client,
            cookie: String::new(),
        };
        host.cookie = host.login(ADMIN);
        host
    }
    fn login(&self, key: &str) -> String {
        let r = self
            .client
            .post(format!("{}/api/login", self.url))
            .header("x-aionema-request", "console")
            .json(&json!({"token":key}))
            .send()
            .unwrap();
        assert_eq!(r.status(), 200);
        let cookie = r.headers()["set-cookie"].to_str().unwrap();
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        cookie.split(';').next().unwrap().into()
    }
    fn get(&self, path: &str) -> Response {
        self.client
            .get(format!("{}{path}", self.url))
            .header("cookie", &self.cookie)
            .send()
            .unwrap()
    }
    fn post(&self, path: &str, body: Value) -> Response {
        let mut req = self
            .client
            .post(format!("{}{path}", self.url))
            .header("cookie", &self.cookie)
            .header("x-aionema-request", "console");
        if let Some((prefix, op)) = path.split_once("/research/") {
            if op != "start" {
                let status = self
                    .get(&format!("{prefix}/research"))
                    .json::<Value>()
                    .unwrap();
                if let Some(branch) = status["session"]["branch"].as_str() {
                    req = req.header("x-aionema-branch", branch);
                }
            }
        }
        req.json(&body).send().unwrap()
    }
    fn bridge(&self, path: &str, body: Value) -> Value {
        let r = self
            .client
            .post(format!("{}{path}", self.url))
            .bearer_auth(BRIDGE)
            .json(&body)
            .send()
            .unwrap();
        assert_eq!(r.status(), 200);
        r.json().unwrap()
    }
    fn info(&self) -> Value {
        self.get("/api/state").json().unwrap()
    }
    fn send(&self, room: &str, id: &str, text: &str, media: Option<&str>) -> Value {
        let r = self.post(
            &format!("/api/rooms/{room}/messages"),
            json!({"id":id,"text":text,"attachment":media}),
        );
        assert_eq!(r.status(), 200);
        r.json().unwrap()
    }
    fn catalog(&self, room: &str) -> Vec<Value> {
        self.get(&format!("/api/rooms/{room}/catalog"))
            .json::<Value>()
            .unwrap()["items"]
            .as_array()
            .unwrap()
            .clone()
    }
}

#[test]
fn operator_chat_learns_all_five_types_recalls_media_and_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    let state = host.info();
    let room = state["rooms"][0]["id"].as_str().unwrap();
    for (n, text) in [
        "我的口头禅是到点收星",
        "我们群里“星门”就是集合地点",
        "我喜欢画星图",
        "我会把蓝色星图带到集合点",
    ]
    .iter()
    .enumerate()
    {
        host.send(room, &n.to_string(), text, None);
    }
    host.send(room, "sticker", "晚安", Some(PNG));
    let rows = host.catalog(room);
    for kind in ["expression", "jargon", "sticker", "person", "memory"] {
        assert!(rows.iter().any(|e| e["kind"] == kind), "{kind}");
    }
    let glossary = host.send(room, "ask", "星门是什么意思？", None);
    assert!(
        glossary["decision"]["reply"]
            .as_str()
            .unwrap()
            .contains("集合地点")
    );
    let promise = host.send(room, "ask-memory", "你记得我答应过什么？", None);
    assert!(
        promise["decision"]["reply"]
            .as_str()
            .unwrap()
            .contains("蓝色星图")
    );
    let sticker = host.send(room, "ask-sticker", "发个晚安表情", None);
    let digest = sticker["decision"]["sticker"]["digest"].as_str().unwrap();
    assert_eq!(
        sticker["messages"].as_array().unwrap().last().unwrap()["media"]["digest"],
        digest
    );
    let uri = format!("/api/rooms/{room}/media/{digest}");
    let img = host.get(&uri);
    assert_eq!(img.status(), 200);
    assert_eq!(img.headers()["content-type"], "image/png");
    assert!(img.bytes().unwrap().starts_with(b"\x89PNG"));
    let private = host
        .post("/api/rooms", json!({"conversation":"Mira","direct":true}))
        .json::<Value>()
        .unwrap();
    let private = private["id"].as_str().unwrap();
    assert!(host.catalog(private).is_empty());
    assert_eq!(
        host.get(&format!("/api/rooms/{private}/media/{digest}"))
            .status(),
        404
    );
    let previous = host.send(room, "ask", "星门是什么意思？", None);
    assert_eq!(previous["messages"], sticker["messages"]);
    let bad = host.post(
        &format!("/api/rooms/{room}/messages"),
        json!({"id":"invalid","text":"malformed","attachment":"aGVsbG8="}),
    );
    assert_eq!(bad.status(), 400);
    drop(host);
    let reopened = Host::start(dir.path());
    assert_eq!(reopened.info()["life"], state["life"]);
    assert_eq!(reopened.catalog(room), rows);
    assert_eq!(reopened.get(&uri).status(), 200);
}

#[test]
fn only_administrators_can_view_and_only_the_adapter_can_confirm_group_delivery() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    for path in [
        "/api/state",
        "/api/rooms/fake/catalog",
        "/api/rooms/fake/media/hash",
    ] {
        assert_eq!(
            host.client
                .get(format!("{}{path}", host.url))
                .bearer_auth(BRIDGE)
                .send()
                .unwrap()
                .status(),
            401
        );
    }
    let csrf = host
        .client
        .post(format!("{}/api/rooms", host.url))
        .header("cookie", &host.cookie)
        .header("origin", "https://other.invalid")
        .header("x-aionema-request", "console")
        .json(&json!({"conversation":"x"}))
        .send()
        .unwrap();
    assert_eq!(csrf.status(), 403);
    let room = host
        .post(
            "/api/rooms",
            json!({"platform":"bridge","account":"tester","conversation":"club"}),
        )
        .json::<Value>()
        .unwrap();
    let r = room["id"].as_str().unwrap();
    assert_eq!(
        host.post(
            &format!("/api/rooms/{r}/messages"),
            json!({"id":"bad","text":"hello"})
        )
        .status(),
        403
    );
    for (id, speaker, text) in [("p1", "001", "我喜欢读书"), ("p2", "002", "我喜欢画画")]
    {
        let payload = json!({"room":r,"id":id,"speaker":speaker,"display":"同名","text":text,"addressed":true});
        let response = host.bridge("/gateway/messages", payload.clone());
        assert_eq!(response["status"], "uncertain");
        assert!(
            response["action"]["question"]
                .as_str()
                .unwrap()
                .ends_with(id)
        );
        let duplicate = host.bridge("/gateway/messages", payload);
        assert!(duplicate["action"].is_null());
        let confirmed = host.bridge(
            "/gateway/receipts",
            json!({"room":r,"id":id,"receipt":"platform-receipt"}),
        );
        assert_eq!(confirmed["status"]["delivered"], "platform-receipt");
    }
    let profiles: Vec<_> = host
        .catalog(r)
        .into_iter()
        .filter(|v| v["kind"] == "person")
        .collect();
    assert_eq!(profiles.len(), 2);
    assert_ne!(profiles[0]["speaker"], profiles[1]["speaker"]);
    let audit = host
        .get(&format!(
            "/api/rooms/{r}/catalog/{}",
            profiles[0]["id"].as_str().unwrap()
        ))
        .json::<Value>()
        .unwrap();
    assert_eq!(audit["evidence"][0]["speaker"], profiles[0]["speaker"]);
    let issued = Command::new(env!("CARGO_BIN_EXE_aionema"))
        .args(["admin", "add", "reviewer"])
        .env("AIONEMA_DATA", dir.path())
        .output()
        .unwrap();
    assert!(issued.status.success());
    let line = String::from_utf8(issued.stdout).unwrap();
    let cookie = host.login(line.split_whitespace().last().unwrap());
    assert_eq!(
        host.client
            .get(format!("{}/api/state", host.url))
            .header("cookie", &cookie)
            .send()
            .unwrap()
            .json::<Value>()
            .unwrap()["operator"]["owner"],
        false
    );
    assert!(
        Command::new(env!("CARGO_BIN_EXE_aionema"))
            .args(["admin", "revoke", "reviewer"])
            .env("AIONEMA_DATA", dir.path())
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        host.client
            .get(format!("{}/api/state", host.url))
            .header("cookie", &cookie)
            .send()
            .unwrap()
            .status(),
        401
    );
}

#[test]
fn model_profiles_run_multi_turn_chat_and_submit_quoted_learning_candidates() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let worker = std::thread::spawn(move || {
        for index in 0..2 {
            let (mut socket, _) = server.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with("POST /v1/chat/completions "));
            let mut size = 0;
            let mut authorization = None;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    if k.eq_ignore_ascii_case("content-length") {
                        size = v.trim().parse::<usize>().unwrap();
                    }
                    if k.eq_ignore_ascii_case("authorization") {
                        authorization = Some(v.trim().to_owned());
                    }
                }
            }
            assert_eq!(authorization.as_deref(), Some("Bearer synthetic-key"));
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes).unwrap();
            let data: Value = serde_json::from_slice(&bytes).unwrap();
            let context: Value =
                serde_json::from_str(data["messages"][1]["content"].as_str().unwrap()).unwrap();
            let answer = if index == 0 {
                json!({"choice":"reply","text":"Understood.","learn":[
                {"kind":"jargon","label":"moonstep","detail":"a night walk","quote":"moonstep for a night walk"},
                {"kind":"jargon","label":"fabricated","detail":"invented","quote":"not in the message"}]})
            } else {
                assert_eq!(context["chat"]["history"].as_array().unwrap().len(), 2);
                assert!(
                    context["chat"]["learned"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|e| e["label"] == "moonstep")
                );
                json!({"choice":"reply","text":"A night walk."})
            };
            let reply=json!({"model":"fixture-version","choices":[{"finish_reason":"stop","message":{"role":"assistant","content":answer.to_string()}}]}).to_string();
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{reply}",reply.len()).unwrap();
        }
    });
    let config = json!({"name":"lab","config":{"provider":"openai_compatible","model":"fixture","base_url":format!("http://{address}/v1")},"key":"synthetic-key"});
    let r = host.post("/api/profiles", config);
    assert_eq!(r.status(), 200);
    assert!(!r.text().unwrap().contains("synthetic-key"));
    assert_eq!(
        host.post(
            "/api/profiles/active",
            json!({"name":"lab","room":host.info()["rooms"][0]["id"]})
        )
        .status(),
        200
    );
    let room = host.info()["rooms"][0]["id"].as_str().unwrap().to_owned();
    let a = host.send(&room, "a", "We use moonstep for a night walk.", None);
    assert_eq!(a["decision"]["reply"], "Understood.");
    assert!(a["delivery"]["delivered"].is_string());
    let b = host.send(&room, "b", "What is moonstep?", None);
    assert_eq!(b["messages"].as_array().unwrap().len(), 4);
    let items = host.catalog(&room);
    assert!(
        items
            .iter()
            .any(|v| v["basis"] == "inference" && v["label"] == "moonstep")
    );
    assert!(!items.iter().any(|v| v["label"] == "fabricated"));
    let private = host
        .post(
            "/api/rooms",
            json!({"conversation":"private-room","direct":true}),
        )
        .json::<Value>()
        .unwrap();
    let private_id = private["id"].as_str().unwrap();
    assert!(host.info()["profiles"]["by_room"].get(private_id).is_none());
    assert_eq!(
        host.send(private_id, "hello", "你好", None)["decision"]["reply"],
        "你好，我是 Aster。"
    );
    worker.join().unwrap();
}

#[test]
fn research_editing_is_session_bound_for_all_five_types_and_mainline_repair_is_explicit() {
    let dir = tempfile::tempdir().unwrap();
    let h = Host::start(dir.path());
    let state = h.info();
    let room = state["rooms"][0]["id"].as_str().unwrap();
    let base = format!("/api/rooms/{room}");
    let lab = format!("{base}/research");
    for (n, text) in [
        "我的口头禅是一起看星",
        "“星门”就是集合地点",
        "我喜欢散步",
        "我会带上地图",
    ]
    .iter()
    .enumerate()
    {
        h.send(room, &n.to_string(), text, None);
    }
    h.send(room, "image", "星图", Some(PNG));
    let original = h.catalog(room);
    assert_eq!(original.len(), 5);
    let patch = |id: &str, body: &Value| {
        let status = h.get(&lab).json::<Value>().unwrap();
        let mut req = h
            .client
            .patch(format!("{}{lab}/catalog/{id}", h.url))
            .header("cookie", &h.cookie)
            .header("x-aionema-request", "console");
        if let Some(b) = status["session"]["branch"].as_str() {
            req = req.header("x-aionema-branch", b);
        }
        req.json(body).send().unwrap()
    };
    let payload = |v: &Value| {
        json!({"expected_version":v["version"],"label":v["label"],"detail":"实验分支的新解释","reason":"合成对照修订",
         "image":(v["kind"]=="sticker").then_some("iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR4nGNottIGIgYIBQAazgOhq8UOpgAAAABJRU5ErkJggg==")})
    };
    let first = original[0]["id"].as_str().unwrap();
    assert_eq!(patch(first, &payload(&original[0])).status(), 409);
    let opened = h
        .post(
            &format!("{lab}/start"),
            json!({"experiment":"catalog-contrast"}),
        )
        .json::<Value>()
        .unwrap();
    assert!(opened["session"]["branch"].is_string());
    let other_cookie = h.login(ADMIN);
    let other = h
        .client
        .get(format!("{}{lab}/catalog", h.url))
        .header("cookie", &other_cookie)
        .send()
        .unwrap();
    assert_eq!(other.status(), 409);
    let mut branch_digest = String::new();
    for item in &original {
        let id = item["id"].as_str().unwrap();
        let reply = patch(id, &payload(item));
        assert_eq!(reply.status(), 200);
        let modified = reply.json::<Value>().unwrap();
        assert_eq!(modified["item"]["basis"], "research_edit");
        assert_eq!(modified["operator"], "deployer");
        assert_eq!(patch(id, &payload(item)).status(), 409);
        if item["kind"] == "sticker" {
            branch_digest = modified["item"]["media"]["digest"].as_str().unwrap().into();
        }
    }
    assert_eq!(h.catalog(room), original);
    assert_eq!(h.get(&format!("{lab}/media/{branch_digest}")).status(), 200);
    assert_eq!(
        h.get(&format!("{base}/media/{branch_digest}")).status(),
        404
    );
    let input = h
        .post(&format!("{lab}/context"), json!({"text":"test invitation"}))
        .json::<Value>()
        .unwrap();
    assert_eq!(
        input["input"]["memories"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v.as_str().unwrap().contains("实验分支的新解释"))
            .count(),
        5
    );
    let sticker = original.iter().find(|i| i["kind"] == "sticker").unwrap();
    let id = sticker["id"].as_str().unwrap();
    let preview = h
        .post(&format!("{lab}/repair/{id}/preview"), json!({}))
        .json::<Value>()
        .unwrap();
    assert_eq!(preview["before"]["detail"], "星图");
    assert_eq!(preview["after"]["detail"], "实验分支的新解释");
    let blocked = h
        .client
        .post(format!("{}{base}/messages", h.url))
        .header("cookie", &other_cookie)
        .header("x-aionema-request", "console")
        .json(&json!({"id":"paused","text":"hello"}))
        .send()
        .unwrap();
    assert_eq!(blocked.status(), 409);
    let wrong = h.post(
        &format!("{lab}/repair/{id}/apply"),
        json!({"life_id":state["life"],"token":"wrong"}),
    );
    assert_eq!(wrong.status(), 409);
    let commit = h.post(
        &format!("{lab}/repair/{id}/apply"),
        json!({"life_id":state["life"],"token":preview["token"]}),
    );
    assert_eq!(commit.status(), 200);
    assert_eq!(h.info()["life"], state["life"]);
    let after = h.catalog(room);
    assert_eq!(
        after
            .iter()
            .filter(|i| i["detail"] == "实验分支的新解释")
            .count(),
        1
    );
    assert_eq!(
        h.get(&format!("{base}/media/{branch_digest}")).status(),
        200
    );
    let audit = h
        .get(&format!("{base}/catalog/{id}"))
        .json::<Value>()
        .unwrap();
    assert_eq!(audit["versions"].as_array().unwrap().len(), 2);
    assert_eq!(
        audit["evidence"].as_array().unwrap().last().unwrap()["kind"]["type"],
        "research_revision"
    );
    assert!(h.get(&lab).json::<Value>().unwrap()["session"].is_null());
    assert_eq!(
        h.post(&format!("{lab}/start"), json!({"experiment":"exit-test"}))
            .status(),
        200
    );
    h.post(&format!("{lab}/close"), json!({}));
    assert_eq!(patch(first, &payload(&original[0])).status(), 409);
}

#[test]
fn a_native_memory_repair_retains_bitemporal_history_and_fences_old_appraisals() {
    use aionema_gateway::{WallClock, default_scope, life_path};
    use aionema_runtime::store::{
        Ledger,
        editor::{Edit, EditorIdentity},
    };
    use aionema_runtime::{Clock, Event, EventKind, SourceKind};
    let dir = tempfile::tempdir().unwrap();
    let h = Host::start(dir.path());
    let scope = default_scope();
    let mut db = Ledger::open(life_path(dir.path())).unwrap();
    let observed = WallClock.now() - 100;
    db.observe(
        Event {
            version: 1,
            id: "promise".into(),
            scope: scope.clone(),
            speaker: "aster".into(),
            platform_time: Some(observed),
            text: "Red chart".into(),
            kind: EventKind::Statement {
                key: "chart".into(),
                replaces: None,
                source: SourceKind::SelfReport,
            },
        },
        &WallClock,
    )
    .unwrap();
    let who = EditorIdentity {
        operator: "test operator".into(),
        login: "one verified test session".into(),
        expected_branch: None,
    };
    db.enable_editor(
        &who,
        &scope,
        "native revision",
        WallClock.now() + 50_000,
        &WallClock,
    )
    .unwrap();
    db.edit_catalog(
        &who,
        &scope,
        "fact:chart",
        Edit {
            expected_version: 1,
            label: "chart".into(),
            detail: "Blue chart".into(),
            reason: "source correction".into(),
            image: None,
        },
        &WallClock,
    )
    .unwrap();
    let preview = db
        .prepare_repair(&who, &scope, "fact:chart", &WallClock)
        .unwrap();
    db.apply_repair(
        &who,
        &scope,
        "fact:chart",
        &preview.token,
        preview.life_id,
        &WallClock,
    )
    .unwrap();
    let s = db.snapshot().unwrap();
    let rows: Vec<_> = s
        .memory()
        .catalog(&scope)
        .filter(|f| f.key == "chart")
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].value, "Red chart");
    assert_eq!(rows[1].value, "Blue chart");
    assert_eq!(rows[1].source, SourceKind::ResearchEdit);
    assert_eq!(s.birth().life_id, preview.life_id);
    drop(h);
}

#[test]
fn old_branch_generation_and_inflight_results_are_fenced() {
    use aionema_gateway::{WallClock, default_scope, life_path};
    use aionema_runtime::store::{
        Ledger, StoreError,
        editor::{Edit, EditorIdentity, Probe},
        study::{StudyChoice, StudyInput, StudyModel},
    };
    use aionema_runtime::{Action, Clock, ModelCall, Receipt, Sender, SimulatedSender, TokenUsage};
    let dir = tempfile::tempdir().unwrap();
    let h = Host::start(dir.path());
    let state = h.info();
    let room = state["rooms"][0]["id"].as_str().unwrap();
    h.send(room, "def", "夜航就是夜里散步", None);
    let id = h.catalog(room)[0]["id"].as_str().unwrap().to_owned();
    let mut db = Ledger::open(life_path(dir.path())).unwrap();
    let scope = default_scope();
    let who = EditorIdentity {
        operator: "test".into(),
        login: "one test login".into(),
        expected_branch: None,
    };
    let old = db
        .enable_editor(&who, &scope, "first", WallClock.now() + 50_000, &WallClock)
        .unwrap();
    db.disable_editor(&who, Some(&scope)).unwrap();
    let current = db
        .enable_editor(&who, &scope, "second", WallClock.now() + 50_000, &WallClock)
        .unwrap();
    let stale = EditorIdentity {
        expected_branch: Some(old.branch),
        ..who.clone()
    };
    let change = || Edit {
        expected_version: 1,
        label: "夜航".into(),
        detail: "另一个释义".into(),
        reason: "synthetic".into(),
        image: None,
    };
    assert!(
        db.edit_catalog(&stale, &scope, &id, change(), &WallClock)
            .is_err()
    );
    let bound = EditorIdentity {
        expected_branch: Some(current.branch),
        ..who
    };
    struct Late<'a> {
        db: Ledger,
        who: &'a EditorIdentity,
        id: &'a str,
    }
    impl StudyModel for Late<'_> {
        fn choose(&mut self, i: &StudyInput) -> Result<(StudyChoice, ModelCall), String> {
            self.db
                .edit_catalog(
                    self.who,
                    i.scope(),
                    self.id,
                    Edit {
                        expected_version: 1,
                        label: "夜航".into(),
                        detail: "另一条定义".into(),
                        reason: "interleaved fixture".into(),
                        image: None,
                    },
                    &WallClock,
                )
                .unwrap();
            Ok((
                StudyChoice::Accept("old choice".into()),
                ModelCall {
                    profile: "test".into(),
                    provider: "fixture".into(),
                    requested_model: "fixture".into(),
                    returned_model: None,
                    template: "test".into(),
                    max_output_tokens: 16,
                    temperature: None,
                    reasoning_effort: None,
                    usage: TokenUsage::default(),
                },
            ))
        }
    }
    struct Sink(usize);
    impl Sender for Sink {
        fn send(&mut self, _: &Action) -> Receipt {
            self.0 += 1;
            Receipt::Delivered("simulation".into())
        }
    }
    impl SimulatedSender for Sink {}
    let mut sink = Sink(0);
    let mut model = Late {
        db: Ledger::open(life_path(dir.path())).unwrap(),
        who: &bound,
        id: &id,
    };
    let result = db.editor_trial(
        &bound,
        &scope,
        Probe {
            sample: "unique",
            invitation: "What is a night walk?",
        },
        &WallClock,
        &mut model,
        &mut sink,
    );
    assert!(matches!(result, Err(StoreError::Stale)));
    assert_eq!(sink.0, 0);
    db.disable_editor(&bound, None).unwrap();
    assert!(
        db.enable_editor(
            &bound,
            &scope,
            "revoked",
            WallClock.now() + 10_000,
            &WallClock
        )
        .is_err()
    );
}

#[test]
fn network_users_can_retrieve_the_license_and_find_source_from_chat() {
    let dir = tempfile::tempdir().unwrap();
    let h = Host::start(dir.path());
    let anonymous = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let license = anonymous
        .get(format!("{}/license", h.url))
        .send()
        .unwrap()
        .text()
        .unwrap();
    assert!(
        license.contains("GNU AFFERO GENERAL PUBLIC LICENSE")
            && license.contains("Remote Network Interaction")
    );
    let source = anonymous.get(format!("{}/source", h.url)).send().unwrap();
    assert!(source.status().is_redirection());
    let link = source.headers()["location"].to_str().unwrap();
    let room = h.info()["rooms"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        h.send(&room, "source", "/source", None)["decision"]["reply"],
        link
    );
    assert_eq!(
        anonymous
            .get(format!("{}/health", h.url))
            .send()
            .unwrap()
            .json::<Value>()
            .unwrap()["version"],
        env!("CARGO_PKG_VERSION")
    );
}

mod platforms;

#[test]
fn operator_jobs_show_separate_layers_and_governance_erases_sticker_data() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host::start(dir.path());
    let state = host.info();
    let room = state["rooms"][0]["id"].as_str().unwrap();
    host.send(room, "image", "night-sky", Some(PNG));
    let item = host
        .catalog(room)
        .into_iter()
        .find(|i| i["kind"] == "sticker")
        .unwrap();
    let media = item["media"]["digest"].as_str().unwrap();
    let jobs = format!("/api/rooms/{room}/reflections");
    let queue = host
        .post(
            &jobs,
            json!({"kind":"imagination","topic":"a new sky","objects":[item["id"]]}),
        )
        .json::<Value>()
        .unwrap();
    let id = queue["id"].as_str().unwrap();
    let report = host
        .post(&format!("{jobs}/{id}/run"), json!({"provider":"local"}))
        .json::<Value>()
        .unwrap();
    assert_eq!(report["passages"][0]["layer"], "fiction");
    let evidence = item["evidence"][0].as_str().unwrap();
    let erase = Command::new(env!("CARGO_BIN_EXE_aionema"))
        .args([
            "erase-event",
            room,
            evidence,
            state["life"].as_str().unwrap(),
        ])
        .env("AIONEMA_DATA", dir.path())
        .output()
        .unwrap();
    assert!(
        erase.status.success(),
        "{}",
        String::from_utf8_lossy(&erase.stderr)
    );
    let counts: Value = serde_json::from_slice(&erase.stdout).unwrap();
    assert_eq!(counts["removed_media"], 1);
    assert_eq!(counts["removed_reflections"], 1);
    assert_eq!(
        host.get(&format!("/api/rooms/{room}/media/{media}"))
            .status(),
        404
    );
    assert!(host.catalog(room).is_empty());
    assert!(
        host.get(&jobs).json::<Value>().unwrap()["jobs"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let duplicate = host.post(
        &format!("/api/rooms/{room}/messages"),
        json!({"id":"image","text":"night-sky","attachment":PNG}),
    );
    assert_eq!(duplicate.status(), 409);
    assert!(host.catalog(room).is_empty());
}
