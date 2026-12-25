//! `kdx-daemon`: a KDX server.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use kdx_client::table;
use kdx_proto::Story;
use kdx_server::{Server, ServerConfig, ServerEvent};
use tokio::net::TcpListener;
use tracing::{info, warn};

/// A KDX server that keeps its accounts, chats, news, settings, and files in a data folder.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Data folder, created on the first run.
    #[arg(long, default_value = "kdx-data")]
    data: PathBuf,
    /// Address to listen on.
    #[arg(long, default_value = "0.0.0.0")]
    address: IpAddr,
    /// Server port; defaults to the port of the settings, 10700 for a new server.
    #[arg(long)]
    port: Option<u16>,
    /// Password of the admin account; needed when the data folder has no accounts. Also read from KDX_ADMIN_PASSWORD.
    #[arg(long, env = "KDX_ADMIN_PASSWORD", hide_env_values = true)]
    admin_password: Option<String>,
    /// Challenge table, or a KDX program file or zip archive that holds it; defaults to the cache.
    #[arg(long)]
    table: Option<PathBuf>,
    /// Server name, kept in the settings.
    #[arg(long)]
    name: Option<String>,
    /// Server description, kept in the settings.
    #[arg(long)]
    description: Option<String>,
    /// Greeting that users get when they log in, kept in the settings.
    #[arg(long)]
    greeting: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let args = Args::parse();
    let table = match &args.table {
        Some(path) => table::load(Story::Kdx, path)?,
        None => table::cached(Story::Kdx).context("no cached KDX story; pass --table")?,
    };
    let providers = kdx_daemon::open(
        &args.data,
        args.admin_password.as_deref().map(str::as_bytes),
    )?;
    let server = Server::new(ServerConfig::default(), providers, table)?;
    let kept = server.state().config();
    let mut config = kept.clone();
    if let Some(name) = args.name {
        config.name = name.into_bytes();
    }
    if let Some(description) = args.description {
        config.description = description.into_bytes();
    }
    if let Some(greeting) = args.greeting {
        config.greeting_enabled = !greeting.is_empty();
        config.greeting = greeting.into_bytes();
    }
    if let Some(port) = args.port {
        config.port = port;
    }
    if config != kept {
        server.state().set_config(config.clone())?;
        server.state().providers().settings.save(&config).await?;
    }

    let mut listeners = Vec::new();
    let mut ports = vec![config.port];
    match config.file_transfer_port {
        0 => {}
        port if port == config.port => {}
        port => ports.push(port),
    }
    for port in ports {
        let addr = SocketAddr::new(args.address, port);
        let listener = TcpListener::bind(addr)
            .await
            .with_context(|| format!("binding {addr}"))?;
        listeners.push(listener);
    }
    tokio::spawn(log_events(server.state().subscribe()));
    let state = server.state().clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            info!("stopping");
            state.shutdown();
        }
    });
    let runs = listeners.into_iter().map(|listener| {
        let server = server.clone();
        async move { server.run_on(listener).await }
    });
    for result in futures_util::future::join_all(runs).await {
        result?;
    }
    Ok(())
}

async fn log_events(mut events: tokio::sync::broadcast::Receiver<ServerEvent>) {
    use tokio::sync::broadcast::error::RecvError;
    loop {
        let event = match events.recv().await {
            Ok(event) => event,
            Err(RecvError::Lagged(n)) => {
                warn!("missed {n} events");
                continue;
            }
            Err(RecvError::Closed) => return,
        };
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        match event {
            ServerEvent::Connected {
                user_id,
                login,
                address,
            } => info!(user_id, login = text(&login), %address, "logged in"),
            ServerEvent::Rejected { address, reason } => {
                warn!(%address, ?reason, "rejected");
            }
            ServerEvent::LoginFailed { login, address } => {
                warn!(login = text(&login), %address, "login failed");
            }
            ServerEvent::UserJoined { user_id, nick } => {
                info!(user_id, nick = text(&nick), "joined");
            }
            ServerEvent::UserChanged { user_id, nick } => {
                info!(user_id, nick = text(&nick), "changed");
            }
            ServerEvent::Disconnected { user_id } => info!(user_id, "disconnected"),
            ServerEvent::ShuttingDown { user_id, mode } => {
                info!(user_id, mode, "shutting down");
            }
            _ => {}
        }
    }
}
