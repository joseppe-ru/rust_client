use tokio::io::AsyncWriteExt;
use tokio::net::UnixStream;
use tokio::sync::mpsc::{Receiver, Sender};

use crate::models::{HaCliMsg, SocketMessage, UserMsg};

pub struct InterCom {
    running: bool,
    tui_rx: Receiver<UserMsg>,
    tui_tx: Sender<HaCliMsg>,
    sock: Option<UnixStream>,
    start_time: std::time::Instant,
}

impl InterCom {
    pub fn new(
        tui_rx: Receiver<UserMsg>,
        tui_tx: Sender<HaCliMsg>,
        start_time: std::time::Instant,
    ) -> Self {
        Self {
            running: true,
            tui_rx,
            tui_tx,
            sock: None,
            start_time,
        }
    }

    pub async fn run(&mut self) {
        let mut read_buf = [0u8; 8192];
        let mut pending: Vec<u8> = Vec::new();
        let mut reconnect_timer = tokio::time::interval(tokio::time::Duration::from_secs(1));

        self.print_debug_info("Intercom aktiv. Suche Daemon-Socket...");

        while self.running {
            tokio::select! {
                Some(msg) = self.tui_rx.recv() => {
                    if let Some(sock) = &mut self.sock {
                        let sock_msg = SocketMessage::UserAction(msg);
                        match postcard::to_allocvec(&sock_msg) {
                            Ok(payload) => {
                                let len = (payload.len() as u32).to_le_bytes();
                                if let Err(e) = sock.write_all(&len).await {
                                    self.print_debug_error(&format!("Socket Schreibfehler (len): {e}"));
                                    self.sock = None;
                                    pending.clear();
                                } else if let Err(e) = sock.write_all(&payload).await {
                                    self.print_debug_error(&format!("Socket Schreibfehler (payload): {e}"));
                                    self.sock = None;
                                    pending.clear();
                                }
                            }
                            Err(e) => {
                                self.print_debug_error(&format!("Serialisierung fehlgeschlagen: {e}"));
                            }
                        }
                    } else {
                        self.print_debug_error("Keine Verbindung zum Daemon (Socket nicht verbunden)");
                    }
                }

                read_ready_result = async {
                    if let Some(sock) = &self.sock {
                        sock.readable().await
                    } else {
                        std::future::pending().await
                    }
                } => {
                    let mut disconnected = false;
                    let mut read_err: Option<String> = None;

                    if read_ready_result.is_ok() {
                        if let Some(sock) = &self.sock {
                            loop {
                                match sock.try_read(&mut read_buf) {
                                    Ok(0) => {
                                        disconnected = true;
                                        break;
                                    }
                                    Ok(n) => {
                                        pending.extend_from_slice(&read_buf[..n]);
                                    }
                                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                        break;
                                    }
                                    Err(e) => {
                                        read_err = Some(e.to_string());
                                        break;
                                    }
                                }
                            }
                        }
                    } else {
                        read_err = Some("readable() wait failed".to_string());
                    }

                    if disconnected {
                        self.print_debug_info("Socket getrennt (Daemon beendet?)");
                        self.sock = None;
                        pending.clear();
                    } else if let Some(e) = read_err {
                        self.print_debug_error(&format!("Socket Lesefehler: {e}"));
                        self.sock = None;
                        pending.clear();
                    } else if !pending.is_empty() {
                        let mut decode_errors: Vec<String> = Vec::new();
                        drain_frames(&mut pending, &self.tui_tx, &mut decode_errors);
                        for err in decode_errors {
                            self.print_debug_error(&err);
                        }
                    }
                }

                _ = reconnect_timer.tick(), if self.sock.is_none() => {
                    match UnixStream::connect("/tmp/rust_client.sock").await {
                        Ok(stream) => {
                            self.sock = Some(stream);
                            pending.clear();
                            self.print_debug_info("Mit Daemon verbunden (/tmp/rust_client.sock)");
                        }
                        Err(e) => {
                            self.print_debug_error(&format!("Keine Verbindung zum Daemon: {e}"));
                        }
                    }
                }
            }
        }
    }

    fn print_debug_error(&mut self, msg: &str) {
        self.print_debug("ERROR", msg);
    }

    fn print_debug_info(&mut self, msg: &str) {
        self.print_debug("INFO", msg);
    }

    fn print_debug(&mut self, t: &str, s: &str) {
        let _ = self.tui_tx.try_send(HaCliMsg::DEBUG(format!(
            "{:>6}ms [{}-TUI] {}",
            self.start_time.elapsed().as_millis(),
            t,
            s
        )));
    }
}

fn drain_frames(pending: &mut Vec<u8>, tx: &Sender<HaCliMsg>, errors: &mut Vec<String>) {
    loop {
        if pending.len() < 4 {
            return;
        }
        let len = u32::from_le_bytes([pending[0], pending[1], pending[2], pending[3]]) as usize;
        if len == 0 || len > 16 * 1024 * 1024 {
            errors.push(format!("Ungültige Frame-Länge ({} bytes) – Puffer verworfen", len));
            pending.clear();
            return;
        }
        if pending.len() < 4 + len {
            return; // wait for more data
        }

        let payload: Vec<u8> = pending[4..4 + len].to_vec();
        pending.drain(0..4 + len);

        match postcard::from_bytes::<SocketMessage>(&payload) {
            Ok(SocketMessage::HaData(data)) => {
                let _ = tx.try_send(data);
            }
            Ok(SocketMessage::UserAction(_)) => {
                errors.push("Unerwarteter UserAction-Frame vom Daemon empfangen".to_string());
            }
            Err(e) => {
                errors.push(format!("Decode-Fehler (frame {} bytes): {e}", len));
                // continue; maybe next frame is still valid
            }
        }
    }
}
