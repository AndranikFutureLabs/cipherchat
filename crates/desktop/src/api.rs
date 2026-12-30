//! REST-клиент CipherChat (совместим с сервером v0.2 и API v0.1).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub struct Api {
    pub base: String,
    pub http: reqwest::Client,
    pub token: std::sync::RwLock<Option<String>>,
    pub refresh_token: std::sync::RwLock<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    #[serde(default)] pub email: Option<String>,
    #[serde(default)] pub displayName: Option<String>,
    #[serde(default)] pub avatarUrl: Option<String>,
    #[serde(default)] pub nameColor: Option<String>,
    #[serde(default)] pub publicKey: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub id: Uuid,
    #[serde(rename = "type")] pub chat_type: String,
    #[serde(default)] pub title: Option<String>,
    #[serde(default)] pub avatarUrl: Option<String>,
    #[serde(default)] pub role: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    #[serde(default)] pub chatId: Option<Uuid>,
    #[serde(default)] pub authorId: Option<Uuid>,
    #[serde(default)] pub encryptedContent: Option<String>,
    #[serde(default)] pub content: Option<Value>,
    #[serde(default)] pub edited: bool,
    #[serde(default)] pub deleted: bool,
    #[serde(default)] pub createdAt: Option<i64>,
}

impl Api {
    pub fn new(base: &str) -> Self {
        Self {
            base: base.trim_end_matches('/').to_string(),
            http: reqwest::Client::builder().no_proxy().build().unwrap_or_default(),
            token: Default::default(),
            refresh_token: Default::default(),
        }
    }

    fn auth(&self) -> Option<String> {
        self.token.read().ok()?.clone()
    }

    /// Ответ → Value, ошибка → текст из JSON {error}.
    async fn parse(resp: reqwest::Response) -> Result<Value> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.json().await?);
        }
        let msg = resp.json::<Value>().await
            .ok()
            .and_then(|v| v["error"].as_str().map(String::from))
            .unwrap_or_else(|| format!("HTTP {status}"));
        anyhow::bail!("{msg}");
    }

    /// GET /health
    pub async fn health(&self) -> Result<()> {
        let mut req = self.http.get(format!("{}/health", self.base));
        req = req.timeout(std::time::Duration::from_secs(10));
        let _ = req.send().await?.error_for_status()?;
        Ok(())
    }

    /// Обновление токенов при 401. true — удалось, можно повторить запрос.
    async fn try_refresh(&self) -> bool {
        let rt_opt = match self.refresh_token.read() {
            Ok(g) => g.clone(),
            Err(_) => return false,
        };
        let Some(rt) = rt_opt else { return false };
        let resp = self.http.post(format!("{}/auth/refresh", self.base))
            .json(&serde_json::json!({"refreshToken": rt}))
            .send().await;
        match resp {
            Ok(r) if r.status().is_success() => {
                match r.json::<Value>().await {
                    Ok(v) => self.save_tokens(&v).is_ok(),
                    Err(_) => false,
                }
            }
            _ => false,
        }
    }

    async fn get(&self, path: &str) -> Result<Value> {
        let build = |t: Option<String>| {
            let mut req = self.http.get(format!("{}{path}", self.base));
            if let Some(t) = t {
                req = req.bearer_auth(t);
            }
            req
        };
        let first = build(self.auth()).send().await?;
        if first.status() == reqwest::StatusCode::UNAUTHORIZED && self.try_refresh().await {
            return Self::parse(build(self.auth()).send().await?).await;
        }
        Self::parse(first).await
    }

    async fn post(&self, path: &str, body: &Value, auth: bool) -> Result<Value> {
        let build = |t: Option<String>| {
            let mut req = self.http.post(format!("{}{path}", self.base)).json(body);
            if auth {
                if let Some(t) = t {
                    req = req.bearer_auth(t);
                }
            }
            req
        };
        let first = build(self.auth()).send().await?;
        if first.status() == reqwest::StatusCode::UNAUTHORIZED && auth && self.try_refresh().await {
            return Self::parse(build(self.auth()).send().await?).await;
        }
        Self::parse(first).await
    }

    /// Регистрация с паролем (основной путь) → токены.
    pub async fn password_register(&self, email: &str, display_name: &str, password: &str) -> Result<()> {
        let v = self.post("/auth/password/register",
            &json!({"email": email, "display_name": display_name, "password": password}), false).await?;
        self.save_tokens(&v)
    }

    /// Вход по паролю → токены.
    pub async fn password_login(&self, email: &str, password: &str) -> Result<()> {
        let v = self.post("/auth/password/login",
            &json!({"email": email, "password": password}), false).await?;
        self.save_tokens(&v)
    }

    /// Регистрация: email → код (требует SMTP на сервере).
    pub async fn register(&self, email: &str, display_name: &str) -> Result<Option<String>> {
        let mut v = self.post("/auth/register",
            &json!({"email": email, "display_name": display_name}), false).await?;
        Ok(v.get("code").and_then(|c| c.as_str()).map(String::from))
    }

    /// Подтверждение регистрации → токены.
    pub async fn register_verify(&self, email: &str, code: &str) -> Result<()> {
        let v = self.post("/auth/register/verify", &json!({"email": email, "code": code}), false).await?;
        self.save_tokens(&v)
    }

    /// Вход: email → код.
    pub async fn login(&self, email: &str) -> Result<Option<String>> {
        let v = self.post("/auth/login", &json!({"email": email}), false).await?;
        Ok(v.get("code").and_then(|c| c.as_str()).map(String::from))
    }

    /// Подтверждение входа → токены.
    pub async fn login_verify(&self, email: &str, code: &str) -> Result<()> {
        let v = self.post("/auth/login/verify", &json!({"email": email, "code": code}), false).await?;
        self.save_tokens(&v)
    }

    fn save_tokens(&self, v: &Value) -> Result<()> {
        *self.token.write().unwrap() = Some(v["token"].as_str().context("no token")?.to_string());
        *self.refresh_token.write().unwrap() = Some(v["refreshToken"].as_str().context("no refresh")?.to_string());
        Ok(())
    }

    /// GET /users/me
    pub async fn me(&self) -> Result<User> {
        let v = self.get("/users/me").await?;
        Ok(serde_json::from_value(v)?)
    }

    /// GET /chats
    pub async fn chats(&self) -> Result<Vec<Chat>> {
        let v = self.get("/chats").await?;
        Ok(serde_json::from_value(v)?)
    }

    /// POST /files/tg?name=… — загрузка файла в Telegram-хранилище (multipart не нужен: raw body).
    pub async fn upload_tg_file(&self, path: &str, name: &str) -> Result<Value> {
        let data = std::fs::read(path)?;
        let mut req = self.http.post(format!("/files/tg?name={}&mime=application/octet-stream", name));
        req = req.header("Content-Type", "application/octet-stream");
        if let Some(t) = self.auth() {
            req = req.bearer_auth(t);
        }
        let resp = req.body(data).timeout(std::time::Duration::from_secs(3600)).send().await?;
        Self::parse(resp).await
    }

    /// GET /users/search?q=
    pub async fn search_users(&self, q: &str) -> Result<Vec<User>> {
        let v = self.get(&format!("/users/search?q={}", urlencode(q))).await?;
        Ok(serde_json::from_value(v)?)
    }

    /// GET /discover — публичные каналы/группы.
    pub async fn discover(&self) -> Result<Vec<Chat>> {
        let v = self.get("/discover").await?;
        Ok(serde_json::from_value(v)?)
    }

    /// POST /chats/:id/join — подписаться.
    pub async fn join_chat(&self, chat_id: Uuid) -> Result<()> {
        let mut req = self.http.post(format!("{}/chats/{chat_id}/join", self.base));
        if let Some(t) = self.auth() {
            req = req.bearer_auth(t);
        }
        req.send().await?.error_for_status()?;
        Ok(())
    }

    /// POST /chats — direct-диалог с peer_id.
    pub async fn create_direct(&self, peer_id: Uuid) -> Result<Chat> {
        let v = self.post("/chats", &json!({"type": "direct", "peer_id": peer_id}), true).await?;
        Ok(serde_json::from_value(v)?)
    }

    /// POST /chats — создать канал/группу.
    pub async fn create_chat(&self, chat_type: &str, title: &str) -> Result<Chat> {
        let v = self.post("/chats", &json!({"type": chat_type, "title": title}), true).await?;
        Ok(serde_json::from_value(v)?)
    }

    /// GET /chats/:id/messages
    pub async fn messages(&self, chat_id: Uuid) -> Result<Vec<Message>> {
        let v = self.get(&format!("/chats/{chat_id}/messages")).await?;
        Ok(serde_json::from_value(v)?)
    }

    /// GET /keys/:user_id
    pub async fn public_key(&self, user_id: Uuid) -> Result<Option<String>> {
        let v = self.get(&format!("/keys/{user_id}")).await?;
        Ok(v["publicKey"].as_str().map(String::from))
    }

    /// POST /keys — опубликовать свой публичный ключ.
    pub async fn publish_key(&self, public_key: &str) -> Result<()> {
        self.post("/keys", &json!({ "public_key": public_key }), true).await?;
        Ok(())
    }

    /// GET /chats/:chat_id/participants — участники (id, имя, роль).
    pub async fn participants(&self, chat_id: Uuid) -> Result<Vec<User>> {
        let v = self.get(&format!("/chats/{chat_id}/participants")).await?;
        Ok(serde_json::from_value(v)?)
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}
