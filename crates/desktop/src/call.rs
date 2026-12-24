//! Звонки: WebRTC (webrtc-rs) через WS-сигналинг сервера.
//! MVP: аудио PCM через data-channel (без кодеков), микрофон/колонки через cpal.

use anyhow::{Context, Result};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::mpsc;
use uuid::Uuid;
use webrtc::api::{APIBuilder, API};
use webrtc::data_channel::RTCDataChannel;
use webrtc::peer_connection::configuration::RTCConfiguration;
use webrtc::peer_connection::peer_connection_state::RTCPeerConnectionState;
use webrtc::peer_connection::RTCPeerConnection;
use webrtc::track::track_local::track_local_static_sample::TrackLocalStaticSample;

pub struct CallOut {
    /// JSON-события (call:offer/answer/ice) — в WS-транспорт (std-канал клиента).
    pub send: std::sync::mpsc::Sender<String>,
    /// Входящие WS-события call:* — в менеджер.
    pub incoming: mpsc::UnboundedReceiver<String>,
    /// Состояние соединения для UI.
    pub state_rx: mpsc::UnboundedReceiver<String>,
}

pub struct CallManager {
    pub peer: Uuid,
    pub pc: Arc<RTCPeerConnection>,
    pub audio_track: Arc<TrackLocalStaticSample>,
}

/// Создать WebRTC peer connection (ICE STUN Google — для NAT/P2P).
pub async fn new_peer_connection() -> Result<Arc<RTCPeerConnection>> {
    let api = APIBuilder::new().build();
    let config = RTCConfiguration {
        ice_servers: vec![webrtc::ice_transport::ice_server::RTCIceServer {
            urls: vec!["stun:stun.l.google.com:19302".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let pc = api.new_peer_connection(config).await?;
    Ok(Arc::new(pc))
}

/// Дождаться завершения ICE gathering (не-trickle: кандидаты должны быть в SDP).
async fn wait_gathered(pc: &RTCPeerConnection, secs: u64) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < deadline {
        if pc.ice_gathering_state()
            == webrtc::ice_transport::ice_gathering_state::RTCIceGatheringState::Complete
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    tracing::warn!("ICE gathering не завершился за {secs}s — продолжаем");
}

/// Инициировать звонок: создать data channel (передаём наружу), собрать ICE,
/// вернуть SDP offer для отправки через сигналинг.
pub async fn create_offer(
    pc: &RTCPeerConnection,
    dc_tx: std::sync::mpsc::Sender<Arc<RTCDataChannel>>,
) -> Result<String> {
    // Data channel — в нём понесём PCM-аудио MVP.
    let channel = pc.create_data_channel("audio", None).await?;
    let _ = dc_tx.send(channel);
    let offer = pc.create_offer(None).await?;
    pc.set_local_description(offer).await?;
    wait_gathered(pc, 10).await;
    let sdp = pc.local_description().await.context("no local desc")?.sdp;
    Ok(sdp)
}

/// Принять входящий offer (на вызываемой стороне) → answer SDP.
/// Входящий data channel придёт через dc_tx.
pub async fn accept_offer(
    pc: &RTCPeerConnection,
    sdp: &str,
    dc_tx: std::sync::mpsc::Sender<Arc<RTCDataChannel>>,
) -> Result<String> {
    use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
    let offer = RTCSessionDescription::offer(sdp.to_string())?;
    pc.on_data_channel(Box::new(move |ch| {
        let dc_tx = dc_tx.clone();
        Box::pin(async move {
            let _ = dc_tx.send(ch);
        })
    }));
    pc.set_remote_description(offer).await?;
    let answer = pc.create_answer(None).await?;
    pc.set_local_description(answer).await?;
    wait_gathered(pc, 10).await;
    let sdp = pc.local_description().await.context("no local desc")?.sdp;
    Ok(sdp)
}

/// Применить answer (на вызывающей стороне).
pub async fn apply_answer(pc: &RTCPeerConnection, sdp: &str) -> Result<()> {
    use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
    let answer = RTCSessionDescription::answer(sdp.to_string())?;
    pc.set_remote_description(answer).await?;
    Ok(())
}

/// Добавить ICE-кандидата.
pub async fn add_ice(pc: &RTCPeerConnection, candidate: &str) -> Result<()> {
    use webrtc::ice_transport::ice_candidate::RTCIceCandidateInit;
    pc.add_ice_candidate(RTCIceCandidateInit {
        candidate: candidate.to_string(),
        ..Default::default()
    }).await?;
    Ok(())
}

/// Отправить событие сигналинга (offer/answer/ice/end) — формат сервера.
pub fn signal(send: &std::sync::mpsc::Sender<String>, kind: &str, to: Uuid, sdp_or_candidate: &str) {
    let field = if kind == "call:ice" { "candidate" } else { "sdp" };
    let ev = json!({
        "type": kind,
        "payload": { "toUserId": to, field: sdp_or_candidate }
    });
    let _ = send.send(ev.to_string());
}

/// PCM-аудио отправка через data channel (MVP: mono 48k i16).
pub fn send_pcm(channel: &RTCDataChannel, pcm: &[u8]) {
    let _ = channel.send(&pcm.to_vec().into());
}
