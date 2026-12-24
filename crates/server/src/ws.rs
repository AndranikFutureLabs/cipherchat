//! WebSocket: JWT-handshake → регистрация онлайн → маршрутизация событий.
//!
//! Протокол: JSON {"type": "...", "payload": {...}} — совместим с v0.1.
//! События с toUserId (remote:*, call:*) ретранслируются адресату,
//! message:new уходит в чат через REST (send_message).

use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use uuid::Uuid;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut tx, mut rx) = socket.split();

    // 1. Handshake: первое сообщение — {"type":"auth","payload":{"token":"..."}}
    let user_id = match rx.next().await {
        Some(Ok(Message::Text(txt))) => authenticate(&state, &txt),
        _ => None,
    };
    let Some(user_id) = user_id else {
        let _ = tx.send(Message::Text(
            serde_json::json!({"type":"error","payload":{"code":401,"message":"auth required"}}).to_string().into(),
        )).await;
        return;
    };

    // 2. Регистрация онлайн + исходящий канал.
    let (_out_tx, mut out_rx) = state.register_ws(user_id).await;

    let _ = tx.send(Message::Text(
        serde_json::json!({"type":"auth:ok","payload":{"userId": user_id}}).to_string().into(),
    )).await;

    // 3. Цикл: исходящие из канала → клиенту; входящие → маршрутизация.
    loop {
        tokio::select! {
            out = out_rx.recv() => {
                match out {
                    Some(text) => if tx.send(Message::Text(text.into())).await.is_err() { break; },
                    None => break,
                }
            }
            incoming = rx.next() => {
                match incoming {
                    Some(Ok(Message::Text(txt))) => {
                        route_event(&state, user_id, &txt).await;
                    }
                    Some(Ok(Message::Ping(p))) => { let _ = tx.send(Message::Pong(p)).await; }
                    Some(Err(_)) | None => break,
                    _ => {}
                }
            }
            _ = state_closed(&state) => break,
        }
    }
    state.unregister_ws(user_id).await;
}

/// Закрытие сессии при остановке сервера (никогда в норме).
async fn state_closed(_state: &AppState) {
    std::future::pending::<()>().await
}

fn authenticate(state: &AppState, txt: &str) -> Option<Uuid> {
    let v: Value = serde_json::from_str(txt).ok()?;
    if v.get("type")?.as_str()? != "auth" { return None; }
    let token = v.get("payload")?.get("token")?.as_str()?;
    crate::auth::verify_access_token(state, token)
}

/// Маршрутизация входящего события.
async fn route_event(state: &AppState, sender: Uuid, txt: &str) {
    let Ok(v) = serde_json::from_str::<Value>(txt) else {
        tracing::warn!("WS: некорректный JSON от {sender}");
        return
    };
    tracing::info!("WS: событие от {sender}: {}", v["type"]);
    let Some(ev_type) = v.get("type").and_then(|t| t.as_str()) else { return };
    let payload = v.get("payload").cloned().unwrap_or(Value::Null);
    let to = payload.get("toUserId").and_then(|u| u.as_str()).and_then(|s| Uuid::parse_str(s).ok());

    match ev_type {
        // Сигналинг remote-доступа и звонков — прямая ретрансляция адресату.
        "remote:request" | "remote:response" | "remote:end" | "remote:offer" | "remote:answer"
        | "remote:ice" | "remote:control" | "remote:screen-size" | "remote:clipboard" | "remote:paste"
        | "remote:frame" | "remote:screen-info"
        | "call:offer" | "call:answer" | "call:ice" | "call:end" => {
            if let Some(target) = to {
                let mut pl = payload.as_object().cloned().unwrap_or_default();
                pl.insert("fromUserId".into(), serde_json::json!(sender));
                let ev = serde_json::json!({ "type": ev_type, "payload": Value::Object(pl) });
                state.send_to_user(target, &ev.to_string()).await;
            }
        }
        // Отправка сообщения через WS (идемпотентно по clientMsgId).
        "message:new" => {
            let chat = payload.get("chatId").and_then(|c| c.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());
            let Some(chat_id) = chat else { return };
            let req = crate::routes::chats::SendReq {
                content: payload.get("content").cloned().filter(|v| !v.is_null()),
                encrypted_content: payload.get("encryptedContent").and_then(|v| v.as_str()).map(String::from),
                msg_type: payload.get("type").and_then(|v| v.as_str()).map(String::from),
                reply_to: parse_uuid(payload.get("replyTo")),
                post_id: parse_uuid(payload.get("postId")),
                client_msg_id: payload.get("clientMsgId").and_then(|v| v.as_str()).map(String::from),
            };
            let _ = crate::routes::chats::send_message(state, sender, chat_id, req).await
                .inspect_err(|e| tracing::warn!("WS message:new ошибка: {e}"));
        }
        // Прочие типы — служебные ack.
        "typing" | "read" => {
            let chat = payload.get("chatId").and_then(|c| c.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());
            if let Some(chat_id) = chat {
                let mut pl = payload.as_object().cloned().unwrap_or_default();
                pl.insert("fromUserId".into(), serde_json::json!(sender));
                let ev = serde_json::json!({ "type": ev_type, "payload": Value::Object(pl) });
                crate::routes::chats::broadcast_chat(state, chat_id, sender, &ev.to_string()).await;
            }
        }
        _ => {
            tracing::debug!("неизвестный WS-тип: {ev_type}");
        }
    }
}

fn parse_uuid(v: Option<&Value>) -> Option<Uuid> {
    v.and_then(|x| x.as_str()).and_then(|s| Uuid::parse_str(s).ok())
}
