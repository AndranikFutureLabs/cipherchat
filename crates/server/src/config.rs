//! Конфигурация сервера из переменных окружения (.env не читаем — переменные задаёт systemd/оболочка).

use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub redis_url: Option<String>,
    pub jwt_secret: String,
    pub jwt_refresh_secret: String,
    pub jwt_expire_secs: i64,
    pub refresh_expire_secs: i64,
    pub code_expire_minutes: i64,
    pub uploads_dir: String,
    pub max_user_quota: u64,
    /// DEV_MODE=1: код входа возвращается в ответе (без почты).
    pub dev_mode: bool,
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>,
    pub smtp_from: String,
    // AI Studio: ключи LLM-цепочки (опционально)
    pub openrouter_key: Option<String>,
    pub mistral_key: Option<String>,
    pub xai_key: Option<String>,
    pub ai_proxy_url: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://localhost/cipherchat".into()),
            redis_url: env::var("REDIS_URL").ok(),
            jwt_secret: env::var("JWT_SECRET").unwrap_or_else(|_| "dev-jwt-secret-change-me".into()),
            jwt_refresh_secret: env::var("JWT_REFRESH_SECRET").unwrap_or_else(|_| "dev-refresh-secret-change-me".into()),
            jwt_expire_secs: 12 * 3600,
            refresh_expire_secs: 30 * 24 * 3600,
            code_expire_minutes: 10,
            uploads_dir: env::var("UPLOADS_DIR").unwrap_or_else(|_| "./uploads".into()),
            max_user_quota: 5 * 1024 * 1024 * 1024, // 5 ГБ
            dev_mode: env::var("DEV_MODE").as_deref() == Ok("1"),
            smtp_host: env::var("SMTP_HOST").ok(),
            smtp_port: env::var("SMTP_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(465),
            smtp_user: env::var("SMTP_USER").ok(),
            smtp_pass: env::var("SMTP_PASS").ok(),
            smtp_from: env::var("SMTP_FROM").unwrap_or_else(|_| {
                // По умолчанию — адрес отправителя Yandex SMTP.
                env::var("SMTP_USER").unwrap_or_else(|_| "noreply@cipherchat.ru".into())
            }),
            openrouter_key: env::var("OPENROUTER_API_KEY").ok(),
            mistral_key: env::var("MISTRAL_API_KEY").ok(),
            xai_key: env::var("XAI_API_KEY").ok(),
            ai_proxy_url: env::var("AI_PROXY_URL").ok(),
        }
    }
}
