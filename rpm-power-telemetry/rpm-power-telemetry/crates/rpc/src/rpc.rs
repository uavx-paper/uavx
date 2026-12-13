use log::{error, trace};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use thiserror::Error;
use tokio::io::AsyncWriteExt;
use tokio::net::UnixListener;
use tokio_util::sync::CancellationToken;

#[derive(Error, Debug)]
pub enum RpcServerError {
    #[error("Could not get parent of path {path}.")]
    FailedToGetParentPath { path: String },
    #[error(transparent)]
    IOError(#[from] std::io::Error),
    #[error(transparent)]
    TokioJoinError(#[from] tokio::task::JoinError),
    #[error(transparent)]
    ReceiveError(#[from] tokio::sync::broadcast::error::RecvError),
    #[error(transparent)]
    SerializerError(#[from] serde_json::Error),
}

pub struct RpcServer {
    socket: PathBuf,
}

impl RpcServer {
    pub fn new(socket: PathBuf) -> Self {
        RpcServer { socket }
    }

    /// Fans one event stream out to every connected subscriber as NDJSON.
    ///
    /// Generic over the event type so RPM and power each get their own socket without duplicating this implementation.
    /// Keeping them on separate sockets preserves the existing wire format.
    pub async fn start<T>(
        self,
        mut rx: tokio::sync::broadcast::Receiver<T>,
        cancel: CancellationToken,
    ) -> Result<(), RpcServerError>
    where
        T: Clone + Serialize + Send + 'static,
    {
        trace!("Starting up event loop for the RPC server on {:?}.", self.socket);
        if self.socket.exists() {
            let _ = std::fs::remove_file(&self.socket)
                .inspect_err(|e| error!("Couldn't delete a file {:?}", e));
        }
        let listener = UnixListener::bind(&self.socket)?;

        let mut subscribers: HashMap<u64, tokio::net::unix::OwnedWriteHalf> = HashMap::new();
        let mut next_id: u64 = 0;

        loop {
            tokio::select! {
                accept = listener.accept() => {
                    trace!("Starting new connection");
                    let (stream, _) = accept?;
                    let (_read_half, write_half) = stream.into_split();
                    subscribers.insert(next_id, write_half);
                    next_id += 1;
                },

                event = rx.recv() => {
                    let event = match event {
                        Ok(e) => e,
                        // Slow subscribers must not take the server down.
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            error!("RPC server lagged behind, dropped {n} event(s).");
                            continue;
                        }
                        Err(e) => return Err(e.into()),
                    };

                    let mut json = serde_json::to_string(&event)?;
                    json.push('\n');

                    let mut dead = vec![];
                    for (&id, writer) in subscribers.iter_mut() {
                        // `write_all`: a short write would corrupt the NDJSON framing.
                        if let Err(e) = writer.write_all(json.as_bytes()).await {
                            error!("Failed to write to subscriber {id}: {e}. Dropping.");
                            dead.push(id);
                        }
                    }
                    for id in dead { subscribers.remove(&id); }
                },

                _ = cancel.cancelled() => {
                    trace!("Shutting down.");
                    break;
                }
            }
        }

        // Leave no stale socket behind for the next start-up.
        let _ = std::fs::remove_file(&self.socket);
        Ok(())
    }
}
