//! CipherChat — общие доменные типы (чаты, сообщения, WS-события).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatType {
    Direct,
    Group,
    Channel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Member,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: Option<String>,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub name_color: Option<String>,
    pub public_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub chat_type: ChatType,
    pub title: String,
    pub avatar_url: Option<String>,
    pub discussion_chat_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub author_id: Uuid,
    /// Шифротекст E2E (сервер не видит содержимое).
    pub encrypted_content: String,
    pub reply_to: Option<Uuid>,
    pub post_id: Option<Uuid>,
    pub client_msg_id: Option<String>,
    pub edited: bool,
    pub created_at: DateTime<Utc>,
}

// ── WebSocket-события ───────────────────────────────────────────

/// Пакет между клиентом и сервером по WS. Типы совместимы с v0.1.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum WsEvent {
    // Сообщения
    MessageNew { chat_id: Uuid, message: Message },
    MessageEdited { chat_id: Uuid, message: Message },
    MessageDeleted { chat_id: Uuid, message_id: Uuid },

    // Remote-доступ (сигналинг WebRTC + события сессии)
    RemoteRequest { to_user_id: Uuid, chat_id: Uuid },
    RemoteResponse { to_user_id: Uuid, accepted: bool, chat_id: Uuid },
    RemoteOffer { to_user_id: Uuid, sdp: String },
    RemoteAnswer { to_user_id: Uuid, sdp: String },
    RemoteIce { to_user_id: Uuid, candidate: String },
    RemoteControl { to_user_id: Uuid, input: InputCommand },
    RemoteEnd { to_user_id: Uuid },

    // Звонки
    CallOffer { to_user_id: Uuid, sdp: String, video: bool },
    CallAnswer { to_user_id: Uuid, sdp: String },
    CallIce { to_user_id: Uuid, candidate: String },
    CallEnd { to_user_id: Uuid },

    Error { code: u16, message: String },
}

/// Команда ввода для remote-сессии. Координаты нормализованы 0..1 —
/// пересчёт в пиксели выполняет хост с учётом DPI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputCommand {
    pub kind: InputKind,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub button: MouseButton,
    #[serde(default)]
    pub key: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    MouseMove,
    MouseDown,
    MouseUp,
    DoubleClick,
    Scroll { delta: f32 },
    KeyDown,
    KeyUp,
    TextInput,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}
