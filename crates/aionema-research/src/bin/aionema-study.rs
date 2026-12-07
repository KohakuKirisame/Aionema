//! Inspect or run the five-arm singing intervention on one synthetic native checkpoint.

use aionema_research::{singing::SingingStudy, star_chart};
use aionema_runtime::provider::Profiles;
use std::{error::Error, ffi::OsString, fs::File};

const USAGE: &str = "Usage: aionema-study --dry-run | --api <providers.json> <profile>\nDry run: inspect five branches without inference. API mode: 20 fresh samples, a simulated sender, and a JSON report.";
fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if matches!(args,[flag] if flag=="--help" || flag=="-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let directory = tempfile::tempdir()?;
    match args {
        [flag] if flag == "--dry-run" => {
            let mut study = SingingStudy::create(&directory.path().join("study.db"))?;
            println!("{}", serde_json::to_string_pretty(&study.preview()?)?);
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
            let study = SingingStudy::create(&directory.path().join("study.db"))?;
            println!("{}", serde_json::to_string_pretty(&study.run(&mut model)?)?);
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
