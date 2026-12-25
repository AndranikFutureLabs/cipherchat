//! Remote-РґРѕСЃС‚СѓРї: РјРѕСЃС‚С‹ РјРµР¶РґСѓ HostSession/РїСЂРѕС‚РѕРєРѕР»РѕРј Рё WS-С‚СЂР°РЅСЃРїРѕСЂС‚РѕРј.

use base64::Engine as _;
use cipherchat_remote_protocol::{ControllerToHost, HostToController, InputEvent};
use serde_json::json;
use uuid::Uuid;

/// РћР±С‘СЂС‚РєР° WS-РєР°РЅР°Р»Р° РґР»СЏ С‚СЂР°РЅСЃРїРѕСЂС‚РЅС‹С… РЅСѓР¶Рґ remote-СЃРµСЃСЃРёР№.
#[derive(Clone)]
pub struct RemoteTransport {
    /// РСЃС…РѕРґСЏС‰РёРµ WS-СЃРѕР±С‹С‚РёСЏ (JSON СЃС‚СЂРѕРєРё РІ РєР°РЅР°Р» РєР»РёРµРЅС‚Р°).
    pub out: std::sync::mpsc::Sender<String>,
    /// Р’С…РѕРґСЏС‰РёРµ СЃРѕР±С‹С‚РёСЏ РІРІРѕРґР° в†’ РѕС‡РµСЂРµРґСЊ СЃРµСЃСЃРёРё С…РѕСЃС‚Р° (РµСЃР»Рё РјС‹ С…РѕСЃС‚).
    pub host_input: Option<std::sync::mpsc::Sender<InputEvent>>,
}

/// Sink РґР»СЏ HostSession (РІС‹Р·С‹РІР°РµС‚СЃСЏ РёР· capture-РїРѕС‚РѕРєР°).
pub struct HostWsSink {
    pub target: Uuid,
    pub out: std::sync::mpsc::Sender<String>,
}

impl cipherchat_remote_host::session::FrameSink for HostWsSink {
    fn send(&self, msg: &HostToController) {
        let ev_type = match msg {
            HostToController::ScreenInfo { .. } => "remote:screen-info",
            HostToController::VideoFrame { .. } => "remote:frame",
            _ => return,
        };
        let ev = json!({
            "type": ev_type,
            "payload": { "toUserId": self.target, "msg": msg }
        });
        // Р¤РѕСЂРјР°С‚ UI-РєР°РЅР°Р»Р°: "ok:ws_event:<json>"
        let _ = self.out.send(format!("ok:ws_event:{}", ev));
    }
}

/// РћС‚РїСЂР°РІРёС‚СЊ СЃРѕР±С‹С‚РёРµ РІРІРѕРґР° РєРѕРЅС‚СЂРѕР»С‘СЂРѕРј в†’ С…РѕСЃС‚Сѓ.
pub fn send_input(
    out: &std::sync::mpsc::Sender<String>,
    target: Uuid,
    event: InputEvent,
) {
    let ev = json!({
        "type": "remote:control",
        "payload": { "toUserId": target, "msg": { "Input": { "seq": 0, "event": event } } }
    });
    let _ = out.send(ev.to_string());
}

/// Р Р°Р·РѕР±СЂР°С‚СЊ РІС…РѕРґСЏС‰РµРµ remote-СЃРѕР±С‹С‚РёРµ РІ HostToController (РµСЃР»Рё СЌС‚Рѕ РєР°РґСЂ/ScreenInfo).
pub fn parse_host_msg(payload: &serde_json::Value) -> Option<HostToController> {
    serde_json::from_value(payload.get("msg")?.clone()).ok()
}

/// Р Р°Р·РѕР±СЂР°С‚СЊ remote:control РІ РєРѕРјР°РЅРґСѓ С…РѕСЃС‚Р° (РІРІРѕРґ/РјРѕРЅРёС‚РѕСЂ/Р±СѓС„РµСЂ/РєР°РґСЂ).
pub fn parse_host_command(
    payload: &serde_json::Value,
) -> Option<crate::rhost::HostCommand> {
    use crate::rhost::HostCommand;
    let msg = payload.get("msg")?;
    if let Some(ev) = msg.get("Input") {
        let event: InputEvent = serde_json::from_value(ev.get("event")?.clone()).ok()?;
        return Some(HostCommand::Input(event));
    }
    if let Some(m) = msg.get("SelectMonitor") {
        let index = m.get("index")?.as_u64()? as usize;
        return Some(HostCommand::SelectMonitor(index));
    }
    if let Some(c) = msg.get("Clipboard") {
        let text = c.get("text")?.as_str()?.to_string();
        return Some(HostCommand::SetClipboard(text));
    }
    if msg.get("RequestKeyframe").is_some() {
        return Some(HostCommand::RequestKeyframe);
    }
    None
}

/// РЎРµСЂРёР°Р»РёР·Р°С†РёСЏ ControllerToHost::SelectMonitor (РґР»СЏ РєРѕРЅС‚СЂРѕР»С‘СЂР°).
pub fn select_monitor(out: &std::sync::mpsc::Sender<String>, target: Uuid, index: usize) {
    let ev = json!({
        "type": "remote:control",
        "payload": { "toUserId": target,
            "msg": { "SelectMonitor": { "index": index } } }
    });
    let _ = out.send(ev.to_string());
}

/// egui Key в†’ Windows VK-РєРѕРґ.
pub fn egui_key_to_vk(key: egui::Key) -> Option<u32> {
    use egui::Key;
    Some(match key {
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Backspace => 0x08,
        Key::Delete => 0x2E,
        Key::Tab => 0x09,
        Key::Space => 0x20,
        Key::ArrowUp => 0x26,
        Key::ArrowDown => 0x28,
        Key::ArrowLeft => 0x25,
        Key::ArrowRight => 0x27,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Insert => 0x2D,
        Key::F1 => 0x70,
        Key::F2 => 0x71,
        Key::F3 => 0x72,
        Key::F4 => 0x73,
        Key::F5 => 0x74,
        Key::F6 => 0x75,
        Key::F7 => 0x76,
        Key::F8 => 0x77,
        Key::F9 => 0x78,
        Key::F10 => 0x79,
        Key::F11 => 0x7A,
        Key::F12 => 0x7B,
        _ => return None,
    })
}

/// egui-РјРѕРґРёС„РёРєР°С‚РѕСЂС‹ в†’ РїСЂРѕС‚РѕРєРѕР»СЊРЅС‹Рµ.
pub fn egui_mods(m: egui::Modifiers) -> cipherchat_remote_protocol::Modifiers {
    cipherchat_remote_protocol::Modifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
        meta: m.mac_cmd || m.command,
    }
}

/// egui Key в†’ СЃРёРјРІРѕР» РґР»СЏ Text-РІРІРѕРґР° (Р»Р°С‚РёРЅРёС†Р°/С†РёС„СЂС‹), РѕСЃС‚Р°Р»СЊРЅРѕРµ вЂ” РїРѕ Text-СЃРѕР±С‹С‚РёСЏРј.
pub fn key_char(key: egui::Key) -> Option<char> {
    use egui::Key;
    Some(match key {
        Key::Space => ' ',
        _ => return None,
    })
}

