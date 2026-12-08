use ha_client::tui_app::{run_tui,TuiApp};
use tokio::{sync::mpsc, task::JoinHandle};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. UnixStream zu /tmp/dein.sock
    // 2. Socket-Daten deserialisieren -> in MPSC schieben
    // 3. run_tui(tui_app) aufrufen
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .init();
    log::info!("TUI frontend started...");
    

    run_tui().await;
    Ok(())
}
