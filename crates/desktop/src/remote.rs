//! Remote-РТ‘РС•РЎРѓРЎвЂљРЎС“РС—: Р СР С•РЎРѓРЎвЂљРЎвЂ№ Р СР ВµРВ¶РТ‘РЎС“ HostSession/РС—РЎР‚РС•РЎвЂљРС•РС”РС•РВ»РС•Р С РС‘ WS-РЎвЂљРЎР‚РВ°РР…РЎРѓРС—РС•РЎР‚РЎвЂљРС•Р С.

use base64::Engine as _;
use cipherchat_remote_protocol::{ControllerToHost, HostToController, InputEvent};
use serde_json::json;
use uuid::Uuid;

/// РС›РВ±РЎвЂРЎР‚РЎвЂљРС”РВ° WS-РС”РВ°РР…РВ°РВ»РВ° РТ‘РВ»РЎРЏ РЎвЂљРЎР‚РВ°РР…РЎРѓРС—РС•РЎР‚РЎвЂљРР…РЎвЂ№РЎвЂ¦ РР…РЎС“РВ¶РТ‘ remote-РЎРѓРВµРЎРѓРЎРѓРС‘Рв„–.
#[derive(Clone)]
pub struct RemoteTransport {
    /// РВРЎРѓРЎвЂ¦РС•РТ‘РЎРЏРЎвЂ°РС‘РВµ WS-РЎРѓРС•РВ±РЎвЂ№РЎвЂљРС‘РЎРЏ (JSON РЎРѓРЎвЂљРЎР‚РС•РС”РС‘ РР† РС”РВ°РР…РВ°РВ» РС”РВ»РС‘РВµРР…РЎвЂљРВ°).
    pub out: std::sync::mpsc::Sender<String>,
    /// РвЂ™РЎвЂ¦РС•РТ‘РЎРЏРЎвЂ°РС‘РВµ РЎРѓРС•РВ±РЎвЂ№РЎвЂљРС‘РЎРЏ РР†РР†РС•РТ‘РВ° РІвЂ вЂ™ РС•РЎвЂЎРВµРЎР‚РВµРТ‘РЎРЉ РЎРѓРВµРЎРѓРЎРѓРС‘РС‘ РЎвЂ¦РС•РЎРѓРЎвЂљРВ° (РВµРЎРѓРВ»РС‘ Р СРЎвЂ№ РЎвЂ¦РС•РЎРѓРЎвЂљ).
    pub host_input: Option<std::sync::mpsc::Sender<InputEvent>>,
}

/// Sink РТ‘РВ»РЎРЏ HostSession (РР†РЎвЂ№РВ·РЎвЂ№РР†РВ°РВµРЎвЂљРЎРѓРЎРЏ РС‘РВ· capture-РС—РС•РЎвЂљРС•РС”РВ°).
pub struct HostWsSink {
    pub target: Uuid,
    pub out: std::sync::mpsc::Sender<String>,
}

impl crate::rhost::FrameSink for HostWsSink {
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
        // РВ¤РС•РЎР‚Р СР В°РЎвЂљ UI-РС”РВ°РР…РВ°РВ»РВ°: "ok:ws_event:<json>"
        let _ = self.out.send(format!("ok:ws_event:{}", ev));
    }
}

/// РС›РЎвЂљРС—РЎР‚РВ°РР†РС‘РЎвЂљРЎРЉ РЎРѓРС•РВ±РЎвЂ№РЎвЂљРС‘РВµ РР†РР†РС•РТ‘РВ° РС”РС•РР…РЎвЂљРЎР‚РС•РВ»РЎвЂРЎР‚РС•Р С РІвЂ вЂ™ РЎвЂ¦РС•РЎРѓРЎвЂљРЎС“.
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

/// РВ РВ°РВ·РС•РВ±РЎР‚РВ°РЎвЂљРЎРЉ РР†РЎвЂ¦РС•РТ‘РЎРЏРЎвЂ°РВµРВµ remote-РЎРѓРС•РВ±РЎвЂ№РЎвЂљРС‘РВµ РР† HostToController (РВµРЎРѓРВ»РС‘ РЎРЊРЎвЂљРС• РС”РВ°РТ‘РЎР‚/ScreenInfo).
pub fn parse_host_msg(payload: &serde_json::Value) -> Option<HostToController> {
    serde_json::from_value(payload.get("msg")?.clone()).ok()
}

/// РВ РВ°РВ·РС•РВ±РЎР‚РВ°РЎвЂљРЎРЉ remote:control РР† РС”РС•Р СР В°РР…РТ‘РЎС“ РЎвЂ¦РС•РЎРѓРЎвЂљРВ° (РР†РР†РС•РТ‘/Р СР С•РР…РС‘РЎвЂљРС•РЎР‚/РВ±РЎС“РЎвЂћРВµРЎР‚/РС”РВ°РТ‘РЎР‚).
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

/// РРЋРВµРЎР‚РС‘РВ°РВ»РС‘РВ·РВ°РЎвЂ РС‘РЎРЏ ControllerToHost::SelectMonitor (РТ‘РВ»РЎРЏ РС”РС•РР…РЎвЂљРЎР‚РС•РВ»РЎвЂРЎР‚РВ°).
pub fn select_monitor(out: &std::sync::mpsc::Sender<String>, target: Uuid, index: usize) {
    let ev = json!({
        "type": "remote:control",
        "payload": { "toUserId": target,
            "msg": { "SelectMonitor": { "index": index } } }
    });
    let _ = out.send(ev.to_string());
}

/// egui Key РІвЂ вЂ™ Windows VK-РС”РС•РТ‘.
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

/// egui-Р СР С•РТ‘РС‘РЎвЂћРС‘РС”РВ°РЎвЂљРС•РЎР‚РЎвЂ№ РІвЂ вЂ™ РС—РЎР‚РС•РЎвЂљРС•РС”РС•РВ»РЎРЉРР…РЎвЂ№РВµ.
pub fn egui_mods(m: egui::Modifiers) -> cipherchat_remote_protocol::Modifiers {
    cipherchat_remote_protocol::Modifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
        meta: m.mac_cmd || m.command,
    }
}

/// egui Key РІвЂ вЂ™ РЎРѓРС‘Р СР Р†РС•РВ» РТ‘РВ»РЎРЏ Text-РР†РР†РС•РТ‘РВ° (РВ»РВ°РЎвЂљРС‘РР…РС‘РЎвЂ РВ°/РЎвЂ РС‘РЎвЂћРЎР‚РЎвЂ№), РС•РЎРѓРЎвЂљРВ°РВ»РЎРЉРР…РС•РВµ РІР‚вЂќ РС—РС• Text-РЎРѓРС•РВ±РЎвЂ№РЎвЂљРС‘РЎРЏР С.
pub fn key_char(key: egui::Key) -> Option<char> {
    use egui::Key;
    Some(match key {
        Key::Space => ' ',
        _ => return None,
    })
}



