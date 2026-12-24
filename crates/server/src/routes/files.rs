//! Файлы: multipart-загрузка с квотой 5 ГБ/юзер + статика /uploads.

use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{auth::AuthUser, state::AppState};

/// POST /files — multipart, поле `file`.
pub async fn upload(auth: AuthUser, State(state): State<AppState>, mut multipart: Multipart) -> impl IntoResponse {
    let mut saved = Vec::new();
    let mut used: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(size), 0) FROM files_usage WHERE user_id = $1")
        .bind(auth.user_id)
        .fetch_one(&*state.pool)
        .await
        .unwrap_or(0);

    while let Some(field) = multipart.next_field().await.unwrap_or(None) {
        if field.name() != Some("file") { continue; }
        let fname = field.file_name().unwrap_or("file").to_string();
        let ctype = field.content_type().unwrap_or("application/octet-stream").to_string();
        let data = match field.bytes().await {
            Ok(d) => d,
            Err(_) => return err400("не удалось прочитать файл").into_response(),
        };
        used += data.len() as i64;
        if used as u64 > state.config.max_user_quota {
            return (StatusCode::PAYLOAD_TOO_LARGE, Json(json!({
                "error": "Превышена квота хранилища (5 ГБ)",
                "hint": "Очистите хранилище в настройках"
            }))).into_response();
        }
        // Кладём по content-hash, чтобы дедуплицировать.
        let hash = hex(&Sha256::digest(&data)[..8]);
        let ext = fname.rsplit('.').next().map(|e| format!(".{e}")).unwrap_or_default();
        let name = format!("{hash}{ext}");
        let dir = std::path::Path::new(&state.config.uploads_dir);
        std::fs::create_dir_all(dir).ok();
        let path = dir.join(&name);
        if !path.exists() {
            std::fs::write(&path, &data).ok();
        }
        saved.push(json!({
            "name": fname,
            "url": format!("/uploads/{name}"),
            "size": data.len(),
            "contentType": ctype,
        }));
        sqlx::query("INSERT INTO files_usage (user_id, name, size) VALUES ($1, $2, $3) ON CONFLICT (user_id, name) DO UPDATE SET size = EXCLUDED.size")
            .bind(auth.user_id).bind(&name).bind(data.len() as i64)
            .execute(&*state.pool).await.ok();
    }
    if saved.is_empty() {
        return err400("поле file обязательно").into_response();
    }
    (StatusCode::OK, Json(json!({ "files": saved }))).into_response()
}

fn err400(msg: &str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg })))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
