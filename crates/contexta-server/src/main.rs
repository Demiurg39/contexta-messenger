//! Contexta backend server entrypoint.

use std::sync::Arc;

use contexta_server::ai::worker::{create_job_channel, spawn_ai_worker};
use contexta_server::ai::AiServices;
use contexta_server::build_router;
use contexta_server::config::ServerConfig;
use contexta_server::sms::ConsoleSmsProvider;
use contexta_server::state::AppState;
use contexta_server::storage::LocalDiskStorage;
use contexta_server::ws::WsHub;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::watch;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("contexta_server=info,tower_http=info")),
        )
        .init();

    let config = ServerConfig::from_env()?;

    let pool = PgPoolOptions::new()
        .max_connections(16)
        .connect(&config.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    tokio::fs::create_dir_all(&config.storage_dir).await?;

    let ai = AiServices::from_config(config.ai);
    let (ai_tx, ai_rx) = create_job_channel();

    let state = AppState::new(
        pool,
        Arc::new(ConsoleSmsProvider),
        Arc::new(LocalDiskStorage::new(config.storage_dir)),
        WsHub::new(),
        config.jwt,
    )
    .with_ai(ai)
    .with_ai_queue(ai_tx);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let worker_handle = spawn_ai_worker(state.clone(), ai_rx, shutdown_rx);

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(config.bind_addr).await?;
    tracing::info!(addr = %config.bind_addr, "contexta-server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("Shutdown signal received");
        })
        .await?;

    let _ = shutdown_tx.send(true);
    let _ = worker_handle.await;
    Ok(())
}
