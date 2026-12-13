mod runtime;

fn _pkg_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}
fn _version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn main() {
    // Initialize pretty-env-logger
    pretty_env_logger::init();

    log::info!("Starting RPM-Power-Telemetry measurement service.");

    match runtime::Runtime::new() {
        Ok(runtime) => match runtime.start(_pkg_name().to_string(), _version().to_string()) {
            Ok(_) => {}
            Err(e) => eprintln!("Error: {:?}", e),
        },
        Err(e) => eprintln!("Error: {:?}", e),
    }

    log::info!("Shutting down RPM-Power-Telemetry measurement service.");
}
