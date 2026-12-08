use tokio::io::AsyncWriteExt;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::broadcast;
use tokio::sync::mpsc::{Receiver, Sender};
use crate::models::{HaCliMsg, SocketMessage, UserMsg};
use log::{info, warn, error};

pub struct SocketCli{
    running: bool,
    cli_rx: Receiver<HaCliMsg>,
    cli_tx: Sender<UserMsg>,
    start_time: std::time::Instant,
}


impl SocketCli{
    pub fn new(
        cli_rx: Receiver<HaCliMsg>,
        cli_tx: Sender<UserMsg>,
        start_time: std::time::Instant,
    ) -> Self {
        Self {
            running: true,
            cli_rx,
            cli_tx,
            start_time,
        }
    }
    pub async fn run(&mut self){

        let socket_path = "/tmp/rust_client.sock";
        let _ = std::fs::remove_file(socket_path);

        let listener = match UnixListener::bind(socket_path) {
            Ok(l) => l,
            Err(e) => {
                error!("Failed to bind unix socket {}: {}", socket_path, e);
                return;
            }
        };
        info!("Unix socket listening at {}", socket_path);

        let (tx, _rx) = broadcast::channel::<HaCliMsg>(128);

        while self.running{
            tokio::select!{
                Some(msg) = self.cli_rx.recv() => {
                    // Broadcast outgoing daemon messages to all connected TUIs.
                    let _ = tx.send(msg);
                }

                Ok((stream, _addr)) = listener.accept() => {
                    info!("TUI client connected to unix socket");
                    let rx_clone = tx.subscribe();
                    let cli_tx_clone = self.cli_tx.clone();
                    let start_time = self.start_time;

                    tokio::spawn(async move {
                        client_handler(stream, rx_clone, cli_tx_clone, start_time).await;
                    });
                }
            }
        }
    }

}

async fn client_handler(
    stream: UnixStream,
    mut rx: broadcast::Receiver<HaCliMsg>,
    tx: Sender<UserMsg>,
    start_time: std::time::Instant,
) {
    let (mut reader, mut writer) = stream.into_split();

    // Send a small hello/debug line so the TUI log shows connection status immediately.
    let hello = HaCliMsg::DEBUG(format!(
        "{:>6}ms [INFO-DAEMON] TUI verbunden (Socket-Session gestartet)",
        start_time.elapsed().as_millis()
    ));
    let _ = write_framed(&mut writer, &SocketMessage::HaData(hello)).await;

    let mut write_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    let sock_msg = SocketMessage::HaData(msg);
                    if write_framed(&mut writer, &sock_msg).await.is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    warn!("TUI client lagged behind and missed {} messages", n);
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let mut read_task = tokio::spawn(async move {
        let mut buffer = [0u8; 8192];
        let mut pending: Vec<u8> = Vec::new();
        loop {
            let read_ready_result = reader.readable().await;
            if read_ready_result.is_err() {
                return;
            }
            loop {
                match reader.try_read(&mut buffer) {
                    Ok(0) => {
                        info!("TUI client disconnected");
                        return;
                    }
                    Ok(n) => {
                        pending.extend_from_slice(&buffer[..n]);
                        drain_incoming_frames(&mut pending, &tx);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        break;
                    }
                    Err(_) => {
                        return;
                    }
                }
            }
        }
    });

    tokio::select! {
        _ = &mut read_task => write_task.abort(),
        _ = &mut write_task => read_task.abort(),
    }

    info!("TUI client handler finished.");
}

async fn write_framed(
    writer: &mut tokio::net::unix::OwnedWriteHalf,
    msg: &SocketMessage,
) -> Result<(), ()> {
    let payload = postcard::to_allocvec(msg).map_err(|e| {
        error!("Fehler beim Serialisieren mit Postcard: {}", e);
    })?;
    let len = (payload.len() as u32).to_le_bytes();
    writer.write_all(&len).await.map_err(|_| ())?;
    writer.write_all(&payload).await.map_err(|_| ())?;
    Ok(())
}

fn drain_incoming_frames(pending: &mut Vec<u8>, tx: &Sender<UserMsg>) {
    loop {
        if pending.len() < 4 {
            return;
        }
        let frame_len = u32::from_le_bytes([pending[0], pending[1], pending[2], pending[3]]) as usize;
        if frame_len > 8 * 1024 * 1024 {
            warn!("Invalid incoming frame length {} bytes, dropping buffer", frame_len);
            pending.clear();
            return;
        }
        if pending.len() < 4 + frame_len {
            return;
        }

        let payload: Vec<u8> = pending[4..4 + frame_len].to_vec();
        pending.drain(0..4 + frame_len);

        match postcard::from_bytes::<SocketMessage>(&payload) {
            Ok(SocketMessage::UserAction(data)) => {
                let _ = tx.try_send(data);
            }
            Ok(SocketMessage::HaData(_)) => {
                warn!("Received unexpected HaData from TUI client");
            }
            Err(e) => {
                warn!("Failed to decode framed socket message from TUI ({} bytes): {}", frame_len, e);
            }
        }
    }
}
