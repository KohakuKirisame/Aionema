//! Local Aionema host and operator credential management.
use aionema_gateway::{
    HostError,
    config::Settings,
    initialize,
    web::{App, router},
};
use std::{net::SocketAddr, path::PathBuf};

const HELP: &str = "Usage: aionema serve | admin add NAME | admin revoke NAME\nAIONEMA_DATA selects the data directory. AIONEMA_LISTEN defaults to 127.0.0.1:8787.";
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(args.as_slice(),[s] if s=="--help"||s=="-h") {
        println!("{HELP}");
        return Ok(());
    }
    let data = std::env::var_os("AIONEMA_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("aionema-data"));
    match args.as_slice() {
        [] | [_] if args.is_empty() || args[0] == "serve" => {
            let supplied = std::env::var("AIONEMA_ADMIN_TOKEN").ok();
            if let Some(token) = initialize(&data, supplied.as_deref())? {
                println!("First administrator token (shown once): {token}");
            }
            let bind: SocketAddr = std::env::var("AIONEMA_LISTEN")
                .unwrap_or_else(|_| "127.0.0.1:8787".into())
                .parse()?;
            let listener = tokio::net::TcpListener::bind(bind).await?;
            println!("Aionema console: http://{}", listener.local_addr()?);
            axum::serve(
                listener,
                router(App::new(data, std::env::var("AIONEMA_GATEWAY_TOKEN").ok())?),
            )
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        }
        [cmd, op, name] if cmd == "admin" && Settings::path(&data).is_file() => {
            let mut settings = Settings::open(&Settings::path(&data))?;
            match op.as_str() {
                "add" => println!(
                    "Administrator token for {name} (shown once): {}",
                    settings.add_admin(name)?
                ),
                "revoke" => {
                    let mut ledger =
                        aionema_runtime::store::Ledger::open(aionema_gateway::life_path(&data))?;
                    if !settings.revoke_admin(name, &mut ledger)? {
                        return Err(
                            HostError::Bad("unknown administrator or protected deployer").into(),
                        );
                    }
                }
                _ => return Err(HELP.into()),
            }
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}
