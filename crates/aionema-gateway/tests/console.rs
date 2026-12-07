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
        let mut child = Command::new(env!("CARGO_BIN_EXE_aionema"))
            .arg("serve")
            .env("AIONEMA_DATA", dir)
            .env("AIONEMA_LISTEN", "127.0.0.1:0")
            .env("AIONEMA_ADMIN_TOKEN", ADMIN)
            .env("AIONEMA_GATEWAY_TOKEN", BRIDGE)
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
        self.client
            .post(format!("{}{path}", self.url))
            .header("cookie", &self.cookie)
            .header("x-aionema-request", "console")
            .json(&body)
            .send()
            .unwrap()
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
