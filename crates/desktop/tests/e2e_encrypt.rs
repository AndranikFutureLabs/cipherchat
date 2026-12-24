//! E2E-С‚РµСЃС‚ С€РёС„СЂРѕРІР°РЅРёСЏ direct-С‡Р°С‚РѕРІ: Alice РїСѓР±Р»РёРєСѓРµС‚ РєР»СЋС‡, С€Р»С‘С‚ С€РёС„СЂРѕРІР°РЅРЅРѕРµ
//! СЃРѕРѕР±С‰РµРЅРёРµ, Bob СЂР°СЃС€РёС„СЂРѕРІС‹РІР°РµС‚ вЂ” СЃРµСЂРІРµСЂ РІРёРґРёС‚ С‚РѕР»СЊРєРѕ С€РёС„СЂРѕС‚РµРєСЃС‚.

use cipherchat_crypto::SecretKey;
use cipherchat_desktop::{api::Api, ws};
use serde_json::json;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use uuid::Uuid;

fn base() -> String {
    std::env::var("CIPHERCHAT_URL").unwrap_or_else(|_| "http://127.0.0.1:8090".into())
}

async fn new_user(name: &str) -> (Api, Uuid) {
    let api = Api::new(&base());
    let email = format!("{name}-{}@example.com", Uuid::new_v4().simple());
    let code = api.register(&email, name).await.expect("register").expect("dev code");
    api.register_verify(&email, &code).await.expect("verify");
    let me = api.me().await.expect("me");
    (api, me.id)
}

fn send_signal(out: &tokio::sync::mpsc::UnboundedSender<String>, kind: &str, to: Uuid, field: &str, value: &str) {
    let ev = json!({ "type": kind, "payload": { "toUserId": to, field: value } });
    let _ = out.send(ev.to_string());
}

#[tokio::test]
async fn e2e_encrypted_direct_chat() {
    let (api_a, _) = new_user("AliceE").await;
    let (api_b, id_b) = new_user("BobE").await;

    let secret_a = SecretKey::generate();
    let secret_b = SecretKey::generate();

    // РџСѓР±Р»РёРєСѓРµРј РїСѓР±Р»РёС‡РЅС‹Рµ РєР»СЋС‡Рё (РєР°Рє РґРµР»Р°РµС‚ РєР»РёРµРЅС‚ РїРѕСЃР»Рµ РІС…РѕРґР°).
    api_a.publish_key(&secret_a.public_b64()).await.expect("publish A");
    api_b.publish_key(&secret_b.public_b64()).await.expect("publish B");

    // Alice РЅР°С…РѕРґРёС‚ Bob, СЃРѕР·РґР°С‘С‚ direct.
    let found = api_a.search_users("BobE").await.expect("search");
    let peer = found.iter().find(|u| u.id == id_b).expect("Bob in search");
    let chat = api_a.create_direct(peer.id).await.expect("create direct");

    // WS РѕР±РµРёС… СЃС‚РѕСЂРѕРЅ.
    let ws_url = base().replacen("http", "ws", 1) + "/ws";
    let tok_a = api_a.token.read().unwrap().clone().unwrap();
    let tok_b = api_b.token.read().unwrap().clone().unwrap();
    let (ws_a, mut rx_a) = ws::connect(&ws_url, &tok_a).await.expect("ws A");
    let (_ws_b, mut rx_b) = ws::connect(&ws_url, &tok_b).await.expect("ws B");

    // Alice С€РёС„СЂСѓРµС‚ СЃРѕРѕР±С‰РµРЅРёРµ РїСѓР±Р»РёС‡РЅС‹Рј РєР»СЋС‡РѕРј Bob.
    let plaintext = "РЎРµРєСЂРµС‚РЅРѕРµ СЃРѕРѕР±С‰РµРЅРёРµ рџ”ђ";
    let pub_b = api_b.public_key(id_b).await.expect("key").expect("published");
    let encrypted = secret_a.encrypt_b64(&pub_b, plaintext.as_bytes()).expect("encrypt");
    assert_ne!(encrypted, plaintext, "СЃРѕРѕР±С‰РµРЅРёРµ РґРѕР»Р¶РЅРѕ Р±С‹С‚СЊ Р·Р°С€РёС„СЂРѕРІР°РЅРѕ!");
    let ev = json!({
        "type": "message:new",
        "payload": { "chatId": chat.id, "clientMsgId": Uuid::new_v4().to_string(),
                     "encryptedContent": encrypted }
    });
    ws_a.outgoing.send(ev.to_string()).unwrap();

    // Bob РїРѕР»СѓС‡Р°РµС‚ message:new Рё СЂР°СЃС€РёС„СЂРѕРІС‹РІР°РµС‚ СЃРІРѕРёРј СЃРµРєСЂРµС‚РЅС‹Рј + pub A.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut decrypted = None;
    while Instant::now() < deadline {
        if let Ok(Some(txt)) = tokio::time::timeout(Duration::from_millis(500), rx_b.recv()).await {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if v["type"] == "message:new" {
                    let enc = v["payload"]["message"]["encryptedContent"].as_str().unwrap().to_string();
                    let pub_a = secret_a.public_b64();
                    let text = secret_b.decrypt_b64(&pub_a, &enc)
                        .map(|b| String::from_utf8_lossy(&b).to_string())
                        .expect("decrypt");
                    decrypted = Some(text);
                    break;
                }
            }
        }
    }
    assert_eq!(decrypted.as_deref(), Some(plaintext));
    println!("E2E-С€РёС„СЂРѕРІР°РЅРёРµ direct-С‡Р°С‚РѕРІ СЂР°Р±РѕС‚Р°РµС‚ вњ… (СЃРµСЂРІРµСЂ РІРёРґРёС‚ С‚РѕР»СЊРєРѕ С€РёС„СЂРѕС‚РµРєСЃС‚)");
    
}


