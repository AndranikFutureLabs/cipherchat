//! WS-клиент: JWT-handshake, отправка событий, приём в канал для UI.

use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub struct WsClient {
    pub outgoing: mpsc::UnboundedSender<String>,
}

/// Подключиться к wss/ws, авторизоваться, слушать. Возвращает (клиент, поток входящих).
pub async fn connect(url: &str, token: &str) -> Result<(WsClient, mpsc::UnboundedReceiver<String>)> {
    let (ws, _) = connect_async(url).await?;
    let (mut sink, mut stream) = ws.split();

    // Handshake
    let auth = serde_json::json!({"type": "auth", "payload": {"token": token}});
    sink.send(Message::Text(auth.to_string().into())).await?;

    // Ждём auth:ok
    loop {
        let msg = tokio::time::timeout(std::time::Duration::from_secs(10), stream.next())
            .await?
            .ok_or_else(|| anyhow::anyhow!("WS закрыт во время handshake"))??;
        match msg {
            Message::Text(txt) => {
                let v: serde_json::Value = serde_json::from_str(&txt)?;
                if v["type"] == "auth:ok" {
                    break;
                }
                if v["type"] == "error" {
                    anyhow::bail!("WS auth failed: {txt}");
                }
            }
            _ => {}
        }
    }

    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let (in_tx, in_rx) = mpsc::unbounded_channel::<String>();

    // Отправка исходящих
    tokio::spawn(async move {
        while let Some(txt) = out_rx.recv().await {
            if sink.send(Message::Text(txt.into())).await.is_err() {
                break;
            }
        }
    });

    // Приём входящих
    tokio::spawn(async move {
        while let Some(Ok(msg)) = stream.next().await {
            if let Message::Text(txt) = msg {
                if in_tx.send(txt.to_string()).is_err() {
                    break;
                }
            }
        }
    });

    Ok((WsClient { outgoing: out_tx }, in_rx))
}