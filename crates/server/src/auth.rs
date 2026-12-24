//! JWT-аутентификация: HS256 (собственная реализация, без ring) + extractor `AuthUser`.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64U;
use base64::Engine as _;
use chrono::Utc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

use crate::state::AppState;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String, // user_id
    pub exp: i64,
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
}

pub fn sign(secret: &str, claims: &Claims) -> String {
    let header = r#"{"alg":"HS256","typ":"JWT"}"#;
    let payload = serde_json::to_string(claims).expect("claims json");
    let head = B64U.encode(header.as_bytes());
    let body = B64U.encode(payload.as_bytes());
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(format!("{head}.{body}").as_bytes());
    let sig = B64U.encode(mac.finalize().into_bytes());
    format!("{head}.{body}.{sig}")
}

pub fn verify(secret: &str, token: &str) -> Option<Claims> {
    let mut parts = token.split('.');
    let head = parts.next()?;
    let body = parts.next()?;
    let sig = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(format!("{head}.{body}").as_bytes());
    let expected = B64U.encode(mac.finalize().into_bytes());
    // constant-time-ish сравнение
    if !subtle_eq(sig.as_bytes(), expected.as_bytes()) {
        return None;
    }
    let claims: Claims = serde_json::from_slice(&B64U.decode(body).ok()?).ok()?;
    if claims.exp < Utc::now().timestamp() {
        return None;
    }
    Uuid::parse_str(&claims.sub).ok()?;
    Some(claims)
}

fn subtle_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn make_token_pair(state: &AppState, user_id: Uuid) -> (String, String) {
    let now = Utc::now().timestamp();
    let access = sign(&state.config.jwt_secret, &Claims {
        sub: user_id.to_string(),
        exp: now + state.config.jwt_expire_secs,
    });
    let refresh = sign(&state.config.jwt_refresh_secret, &Claims {
        sub: user_id.to_string(),
        exp: now + state.config.refresh_expire_secs,
    });
    (access, refresh)
}

fn verify_token_inner(state: &AppState, token: &str, refresh: bool) -> Option<Uuid> {
    let secret = if refresh { &state.config.jwt_refresh_secret } else { &state.config.jwt_secret };
    verify(secret, token).map(|c| Uuid::parse_str(&c.sub).ok())?
}

pub fn verify_access_token(state: &AppState, token: &str) -> Option<Uuid> {
    verify_token_inner(state, token, false)
}

pub fn verify_refresh_token(state: &AppState, token: &str) -> Option<Uuid> {
    verify_token_inner(state, token, true)
}

/// Bearer-токен из заголовка Authorization.
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = (axum::http::StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or((axum::http::StatusCode::UNAUTHORIZED, "missing Authorization header"))?;
        let token = header
            .strip_prefix("Bearer ")
            .ok_or((axum::http::StatusCode::UNAUTHORIZED, "expected Bearer token"))?;
        verify_access_token(state, token)
            .map(|user_id| AuthUser { user_id })
            .ok_or((axum::http::StatusCode::UNAUTHORIZED, "invalid or expired token"))
    }
}
