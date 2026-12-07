//! Replay the published scenario with fixed choices or a named HTTP model service.

use aionema_research::{Replay, star_chart};
use aionema_runtime::Gate;
use aionema_runtime::provider::Profiles;
use std::error::Error;
use std::ffi::OsString;
use std::fs::File;

const USAGE: &str = "Usage: aionema-replay [--api <providers.json> <profile>]\nWithout options: two offline policies. With --api: one Relevant run, up to four model requests, simulated delivery.";

fn print_run(gate: Gate, replay: Replay) -> Result<(), Box<dyn Error>> {
    println!("\n{gate:?}  life={}", replay.subject.birth().life_id);
    for trace in replay.subject.trace() {
        println!("{}", serde_json::to_string(trace)?);
    }
    for (at, event) in &replay.withheld {
        println!("Environment only  {at}  {}  undelivered", event.id);
    }
    println!("Totals {}", serde_json::to_string(&replay.totals())?);
    Ok(())
}

fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let scenario = star_chart::fixture();
    println!(
        "Star chart v{}  sha256={}",
        scenario.version,
        scenario.fingerprint()?
    );
    match args {
        [] => {
            for gate in [Gate::MentionsOnly, Gate::Relevant] {
                print_run(gate, scenario.replay(gate)?)?;
            }
        }
        [flag, file, name] if flag == "--api" => {
            let config: Profiles = serde_json::from_reader(File::open(file)?).map_err(|e| {
                format!(
                    "invalid provider configuration at line {}, column {}",
                    e.line(),
                    e.column()
                )
            })?;
            let mut model = config.connect(
                name.to_str().ok_or("invalid profile name")?,
                vec![star_chart::group()],
            )?;
            print_run(
                Gate::Relevant,
                scenario.replay_with_model(Gate::Relevant, &mut model)?,
            )?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            std::process::ExitCode::FAILURE
        }
    }
}
