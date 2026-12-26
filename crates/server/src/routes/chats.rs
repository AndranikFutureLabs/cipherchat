//! Чаты, участники, сообщения, поиск, discover.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::{auth::AuthUser, state::AppState};

fn now_ms() -> i64 { Utc::now().timestamp_millis() }

#[derive(Deserialize)]
pub struct SearchQuery { pub q: String }

/// GET /users/search?q=
pub async fn search_users(auth: AuthUser, State(state): State<AppState>, Query(q): Query<SearchQuery>) -> impl IntoResponse {
    let like = format!("%{}%", q.q.replace('%', ""));
    let rows = sqlx::query(
        "SELECT id, display_name, username, avatar_url, name_color FROM users
         WHERE id <> $1 AND (display_name ILIKE $2 OR username ILIKE $2 OR email ILIKE $2) LIMIT 20")
        .bind(auth.user_id).bind(&like).fetch_all(&*state.pool).await.unwrap();
    Json(json!(rows.iter().map(|r| json!({
        "id": r.get::<Uuid, _>("id"),
        "displayName": r.get::<String, _>("display_name"),
        "username": r.get::<Option<String>, _>("username"),
        "avatarUrl": r.get::<Option<String>, _>("avatar_url"),
        "nameColor": r.get::<Option<String>, _>("name_color"),
    })).collect::<Vec<_>>()))
}

/// GET /discover — публичные каналы/группы.
pub async fn discover(auth: AuthUser, State(state): State<AppState>) -> impl IntoResponse {
    let rows = sqlx::query(
        "SELECT id, type, name, avatar_url FROM chats WHERE type IN ('channel','group') AND name IS NOT NULL LIMIT 50")
        .fetch_all(&*state.pool).await.unwrap();
    Json(json!(rows.iter().map(|r| json!({
        "id": r.get::<Uuid, _>("id"),
        "type": r.get::<String, _>("type"),
        "title": r.get::<Option<String>, _>("name"),
        "avatarUrl": r.get::<Option<String>, _>("avatar_url"),
    })).collect::<Vec<_>>()))
}

#[derive(Deserialize)]
pub struct CreateChatReq {
    #[serde(rename = "type")] pub chat_type: String,
    #[serde(default)] pub title: Option<String>,
    #[serde(default)] pub member_ids: Vec<Uuid>,
    #[serde(default)] pub peer_id: Option<Uuid>,
}

/// POST /chats — создать direct/group/channel.
pub async fn create_chat(auth: AuthUser, State(state): State<AppState>, Json(req): Json<CreateChatReq>) -> impl IntoResponse {
    let chat_id = Uuid::new_v4();
    let n = now_ms();
    // Для direct-диалога имя = имя собеседника.
    let mut title = if req.chat_type == "direct" { None } else { req.title.clone() };
    if req.chat_type == "direct" {
        if let Some(peer) = req.peer_id {
            title = sqlx::query("SELECT display_name FROM users WHERE id = $1")
                .bind(peer).fetch_optional(&*state.pool).await.ok()
                .and_then(|r| r.and_then(|r| r.try_get::<String, _>(0).ok()));
        }
    }
    sqlx::query("INSERT INTO chats (id, type, name, created_at, updated_at) VALUES ($1, $2, $3, $4, $4)")
        .bind(chat_id).bind(&req.chat_type).bind(&title).bind(n)
        .execute(&*state.pool).await.expect("insert chat");
    // Создатель — owner.
    add_member(&state, chat_id, auth.user_id, "owner").await;
    if req.chat_type == "direct" {
        if let Some(peer) = req.peer_id {
            add_member(&state, chat_id, peer, "member").await;
        }
    } else {
        for m in &req.member_ids {
            add_member(&state, chat_id, *m, "member").await;
        }
    }
    Json(json!({ "id": chat_id, "type": req.chat_type, "title": title }))
}

async fn add_member(state: &AppState, chat_id: Uuid, user_id: Uuid, role: &str) {
    sqlx::query("INSERT INTO chat_participants (chat_id, user_id, role, joined_at) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING")
        .bind(chat_id).bind(user_id).bind(role).bind(now_ms())
        .execute(&*state.pool).await.ok();
}

/// GET /chats — мои чаты (для direct имя = имя собеседника с точки зрения зрителя).
pub async fn list_chats(auth: AuthUser, State(state): State<AppState>) -> impl IntoResponse {
    let rows = sqlx::query(
        "SELECT c.id, c.type, c.name, c.avatar_url, c.discussion_chat_id, c.updated_at, cp.role
         FROM chats c JOIN chat_participants cp ON cp.chat_id = c.id
         WHERE cp.user_id = $1 ORDER BY c.updated_at DESC")
        .bind(auth.user_id).fetch_all(&*state.pool).await.unwrap();
    let mut out = Vec::with_capacity(rows.len());
    for r in &rows {
        let mut title = r.get::<Option<String>, _>("name");
        // direct: подставляем имя собеседника для текущего пользователя.
        if r.get::<String, _>("type") == "direct" {
            title = sqlx::query(
                "SELECT u.display_name FROM chat_participants cp
                 JOIN users u ON u.id = cp.user_id
                 WHERE cp.chat_id = $1 AND cp.user_id <> $2 LIMIT 1")
                .bind(r.get::<Uuid, _>("id")).bind(auth.user_id)
                .fetch_optional(&*state.pool).await.unwrap()
                .and_then(|p| p.try_get::<String, _>(0).ok());
        }
        out.push(json!({
            "id": r.get::<Uuid, _>("id"),
            "type": r.get::<String, _>("type"),
            "title": title,
            "avatarUrl": r.get::<Option<String>, _>("avatar_url"),
            "discussionChatId": r.get::<Option<Uuid>, _>("discussion_chat_id"),
            "updatedAt": r.get::<i64, _>("updated_at"),
            "role": r.get::<Option<String>, _>("role"),
        }));
    }
    Json(out)
}

/// POST /chats/:chat_id/join — подписка на канал/группу (+авто на обсуждения).
pub async fn join_chat(auth: AuthUser, State(state): State<AppState>, Path(chat_id): Path<Uuid>) -> impl IntoResponse {
    add_member(&state, chat_id, auth.user_id, "member").await;
    // Автоподписка на группу обсуждений канала.
    if let Some(row) = sqlx::query("SELECT discussion_chat_id FROM chats WHERE id = $1")
        .bind(chat_id).fetch_optional(&*state.pool).await.unwrap()
    {
        if let Some(d) = row.get::<Option<Uuid>, _>("discussion_chat_id") {
            add_member(&state, d, auth.user_id, "member").await;
        }
    }
    Json(json!({ "ok": true }))
}

/// GET /chats/:chat_id/participants — участники с профилем.
pub async fn list_participants(
    auth: AuthUser, State(state): State<AppState>, Path(chat_id): Path<Uuid>,
) -> impl IntoResponse {
    let rows = sqlx::query(
        "SELECT u.id, u.display_name, u.username, u.avatar_url, cp.role
         FROM chat_participants cp JOIN users u ON u.id = cp.user_id
         WHERE cp.chat_id = $1")
        .bind(chat_id).fetch_all(&*state.pool).await.unwrap();
    Json(json!(rows.iter().map(|r| json!({
        "id": r.get::<Uuid, _>("id"),
        "displayName": r.get::<String, _>("display_name"),
        "username": r.get::<Option<String>, _>("username"),
        "avatarUrl": r.get::<Option<String>, _>("avatar_url"),
        "role": r.get::<Option<String>, _>("role"),
    })).collect::<Vec<_>>()))
}

/// GET /chats/:chat_id/messages?limit=&before=
pub async fn list_messages(
    auth: AuthUser, State(state): State<AppState>, Path(chat_id): Path<Uuid>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let is_member: Option<(Uuid,)> = sqlx::query_as(
        "SELECT chat_id FROM chat_participants WHERE chat_id = $1 AND user_id = $2")
        .bind(chat_id).bind(auth.user_id).fetch_optional(&*state.pool).await.unwrap();
    if is_member.is_none() {
        return (StatusCode::FORBIDDEN, Json(json!({"error": "нет доступа"}))).into_response();
    }
    let limit: i64 = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(50);
    let before: i64 = q.get("before").and_then(|v| v.parse().ok()).unwrap_or_else(now_ms);
    let rows = sqlx::query(
        "SELECT id, sender_id, type, content, encrypted_content, reply_to, post_id, status, created_at, edited_at, deleted_at
         FROM messages WHERE chat_id = $1 AND created_at < $2 ORDER BY created_at DESC LIMIT $3")
        .bind(chat_id).bind(before).bind(limit)
        .fetch_all(&*state.pool).await.unwrap();
    (StatusCode::OK, Json(json!(rows.iter().map(|r| message_json(r)).collect::<Vec<_>>()))).into_response()
}

fn message_json(r: &sqlx::postgres::PgRow) -> serde_json::Value {
    json!({
        "id": r.get::<Uuid, _>("id"),
        "chatId": r.get::<Uuid, _>("chat_id"),
        "authorId": r.get::<Uuid, _>("sender_id"),
        "type": r.get::<Option<String>, _>("type"),
        "content": r.get::<Option<serde_json::Value>, _>("content"),
        "encryptedContent": r.get::<Option<String>, _>("encrypted_content"),
        "replyTo": r.get::<Option<Uuid>, _>("reply_to"),
        "postId": r.get::<Option<Uuid>, _>("post_id"),
        "status": r.get::<Option<String>, _>("status"),
        "createdAt": r.get::<i64, _>("created_at"),
        "edited": r.get::<Option<i64>, _>("edited_at").is_some(),
        "deleted": r.get::<Option<i64>, _>("deleted_at").is_some(),
    })
}

#[derive(Deserialize)]
pub struct SendReq {
    #[serde(default)] pub content: Option<serde_json::Value>,
    #[serde(default)] pub encrypted_content: Option<String>,
    #[serde(rename = "type", default)] pub msg_type: Option<String>,
    #[serde(default)] pub reply_to: Option<Uuid>,
    #[serde(default)] pub post_id: Option<Uuid>,
    #[serde(default)] pub client_msg_id: Option<String>,
}

/// Внутренний хендлер отправки (используется и WS).
pub async fn send_message(state: &AppState, sender: Uuid, chat_id: Uuid, req: SendReq) -> Result<Uuid, String> {
    let member: Option<(Uuid,)> = sqlx::query_as(
        "SELECT chat_id FROM chat_participants WHERE chat_id = $1 AND user_id = $2")
        .bind(chat_id).bind(sender).fetch_optional(&*state.pool).await.map_err(|e| e.to_string())?;
    if member.is_none() {
        return Err("нет доступа к чату".into());
    }
    // Идемпотентность по client_msg_id.
    if let Some(cmid) = &req.client_msg_id {
        let dup: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM messages WHERE sender_id = $1 AND client_msg_id = $2")
            .bind(sender).bind(cmid).fetch_optional(&*state.pool).await.map_err(|e| e.to_string())?;
        if let Some((id,)) = dup {
            return Ok(id);
        }
    }
    let msg_id = Uuid::new_v4();
    let n = now_ms();
    sqlx::query(
        "INSERT INTO messages (id, chat_id, sender_id, type, content, encrypted_content, reply_to, post_id, client_msg_id, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)")
        .bind(msg_id).bind(chat_id).bind(sender)
        .bind(req.msg_type.as_deref().unwrap_or("text"))
        .bind(&req.content).bind(&req.encrypted_content)
        .bind(req.reply_to).bind(req.post_id).bind(&req.client_msg_id).bind(n)
        .execute(&*state.pool).await.map_err(|e| e.to_string())?;
    sqlx::query("UPDATE chats SET updated_at = $2 WHERE id = $1")
        .bind(chat_id).bind(n).execute(&*state.pool).await.ok();

    // WS: message:new всем участникам.
    let ev = json!({ "type": "message:new", "payload": {
        "chatId": chat_id, "message": {
            "id": msg_id, "chatId": chat_id, "authorId": sender,
            "type": req.msg_type.as_deref().unwrap_or("text"),
            "content": req.content, "encryptedContent": req.encrypted_content,
            "replyTo": req.reply_to, "postId": req.post_id,
            "createdAt": n, "edited": false, "deleted": false,
        }
    }});
    broadcast_chat(state, chat_id, Uuid::nil(), &ev.to_string()).await;
    Ok(msg_id)
}

/// Разослать событие всем онлайн-участникам чата (кроме автора).
pub async fn broadcast_chat(state: &AppState, chat_id: Uuid, except: Uuid, text: &str) {
    let rows = sqlx::query("SELECT user_id FROM chat_participants WHERE chat_id = $1")
        .bind(chat_id).fetch_all(&*state.pool).await.unwrap();
    for r in rows {
        let uid: Uuid = r.get("user_id");
        if uid != except {
            state.send_to_user(uid, text).await;
        }
    }
}

/// PATCH /messages/:id — правка (только автор).
pub async fn edit_message(
    auth: AuthUser, State(state): State<AppState>, Path(id): Path<Uuid>,
    Json(mut req): Json<SendReq>,
) -> impl IntoResponse {
    let _ = &mut req;
    let n = now_ms();
    let res = sqlx::query(
        "UPDATE messages SET encrypted_content = COALESCE($2, encrypted_content),
            content = COALESCE($3, content), edited_at = $4
         WHERE id = $1 AND sender_id = $5 AND deleted_at IS NULL")
        .bind(id).bind(&req.encrypted_content).bind(&req.content).bind(n).bind(auth.user_id)
        .execute(&*state.pool).await.unwrap();
    if res.rows_affected() == 0 {
        return (StatusCode::FORBIDDEN, Json(json!({"error": "можно править только свои сообщения"}))).into_response();
    }
    notify_message_change(&state, id, "message:edited").await;
    (StatusCode::OK, Json(json!({"ok": true}))).into_response()
}

/// DELETE /messages/:id — автор или owner/admin канала.
pub async fn delete_message(
    auth: AuthUser, State(state): State<AppState>, Path(id): Path<Uuid>,
) -> impl IntoResponse {
    let row = sqlx::query("SELECT chat_id, sender_id FROM messages WHERE id = $1")
        .bind(id).fetch_optional(&*state.pool).await.unwrap();
    let Some(row) = row else {
        return (StatusCode::NOT_FOUND, Json(json!({"error": "не найдено"}))).into_response();
    };
    let chat_id: Uuid = row.get("chat_id");
    let sender: Uuid = row.get("sender_id");
    if sender != auth.user_id {
        let role: Option<String> = sqlx::query(
            "SELECT role FROM chat_participants WHERE chat_id = $1 AND user_id = $2")
            .bind(chat_id).bind(auth.user_id).fetch_optional(&*state.pool).await.unwrap()
            .and_then(|r| r.try_get(0).ok());
        if !matches!(role.as_deref(), Some("owner") | Some("admin")) {
            return (StatusCode::FORBIDDEN, Json(json!({"error": "нет прав"}))).into_response();
        }
    }
    sqlx::query("UPDATE messages SET deleted_at = $2 WHERE id = $1")
        .bind(id).bind(now_ms()).execute(&*state.pool).await.unwrap();
    notify_message_change(&state, id, "message:deleted").await;
    (StatusCode::OK, Json(json!({"ok": true}))).into_response()
}

async fn notify_message_change(state: &AppState, msg_id: Uuid, ev_type: &str) {
    if let Some(row) = sqlx::query("SELECT chat_id FROM messages WHERE id = $1")
        .bind(msg_id).fetch_optional(&*state.pool).await.unwrap()
    {
        let chat_id: Uuid = row.get("chat_id");
        let ev = json!({ "type": ev_type, "payload": { "chatId": chat_id, "messageId": msg_id } });
        broadcast_chat(state, chat_id, Uuid::nil(), &ev.to_string()).await;
    }
}
