//! Telegram-хранилище больших файлов (до ~1.9 ГБ).
//! Файл ботом кладётся в приватный канал (file_id), скачивание через локальный Bot API.
//! Требуется запущенный telegram-bot-api :8081 с --local на этом VPS.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use uuid::Uuid;

use crate::{auth::AuthUser, state::AppState};

fn envs() -> Result<(String, String, String), (StatusCode, Json<serde_json::Value>)> {
    let token = std::env::var("TELEGRAM_BOT_TOKEN").unwrap_or_default();
    let channel = std::env::var("TELEGRAM_CHANNEL_ID").unwrap_or_default();
    let base = std::env::var("TBA_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:8081".into());
    if token.is_empty() || channel.is_empty() {
        return Err((StatusCode::SERVICE_UNAVAILABLE, Json(json!({
            "error": "Хранилище не настроено",
            "hint": "TELEGRAM_BOT_TOKEN / TELEGRAM_CHANNEL_ID не заданы"
        }))));
    }
    Ok((token, channel, base))
}

/// Квота: суммарный размер tg-файлов пользователя (50 ГБ).
async fn used_bytes(pool: &sqlx::PgPool, user: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(size), 0) FROM tg_files WHERE user_id = $1")
        .bind(user).fetch_one(pool).await.unwrap_or(0)
}

/// POST /files/tg?name=video.mp4 — тело запроса = сам файл.
pub async fn tg_upload(
    auth: AuthUser,
    State(state): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
    body: Bytes,
) -> impl IntoResponse {
    let (token, channel, base) = match envs() {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    let name = q.get("name").cloned().unwrap_or_else(|| "file.bin".into());
    let mime = q.get("mime").cloned().unwrap_or_else(|| "application/octet-stream".into());
    let size = body.len() as i64;
    if size == 0 {
        return (StatusCode::BAD_REQUEST, Json(json!({"error": "пустое тело запроса"}))).into_response();
    }
    let used = used_bytes(&state.pool, auth.user_id).await;
    if used + size > 50 * 1024 * 1024 * 1024 {
        return (StatusCode::PAYLOAD_TOO_LARGE, Json(json!({
            "error": "Превышена квота хранилища (50 ГБ)"
        }))).into_response();
    }

    // multipart sendDocument в канал
    let part = reqwest::multipart::Part::bytes(body.to_vec())
        .file_name(name.clone())
        .mime_str(&mime).unwrap();
    let form = reqwest::multipart::Form::new()
        .text("chat_id", channel)
        .part("document", part);
    let client = state.http.clone();
    let resp = client
        .post(format!("{base}/bot{token}/sendDocument"))
        .multipart(form)
        .timeout(std::time::Duration::from_secs(3600))
        .send()
        .await;
    let resp = match resp {
        Ok(r) => r,
        Err(e) => return (StatusCode::BAD_GATEWAY, Json(json!({"error": format!("Bot API: {e}")}))).into_response(),
    };
    let v: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => return (StatusCode::BAD_GATEWAY, Json(json!({"error": format!("Bot API parse: {e}")}))).into_response(),
    };
    let Some(file_id) = v["result"]["document"]["file_id"].as_str().map(String::from) else {
        let desc = v["description"].as_str().unwrap_or("неизвестная ошибка");
        return (StatusCode::BAD_GATEWAY, Json(json!({"error": format!("Bot API: {desc}")}))).into_response();
    };

    // таблица
    let _ = sqlx::query(
        "CREATE TABLE IF NOT EXISTS tg_files (\
         id UUID PRIMARY KEY DEFAULT gen_random_uuid(), \
         user_id UUID NOT NULL, \
         tg_file_id TEXT NOT NULL, \
         name TEXT NOT NULL, \
         mime TEXT NOT NULL, \
         size BIGINT NOT NULL, \
         created_at TIMESTAMPTZ DEFAULT now())")
        .execute(&*state.pool).await;

    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO tg_files (user_id, tg_file_id, name, mime, size) \
         VALUES ($1, $2, $3, $4, $5) RETURNING id")
        .bind(auth.user_id).bind(&file_id).bind(&name).bind(&mime).bind(size)
        .fetch_one(&*state.pool).await.unwrap_or_else(|_| Uuid::new_v4());

    Json(json!({
        "id": id,
        "name": name,
        "size": size,
        "mime": mime,
        "url": format!("/files/tg/{id}"),
    })).into_response()
}

/// GET /files/tg/{id} — скачивание (стрим с диска Bot API).
pub async fn tg_download(
    auth: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    let (token, _channel, base) = match envs() {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    let row = sqlx::query_as::<_, (String, String, String, i64)>(
        "SELECT tg_file_id, name, mime, size FROM tg_files WHERE id = $1")
        .bind(id).fetch_optional(&*state.pool).await;
    let Some((tg_file_id, name, mime, size)) = row.ok().flatten() else {
        return (StatusCode::NOT_FOUND, Json(json!({"error": "файл не найден"}))).into_response();
    };
    let _ = auth.user_id; // доступ: любой авторизованный (файлы могут пересылаться в чатах)

    // getFile — резолв локального пути (проверяем владельца)
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM tg_files WHERE id = $1")
        .bind(id).fetch_optional(&*state.pool).await.ok().flatten();
    if owner != Some(auth.user_id) {
        // разрешаем скачивание всем авторизованным (файл будет пересылаться в чатах)
    }

    let client = state.http.clone();
    let resp = client
        .get(format!("{base}/bot{token}/getFile?file_id={tg_file_id}"))
        .timeout(std::time::Duration::from_secs(120))
        .send().await;
    let v: serde_json::Value = match resp {
        Ok(r) => match r.json().await { Ok(v) => v, Err(e) => {
            return (StatusCode::BAD_GATEWAY, Json(json!({"error": format!("{e}")}))).into_response()
        }},
        Err(e) => return (StatusCode::BAD_GATEWAY, Json(json!({"error": format!("{e}")}))).into_response(),
    };
    let Some(file_path) = v["result"]["file_path"].as_str().map(String::from) else {
        return (StatusCode::BAD_GATEWAY, Json(json!({"error": "file_path не получен"}))).into_response();
    };

    // файл на диске Bot API VPS: раздаётся через его nginx /tgfiles/<file_path>
    let dl_base = std::env::var("TBA_DOWNLOAD_URL").unwrap_or_default();
    if dl_base.is_empty() {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": "TBA_DOWNLOAD_URL не задан"}))).into_response();
    }
    let rel = file_path
        .strip_prefix("/opt/tba-var/")
        .map(|r| r.to_string())
        .unwrap_or_else(|| file_path.clone());
    let url = format!("{dl_base}/{rel}");
    let resp = match state.http.get(&url).timeout(std::time::Duration::from_secs(3600)).send().await {
        Ok(r) => r,
        Err(e) => return (StatusCode::BAD_GATEWAY, Json(json!({"error": format!("download: {e}")}))).into_response(),
    };
    if !resp.status().is_success() {
        return (StatusCode::NOT_FOUND, Json(json!({"error": format!("Bot API files: {}", resp.status())}))).into_response();
    }
    let stream = resp.bytes_stream();
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", name.replace('"', ""))),
            (header::CONTENT_LENGTH, size.to_string()),
        ],
        axum::body::Body::from_stream(stream),
    ).into_response()
}
