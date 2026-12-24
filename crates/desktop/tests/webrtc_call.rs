use cipherchat_desktop::{api::Api, call, ws};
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

async fn wait_event(rx: &mut tokio::sync::mpsc::UnboundedReceiver<String>, kind: &str, secs: u64) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if let Ok(Some(txt)) = tokio::time::timeout(Duration::from_millis(500), rx.recv()).await {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                if v["type"] == kind {
                    return v;
                }
            }
        }
    }
    panic!("РЅРµ РґРѕР¶РґР°Р»РёСЃСЊ СЃРѕР±С‹С‚РёСЏ {kind}");
}

fn send_signal(out: &tokio::sync::mpsc::UnboundedSender<String>, kind: &str, to: Uuid, field: &str, value: &str) {
    let ev = json!({ "type": kind, "payload": { "toUserId": to, field: value } });
    let _ = out.send(ev.to_string());
}

#[tokio::test]
async fn webrtc_call_flow() {
    let (api_a, id_a) = new_user("CallerA").await;
    let (api_b, id_b) = new_user("CalleeB").await;
    let ws_url = base().replacen("http", "ws", 1) + "/ws";
    let tok_a = api_a.token.read().unwrap().clone().unwrap();
    let tok_b = api_b.token.read().unwrap().clone().unwrap();

    let (ws_a, mut rx_a) = ws::connect(&ws_url, &tok_a).await.expect("ws A");
    let (ws_b, mut rx_b) = ws::connect(&ws_url, &tok_b).await.expect("ws B");

    let pc_a = call::new_peer_connection().await.expect("pc A");
    let (dtx_a, dc_rx_a) = mpsc::channel();
    let offer = call::create_offer(&pc_a, dtx_a).await.expect("offer");
    println!("offer has candidates: {}", offer.contains("a=candidate"));
    send_signal(&ws_a.outgoing, "call:offer", id_b, "sdp", &offer);

    let offer_ev = wait_event(&mut rx_b, "call:offer", 15).await;
    let sdp = offer_ev["payload"]["sdp"].as_str().expect("sdp").to_string();
    let pc_b = call::new_peer_connection().await.expect("pc B");
    let (dtx_b, dc_rx_b) = mpsc::channel();
    let answer = call::accept_offer(&pc_b, &sdp, dtx_b).await.expect("answer");
    println!("answer has candidates: {}", answer.contains("a=candidate"));
    send_signal(&ws_b.outgoing, "call:answer", id_a, "sdp", &answer);

    let answer_ev = wait_event(&mut rx_a, "call:answer", 15).await;
    let sdp = answer_ev["payload"]["sdp"].as_str().expect("sdp").to_string();
    call::apply_answer(&pc_a, &sdp).await.expect("apply answer");

    let deadline = Instant::now() + Duration::from_secs(25);
    let (mut a_open, mut b_open) = (false, false);
    let mut dc_a: Option<std::sync::Arc<webrtc::data_channel::RTCDataChannel>> = None;
    let mut dc_b: Option<std::sync::Arc<webrtc::data_channel::RTCDataChannel>> = None;
    while Instant::now() < deadline && !(a_open && b_open) {
        let st_a = pc_a.connection_state();
        if !a_open {
            if dc_a.is_none() {
                if let Ok(dc) = dc_rx_a.try_recv() {
                    dc_a = Some(dc);
                }
            }
            if let Some(dc) = &dc_a {
                if dc.ready_state()
                    == webrtc::data_channel::data_channel_state::RTCDataChannelState::Open
                {
                    a_open = true;
                    println!("A: data channel РѕС‚РєСЂС‹С‚");
                }
            }
        }
        if !b_open {
            if dc_b.is_none() {
                if let Ok(dc) = dc_rx_b.try_recv() {
                    dc_b = Some(dc);
                }
            }
            if let Some(dc) = &dc_b {
                if dc.ready_state()
                    == webrtc::data_channel::data_channel_state::RTCDataChannelState::Open
                {
                    b_open = true;
                    println!("B: data channel РѕС‚РєСЂС‹С‚");
                }
            }
        }
        if st_a == webrtc::peer_connection::peer_connection_state::RTCPeerConnectionState::Failed {
            panic!("WebRTC СЃРѕРµРґРёРЅРµРЅРёРµ A РїРµСЂРµС€Р»Рѕ РІ Failed");
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(a_open, "data channel РЅРµ РѕС‚РєСЂС‹Р»СЃСЏ Сѓ A");
    assert!(b_open, "data channel РЅРµ РѕС‚РєСЂС‹Р»СЃСЏ Сѓ B");
    println!("WebRTC-Р·РІРѕРЅРѕРє: P2P СѓСЃС‚Р°РЅРѕРІР»РµРЅРѕ, data channels РѕС‚РєСЂС‹С‚С‹ вњ…");
}
