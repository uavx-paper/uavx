use std::path::PathBuf;

use thiserror::Error;
use tracing::{info, trace};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{fmt, fmt::time::ChronoLocal};

use crate::cli_parser::{CliParser, CliParserError};
use crate::orchestrator::Orchestrator;
use crate::orchestrator::OrchestratorError;
use tokio::{
    runtime,
    signal::unix::{SignalKind, signal},
};
use tokio_util::sync::CancellationToken;

#[derive(Error, Debug)]
pub enum RuntimeError {
    #[error(transparent)]
    IOError(#[from] std::io::Error),
    #[error(transparent)]
    CliParserErr(#[from] CliParserError),
    #[error(transparent)]
    OrchestratorErr(#[from] OrchestratorError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    DecodePassthrough,
    Attack,
}

pub struct Runtime {
    cli_parser: CliParser,
}

impl Runtime {
    pub fn new() -> Result<Self, RuntimeError> {
        let cli_parser = CliParser::new()?;

        let runtime = Runtime { cli_parser };
        Ok(runtime)
    }

    pub fn start(self, name: String, version: String) -> Result<(), RuntimeError> {
        self.init_logging();

        trace!("Starting up runtime.");

        if self.cli_parser.version {
            println!("{name} {version}");
            return Ok(());
        }
        let mode = match self.cli_parser.decode_passthrough {
            true => Mode::DecodePassthrough,
            false => Mode::Attack,
        };
        let scenario_path = self.cli_parser.scenario.clone();
        let devices = crate::interceptor_reader::resolve_devices(self.cli_parser.devices.clone());

        let rt = runtime::Builder::new_multi_thread().enable_all().build()?;
        rt.block_on(self.spawn_tasks(scenario_path, mode, devices))?;
        Ok(())
    }

    async fn spawn_tasks(
        self,
        scenario_path: Option<PathBuf>,
        mode: Mode,
        devices: Vec<PathBuf>,
    ) -> Result<(), RuntimeError> {
        let runtime_cancellation_token = CancellationToken::new();
        tokio::spawn(Self::start_signal_handler(
            runtime_cancellation_token.clone(),
        ));

        // Start the orchestrator
        Orchestrator::new(scenario_path, mode, devices)?
            .start_headless(runtime_cancellation_token)
            .await?;
        Ok(())
    }
    async fn start_signal_handler(token: CancellationToken) -> Result<(), RuntimeError> {
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;

        tokio::select! {
            _ = sigterm.recv() => {
                info!("Received SIGTERM.");
            }
            _ = sigint.recv() => {
                info!("Received SIGINT.");
            }
        };
        token.cancel();

        Ok(())
    }

    fn init_logging(&self) {
        let fmt_layer = fmt::layer()
            .compact()
            .with_line_number(true)
            .with_thread_names(true)
            .with_target(true)
            .with_file(false)
            .with_timer(ChronoLocal::new("%H:%M:%S%.3f".to_string()));
        tracing_subscriber::registry()
            .with(fmt_layer)
            .with(EnvFilter::from_default_env())
            .init();
    }
}
