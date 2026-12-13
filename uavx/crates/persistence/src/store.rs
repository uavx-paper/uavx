use dotenv::dotenv;
use futures::stream;
use influxdb2::models::data_point::DataPoint;
use influxdb2::models::data_point::DataPointError;
use influxdb2::{BuildError, Client, ClientBuilder, RequestError};
use std::collections::VecDeque;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::{Mutex, Notify};
use tokio_util::sync::CancellationToken;
use tracing::{error, trace};
use url::{ParseError, Url};

use crate::InterceptorEvent;

#[derive(Debug)]
pub struct Store {
    client: Client,
    bucket: String,
}

#[derive(Error, Debug)]
pub enum StoreError {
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
    #[error("Watch channel for events has been closed.")]
    WatchChannelClosedError,
}

const QUEUE_SIZE: usize = 600;

impl Store {
    pub fn new(bucket: String, host: String, org: String) -> Result<Self, StoreError> {
        dotenv().ok();
        // Get the authentication token
        let authtoken = std::env::var("authToken").map_err(|e| StoreError::EnvVariableError {
            name: "authToken".into(),
            source: e,
        })?;

        trace!(
            "Attempting to connect to the interceptor event storage client on host '{}' for organisation '{}' with bucket '{}'.",
            host, org, bucket
        );
        // Preparsing url since influxdb2 crate decided to leave panic inside
        Url::parse(&host)?;
        // Builds new client
        let client = ClientBuilder::new(host, org, authtoken).build()?;
        trace!("Succeffuly connected to the interceptor event storage.");
        Ok(Self { client, bucket })
    }

    pub async fn start(
        &self,
        mut rpm_rx: tokio::sync::broadcast::Receiver<InterceptorEvent>,
        cancel: CancellationToken,
    ) -> Result<(), StoreError> {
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

        // Main loop for adding the events
        loop {
            tokio::select! {
                event = rpm_rx.recv() => {
                    let interceptor_event = event?;

                    trace!("Attempting writing event: {interceptor_event}");
                    let points = event_to_datapoint(&interceptor_event)?;

                    // Add to buffer, drop oldest if full
                    {
                        let mut guard = buffer.lock().await;
                        let l = guard.len();
                        trace!("Event queue length: {l}.");
                        if guard.len() == QUEUE_SIZE {
                            guard.pop_front(); // drop oldest
                        }
                        guard.push_back(points);
                    }
                    notify.notify_one();
                }

                _ = cancel.cancelled() => break,
            }
        }

        notify.notify_one();
        writer.await.map_err(|_| StoreError::FatalError)?
    }
}
/// Converts a decoded [`InterceptorEvent`] into an InfluxDB [`DataPoint`].
fn event_to_datapoint(event: &InterceptorEvent) -> Result<DataPoint, DataPointError> {
    // `stage` (received vs tampered) and `seq` are tags.
    // `seq` is a bounded u16 frame counter (wraps at 65536, so its tag cardinality can never grow past that) shared by a received frame and its tampered copy (as a tag it lets a single `pivot(rowKey:["seq"], columnKey:["stage"])` pair the two directly.
    // `fw_ts_us` (the interceptor's microsecond clock at emit time) stays a field;
    // a paired tampered−received `fw_ts_us` difference is the exact injected latency, independent of coarse host read timing.
    match *event {
        InterceptorEvent::DShot {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            m1,
            m2,
            m3,
            m4,
            timestamp,
        } => DataPoint::builder("rpm")
            .tag("stage", stage.as_tag())
            .tag("seq", seq.to_string())
            .field("fw_ts_us", fw_timestamp_us as i64)
            .field("emit_seq", emit_seq as i64)
            .field("m1", m1 as f64)
            .field("m2", m2 as f64)
            .field("m3", m3 as f64)
            .field("m4", m4 as f64)
            .timestamp(timestamp)
            .build(),
        InterceptorEvent::Crsf {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            channels,
            timestamp,
        } => {
            let mut builder = DataPoint::builder("crsf")
                .tag("stage", stage.as_tag())
                .tag("seq", seq.to_string())
                .field("fw_ts_us", fw_timestamp_us as i64)
                .field("emit_seq", emit_seq as i64);
            for (i, ch) in channels.iter().enumerate() {
                builder = builder.field(format!("channel_{i}"), *ch as i64);
            }
            builder.timestamp(timestamp).build()
        }
        InterceptorEvent::IrcTramp {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            frequency_mhz,
            power_mw,
            temperature_c,
            timestamp,
        } => DataPoint::builder("vtx")
            .tag("stage", stage.as_tag())
            .tag("seq", seq.to_string())
            .field("fw_ts_us", fw_timestamp_us as i64)
            .field("emit_seq", emit_seq as i64)
            .field("frequency_mhz", frequency_mhz as i64)
            .field("power_mw", power_mw as i64)
            .field("temperature_c", temperature_c as i64)
            .timestamp(timestamp)
            .build(),
        // Per-frame DShot events go to their own measurement so the aggregate `rpm` dashboards are untouched.
        // `port` joins the pairing key so each motor's received/tampered frames are matched independently.
        InterceptorEvent::DShotFrame {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            port,
            value,
            timestamp,
        } => DataPoint::builder("rpm_frame")
            .tag("stage", stage.as_tag())
            .tag("seq", seq.to_string())
            .tag("port", port.to_string())
            .field("fw_ts_us", fw_timestamp_us as i64)
            .field("emit_seq", emit_seq as i64)
            .field("value", value as i64)
            .timestamp(timestamp)
            .build(),
        InterceptorEvent::Ubx {
            stage,
            seq,
            fw_timestamp_us,
            emit_seq,
            fix_type,
            num_sv,
            longitude,
            latitude,
            height_mm,
            ground_speed_mm_s,
            timestamp,
        } => DataPoint::builder("gps")
            .tag("stage", stage.as_tag())
            .tag("seq", seq.to_string())
            .field("fw_ts_us", fw_timestamp_us as i64)
            .field("emit_seq", emit_seq as i64)
            .field("fix_type", fix_type as i64)
            .field("num_sv", num_sv as i64)
            .field("longitude", longitude as i64)
            .field("latitude", latitude as i64)
            .field("height_mm", height_mm as i64)
            .field("ground_speed_mm_s", ground_speed_mm_s as i64)
            .timestamp(timestamp)
            .build(),
        // Flight mode is a standalone FC telemetry reading (no received/tampered pairing).
        // `mode` is the raw CRSF string;
        // `failsafe` is a convenience boolean so a query can filter/alert on the failsafe transition directly.
        InterceptorEvent::CrsfFlightMode {
            fw_timestamp_us,
            emit_seq,
            ref mode,
            timestamp,
        } => DataPoint::builder("flightmode")
            .field("fw_ts_us", fw_timestamp_us as i64)
            .field("emit_seq", emit_seq as i64)
            .field("mode", mode.clone())
            .field("failsafe", mode.as_str() == "!FS!")
            .timestamp(timestamp)
            .build(),
    }
}

async fn attempt_write(
    client: Client,
    bucket: String,
    writer_buffer: Arc<Mutex<VecDeque<DataPoint>>>,
    writer_cancel: CancellationToken,
    writer_notify: Arc<Notify>,
) -> Result<(), StoreError> {
    loop {
        tokio::select! {
            // Check for shutdown
            _ = writer_cancel.cancelled() => break,
            // Gets notified when the new event is received
            _ = writer_notify.notified() => {
                // Check if the server is up before writing
                if let Err(e) = client.health().await {
                    error!("InfluxDB unreachable, skipping write attempt: {e}.");
                    continue;
                }

                let mut guard = writer_buffer.lock().await;
                let capacity = guard.len();
                let mut points = VecDeque::with_capacity(capacity);
                // To avoid cloning the data
                std::mem::swap(&mut *guard, &mut points);
                drop(guard);

                // If we couldn't write while the server is up this is considered fatal error
                client.write(&bucket, stream::iter(points)).await?;
                trace!("writting succefull")
            }

        };
    }
    Ok(())
}
