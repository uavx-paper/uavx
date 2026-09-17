use clap::Parser;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CliParserError {
    #[error(transparent)]
    IOError(#[from] std::io::Error),
}

#[derive(Parser)]
#[command(
    version,
    about,
    long_about = None,
    disable_version_flag = true,
    propagate_version = true,
)]
pub struct CliParser {
    /// Print version
    #[clap(short = 'v', short_alias = 'V', long, help = "Print version")]
    pub version: bool,

    /// Set the scenario
    #[arg(
        short, 
        long, 
        value_name = "SCN", 
        help = "Set the scenario", 
        required_unless_present_any = ["version", "decode_passthrough"],
    )]
    pub scenario: Option<PathBuf>,

    /// Set all supplied interceptors to decode-passthrough mode
    #[arg(
        short = 'd',
        short_alias = 'D',
        long,
        help = "Set all interceptors to decode passthrough mode",
        conflicts_with = "scenario"

    )]
    pub decode_passthrough: bool,

    /// Serial device(s) to read decoded interceptor telemetry from (repeatable).
    /// The frame's type byte identifies the interceptor, so ordering is irrelevant.
    /// Falls back to the comma-separated `UAVX_DEVICES` env var.
    #[arg(
        long = "device",
        value_name = "DEV",
        help = "Interceptor serial device to read decoded telemetry from (repeatable, e.g., /dev/ttyACM0)"
    )]
    pub devices: Vec<PathBuf>,
}

impl CliParser {
    pub fn new() -> Result<Self, CliParserError> {
        use clap::Parser;
        let cli_parser = CliParser::parse();
        Ok(cli_parser)
    }
}
