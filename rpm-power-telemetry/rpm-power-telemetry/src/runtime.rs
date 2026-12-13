use cli::cli::{Cli, CliError};
use futures::TryFutureExt;
use log::{error, info, trace};
use persistence::store::{PowerStore, RpmStore, StorageError};
use power_uavfuzz_shared::PowerEvent;
use rpc::rpc::{RpcServer, RpcServerError};
use rpm_uavfuzz_shared::RpmEvent;
use telemetry::telemetry::{TelemetryError, TelemetryReader};
use thiserror::Error;
use tokio::{
    runtime,
    signal::unix::{SignalKind, signal},
    sync::broadcast,
    task::JoinSet,
};
use tokio_util::sync::CancellationToken;

#[derive(Error, Debug)]
pub enum RuntimeError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error("Missing CLI argument '{argument}'.")]
    MissingCliArgument { argument: String },
    #[error(transparent)]
    TelemetryErr(#[from] TelemetryError),
    // One error type covers both stores: they share an implementation and differ only in the `Measurement` impl.
    #[error(transparent)]
    StorageErr(#[from] StorageError),
    #[error(transparent)]
    CliErr(#[from] CliError),
    #[error(transparent)]
    TaskJoinErr(#[from] tokio::task::JoinError),
    #[error(transparent)]
    RpcServerErr(#[from] RpcServerError),
    #[error("Thread panicked.")]
    ThreadPanic,
}

pub struct Runtime {}

impl From<Box<dyn std::any::Any + Send>> for RuntimeError {
    fn from(_: Box<dyn std::any::Any + Send>) -> Self {
        RuntimeError::ThreadPanic
    }
}

impl Runtime {
    pub fn new() -> Result<Self, RuntimeError> {
        trace!("Creating new runtime instance.");
        Ok(Runtime {})
    }

    pub fn start(self, name: String, version: String) -> Result<(), RuntimeError> {
        trace!("Starting up runtime.");
        let rt = runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        rt.block_on(self.run(name, version))?;
        Ok(())
    }

    async fn run(self, name: String, version: String) -> Result<(), RuntimeError> {
        // First, we start the CLI
        let cli = Cli::new(name, version)?;
        cli.start()?;

        let serial_device = cli
            .device()
            .ok_or_else(|| RuntimeError::MissingCliArgument {
                argument: "device".into(),
            })?;
        let baud_rate = cli
            .baud_rate()
            .ok_or_else(|| RuntimeError::MissingCliArgument {
                argument: "baud-rate".into(),
            })?;
        let rpm_socket = cli
            .rpm_socket()
            .ok_or_else(|| RuntimeError::MissingCliArgument {
                argument: "socket".into(),
            })?;
        let power_socket = cli
            .power_socket()
            .ok_or_else(|| RuntimeError::MissingCliArgument {
                argument: "power-socket".into(),
            })?;
        let host = cli.host().ok_or_else(|| RuntimeError::MissingCliArgument {
            argument: "host".into(),
        })?;
        let org = cli.org().ok_or_else(|| RuntimeError::MissingCliArgument {
            argument: "org".into(),
        })?;
        let bucket = cli
            .bucket()
            .ok_or_else(|| RuntimeError::MissingCliArgument {
                argument: "bucket".into(),
            })?;

        let mut set = JoinSet::<Result<(), RuntimeError>>::new();
        let cancel = CancellationToken::new();

        // One reader, two fan-out channels.
        // Both stores and both RPC servers subscribe before the reader starts, so no events are missed.
        let (rpm_tx, _) = broadcast::channel::<RpmEvent>(1024);
        let (power_tx, _) = broadcast::channel::<PowerEvent>(1024);
        let rpm_store_rx = rpm_tx.subscribe();
        let rpm_rpc_rx = rpm_tx.subscribe();
        let power_store_rx = power_tx.subscribe();
        let power_rpc_rx = power_tx.subscribe();

        // RPM storage
        set.spawn(
            {
                let store_cancel = cancel.clone();
                let bucket = bucket.to_owned();
                let host = host.to_owned();
                let org = org.to_owned();
                async move {
                    async {
                        let store = RpmStore::new(bucket, host, org)?;
                        store.start(rpm_store_rx, store_cancel.clone()).await
                    }
                    .await
                }
            }
            .map_err(|e: StorageError| e.into()),
        );

        // Power storage
        set.spawn(
            {
                let store_cancel = cancel.clone();
                let bucket = bucket.to_owned();
                let host = host.to_owned();
                let org = org.to_owned();
                async move {
                    async {
                        let store = PowerStore::new(bucket, host, org)?;
                        store.start(power_store_rx, store_cancel.clone()).await
                    }
                    .await
                }
            }
            .map_err(|e: StorageError| e.into()),
        );

        // The single serial reader.
        set.spawn(
            {
                let reader_cancel = cancel.clone();
                let device = serial_device.clone();
                async move {
                    async {
                        let reader = TelemetryReader::new(device, baud_rate, rpm_tx, power_tx)?;
                        reader.start(reader_cancel.clone()).await
                    }
                    .await
                }
            }
            .map_err(|e: TelemetryError| e.into()),
        );

        // RPC: one socket per event type, so existing consumers keep their wire format
        set.spawn(
            {
                let rpc_cancel = cancel.clone();
                let socket = rpm_socket.clone();
                async move {
                    RpcServer::new(socket)
                        .start(rpm_rpc_rx, rpc_cancel.clone())
                        .await
                }
            }
            .map_err(|e: RpcServerError| e.into()),
        );

        set.spawn(
            {
                let rpc_cancel = cancel.clone();
                let socket = power_socket.clone();
                async move {
                    RpcServer::new(socket)
                        .start(power_rpc_rx, rpc_cancel.clone())
                        .await
                }
            }
            .map_err(|e: RpcServerError| e.into()),
        );

        set.spawn(Self::wait_for_signal());

        // As soon as the first task finishes (cleanly or not), tell the others to wind down, 
        // but keep draining the set so every task gets the chance to shut down gracefully instead of being dropped mid-write.
        let mut first_error: Option<RuntimeError> = None;
        while let Some(res) = set.join_next().await {
            cancel.cancel();
            match res {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    error!("Task terminated with an error: {e}");
                    first_error.get_or_insert(e);
                }
                Err(e) => {
                    error!("Task failed to join: {e}");
                    first_error.get_or_insert(e.into());
                }
            }
        }

        self.clean_up()?;

        match first_error {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    async fn wait_for_signal() -> Result<(), RuntimeError> {
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;

        tokio::select! {
            _ = sigterm.recv() => info!("Received SIGTERM."),
            _ = sigint.recv() => info!("Received SIGINT."),
        }

        Ok(())
    }

    fn clean_up(&self) -> Result<(), RuntimeError> {
        trace!("Cleaning up.");
        trace!("Clean up finished.");
        Ok(())
    }
}
