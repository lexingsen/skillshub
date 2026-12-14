use hub_core::settings::Config;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut home = hub_core::settings::home_dir();
    let mut port: Option<u16> = None;
    let mut web: Option<PathBuf> = None;

    let mut i = 1;
    while i + 1 < args.len() {
        match args[i].as_str() {
            "--port" => port = args[i + 1].parse().ok(),
            "--home" => home = PathBuf::from(&args[i + 1]),
            "--web" => web = Some(PathBuf::from(&args[i + 1])),
            _ => {}
        }
        i += 2;
    }

    let port = port
        .or(Config::load(&home).port)
        .unwrap_or(hub_server::DEFAULT_PORT);
    if let Err(e) = hub_server::serve(home, port, web).await {
        eprintln!("skillhub-server: {e}");
        std::process::exit(1);
    }
}
