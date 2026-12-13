use dotenv::dotenv;
use futures::stream;
use influxdb2::models::data_point::DataPoint;
use influxdb2::models::data_point::DataPointError;
use influxdb2::{BuildError, Client, ClientBuilder, RequestError};
use log::{error, trace};
use power_uavfuzz_shared::PowerEvent;
use rpm_uavfuzz_shared::RpmEvent;
use std::collections::VecDeque;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::{Mutex, Notify};
use tokio_util::sync::CancellationToken;
use url::{ParseError, Url};

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("Fatal error.")]
    FatalError,
    #[error("Environment variable `{name}` error: {source}")]
    EnvVariableError {
        name: String,
        #[source]
        source: std::env::VarError,
    },
    #[error(transparent)]
    DataPointError(#[from] DataPointError),
    #[error(transparent)]
    RequestError(#[from] RequestError),
    #[error(transparent)]
    UrlParseError(#[from] ParseError),
    #[error(transparent)]
    DatabaseBuildError(#[from] BuildError),
    #[error(transparent)]
    ReceiveError(#[from] tokio::sync::broadcast::error::RecvError),
    #[error("Watch channel for events has been closed")]
    WatchChannelClosedError,
}

const QUEUE_SIZE: usize = 600;

/// An event that can be persisted as an InfluxDB point.
///
/// Implemented for both telemetry event types so the buffering, health-check and flush logic below exists once rather than per measurement.
pub trait Measurement: Clone + Debug + Send + 'static {
    /// InfluxDB measurement name. 
    /// Distinct names keep both streams in one bucket without colliding.
    const NAME: &'static str;

    fn to_data_point(&self) -> Result<DataPoint, DataPointError>;
}

impl Measurement for RpmEvent {
    const NAME: &'static str = "rpm";

    fn to_data_point(&self) -> Result<DataPoint, DataPointError> {
        match *self {
            RpmEvent::Read {
                m1,
                m2,
                m3,
                m4,
                timestamp,
            } => DataPoint::builder(Self::NAME)
                .field("m1", m1 as f64)
                .field("m2", m2 as f64)
                .field("m3", m3 as f64)
                .field("m4", m4 as f64)
                .timestamp(timestamp)
                .build(),
        }
    }
}

impl Measurement for PowerEvent {
    const NAME: &'static str = "power";

    fn to_data_point(&self) -> Result<DataPoint, DataPointError> {
        match *self {
            PowerEvent::Read {
                voltage_v,
                current_a,
                power_w,
                timestamp,
            } => DataPoint::builder(Self::NAME)
                .field("voltage_v", voltage_v as f64)
                .field("current_a", current_a as f64)
                .field("power_w", power_w as f64)
                .timestamp(timestamp)
                .build(),
        }
    }
}

/// Buffered InfluxDB writer for one measurement type.
#[derive(Debug)]
pub struct Store<T: Measurement> {
    client: Client,
    bucket: String,
    _marker: PhantomData<fn() -> T>,
}

/// Both stores share an implementation; only the trait impl above differs.
pub type RpmStore = Store<RpmEvent>;
pub type PowerStore = Store<PowerEvent>;

impl<T: Measurement> Store<T> {
    pub fn new(bucket: String, host: String, org: String) -> Result<Self, StorageError> {
        dotenv().ok();
        // Get the authentication token
        let authtoken = std::env::var("authToken").map_err(|e| StorageError::EnvVariableError {
            name: "authToken".into(),
            source: e,
        })?;

        trace!(
            "Attempting to connect to the {} storage client on host={} for organisation={} with bucket {}.",
            T::NAME,
            host,
            org,
            bucket
        );
        // Preparsing url since influxdb2 crate decided to leave panic inside
        Url::parse(&host)?;
        // Build new client
        let client = ClientBuilder::new(host, org, authtoken).build()?;
        trace!("Successfully connected to the {} storage", T::NAME);
        Ok(Self {
            client,
            bucket,
            _marker: PhantomData,
        })
    }

    pub async fn start(
        &self,
        mut rx: tokio::sync::broadcast::Receiver<T>,
        cancel: CancellationToken,
    ) -> Result<(), StorageError> {
        // Shared buffer and notify for writer task
        let buffer = Arc::new(Mutex::new(VecDeque::<DataPoint>::with_capacity(QUEUE_SIZE)));
        let notify = Arc::new(Notify::new());

        // Clone only the fields needed for the writer task
        let client = self.client.clone();
        let bucket = self.bucket.clone();
        let writer_buffer = buffer.clone();
        let writer_notify = notify.clone();
        let writer_cancel = cancel.clone();

        // Writer task
        let writer = tokio::spawn(attempt_write(
            client,
            bucket,
            writer_buffer,
            writer_cancel,
            writer_notify,
        ));

        // Main loop for writing the measurements to InfluxDB
        loop {
            tokio::select! {
                event = rx.recv() => {
                    let event = match event {
                        Ok(e) => e,
                        // A lagging receiver is recoverable:
                        // We lost samples, but the stream itself is still alive.
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            error!("{} storage lagged behind, dropped {n} event(s).", T::NAME);
                            continue;
                        }
                        Err(e) => return Err(e.into()),
                    };

                    let point = event.to_data_point()?;
                    trace!("Attempting to write {}: {event:?}", T::NAME);

                    // Add to buffer, drop oldest if full
                    {
                        let mut guard = buffer.lock().await;
                        let l = guard.len();
                        trace!("{} queue length {l}", T::NAME);
                        if guard.len() == QUEUE_SIZE {
                            guard.pop_front(); // drop oldest
                        }
                        guard.push_back(point);
                    }
                    notify.notify_one();
                }

                _ = cancel.cancelled() => break,
            }
        }

        notify.notify_one();
        writer.await.map_err(|_| StorageError::FatalError)?
    }
}

async fn attempt_write(
    client: Client,
    bucket: String,
    writer_buffer: Arc<Mutex<VecDeque<DataPoint>>>,
    writer_cancel: CancellationToken,
    writer_notify: Arc<Notify>,
) -> Result<(), StorageError> {
    loop {
        tokio::select! {
            // Check for shutdown
            _ = writer_cancel.cancelled() => break,
            // Gets notified when a new event is received
            _ = writer_notify.notified() => {
                // Check if the server is up before writing
                if let Err(e) = client.health().await {
                    error!("influxdb unreachable, skipping write attempt: {e}");
                    continue;
                }

                let mut guard = writer_buffer.lock().await;
                let capacity = guard.len();
                let mut points = VecDeque::with_capacity(capacity);
                // To avoid cloning the data
                std::mem::swap(&mut *guard, &mut points);
                drop(guard);

                if points.is_empty() {
                    continue;
                }

                // If we couldn't write while the server is up this is considered a fatal error
                client.write(&bucket, stream::iter(points)).await?;
                trace!("writing successful")
            }
        };
    }
    Ok(())
}

