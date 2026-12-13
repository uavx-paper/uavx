use std::sync::Arc;

use power_control_shared::{Command, PowerState, Response};
use std::env;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;
use tracing::{error, info, trace};

use rppal::gpio::{Gpio, OutputPin};

struct Config {
    rpi_power_bcm_gpio_nr: u8,
    socket_path: String,
    init_gpio_max_retries: u32,
    init_gpio_retry_delay_secs: u64,
}

type SharedPin = Arc<Mutex<OutputPin>>;

fn read_env<T: std::str::FromStr>(key: &str) -> Result<T, String>
where
    T::Err: std::fmt::Display,
{
    env::var(key)
        .map_err(|_| format!("{} not set", key))?
        .parse::<T>()
        .map_err(|e| format!("Failed to parse {}: {}", key, e))
}

fn load_config() -> Result<Config, String> {
    Ok(Config {
        rpi_power_bcm_gpio_nr: read_env("RPI_POWER_BCM_GPIO_NR")?,
        socket_path: read_env("SOCKET_PATH")?,
        init_gpio_max_retries: read_env("INIT_GPIO_MAX_RETRIES")?,
        init_gpio_retry_delay_secs: read_env("INIT_GPIO_RETRY_DELAY_SECS")?,
    })
}

async fn init_with_retries(config: &Config) -> Result<OutputPin, String> {
    for attempt in 1..=config.init_gpio_max_retries {
        trace!(
            "Attempt {}/{} to initialize BCM GPIO pin {}",
            attempt, config.init_gpio_max_retries, config.rpi_power_bcm_gpio_nr
        );
        match Gpio::new()
            .and_then(|gpio| gpio.get(config.rpi_power_bcm_gpio_nr))
            .map(|p| p.into_output())
        {
            Ok(pin) => return Ok(pin),
            Err(e) => {
                error!(
                    "Attempt {}/{} failed: {}",
                    attempt, config.init_gpio_max_retries, e
                );
                if attempt < config.init_gpio_max_retries {
                    trace!("Retrying in {}s...", config.init_gpio_retry_delay_secs);
                    tokio::time::sleep(std::time::Duration::from_secs(
                        config.init_gpio_retry_delay_secs,
                    ))
                    .await;
                }
            }
        }
    }
    Err(format!(
        "Failed to initialize BCM GPIO pin {} after {} attempts.",
        config.rpi_power_bcm_gpio_nr, config.init_gpio_max_retries
    ))
}
async fn handle_client(
    stream: UnixStream,
    pin: SharedPin,
) -> Result<(), Box<dyn std::error::Error>> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut buffer = String::new();

    // Read one request per connection
    let n = reader.read_line(&mut buffer).await?;
    if n == 0 {
        return Ok(());
    }

    let response = match serde_json::from_str::<Command>(&buffer) {
        Ok(cmd) => execute_command(cmd, &pin).await,
        Err(e) => Response::err(format!("Invalid command: {}", e)),
    };

    let json = serde_json::to_string(&response)?;
    write_half.write_all(json.as_bytes()).await?;
    write_half.write_all(b"\n").await?;

    Ok(())
}
async fn execute_command(cmd: Command, pin: &SharedPin) -> Response {
    match cmd {
        Command::SetPower { state } => {
            let mut pin = pin.lock().await;

            match state {
                PowerState::On => {
                    pin.set_high();
                    Response::state(PowerState::On)
                }
                PowerState::Off => {
                    pin.set_low();
                    Response::state(PowerState::Off)
                }
            }
        }

        Command::Status => {
            let pin = pin.lock().await;

            let state = if pin.is_set_high() {
                PowerState::On
            } else {
                PowerState::Off
            };

            Response::state(state)
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), String> {
    tracing_subscriber::fmt::init();

    let config = load_config()?;

    // Ensure no stale socket remains
    let _ = std::fs::remove_file(&config.socket_path);

    // Bind IPC socket
    let listener = UnixListener::bind(&config.socket_path)
        .inspect_err(|e| error!("Could not bind IPC socket. Error: {e:?}"))
        .map_err(|e| e.to_string())?;
    info!("IPC server listening on {}", &config.socket_path);

    // Initialize GPIO pin
    let mut pin = init_with_retries(&config).await?;
    // We pull the PIN high on start up
    pin.set_high();
    info!("BCM GPIO Pin {} set high.", config.rpi_power_bcm_gpio_nr);

    // We must guard the pin because multiple clients may connect
    let shared_pin: SharedPin = Arc::new(Mutex::new(pin));

    loop {
        let (stream, _) = listener
            .accept()
            .await
            .inspect_err(|e| error!("Failed to accept new connection from client. Error: {e:?}"))
            .map_err(|e| e.to_string())?;
        let pin = shared_pin.clone();

        tokio::spawn(async move {
            if let Err(e) = handle_client(stream, pin).await {
                error!("Client error: {}", e);
            }
        });
    }
}

