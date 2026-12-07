//! Exercise durable native birth and inspection in one or two processes.

use aionema_research::{ManualClock, Step, star_chart};
use aionema_runtime::Gate;
use aionema_runtime::store::{Ledger, Lifecycle};
use std::error::Error;
use std::path::Path;

fn birth(path: &Path) -> Result<(), Box<dyn Error>> {
    let s = star_chart::fixture();
    let mut store = Ledger::create(path, s.profile, &ManualClock::at(0), Gate::Relevant)?;
    store.transition(Lifecycle::Active, &ManualClock::at(0))?;
    for (recorded, step) in [1, 4, 5].into_iter().zip(&s.steps) {
        let Step::Deliver(event) = &step.1 else {
            return Err("invalid birth fixture".into());
        };
        store.observe(event.clone(), &ManualClock::at(recorded))?;
    }
    let checkpoint = store.checkpoint()?;
    println!(
        "Born {}  checkpoint={}",
        checkpoint.birth().life_id,
        checkpoint.revision()
    );
    Ok(())
}

fn inspect(path: &Path) -> Result<(), Box<dyn Error>> {
    let store = Ledger::open(path)?;
    let snapshot = store.snapshot()?;
    println!(
        "Reopened {}  revision={}  lifecycle={:?}",
        snapshot.birth().life_id,
        snapshot.revision(),
        snapshot.lifecycle()
    );
    for known_at in [3, 5] {
        let fact = snapshot
            .memory()
            .as_of(&star_chart::group(), "chart", 2, known_at)
            .ok_or("missing star-chart evidence")?;
        println!(
            "Group chart at t=2, known at t={known_at}  v{}  {}  [{}]",
            fact.version, fact.value, fact.event
        );
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join("aster.db");
            birth(&path)?;
            inspect(&path)
        }
        [mode, path] if mode == "birth" => birth(Path::new(path)),
        [mode, path] if mode == "inspect" => inspect(Path::new(path)),
        _ => Err("usage: aionema-ledger [birth <new-database> | inspect <database>]".into()),
    }
}
