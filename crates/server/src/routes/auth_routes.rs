//! Auth: СЂРµРіРёСЃС‚СЂР°С†РёСЏ/РІС…РѕРґ РїРѕ РѕРґРЅРѕСЂР°Р·РѕРІРѕРјСѓ email-РєРѕРґСѓ, JWT-РїР°СЂР°, РїСЂРѕС„РёР»СЊ.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::{auth, mailer, state::AppState};

fn code400(msg: &str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg })))
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn gen_code() -> String {
    format!("{}", 1000 + rand::random::<u32>() % 9000)
}

#[derive(Deserialize)]
pub struct RegisterReq {
    pub email: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

/// POST /auth/register вЂ” СЃРѕР·РґР°С‚СЊ РєРѕРґ СЂРµРіРёСЃС‚СЂР°С†РёРё.
pub async fn register(State(state): State<AppState>, Json(req): Json<RegisterReq>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let email = req.email.trim().to_lowercase();
    if email.is_empty() {
        return code400("email РѕР±СЏР·Р°С‚РµР»РµРЅ").into_response();
    }
    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE email = $1")
        .bind(&email).fetch_optional(&*state.pool).await.unwrap();
    if existing.is_some() {
        return (StatusCode::CONFLICT, Json(json!({"error": "РџРѕР»СЊР·РѕРІР°С‚РµР»СЊ СЃ С‚Р°РєРёРј email СѓР¶Рµ СЃСѓС‰РµСЃС‚РІСѓРµС‚"}))).into_response();
    }
    issue_code(state, email, "register", req.display_name).await.into_response()
}

#[derive(Deserialize)]
pub struct VerifyReq {
    pub email: String,
    pub code: String,
}

/// POST /auth/register/verify вЂ” СЃРѕР·РґР°С‚СЊ РїРѕР»СЊР·РѕРІР°С‚РµР»СЏ, РІРµСЂРЅСѓС‚СЊ JWT-РїР°СЂСѓ.
pub async fn register_verify(State(state): State<AppState>, Json(req): Json<VerifyReq>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let email = req.email.trim().to_lowercase();
    if !consume_code(&state, &email, &req.code, "register").await {
        return code400("РќРµРІРµСЂРЅС‹Р№ РёР»Рё РїСЂРѕСЃСЂРѕС‡РµРЅРЅС‹Р№ РєРѕРґ").into_response();
    }
    let display_name: String = sqlx::query(
        "SELECT display_name FROM email_codes WHERE email = $1 AND purpose = 'register'")
        .bind(&email).fetch_optional(&*state.pool).await.ok()
        .flatten()
        .and_then(|r| r.try_get::<Option<String>, _>(0).ok().flatten())
        .unwrap_or_else(|| email.split('@').next().unwrap_or(&email).to_string());

    let user_id = Uuid::new_v4();
    let n = now_ms();
    sqlx::query("INSERT INTO users (id, email, display_name, status, created_at, last_seen) VALUES ($1, $2, $3, 'online', $4, $4)")
        .bind(user_id).bind(&email).bind(&display_name).bind(n)
        .execute(&*state.pool).await.expect("insert user");
    auth_success(&state, user_id).into_response()
}

#[derive(Deserialize)]
pub struct LoginReq {
    pub email: String,
}

/// POST /auth/login вЂ” РєРѕРґ РІС…РѕРґР° РґР»СЏ СЃСѓС‰РµСЃС‚РІСѓСЋС‰РµРіРѕ РїРѕР»СЊР·РѕРІР°С‚РµР»СЏ.
pub async fn login(State(state): State<AppState>, Json(req): Json<LoginReq>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let email = req.email.trim().to_lowercase();
    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE email = $1")
        .bind(&email).fetch_optional(&*state.pool).await.unwrap();
    if existing.is_none() {
        return (StatusCode::NOT_FOUND, Json(json!({"error": "РџРѕР»СЊР·РѕРІР°С‚РµР»СЊ РЅРµ РЅР°Р№РґРµРЅ. Р—Р°СЂРµРіРёСЃС‚СЂРёСЂСѓР№С‚РµСЃСЊ."}))).into_response();
    }
    issue_code(state, email, "login", None).await.into_response()
}

/// POST /auth/login/verify вЂ” РїСЂРѕРІРµСЂРёС‚СЊ РєРѕРґ РІС…РѕРґР°, РІРµСЂРЅСѓС‚СЊ JWT-РїР°СЂСѓ.
pub async fn login_verify(State(state): State<AppState>, Json(req): Json<VerifyReq>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let email = req.email.trim().to_lowercase();
    if !consume_code(&state, &email, &req.code, "login").await {
        return code400("РќРµРІРµСЂРЅС‹Р№ РёР»Рё РїСЂРѕСЃСЂРѕС‡РµРЅРЅС‹Р№ РєРѕРґ").into_response();
    }
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE email = $1")
        .bind(&email).fetch_optional(&*state.pool).await.unwrap();
    match row {
        Some((user_id,)) => {
            sqlx::query("UPDATE users SET status = 'online', last_seen = $2 WHERE id = $1")
                .bind(user_id).bind(now_ms()).execute(&*state.pool).await.ok();
            auth_success(&state, user_id).into_response()
        }
        None => (StatusCode::NOT_FOUND, Json(json!({"error": "РџРѕР»СЊР·РѕРІР°С‚РµР»СЊ РЅРµ РЅР°Р№РґРµРЅ"}))).into_response(),
    }
}

#[derive(Deserialize)]
pub struct RefreshReq {
    pub refresh_token: String,
}

/// POST /auth/refresh вЂ” РЅРѕРІР°СЏ РїР°СЂР° РїРѕ refresh-С‚РѕРєРµРЅСѓ.
pub async fn refresh(State(state): State<AppState>, Json(req): Json<RefreshReq>) -> axum::response::Response {
    use axum::response::IntoResponse;
    match auth::verify_refresh_token(&state, &req.refresh_token) {
        Some(user_id) => auth_success(&state, user_id).into_response(),
        None => (StatusCode::UNAUTHORIZED, Json(json!({"error": "invalid refresh token"}))).into_response(),
    }
}

/// GET /users/me
pub async fn me(auth: auth::AuthUser, State(state): State<AppState>) -> axum::response::Response {
    use axum::response::IntoResponse;
    match user_json(&state, auth.user_id).await {
        Some(u) => (StatusCode::OK, Json(u)).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({"error": "not found"}))).into_response(),
    }
}

#[derive(Deserialize)]
pub struct UpdateMeReq {
    #[serde(default)] pub display_name: Option<String>,
    #[serde(default)] pub username: Option<String>,
    #[serde(default)] pub avatar_url: Option<String>,
    #[serde(default)] pub name_color: Option<String>,
    #[serde(default)] pub birth_date: Option<String>,
    #[serde(default)] pub public_key: Option<String>,
}

/// PATCH /users/me
pub async fn update_me(auth: auth::AuthUser, State(state): State<AppState>, Json(req): Json<UpdateMeReq>) -> axum::response::Response {
    use axum::response::IntoResponse;
    sqlx::query(
        "UPDATE users SET
            display_name = COALESCE($2, display_name),
            username = COALESCE($3, username),
            avatar_url = COALESCE($4, avatar_url),
            name_color = COALESCE($5, name_color),
            birth_date = COALESCE($6, birth_date),
            public_key = COALESCE($7, public_key)
         WHERE id = $1")
        .bind(auth.user_id)
        .bind(&req.display_name).bind(&req.username).bind(&req.avatar_url)
        .bind(&req.name_color).bind(&req.birth_date).bind(&req.public_key)
        .execute(&*state.pool).await.expect("update user");
    (StatusCode::OK, Json(user_json(&state, auth.user_id).await.unwrap_or(json!({})))).into_response()
}

// ── Парольная аутентификация (основной путь без SMTP) ──────────

#[derive(Deserialize)]
pub struct PasswordRegisterReq {
    pub email: String,
    pub display_name: String,
    pub password: String,
}

/// POST /auth/password/register — создать юзера с паролем, вернуть JWT-пару.
pub async fn password_register(
    State(state): State<AppState>,
    Json(req): Json<PasswordRegisterReq>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    use argon2::password_hash::{PasswordHasher, SaltString};
    let email = req.email.trim().to_lowercase();
    if email.is_empty() || req.password.len() < 6 {
        return code400("email и пароль (мин. 6 символов) обязательны").into_response();
    }
    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE email = $1")
        .bind(&email).fetch_optional(&*state.pool).await.unwrap();
    if existing.is_some() {
        return (StatusCode::CONFLICT, Json(json!({"error": "Пользователь уже существует"}))).into_response();
    }
    let salt = SaltString::generate(&mut rand::rngs::OsRng);
    let hash = match argon2::Argon2::default().hash_password(req.password.as_bytes(), &salt) {
        Ok(h) => h.to_string(),
        Err(_) => return code400("ошибка хеширования").into_response(),
    };
    let user_id = Uuid::new_v4();
    let n = now_ms();
    sqlx::query(
        "INSERT INTO users (id, email, display_name, password_hash, status, created_at, last_seen)
         VALUES ($1, $2, $3, $4, 'online', $5, $5)")
        .bind(user_id).bind(&email).bind(&req.display_name).bind(&hash).bind(n)
        .execute(&*state.pool).await.expect("insert user");
    auth_success(&state, user_id).into_response()
}

#[derive(Deserialize)]
pub struct PasswordLoginReq {
    pub email: String,
    pub password: String,
}

/// POST /auth/password/login — вход по паролю.
pub async fn password_login(
    State(state): State<AppState>,
    Json(req): Json<PasswordLoginReq>,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    use argon2::Argon2;
    let email = req.email.trim().to_lowercase();
    let row: Option<(Uuid, Option<String>)> = sqlx::query_as(
        "SELECT id, password_hash FROM users WHERE email = $1")
        .bind(&email).fetch_optional(&*state.pool).await.unwrap();
    let Some((user_id, Some(hash))) = row else {
        return (StatusCode::UNAUTHORIZED, Json(json!({"error": "неверный email или пароль"}))).into_response();
    };
    let parsed = match PasswordHash::new(&hash) {
        Ok(p) => p,
        Err(_) => return code400("битый хеш пароля").into_response(),
    };
    if Argon2::default().verify_password(req.password.as_bytes(), &parsed).is_err() {
        return (StatusCode::UNAUTHORIZED, Json(json!({"error": "неверный email или пароль"}))).into_response();
    }
    sqlx::query("UPDATE users SET status = 'online', last_seen = $2 WHERE id = $1")
        .bind(user_id).bind(now_ms()).execute(&*state.pool).await.ok();
    auth_success(&state, user_id).into_response()
}


// в”Ђв”Ђ helpers в”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђ

async fn issue_code(
    state: AppState, email: String, purpose: &'static str, display_name: Option<String>,
) -> axum::Json<serde_json::Value> {
    let code = gen_code();
    let expires = now_ms() + state.config.code_expire_minutes * 60 * 1000;
    sqlx::query(
        "INSERT INTO email_codes (email, code, purpose, display_name, expires_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (email, code, purpose)
         DO UPDATE SET display_name = EXCLUDED.display_name, expires_at = EXCLUDED.expires_at, used = false")
        .bind(&email).bind(&code).bind(purpose).bind(&display_name).bind(expires)
        .execute(&*state.pool).await.ok();
    let send = mailer::send_code_email(&state.config, &email, &code, purpose).await;
    if let Err(ref e) = send {
        tracing::error!("SMTP send to {email} failed: {e:#}");
    }
    let mut out = json!({ "success": send.is_ok(), "message": "РљРѕРґ РѕС‚РїСЂР°РІР»РµРЅ РЅР° email" });
    // DEV-СЂРµР¶РёРј РёР»Рё СЃР±РѕР№ РїРѕС‡С‚С‹: РѕС‚РґР°С‘Рј РєРѕРґ РІ РѕС‚РІРµС‚Рµ (РєР°Рє РІ v0.1).
    if send.is_err() || state.config.dev_mode {
        out["code"] = json!(code);
    }
    axum::Json(out)
}

async fn consume_code(state: &AppState, email: &str, code: &str, purpose: &str) -> bool {
    let res = sqlx::query(
        "UPDATE email_codes SET used = true
         WHERE email = $1 AND code = $2 AND purpose = $3 AND used = false AND expires_at > $4")
        .bind(email).bind(code).bind(purpose).bind(now_ms())
        .execute(&*state.pool).await;
    matches!(res, Ok(r) if r.rows_affected() > 0)
}

async fn user_json(state: &AppState, user_id: Uuid) -> Option<serde_json::Value> {
    let row = sqlx::query("SELECT id, email, display_name, username, avatar_url, name_color, public_key, status, created_at, last_seen FROM users WHERE id = $1")
        .bind(user_id).fetch_optional(&*state.pool).await.ok()??;
    Some(json!({
        "id": row.get::<Uuid, _>("id"),
        "email": row.get::<String, _>("email"),
        "displayName": row.get::<String, _>("display_name"),
        "username": row.get::<Option<String>, _>("username"),
        "avatarUrl": row.get::<Option<String>, _>("avatar_url"),
        "nameColor": row.get::<Option<String>, _>("name_color"),
        "publicKey": row.get::<Option<String>, _>("public_key").unwrap_or_default(),
        "status": row.get::<Option<String>, _>("status"),
        "createdAt": row.get::<i64, _>("created_at"),
        "lastSeen": row.get::<Option<i64>, _>("last_seen"),
    }))
}

fn auth_success(state: &AppState, user_id: Uuid) -> axum::Json<serde_json::Value> {
    let (token, refresh_token) = auth::make_token_pair(state, user_id);
    axum::Json(json!({ "token": token, "refreshToken": refresh_token }))
}
