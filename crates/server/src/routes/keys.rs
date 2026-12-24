//! Публичные E2E-ключи пользователей (X25519 + prekey bundles).

use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::{auth::AuthUser, state::AppState};

#[derive(Deserialize)]
pub struct PublishKeyReq {
    pub public_key: String,
    #[serde(default)]
    pub prekeys: Option<serde_json::Value>,
}

/// POST /keys — опубликовать свой публичный ключ.
pub async fn publish_key(auth: AuthUser, State(state): State<AppState>, Json(req): Json<PublishKeyReq>) -> impl IntoResponse {
    sqlx::query("UPDATE users SET public_key = $2 WHERE id = $1")
        .bind(auth.user_id).bind(&req.public_key)
        .execute(&*state.pool).await.unwrap();
    Json(json!({ "ok": true }))
}

/// GET /keys/:user_id — публичный ключ пользователя.
pub async fn get_key(State(state): State<AppState>, Path(user_id): Path<Uuid>) -> impl IntoResponse {
    let row = sqlx::query("SELECT public_key FROM users WHERE id = $1")
        .bind(user_id).fetch_optional(&*state.pool).await.unwrap();
    match row {
        Some(r) => {
            let pk: Option<String> = r.get("public_key");
            Json(json!({ "userId": user_id, "publicKey": pk }))
        }
        None => Json(json!({ "userId": user_id, "publicKey": null })),
    }
}
