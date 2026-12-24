//! Remote-доступ: мосты между HostSession/протоколом и WS-транспортом.

use base64::Engine as _;
use cipherchat_remote_protocol::{ControllerToHost, HostToController, InputEvent};
use serde_json::json;
use uuid::Uuid;

/// Обёртка WS-канала для транспортных нужд remote-сессий.
#[derive(Clone)]
pub struct RemoteTransport {
    /// Исходящие WS-события (JSON строки в канал клиента).
    pub out: std::sync::mpsc::Sender<String>,
    /// Входящие события ввода → очередь сессии хоста (если мы хост).
    pub host_input: Option<std::sync::mpsc::Sender<InputEvent>>,
}

/// Sink для HostSession (вызывается из capture-потока).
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
        // Формат UI-канала: "ok:ws_event:<json>"
        let _ = self.out.send(format!("ok:ws_event:{}", ev));
    }
}

/// Отправить событие ввода контролёром → хосту.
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

/// Разобрать входящее remote-событие в HostToController (если это кадр/ScreenInfo).
pub fn parse_host_msg(payload: &serde_json::Value) -> Option<HostToController> {
    serde_json::from_value(payload.get("msg")?.clone()).ok()
}

/// Разобрать remote:control в команду хоста (ввод/монитор/буфер/кадр).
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

/// Сериализация ControllerToHost::SelectMonitor (для контролёра).
pub fn select_monitor(out: &std::sync::mpsc::Sender<String>, target: Uuid, index: usize) {
    let ev = json!({
        "type": "remote:control",
        "payload": { "toUserId": target,
            "msg": { "SelectMonitor": { "index": index } } }
    });
    let _ = out.send(ev.to_string());
}

/// egui Key → Windows VK-код.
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

/// egui-модификаторы → протокольные.
pub fn egui_mods(m: egui::Modifiers) -> cipherchat_remote_protocol::Modifiers {
    cipherchat_remote_protocol::Modifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
        meta: m.mac_cmd || m.command,
    }
}

/// egui Key → символ для Text-ввода (латиница/цифры), остальное — по Text-событиям.
pub fn key_char(key: egui::Key) -> Option<char> {
    use egui::Key;
    Some(match key {
        Key::Space => ' ',
        _ => return None,
    })
}
