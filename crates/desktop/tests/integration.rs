//! Интеграционный тест: клиент (Api + WS) против запущенного сервера.
//! Требуется: сервер на http://127.0.0.1:8090 с DEV_MODE=1 и БД.
//! Запуск: cargo test -p cipherchat-desktop -- --ignored --nocapture

use cipherchat_desktop::{api::Api, ws};
use serde_json::json;
use uuid::Uuid;

fn base() -> String {
    std::env::var("CIPHERCHAT_URL").unwrap_or_else(|_| "http://127.0.0.1:8090".into())
}

async fn new_user(prefix: &str) -> (Api, Uuid) {
    let api = Api::new(&base());
    let email = format!("{prefix}-{}@example.com", Uuid::new_v4().simple());
    let code = api.register(&email, prefix).await.expect("register").expect("dev code");
    api.register_verify(&email, &code).await.expect("verify");
    let me = api.me().await.expect("me");
    (api, me.id)
}

#[tokio::test]
async fn full_message_flow() {
    let api = Api::new(&base());
    let email = format!("it-{}@example.com", Uuid::new_v4().simple());

    // Регистрация + верификация
    let code = api.register(&email, "Integration").await.expect("register");
    let code = code.expect("DEV_MODE должен вернуть код");
    api.register_verify(&email, &code).await.expect("verify");

    // Профиль
    let me = api.me().await.expect("me");
    assert_eq!(me.displayName.as_deref(), Some("Integration"));

    // Канал
    let chat = api.create_chat("channel", "IT-channel").await.expect("create_chat");

    // WS-подключение
    let token = api.token.read().unwrap().clone().unwrap();
    let ws_url = base().replacen("http", "ws", 1) + "/ws";
    let (ws, mut rx) = ws::connect(&ws_url, &token).await.expect("ws connect");

    // Отправка сообщения по WS
    let ev = json!({
        "type": "message:new",
        "payload": {
            "chatId": chat.id,
            "clientMsgId": Uuid::new_v4().to_string(),
            "encryptedContent": "Привет из интеграционного теста!",
        }
    });
    ws.outgoing.send(ev.to_string()).unwrap();

    // Ожидаем эхо message:new
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut got = None;
    while std::time::Instant::now() < deadline {
        match tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await {
            Ok(Some(txt)) => {
                let v: serde_json::Value = serde_json::from_str(&txt).unwrap();
                if v["type"] == "message:new"
                    && v["payload"]["message"]["chatId"] == json!(chat.id)
                {
                    got = Some(v);
                    break;
                }
            }
            Ok(None) => break,
            Err(_) => continue,
        }
    }
    let v = got.expect("не получили message:new по WS");
    assert_eq!(
        v["payload"]["message"]["encryptedContent"],
        json!("Привет из интеграционного теста!")
    );
    println!("E2E-поток сообщений работает ✅");
}

#[tokio::test]
async fn password_auth_flow() {
    let api = Api::new(&base());
    let email = format!("pw-{}@example.com", Uuid::new_v4().simple());
    // Регистрация с паролем → сразу токены.
    api.password_register(&email, "PWUser", "secret123").await.expect("register");
    // Профиль доступен.
    let me = api.me().await.expect("me");
    assert_eq!(me.displayName.as_deref(), Some("PWUser"));
    // Повторная регистрация → конфликт.
    assert!(api.password_register(&email, "PWUser", "secret123").await.is_err());
    // Вход по паролю → новые токены.
    let api2 = Api::new(&base());
    api2.password_login(&email, "secret123").await.expect("login");
    let me2 = api2.me().await.expect("me2");
    assert_eq!(me2.id, me.id);
    // Неверный пароль → отказ.
    let api3 = Api::new(&base());
    assert!(api3.password_login(&email, "wrongpass").await.is_err());
    println!("Парольная аутентификация работает ✅");
}

#[tokio::test]
async fn remote_relay_flow() {
    let (api_a, id_a) = new_user("host").await;
    let (api_b, id_b) = new_user("ctrl").await;
    let ws_url = base().replacen("http", "ws", 1) + "/ws";

    // Хост (A) и контролёр (B) подключаются к WS.
    let tok_a = api_a.token.read().unwrap().clone().unwrap();
    let tok_b = api_b.token.read().unwrap().clone().unwrap();
    let (ws_a, mut rx_a) = ws::connect(&ws_url, &tok_a).await.expect("ws host");
    let (ws_b, mut rx_b) = ws::connect(&ws_url, &tok_b).await.expect("ws ctrl");

    // 1. Хост → контролёр: ScreenInfo (метрики мониторов с DPI).
    let screen_info = json!({
        "type": "remote:screen-info",
        "payload": { "toUserId": id_b, "msg": { "ScreenInfo": { "monitors": [
            { "index": 0, "width": 2560, "height": 1440, "origin_x": 0, "origin_y": 0,
              "dpi_scale": 1.25, "primary": true }
        ] } } }
    });
    ws_a.outgoing.send(screen_info.to_string()).unwrap();

    // 2. Контролёр → хост: клик мыши с нормализованными координатами.
    let click = json!({
        "type": "remote:control",
        "payload": { "toUserId": id_a, "msg": { "Input": { "seq": 1, "event": {
            "MouseButton": { "x": 0.5, "y": 0.5, "button": "Left", "down": true }
        } } } }
    });
    ws_b.outgoing.send(click.to_string()).unwrap();

    // Ожидания: B получает screen-info, A получает control.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let (mut got_info, mut got_click) = (false, false);
    while std::time::Instant::now() < deadline && !(got_info && got_click) {
        // читаем из обоих каналов по очереди
        tokio::select! {
            maybe = tokio::time::timeout(std::time::Duration::from_millis(500), rx_b.recv()) => {
                if let Ok(Some(txt)) = maybe {
                    let v: serde_json::Value = serde_json::from_str(&txt).unwrap();
                    if v["type"] == "remote:screen-info"
                        && v["payload"]["msg"]["ScreenInfo"]["monitors"][0]["dpi_scale"] == json!(1.25)
                    {
                        got_info = true;
                    }
                }
            }
            maybe = tokio::time::timeout(std::time::Duration::from_millis(500), rx_a.recv()) => {
                if let Ok(Some(txt)) = maybe {
                    let v: serde_json::Value = serde_json::from_str(&txt).unwrap();
                    if v["type"] == "remote:control"
                        && v["payload"]["msg"]["Input"]["event"]["MouseButton"]["x"] == json!(0.5)
                    {
                        got_click = true;
                    }
                }
            }
        }
    }
    assert!(got_info, "контролёр не получил ScreenInfo");
    assert!(got_click, "хост не получил событие ввода");
    println!("Remote-ретрансляция: ScreenInfo и ввод доходят ✅");
}
