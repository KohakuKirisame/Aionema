//! Run isolated reflection and compare it with a fixed recent-memory baseline.
use aionema_research::{reflection, star_chart};
use aionema_runtime::{provider::Profiles, store::reflection_rules::RuleReflector};
use std::{error::Error, ffi::OsString, fs::File};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let comparison = match args.as_slice() {
        [] => reflection::compare(&mut RuleReflector::Prioritized)?,
        [flag, file, name] if flag == "--api" => {
            let profiles: Profiles = serde_json::from_reader(File::open(file)?)
                .map_err(|_| "invalid provider configuration")?;
            reflection::compare(&mut profiles.connect(
                name.to_str().ok_or("invalid profile")?,
                vec![star_chart::group()],
            )?)?
        }
        _ => return Err(
            "usage: aionema-reflect [--api <profiles.json> <profile>] (four optional API calls)"
                .into(),
        ),
    };
    println!("{}", serde_json::to_string_pretty(&comparison)?);
    Ok(())
}
