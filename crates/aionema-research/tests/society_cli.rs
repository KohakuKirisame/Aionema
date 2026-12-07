//! Cross-process recovery and stop contracts for the real-time, synthetic-only runner.
use serde_json::Value;
use std::{
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const EXE: &str = env!("CARGO_BIN_EXE_aionema-society");
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn status(path: &Path) -> Option<Value> {
    let obj = Command::new(EXE)
        .arg("--soak-status")
        .arg(path)
        .output()
        .unwrap();
    if !obj.status.success() {
        return None;
    }
    serde_json::from_slice(&obj.stdout).ok()
}
fn until(path: &Path, f: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        if let Some(v) = status(path).filter(|v| f(v)) {
            return v;
        }
        std::thread::sleep(Duration::from_millis(35));
    }
    panic!(
        "experiment did not reach expected state: {:?}",
        status(path)
    )
}
#[test]
fn an_interrupted_paced_run_keeps_its_lives_fences_old_leases_and_obeys_stop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("observatory");
    let mut first = Running(
        Command::new(EXE)
            .arg("--soak")
            .arg(&path)
            .args(["--duration-seconds", "60", "--cycle-seconds", "1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let initial = until(&path, |v| {
        v["inflight_cycles"] == 1 && v["life_ids"].is_array()
    });
    let duplicate = Command::new(EXE)
        .arg("--soak-resume")
        .arg(&path)
        .output()
        .unwrap();
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("another runner"));
    until(&path, |v| v["inflight_cycles"] == 1);
    first.0.kill().unwrap();
    first.0.wait().unwrap();
    let mut recovered = Running(
        Command::new(EXE)
            .arg("--soak-resume")
            .arg(&path)
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let running = until(&path, |v| {
        v["launches"] == 2
            && v["interrupted_cycles"].as_u64().unwrap_or(0) > 0
            && v["completed_cycles"].as_u64().unwrap_or(0) > 0
    });
    assert_eq!(running["life_ids"], initial["life_ids"]);
    let stop = Command::new(EXE)
        .arg("--soak-stop")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        stop.status.success(),
        "{}",
        String::from_utf8_lossy(&stop.stderr)
    );
    assert!(recovered.0.wait().unwrap().success());
    let stopped = status(&path).unwrap();
    assert_eq!(stopped["phase"], "stopped");
    assert_eq!(stopped["life_ids"], initial["life_ids"]);
    assert_eq!(stopped["uninterrupted_window_observed"], false);
    let reopened = Command::new(EXE)
        .arg("--soak-resume")
        .arg(path)
        .output()
        .unwrap();
    assert!(reopened.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&reopened.stdout).unwrap(),
        stopped
    );
}
