//! REST API: auth, users, keys, chats, messages, files. Совместимо с клиентом v0.1.

pub mod aistudio;
pub mod auth_routes;
pub mod chats;
pub mod files;
pub mod keys;
pub mod tg_files;

use axum::routing::{get, post};
use axum::Router;
use serde_json::json;

use crate::{auth::AuthUser, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        // Большие файлы в Telegram-хранилище: лимит тела ~1.9 ГБ
        .layer(axum::extract::DefaultBodyLimit::max(1900 * 1024 * 1024))
        .route("/", get(health))
        .route("/health", get(health))
        .route("/ws", get(crate::ws::ws_handler))
        // Auth
        .route("/auth/register", post(auth_routes::register))
        .route("/auth/register/verify", post(auth_routes::register_verify))
        .route("/auth/login", post(auth_routes::login))
        .route("/auth/login/verify", post(auth_routes::login_verify))
        .route("/auth/refresh", post(auth_routes::refresh))
        .route("/auth/password/register", post(auth_routes::password_register))
        .route("/auth/password/login", post(auth_routes::password_login))
        // Users / keys
        .route("/users/me", get(auth_routes::me).patch(auth_routes::update_me))
        .route("/users/search", get(chats::search_users))
        .route("/keys", post(keys::publish_key))
        .route("/keys/{user_id}", get(keys::get_key))
        // Chats & messages
        .route("/chats", get(chats::list_chats).post(chats::create_chat))
        .route("/chats/{chat_id}/messages", get(chats::list_messages))
        .route("/chats/{chat_id}/participants", get(chats::list_participants))
        .route("/chats/{chat_id}/join", post(chats::join_chat))
        .route("/messages/{id}", axum::routing::patch(chats::edit_message).delete(chats::delete_message))
        .route("/discover", get(chats::discover))
        // Files
        .route("/files", post(files::upload))
        .route("/files/tg", post(tg_files::tg_upload))
        .route("/files/tg/{id}", get(tg_files::tg_download))
        // AI Studio
        .route("/aistudio/article", post(aistudio::article))
        .route("/aistudio/image", post(aistudio::image))
        .route("/aistudio/text", post(aistudio::text))
        .nest_service("/uploads", tower_http::services::ServeDir::new(&state.config.uploads_dir))
        .layer(axum::extract::DefaultBodyLimit::max(1900 * 1024 * 1024))
        .with_state(state)
}

async fn health() -> axum::Json<serde_json::Value> {
    axum::Json(json!({ "ok": true, "service": "cipherchat-server", "version": env!("CARGO_PKG_VERSION") }))
}

// AuthUser нужен маршрутам — используется во вложенных модулях.
#[allow(unused_imports)]
use AuthUser as _AuthUserUsed;
