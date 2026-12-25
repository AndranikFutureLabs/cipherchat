//! Remote-Р Т‘Р С•РЎРѓРЎвЂљРЎС“Р С—: Р СР С•РЎРѓРЎвЂљРЎвЂ№ Р СР ВµР В¶Р Т‘РЎС“ HostSession/Р С—РЎР‚Р С•РЎвЂљР С•Р С”Р С•Р В»Р С•Р С Р С‘ WS-РЎвЂљРЎР‚Р В°Р Р…РЎРѓР С—Р С•РЎР‚РЎвЂљР С•Р С.

use base64::Engine as _;
use cipherchat_remote_protocol::{ControllerToHost, HostToController, InputEvent};
use serde_json::json;
use uuid::Uuid;

/// Р С›Р В±РЎвЂРЎР‚РЎвЂљР С”Р В° WS-Р С”Р В°Р Р…Р В°Р В»Р В° Р Т‘Р В»РЎРЏ РЎвЂљРЎР‚Р В°Р Р…РЎРѓР С—Р С•РЎР‚РЎвЂљР Р…РЎвЂ№РЎвЂ¦ Р Р…РЎС“Р В¶Р Т‘ remote-РЎРѓР ВµРЎРѓРЎРѓР С‘Р в„–.
#[derive(Clone)]
pub struct RemoteTransport {
    /// Р ВРЎРѓРЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р Вµ WS-РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘РЎРЏ (JSON РЎРѓРЎвЂљРЎР‚Р С•Р С”Р С‘ Р Р† Р С”Р В°Р Р…Р В°Р В» Р С”Р В»Р С‘Р ВµР Р…РЎвЂљР В°).
    pub out: std::sync::mpsc::Sender<String>,
    /// Р вЂ™РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р Вµ РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘РЎРЏ Р Р†Р Р†Р С•Р Т‘Р В° РІвЂ вЂ™ Р С•РЎвЂЎР ВµРЎР‚Р ВµР Т‘РЎРЉ РЎРѓР ВµРЎРѓРЎРѓР С‘Р С‘ РЎвЂ¦Р С•РЎРѓРЎвЂљР В° (Р ВµРЎРѓР В»Р С‘ Р СРЎвЂ№ РЎвЂ¦Р С•РЎРѓРЎвЂљ).
    pub host_input: Option<std::sync::mpsc::Sender<InputEvent>>,
}

/// Sink Р Т‘Р В»РЎРЏ HostSession (Р Р†РЎвЂ№Р В·РЎвЂ№Р Р†Р В°Р ВµРЎвЂљРЎРѓРЎРЏ Р С‘Р В· capture-Р С—Р С•РЎвЂљР С•Р С”Р В°).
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
        // Р В¤Р С•РЎР‚Р СР В°РЎвЂљ UI-Р С”Р В°Р Р…Р В°Р В»Р В°: "ok:ws_event:<json>"
        let _ = self.out.send(format!("ok:ws_event:{}", ev));
    }
}

/// Р С›РЎвЂљР С—РЎР‚Р В°Р Р†Р С‘РЎвЂљРЎРЉ РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘Р Вµ Р Р†Р Р†Р С•Р Т‘Р В° Р С”Р С•Р Р…РЎвЂљРЎР‚Р С•Р В»РЎвЂРЎР‚Р С•Р С РІвЂ вЂ™ РЎвЂ¦Р С•РЎРѓРЎвЂљРЎС“.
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

/// Р В Р В°Р В·Р С•Р В±РЎР‚Р В°РЎвЂљРЎРЉ Р Р†РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р ВµР Вµ remote-РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘Р Вµ Р Р† HostToController (Р ВµРЎРѓР В»Р С‘ РЎРЊРЎвЂљР С• Р С”Р В°Р Т‘РЎР‚/ScreenInfo).
pub fn parse_host_msg(payload: &serde_json::Value) -> Option<HostToController> {
    serde_json::from_value(payload.get("msg")?.clone()).ok()
}

/// Р В Р В°Р В·Р С•Р В±РЎР‚Р В°РЎвЂљРЎРЉ remote:control Р Р† Р С”Р С•Р СР В°Р Р…Р Т‘РЎС“ РЎвЂ¦Р С•РЎРѓРЎвЂљР В° (Р Р†Р Р†Р С•Р Т‘/Р СР С•Р Р…Р С‘РЎвЂљР С•РЎР‚/Р В±РЎС“РЎвЂћР ВµРЎР‚/Р С”Р В°Р Т‘РЎР‚).
pub fn parse_host_command(
    payload: &serde_json::Value,
) -> Option<cipherchat_remote_host::HostCommand> {
    use cipherchat_remote_host::HostCommand;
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

/// Р РЋР ВµРЎР‚Р С‘Р В°Р В»Р С‘Р В·Р В°РЎвЂ Р С‘РЎРЏ ControllerToHost::SelectMonitor (Р Т‘Р В»РЎРЏ Р С”Р С•Р Р…РЎвЂљРЎР‚Р С•Р В»РЎвЂРЎР‚Р В°).
pub fn select_monitor(out: &std::sync::mpsc::Sender<String>, target: Uuid, index: usize) {
    let ev = json!({
        "type": "remote:control",
        "payload": { "toUserId": target,
            "msg": { "SelectMonitor": { "index": index } } }
    });
    let _ = out.send(ev.to_string());
}

/// egui Key РІвЂ вЂ™ Windows VK-Р С”Р С•Р Т‘.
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

/// egui-Р СР С•Р Т‘Р С‘РЎвЂћР С‘Р С”Р В°РЎвЂљР С•РЎР‚РЎвЂ№ РІвЂ вЂ™ Р С—РЎР‚Р С•РЎвЂљР С•Р С”Р С•Р В»РЎРЉР Р…РЎвЂ№Р Вµ.
pub fn egui_mods(m: egui::Modifiers) -> cipherchat_remote_protocol::Modifiers {
    cipherchat_remote_protocol::Modifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
        meta: m.mac_cmd || m.command,
    }
}

/// egui Key РІвЂ вЂ™ РЎРѓР С‘Р СР Р†Р С•Р В» Р Т‘Р В»РЎРЏ Text-Р Р†Р Р†Р С•Р Т‘Р В° (Р В»Р В°РЎвЂљР С‘Р Р…Р С‘РЎвЂ Р В°/РЎвЂ Р С‘РЎвЂћРЎР‚РЎвЂ№), Р С•РЎРѓРЎвЂљР В°Р В»РЎРЉР Р…Р С•Р Вµ РІР‚вЂќ Р С—Р С• Text-РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘РЎРЏР С.
pub fn key_char(key: egui::Key) -> Option<char> {
    use egui::Key;
    Some(match key {
        Key::Space => ' ',
        _ => return None,
    })
}


