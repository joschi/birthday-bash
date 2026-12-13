use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use clap::Parser;
use tracing_subscriber::EnvFilter;

use birthday_bash::{
    AppConfig, OrtPoseDetector, PoseDetector, StubPoseDetector, build_app_with_assets,
    detect_join_url, resolve_startup_pin,
};

#[derive(Debug, Parser)]
#[command(name = "birthday-bash", about = "Local animated drawings party server")]
struct Cli {
    /// TCP port to bind on 0.0.0.0.
    #[arg(long, default_value_t = 8080)]
    port: u16,

    /// Directory for persisted SQLite database and Character assets.
    #[arg(long, default_value = "data")]
    data_dir: PathBuf,

    /// Directory for the pose model and starter assets.
    #[arg(long)]
    assets_dir: Option<PathBuf>,

    /// Disable the 4-digit PIN gate on /host.
    #[arg(long)]
    no_pin: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let join_url = detect_join_url(cli.port);
    let host_pin = resolve_startup_pin(cli.no_pin);

    let config = AppConfig {
        data_dir: cli.data_dir,
        join_url: join_url.clone(),
        host_pin: host_pin.clone(),
    };

    let assets_dir = cli.assets_dir.unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|directory| directory.join("assets")))
            .filter(|directory| directory.is_dir())
            .unwrap_or_else(|| PathBuf::from("assets"))
    });
    let model = assets_dir.join("drawn_humanoid_pose.onnx");
    let pose_detector: Arc<dyn PoseDetector> = if model.try_exists()? {
        Arc::new(OrtPoseDetector::load(model)?)
    } else {
        eprintln!(
            "Pose model missing at {}. Humanoid pose detection is disabled.",
            model.display()
        );
        Arc::new(StubPoseDetector)
    };
    let app = build_app_with_assets(config, pose_detector, &assets_dir).await?;
    let addr = SocketAddr::from(([0, 0, 0, 0], cli.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!(
        "Birthday Bash server listening on http://0.0.0.0:{}",
        cli.port
    );
    println!("Players (/join): {join_url}");
    println!("Stage   (/stage): http://127.0.0.1:{}/stage", cli.port);
    match &host_pin {
        Some(pin) => println!(
            "Host    (/host): http://127.0.0.1:{}/host (PIN: {pin})",
            cli.port
        ),
        None => println!(
            "Host    (/host): http://127.0.0.1:{}/host (PIN disabled)",
            cli.port
        ),
    }

    axum::serve(listener, app).await?;
    Ok(())
}
