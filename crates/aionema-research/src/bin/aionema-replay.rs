//! Run the same published scenario through two native attention policies.

use aionema_research::star_chart;
use aionema_runtime::Gate;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scenario = star_chart::fixture();
    println!(
        "Star chart v{}  sha256={}",
        scenario.version,
        scenario.fingerprint()?
    );
    for gate in [Gate::MentionsOnly, Gate::Relevant] {
        let replay = scenario.replay(gate)?;
        println!("\n{gate:?}  life={}", replay.subject.birth().life_id);
        for trace in replay.subject.trace() {
            println!("{}", serde_json::to_string(trace)?);
        }
        for (at, event) in &replay.withheld {
            println!("Environment only  {at}  {}  undelivered", event.id);
        }
        println!("Totals {}", serde_json::to_string(&replay.totals())?);
    }
    Ok(())
}
