use clap::Parser;
use log::trace;
use std::path::PathBuf;
use thiserror::Error;

pub struct Cli {
    name: String,
    version: String,
    parser: CliParser,
}

// NOTE: We cannot use the default version cmd, because this will only output the version of the CLI lib.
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
    version: bool,

    /// Set the serial device
    #[arg(
        short = 'd',
        long,
        value_name = "DEV",
        help = "Set the Pico device",
        required_unless_present = "version"
    )]
    device: Option<PathBuf>,

    /// Set the baud rate
    #[arg(
        short = 'b',
        long,
        value_name = "BAUD",
        help = "Set the baud rate",
        required_unless_present = "version"
    )]
    baud_rate: Option<u32>,

    /// Set the socket path to use for streaming power telemetry
    #[arg(
        short = 'p',
        long,
        value_name = "POW_SOCK",
        help = "Set the socket path for streaming power telemetry",
        required_unless_present = "version"
    )]
    power_socket: Option<PathBuf>,

    /// Set the socket path to use for streaming RPM telemetry
    #[arg(
        short = 'r',
        long,
        value_name = "RPM_SOCK",
        help = "Set the socket path for streaming RPM telemetry",
        required_unless_present = "version"
    )]
    rpm_socket: Option<PathBuf>,

    /// Set the host for the database
    #[arg(
        short = 'H',
        long,
        value_name = "HOST",
        help = "Set the host for the database",
        required_unless_present = "version"
    )]
    host: Option<String>,

    /// Set the organisation for the database
    #[arg(
        short = 'o',
        long,
        value_name = "ORG",
        help = "Set the organisation for the database",
        required_unless_present = "version"
    )]
    org: Option<String>,

    /// Set the bucket to write to in the database
    #[arg(
        short = 'B',
        long,
        value_name = "BUCKET",
        help = "Set the bucket to write to in the database",
        required_unless_present = "version"
    )]
    bucket: Option<String>,
}

#[derive(Error, Debug)]
pub enum CliError {
    #[error("Fatal error.")]
    FatalError,
    #[error(transparent)]
    IOError(#[from] std::io::Error),
}

impl Cli {
    pub fn new(name: String, version: String) -> Result<Self, CliError> {
        trace!("Creating new CLI instance.");
        let cli_parser = CliParser::new()?;
        let cli = Cli {
            name,
            version,
            parser: cli_parser,
        };
        Ok(cli)
    }

    pub fn start(&self) -> Result<(), CliError> {
        trace!("Starting up CLI.");
        if self.parser.version() {
            self.print_version();
        }
        Ok(())
    }

    fn print_version(&self) {
        println!("{} {}", &self.name, &self.version);
    }

    pub fn device(&self) -> Option<&PathBuf> {
        self.parser.device.as_ref()
    }

    pub fn baud_rate(&self) -> Option<u32> {
        self.parser.baud_rate
    }

    pub fn power_socket(&self) -> Option<&PathBuf> {
        self.parser.power_socket.as_ref()
    }
    pub fn rpm_socket(&self) -> Option<&PathBuf> {
        self.parser.rpm_socket.as_ref()
    }
    pub fn host(&self) -> Option<&str> {
        self.parser.host.as_deref()
    }

    pub fn org(&self) -> Option<&str> {
        self.parser.org.as_deref()
    }

    pub fn bucket(&self) -> Option<&str> {
        self.parser.bucket.as_deref()
    }
}

impl CliParser {
    pub fn new() -> Result<Self, CliError> {
        trace!("Parsing CLI arguments.");
        let cli_parser = CliParser::parse();
        trace!("Parsed CLI arguments.");
        Ok(cli_parser)
    }

    pub fn version(&self) -> bool {
        self.version
    }
}
