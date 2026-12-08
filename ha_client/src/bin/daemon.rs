use ha_client::ha_client::run_ha_cli;
use tokio::net::UnixListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .init();
    log::info!("info");
    log::error!("error");
    log::warn!("warning");
    log::debug!("degub");
    run_ha_cli().await;
    Ok(())
}
