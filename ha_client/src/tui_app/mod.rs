use color_eyre::eyre;
use tokio::sync::mpsc;

use crate::models::{HaCliMsg, UserMsg};

pub mod intercom;
pub mod tui_app;
pub use self::intercom::InterCom;
pub use self::tui_app::TuiApp;

pub async fn run_tui() -> eyre::Result<(), &'static str> {
    log::info!("Starting TUI frontend");

    let time_start = std::time::Instant::now();

    let (tui_com_tx, tui_com_rx) = mpsc::channel::<UserMsg>(10);
    let (com_tui_tx, com_tui_rx) = mpsc::channel::<HaCliMsg>(100);

    let mut com = InterCom::new(tui_com_rx, com_tui_tx, time_start.clone());
    let mut app = TuiApp::new(com_tui_rx, tui_com_tx, time_start);

    tokio::select! {
        _ = app.run() => {
            log::info!("TUI app exited. InterCom task will be aborted.");
        }

        _ = com.run() => {
            log::info!("InterCom exited. TUI will be stopped.");
        }
    }

    log::info!("TUI frontend shutdown complete.");
    Ok(())
}
