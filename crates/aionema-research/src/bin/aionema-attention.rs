//! Compare three frozen attention policies under two identical resource budgets.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "{}",
        serde_json::to_string_pretty(&aionema_research::attention::compare()?)?
    );
    Ok(())
}
