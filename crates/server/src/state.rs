//! Состояние сервера: конфиг, пул PostgreSQL, онлайн-пользователи, шина WS.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, RwLock};
use uuid::Uuid;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub pool: Arc<sqlx::PgPool>,
    pub http: reqwest::Client,
    inner: Arc<Inner>,
}

pub struct Inner {
    /// user_id → WS-канал исходящих сообщений (строки-JSON).
    pub online: RwLock<HashMap<Uuid, mpsc::UnboundedSender<String>>>,
}

impl AppState {
    pub async fn init(config: Config) -> anyhow::Result<Self> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(20)
            .acquire_timeout(std::time::Duration::from_secs(5))
            .connect(&config.database_url)
            .await?;
        // Миграции применяются идемпотентно при старте.
        sqlx::migrate!("./migrations").run(&pool).await?;
        tracing::info!("БД подключена, схема применена");
        Ok(Self {
            config: Arc::new(config),
            pool: Arc::new(pool),
            http: reqwest::Client::builder().no_proxy().build().unwrap_or_default(),
            inner: Arc::new(Inner { online: RwLock::new(HashMap::new()) }),
        })
    }

    /// Зарегистрировать WS-соединение пользователя; возвращает каналы (отправка, приём).
    pub async fn register_ws(&self, user_id: Uuid) -> (mpsc::UnboundedSender<String>, mpsc::UnboundedReceiver<String>) {
        let (tx, rx) = mpsc::unbounded_channel();
        self.inner.online.write().await.insert(user_id, tx.clone());
        (tx, rx)
    }

    pub async fn unregister_ws(&self, user_id: Uuid) {
        self.inner.online.write().await.remove(&user_id);
    }

    /// Доставить JSON-событие пользователю, если он онлайн.
    pub async fn send_to_user(&self, user_id: Uuid, json: &str) -> bool {
        if let Some(tx) = self.inner.online.read().await.get(&user_id) {
            tx.send(json.to_string()).is_ok()
        } else {
            false
        }
    }
}
