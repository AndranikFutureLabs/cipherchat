//! CipherChat Server — Axum REST + WebSocket.
//! Этап 0: каркас. Полная логика (auth, чаты, файлы, remote-сигналинг) — Этап 1.

mod auth;
mod config;
mod mailer;
mod routes;
mod state;
mod ws;

use crate::config::Config;
use state::AppState;
use std::net::SocketAddr;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cipherchat_server=info,tower_http=info".into()),
        )
        .init();

    let port: u16 = std::env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8080);
    let state = AppState::init(Config::from_env()).await?;

    let app = routes::router(state).layer(CorsLayer::permissive()).layer(TraceLayer::new_for_http());

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("CipherChat server listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
