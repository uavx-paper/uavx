mod cli_parser;
mod interceptor_reader;
mod orchestrator;
mod runtime;

fn _pkg_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}
fn _version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn main() {
    match runtime::Runtime::new() {
        Ok(runtime) => match runtime.start(_pkg_name().to_string(), _version().to_string()) {
            Ok(_) => {}
            Err(e) => eprintln!("Error: {:?}", e),
        },
        Err(e) => eprintln!("Error: {:?}", e),
    }
}
