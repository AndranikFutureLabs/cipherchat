//! Р СџРЎР‚Р С‘Р В»Р С•Р В¶Р ВµР Р…Р С‘Р Вµ CipherChat: РЎРЊР С”РЎР‚Р В°Р Р…РЎвЂ№ Auth РІвЂ вЂ™ Chats РІвЂ вЂ™ Chat.

use egui::{Color32, RichText, TextureHandle};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{Api, Chat, Message};
use cipherchat_crypto::SecretKey;
use crate::remote;
use crate::ws;
use cipherchat_remote_host::HostSession;
use cipherchat_remote_protocol::HostToController;

#[derive(PartialEq)]
pub enum Screen {
    Auth,
    Chats,
    Chat(Uuid),
    Remote,
    Ai,
    Call(Uuid),
}

pub struct App {
    pub rt: tokio::runtime::Runtime,
    pub api: Api,
    pub screen: Screen,
    pub secret: SecretKey,

    // auth
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub use_code_auth: bool,
    pub code: String,
    pub pending_code: bool,
    pub auth_error: String,
    pub status: String,
    pub busy: bool,
    pub new_server_url: String,

    // chats
    pub chats: Vec<Chat>,
    pub new_chat_title: String,
    pub search_query: String,
    pub search_results: Vec<crate::api::User>,
    pub discover: Vec<Chat>,
    pub joined_chat_ids: Vec<Uuid>,

    // chat
    pub messages: Vec<Message>,
    pub input: String,
    pub ws_out: Option<ws::WsClient>,
    pub ui_events: std::sync::mpsc::Receiver<String>,
    pub ui_events_tx: std::sync::mpsc::Sender<String>,

    // remote
    pub host_session: Option<HostSession>,
    /// WS-Р С•РЎвЂљР С—РЎР‚Р В°Р Р†Р С‘РЎвЂљР ВµР В»РЎРЉ Р Т‘Р В»РЎРЏ remote (РЎвЂљРЎР‚Р В°Р Р…РЎРѓР С—Р С•РЎР‚РЎвЂљ).
    pub remote_tx: Option<std::sync::mpsc::Sender<String>>,
    pub remote_target: Option<Uuid>,
    pub remote_target_str: String,
    pub remote_frame: Option<Vec<u8>>, // Р С—Р С•РЎРѓР В»Р ВµР Т‘Р Р…Р С‘Р в„– JPEG
    pub remote_frame_tex: Option<TextureHandle>,
    pub remote_screen_info: Option<Vec<cipherchat_remote_protocol::MonitorInfo>>,
    pub remote_selected_monitor: usize,
    pub remote_clipboard_text: String,
    pub remote_status: String,

    // ai studio
    pub ai: crate::ai::AiStudio,

    // E2E: Р С”Р В»РЎР‹РЎвЂЎ РЎРѓР С•Р В±Р ВµРЎРѓР ВµР Т‘Р Р…Р С‘Р С”Р В° Р Т‘Р В»РЎРЏ РЎвЂљР ВµР С”РЎС“РЎвЂ°Р ВµР С–Р С• direct-РЎвЂЎР В°РЎвЂљР В°, Р СР С•Р в„– Р С—РЎС“Р В±Р В»Р С‘РЎвЂЎР Р…РЎвЂ№Р в„–, Р СР С•Р в„– id
    pub chat_peer_key: Option<String>,
    pub chat_is_direct: bool,
    pub my_pub: String,
    pub me_id: Option<Uuid>,

    // calls
    pub call_pc: Option<Arc<webrtc::peer_connection::RTCPeerConnection>>,
    pub call_peer: Option<Uuid>,
    pub call_status: String,
    pub incoming_call: Option<Uuid>,
    pub incoming_offer: Option<String>,
    pub call_tx: Option<tokio::sync::mpsc::UnboundedSender<String>>,
    /// Data channel Р В°Р С”РЎвЂљР С‘Р Р†Р Р…Р С•Р С–Р С• Р В·Р Р†Р С•Р Р…Р С”Р В°.
    pub dc: Option<Arc<webrtc::data_channel::RTCDataChannel>>,
    /// Р СџРЎР‚Р С‘РЎвЂР С data channel Р С•РЎвЂљ webrtc-rs.
    pub dc_rx: Option<std::sync::mpsc::Receiver<Arc<webrtc::data_channel::RTCDataChannel>>>,
    /// Р С’РЎС“Р Т‘Р С‘Р С•-Р С—Р С•РЎвЂљР С•Р С”Р С‘ РЎвЂљР ВµР С”РЎС“РЎвЂ°Р ВµР С–Р С• Р В·Р Р†Р С•Р Р…Р С”Р В°.
    pub audio: Option<crate::audio::AudioStreams>,
}

type Tx = std::sync::mpsc::Sender<String>;

/// POST РЎРѓ Р В°Р Р†РЎвЂљР С•РЎР‚Р С‘Р В·Р В°РЎвЂ Р С‘Р ВµР в„–, Р С•РЎвЂљР Р†Р ВµРЎвЂљ РІР‚вЂќ serde_json::Value.
async fn api_post(api: &Api, path: &str, body: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
    let token = api.token.read().unwrap().clone().unwrap_or_default();
    let resp = api.http
        .post(format!("{}{path}", api.base))
        .bearer_auth(token)
        .json(body)
        .send()
        .await?
        .error_for_status()?;
    Ok(resp.json().await?)
}

impl App {
    fn session_path() -> Option<std::path::PathBuf> {
        dirs::config_dir().map(|d| d.join("cipherchat").join("session.json"))
    }

    fn save_session(&self) {
        if let Some(path) = Self::session_path() {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).ok();
            }
            let secret_b64 = {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD.encode(self.secret.to_bytes())
            };
            let s = serde_json::json!({
                "base": self.api.base,
                "token": self.api.token.read().unwrap().clone(),
                "refresh": self.api.refresh_token.read().unwrap().clone(),
                "secret": secret_b64,
            });
            std::fs::write(path, s.to_string()).ok();
        }
    }

    fn load_session(&mut self) -> bool {
        let Some(path) = Self::session_path() else { return false };
        let Ok(txt) = std::fs::read_to_string(path) else { return false };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { return false };
        let (Some(base), Some(token)) = (
            v["base"].as_str().map(String::from),
            v["token"].as_str().map(String::from),
        ) else { return false };
        self.api = Api::new(&base);
        *self.api.token.write().unwrap() = Some(token);
        if let Some(r) = v["refresh"].as_str() {
            *self.api.refresh_token.write().unwrap() = Some(r.to_string());
        }
        // E2E-Р С”Р В»РЎР‹РЎвЂЎ: Р Р†Р С•РЎРѓРЎРѓРЎвЂљР В°Р Р…Р В°Р Р†Р В»Р С‘Р Р†Р В°Р ВµР С Р С‘Р В»Р С‘ РЎРѓР С•Р В·Р Т‘Р В°РЎвЂР С
        if let Some(sec) = v["secret"].as_str() {
            if let Ok(b) = {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD.decode(sec)
            } {
                if let Ok(arr) = <[u8; 32]>::try_from(b.as_slice()) {
                    self.secret = cipherchat_crypto::SecretKey::from_bytes(&arr);
                }
            }
        }
        self.my_pub = self.secret.public_b64();
        true
    }

    pub fn new() -> Self {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let (tx, rx) = std::sync::mpsc::channel();
        let mut app = Self {
            rt,
            api: Api::new("https://cipherchat.ru"),
            screen: Screen::Auth,
            secret: SecretKey::generate(),
            email: String::new(),
            display_name: String::new(),
            password: String::new(),
            use_code_auth: false,
            code: String::new(),
            pending_code: false,
            auth_error: String::new(),
            status: String::new(),
            busy: false,
            new_server_url: String::new(),
            chats: Vec::new(),
            new_chat_title: String::new(),
            search_query: String::new(),
            search_results: Vec::new(),
            discover: Vec::new(),
            joined_chat_ids: Vec::new(),
            messages: Vec::new(),
            input: String::new(),
            ws_out: None,
            ui_events: rx,
            ui_events_tx: tx,
            host_session: None,
            remote_tx: None,
            remote_target: None,
            remote_target_str: String::new(),
            remote_frame: None,
            remote_frame_tex: None,
            remote_screen_info: None,
            remote_selected_monitor: 0,
            remote_clipboard_text: String::new(),
            remote_status: String::new(),
            ai: Default::default(),
            chat_peer_key: None,
            chat_is_direct: false,
            my_pub: String::new(),
            me_id: None,
            call_pc: None,
            call_peer: None,
            call_status: String::new(),
            incoming_call: None,
            incoming_offer: None,
            call_tx: None,
            dc: None,
            dc_rx: None,
            audio: None,
        };
        app.my_pub = app.secret.public_b64();
        // Р вЂ™Р С•РЎРѓРЎРѓРЎвЂљР В°Р Р…Р С•Р Р†Р В»Р ВµР Р…Р С‘Р Вµ РЎРѓР ВµРЎРѓРЎРѓР С‘Р С‘ Р СР ВµР В¶Р Т‘РЎС“ Р В·Р В°Р С—РЎС“РЎРѓР С”Р В°Р СР С‘.
        if app.load_session() {
            app.screen = Screen::Chats;
            app.reload_chats();
        }
        app
    }

    fn clone_api(&self) -> Api {
        let api = Api::new(&self.api.base);
        *api.token.write().unwrap() = self.api.token.read().unwrap().clone();
        *api.refresh_token.write().unwrap() = self.api.refresh_token.read().unwrap().clone();
        api
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_view(ctx);
    }
}

impl App {
    /// РћР±С‰Р°СЏ РѕС‚СЂРёСЃРѕРІРєР° РєР°РґСЂР°: РёСЃРїРѕР»СЊР·СѓРµС‚СЃСЏ eframe (desktop) Рё СЂСѓС‡РЅС‹Рј
    /// winit-Р»СѓРїРѕРј РЅР° Android.
    pub fn update_view(&mut self, ctx: &egui::Context) {
        // Р СћРЎвЂР СР Р…Р В°РЎРЏ РЎвЂљР ВµР СР В° + РЎвЂћР С‘РЎР‚Р СР ВµР Р…Р Р…РЎвЂ№Р в„– Р В°Р С”РЎвЂ Р ВµР Р…РЎвЂљ.
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(13, 18, 32);
        visuals.extreme_bg_color = Color32::from_rgb(23, 30, 48);
        visuals.faint_bg_color = Color32::from_rgb(20, 27, 46);
        visuals.selection.bg_fill = Color32::from_rgb(91, 140, 255);
        ctx.set_visuals(visuals);
        while let Ok(ev) = self.ui_events.try_recv() {
            self.handle_event(ev);
        }
        self.poll_data_channel();
        match self.screen {
            Screen::Auth => self.ui_auth(ctx),
            Screen::Chats => self.ui_chats(ctx),
            Screen::Chat(id) => self.ui_chat(ctx, id),
            Screen::Remote => self.ui_remote(ctx),
            Screen::Ai => {
                let req = self.ai.ui(ctx);
                if let Some((kind, body)) = req {
                    let api = self.clone_api();
                    let tx = self.ui_events_tx.clone();
                    self.rt.spawn(async move {
                        let r = match kind {
                            "article" => api_post(&api, "/aistudio/article", &body).await
                                .map(|v| format!("ok:ai_result:{}", v["markdown"].as_str().unwrap_or(""))),
                            "image" => api_post(&api, "/aistudio/image", &body).await
                                .map(|v| format!("ok:ai_image:{}", v["url"].as_str().unwrap_or(""))),
                            "text" => api_post(&api, "/aistudio/text", &body).await
                                .map(|v| format!("ok:ai_result:{}", v["text"].as_str().unwrap_or(""))),
                            _ => Err(anyhow::anyhow!("unknown")),
                        };
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                    });
                }
            }
            Screen::Call(peer) => self.ui_call(ctx, peer),
        }
    }
}

impl App {
    fn handle_event(&mut self, ev: String) {
        self.busy = false;
        let Some((kind, payload)) = ev.split_once(':') else { return };
        match kind {
            "err" => self.auth_error = payload.to_string(),
            "ok" => self.handle_ok(payload),
            _ => {}
        }
    }

    fn handle_ok(&mut self, payload: &str) {
        let Some((tag, data)) = payload.split_once(':') else { return };
        self.auth_error.clear();
        match tag {
            "registered" | "login_code" => {
                self.pending_code = true;
                self.status = if data.is_empty() {
                    "Р С™Р С•Р Т‘ Р С•РЎвЂљР С—РЎР‚Р В°Р Р†Р В»Р ВµР Р… Р Р…Р В° email".into()
                } else {
                    format!("Dev-Р С”Р С•Р Т‘: {data}")
                };
            }
            "authed" => {
                self.status.clear();
                self.screen = Screen::Chats;
                self.save_session();
                // Р СџРЎС“Р В±Р В»Р С‘Р С”РЎС“Р ВµР С E2E-Р С—РЎС“Р В±Р В»Р С‘РЎвЂЎР Р…РЎвЂ№Р в„– Р С”Р В»РЎР‹РЎвЂЎ.
                let api = self.clone_api();
                let pk = self.secret.public_b64();
                self.my_pub = pk.clone();
                self.rt.spawn(async move {
                    let _ = api.publish_key(&pk).await;
                });
                // Р РЋР Р†Р С•Р в„– id (Р Т‘Р В»РЎРЏ РЎР‚Р В°РЎРѓРЎв‚¬Р С‘РЎвЂћРЎР‚Р С•Р Р†Р С”Р С‘ РЎРѓР Р†Р С•Р С‘РЎвЂ¦ РЎРѓР С•Р С•Р В±РЎвЂ°Р ВµР Р…Р С‘Р в„–).
                let api = self.clone_api();
                let tx = self.ui_events_tx.clone();
                self.rt.spawn(async move {
                    if let Ok(me) = api.me().await {
                        let _ = tx.send(format!("ok:me_id:{}", me.id));
                    }
                });
                self.reload_chats();
            }
            "me_id" => {
                self.me_id = Uuid::parse_str(data).ok();
            }
            "peer_key" => {
                self.chat_peer_key = Some(data.to_string());
            }
            "chats" => {
                if let Ok(list) = serde_json::from_str::<Vec<Chat>>(data) {
                    self.joined_chat_ids = list.iter().map(|c| c.id).collect();
                    self.chats = list;
                }
            }
            "messages" => {
                if let Ok(list) = serde_json::from_str::<Vec<Message>>(data) {
                    self.messages = list;
                }
            }
            "chat_created" => {
                self.reload_chats();
            }
            "discover" => {
                if let Ok(list) = serde_json::from_str::<Vec<Chat>>(data) {
                    self.discover = list;
                }
            }
            "joined" => {
                self.reload_chats();
            }
            "search" => {
                if let Ok(list) = serde_json::from_str::<Vec<crate::api::User>>(data) {
                    self.search_results = list;
                }
            }
            "direct_created" => {
                self.reload_chats();
            }
            "ai_result" => {
                self.ai.busy = false;
                self.ai.result = data.to_string();
            }
            "ai_image" => {
                self.ai.busy = false;
                self.ai.image_url = data.to_string();
            }
            "ws_connected" => {
                self.status = "WS Р С—Р С•Р Т‘Р С”Р В»РЎР‹РЎвЂЎРЎвЂР Р…".into();
                // remote-РЎвЂљРЎР‚Р В°Р Р…РЎРѓР С—Р С•РЎР‚РЎвЂљ Р С‘РЎРѓР С—Р С•Р В»РЎРЉР В·РЎС“Р ВµРЎвЂљ РЎвЂљР С•РЎвЂљ Р В¶Р Вµ WS-Р С”Р В°Р Р…Р В°Р В» РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘Р в„–,
                // Р Р…Р С• РЎвЂљРЎР‚Р ВµР В±РЎС“Р ВµРЎвЂљ РЎРѓР С•Р В±РЎРѓРЎвЂљР Р†Р ВµР Р…Р Р…РЎвЂ№Р в„– mpsc Р Т‘Р В»РЎРЏ capture-Р С—Р С•РЎвЂљР С•Р С”Р В°.
            }
            "ws_event" => self.handle_ws_event(data),
            "remote_started" => {
                self.remote_status = "Р В Р В°Р В·Р Т‘Р В°РЎвЂР С РЎРЊР С”РЎР‚Р В°Р Р…".into();
            }
            _ => {}
        }
    }

    fn handle_ws_event(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return };
        // Remote-РЎРѓР С•Р В±РЎвЂ№РЎвЂљР С‘РЎРЏ Р С‘Р Т‘РЎС“РЎвЂљ Р С•РЎвЂљР Т‘Р ВµР В»РЎРЉР Р…РЎвЂ№Р С Р С—Р С•РЎвЂљР С•Р С”Р С•Р С Р С•Р В±РЎР‚Р В°Р В±Р С•РЎвЂљР С”Р С‘.
        let ev_type = v["type"].as_str().unwrap_or("");
        if ev_type.starts_with("remote:") {
            self.handle_remote_event(&v);
            return;
        }
        if ev_type.starts_with("call:") {
            self.handle_call_event(&v);
            return;
        }
        match ev_type {
            "message:new" => {
                if let Ok(msg) = serde_json::from_value::<Message>(v["payload"]["message"].clone()) {
                    if matches!(self.screen, Screen::Chat(id) if msg.chatId == Some(id)) {
                        self.messages.push(msg);
                    }
                }
            }
            "message:deleted" => {
                if let Ok(id) = serde_json::from_value::<Uuid>(v["payload"]["messageId"].clone()) {
                    for m in &mut self.messages {
                        if m.id == id {
                            m.deleted = true;
                        }
                    }
                }
            }
            "message:edited" => {
                if let Ok(msg) = serde_json::from_value::<Message>(v["payload"].clone()) {
                    for m in &mut self.messages {
                        if m.id == msg.id {
                            m.encryptedContent = msg.encryptedContent.clone();
                            m.edited = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn reload_chats(&mut self) {
        let api = self.clone_api();
        let tx = self.ui_events_tx.clone();
        self.rt.spawn(async move {
            let r = api.chats().await
                .map(|l| format!("ok:chats:{}", serde_json::to_string(&l).unwrap_or_default()));
            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
        });
    }

    // РІвЂќР‚РІвЂќР‚ Auth РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚
    fn ui_auth(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(13, 18, 32)))
            .show(ctx, |ui| {
                ui.add_space(40.0);
                // Р СћРЎвЂР СР Р…Р В°РЎРЏ Р С”Р В°РЎР‚РЎвЂљР С•РЎвЂЎР С”Р В° Р С—Р С• РЎвЂ Р ВµР Р…РЎвЂљРЎР‚РЎС“.
                egui::Frame::none()
                    .fill(Color32::from_rgb(23, 30, 48))
                    .rounding(18.0)
                    .inner_margin(egui::Margin::symmetric(32.0, 28.0))
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(55, 71, 104)))
                    .show(ui, |ui| {
                        ui.set_width(340.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("Cipher")
                                .size(32.0).strong()
                                .color(Color32::from_rgb(91, 140, 255)));
                            ui.label(RichText::new("CHAT")
                                .size(32.0).strong().color(Color32::WHITE));
                            ui.add_space(4.0);
                            ui.label(RichText::new("E2E-Р СР ВµРЎРѓРЎРѓР ВµР Р…Р Т‘Р В¶Р ВµРЎР‚ Р Р…Р В° Rust").small()
                                .color(Color32::from_rgb(154, 167, 189)));
                            ui.add_space(22.0);
                        });

                        let w = 276.0;
                        ui.add(egui::TextEdit::singleline(&mut self.email)
                            .hint_text("Email").desired_width(w));
                        ui.add_space(8.0);
                        ui.add(egui::TextEdit::singleline(&mut self.display_name)
                            .hint_text("Р ВР СРЎРЏ (Р Т‘Р В»РЎРЏ РЎР‚Р ВµР С–Р С‘РЎРѓРЎвЂљРЎР‚Р В°РЎвЂ Р С‘Р С‘)").desired_width(w));
                        ui.add_space(8.0);
                        if self.use_code_auth {
                            if self.pending_code {
                                ui.add(egui::TextEdit::singleline(&mut self.code)
                                    .hint_text("Р С™Р С•Р Т‘ Р С‘Р В· Р С—Р С‘РЎРѓРЎРЉР СР В°").desired_width(w));
                                ui.add_space(8.0);
                            }
                        } else {
                            ui.add(egui::TextEdit::singleline(&mut self.password)
                                .hint_text("Р СџР В°РЎР‚Р С•Р В»РЎРЉ (Р СР С‘Р Р…. 6 РЎРѓР С‘Р СР Р†Р С•Р В»Р С•Р Р†)")
                                .password(true).desired_width(w));
                            ui.add_space(8.0);
                        }

                        let tx = self.ui_events_tx.clone();
                        let accent = Color32::from_rgb(91, 140, 255);

                        // Р С™Р Р…Р С•Р С—Р С”Р С‘ РІР‚вЂќ Р Р…Р В° Р Р†РЎРѓРЎР‹ РЎв‚¬Р С‘РЎР‚Р С‘Р Р…РЎС“ Р С”Р В°РЎР‚РЎвЂљР С•РЎвЂЎР С”Р С‘.
                        if self.use_code_auth {
                            if self.pending_code {
                                let btn = egui::Button::new(RichText::new("Р СџР С•Р Т‘РЎвЂљР Р†Р ВµРЎР‚Р Т‘Р С‘РЎвЂљРЎРЉ Р С”Р С•Р Т‘").strong())
                                    .fill(accent).min_size(egui::vec2(w, 38.0)).rounding(10.0);
                                if ui.add_enabled(!self.busy, btn).clicked() && !self.code.is_empty() {
                                    self.busy = true;
                                    let api = self.clone_api();
                                    let (email, code) = (self.email.clone(), self.code.clone());
                                    self.rt.spawn(async move {
                                        let r = match api.login_verify(&email, &code).await {
                                            Ok(()) => Ok("ok:authed:".to_string()),
                                            Err(_) => api.register_verify(&email, &code).await
                                                .map(|_| "ok:authed:".to_string()),
                                        };
                                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                    });
                                }
                            } else {
                                let r1 = egui::Button::new("Р вЂ”Р В°Р С—РЎР‚Р С•РЎРѓР С‘РЎвЂљРЎРЉ Р С”Р С•Р Т‘ (РЎР‚Р ВµР С–Р С‘РЎРѓРЎвЂљРЎР‚Р В°РЎвЂ Р С‘РЎРЏ)")
                                    .min_size(egui::vec2(w, 34.0)).rounding(10.0);
                                if ui.add_enabled(!self.busy, r1).clicked() && !self.email.is_empty() {
                                    self.busy = true;
                                    let api = self.clone_api();
                                    let (email, name) = (self.email.clone(), self.display_name.clone());
                                    let tx = tx.clone();
                                    self.rt.spawn(async move {
                                        let r = api.register(&email, &name).await
                                            .map(|c| format!("ok:registered:{}", c.unwrap_or_default()));
                                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                    });
                                }
                                ui.add_space(4.0);
                                let r2 = egui::Button::new("Р вЂ”Р В°Р С—РЎР‚Р С•РЎРѓР С‘РЎвЂљРЎРЉ Р С”Р С•Р Т‘ (Р Р†РЎвЂ¦Р С•Р Т‘)")
                                    .min_size(egui::vec2(w, 34.0)).rounding(10.0);
                                if ui.add_enabled(!self.busy, r2).clicked() && !self.email.is_empty() {
                                    self.busy = true;
                                    let api = self.clone_api();
                                    let email = self.email.clone();
                                    let tx = tx.clone();
                                    self.rt.spawn(async move {
                                        let r = api.login(&email).await
                                            .map(|c| format!("ok:login_code:{}", c.unwrap_or_default()));
                                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                    });
                                }
                            }
                        } else {
                            let reg = egui::Button::new(RichText::new("Р РЋР С•Р В·Р Т‘Р В°РЎвЂљРЎРЉ Р В°Р С”Р С”Р В°РЎС“Р Р…РЎвЂљ").strong())
                                .fill(accent).min_size(egui::vec2(w, 38.0)).rounding(10.0);
                            if ui.add_enabled(!self.busy, reg).clicked()
                                && !self.email.is_empty() && !self.display_name.is_empty()
                                && self.password.len() >= 6
                            {
                                self.busy = true;
                                let api = self.clone_api();
                                let (email, name, pw) =
                                    (self.email.clone(), self.display_name.clone(), self.password.clone());
                                let tx = tx.clone();
                                self.rt.spawn(async move {
                                    let r = api.password_register(&email, &name, &pw).await
                                        .map(|_| "ok:authed:".to_string());
                                    let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                });
                            }
                            ui.add_space(4.0);
                            let login = egui::Button::new(RichText::new("Р вЂ™Р С•Р в„–РЎвЂљР С‘").strong())
                                .min_size(egui::vec2(w, 38.0)).rounding(10.0);
                            if ui.add_enabled(!self.busy, login).clicked()
                                && !self.email.is_empty() && !self.password.is_empty()
                            {
                                self.busy = true;
                                let api = self.clone_api();
                                let (email, pw) = (self.email.clone(), self.password.clone());
                                let tx = tx.clone();
                                self.rt.spawn(async move {
                                    let r = api.password_login(&email, &pw).await
                                        .map(|_| "ok:authed:".to_string());
                                    let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                });
                            }
                        }

                        ui.add_space(14.0);
                        if !self.status.is_empty() {
                            ui.label(RichText::new(&self.status)
                                .color(Color32::from_rgb(120, 220, 140)).small());
                        }
                        if !self.auth_error.is_empty() {
                            ui.label(RichText::new(&self.auth_error)
                                .color(Color32::from_rgb(255, 110, 110)).small());
                        }
                    });
                ui.add_space(30.0);
            });
    }

    // РІвЂќР‚РІвЂќР‚ Chats РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚
    fn ui_chats(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("chats_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Р В§Р В°РЎвЂљРЎвЂ№").size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("СЂСџвЂ“Тђ Remote").clicked() {
                        self.screen = Screen::Remote;
                    }
                    if ui.button("РІСљРЃ AI").clicked() {
                        self.screen = Screen::Ai;
                    }
                    if ui.button("РїСвЂ№ Р РЋР С•Р В·Р Т‘Р В°РЎвЂљРЎРЉ").clicked() && !self.new_chat_title.is_empty() {
                        self.busy = true;
                        let api = self.clone_api();
                        let title = self.new_chat_title.clone();
                        let tx = self.ui_events_tx.clone();
                        self.rt.spawn(async move {
                            let r = api.create_chat("channel", &title).await
                                .map(|c| format!("ok:chat_created:{}", c.id));
                            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                        });
                        self.new_chat_title.clear();
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.new_chat_title)
                        .hint_text("Р СњР В°Р В·Р Р†Р В°Р Р…Р С‘Р Вµ Р С”Р В°Р Р…Р В°Р В»Р В°").desired_width(140.0));
                });
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("СЂСџвЂќРЊ Р СџР С•Р С‘РЎРѓР С” Р В»РЎР‹Р Т‘Р ВµР в„–:");
                if ui.add(egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Р С‘Р СРЎРЏ Р С‘Р В»Р С‘ @username").desired_width(200.0)).lost_focus()
                    && !self.search_query.is_empty()
                {
                    let api = self.clone_api();
                    let q = self.search_query.clone();
                    let tx = self.ui_events_tx.clone();
                    self.rt.spawn(async move {
                        let r = api.search_users(&q).await
                            .map(|l| format!("ok:search:{}", serde_json::to_string(&l).unwrap_or_default()));
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                    });
                }
                if ui.button("Р СњР В°Р в„–РЎвЂљР С‘").clicked() && !self.search_query.is_empty() {
                    let api = self.clone_api();
                    let q = self.search_query.clone();
                    let tx = self.ui_events_tx.clone();
                    self.rt.spawn(async move {
                        let r = api.search_users(&q).await
                            .map(|l| format!("ok:search:{}", serde_json::to_string(&l).unwrap_or_default()));
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                    });
                }
            });
            for u in self.search_results.clone() {
                ui.horizontal(|ui| {
                    let name = u.displayName.clone().unwrap_or_else(|| u.id.to_string()[..8].into());
                    ui.label(RichText::new(format!("СЂСџвЂВ¤ {name}")));
                    if ui.small_button("СЂСџвЂ™В¬ Р вЂќР С‘Р В°Р В»Р С•Р С–").clicked() {
                        let api = self.clone_api();
                        let peer = u.id;
                        let tx = self.ui_events_tx.clone();
                        self.rt.spawn(async move {
                            let r = api.create_direct(peer).await
                                .map(|c| format!("ok:direct_created:{}", c.id));
                            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                        });
                    }
                });
            }
            ui.separator();
            // Р С™Р В°РЎвЂљР В°Р В»Р С•Р С– Р С”Р В°Р Р…Р В°Р В»Р С•Р Р†: discover + Р С—Р С•Р Т‘Р С—Р С‘РЎРѓР С”Р В°.
            ui.horizontal(|ui| {
                ui.label(RichText::new("СЂСџРЉС’ Р С™Р В°РЎвЂљР В°Р В»Р С•Р С– Р С”Р В°Р Р…Р В°Р В»Р С•Р Р†:").strong());
                if ui.small_button("Р С›Р В±Р Р…Р С•Р Р†Р С‘РЎвЂљРЎРЉ Р С”Р В°РЎвЂљР В°Р В»Р С•Р С–").clicked() || self.discover.is_empty() {
                    let api = self.clone_api();
                    let tx = self.ui_events_tx.clone();
                    self.rt.spawn(async move {
                        let r = api.discover().await
                            .map(|l| format!("ok:discover:{}", serde_json::to_string(&l).unwrap_or_default()));
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                    });
                }
            });
            for d in self.discover.clone() {
                if self.joined_chat_ids.contains(&d.id) {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.label(format!("СЂСџвЂњСћ {}", d.title.clone().unwrap_or_default()));
                    if ui.small_button("РІС›вЂў Р СџР С•Р Т‘Р С—Р С‘РЎРѓР В°РЎвЂљРЎРЉРЎРѓРЎРЏ").clicked() {
                        let api = self.clone_api();
                        let id = d.id;
                        let tx = self.ui_events_tx.clone();
                        self.rt.spawn(async move {
                            let r = api.join_chat(id).await.map(|_| "ok:joined:".to_string());
                            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                        });
                    }
                });
            }
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for chat in self.chats.clone() {
                    let title = chat.title.clone().unwrap_or_else(|| "Р вЂР ВµР В· Р Р…Р В°Р В·Р Р†Р В°Р Р…Р С‘РЎРЏ".into());
                    let id = chat.id;
                    if ui.add(
                        egui::Button::new(RichText::new(format!("#{title}")).size(15.0))
                            .fill(Color32::from_rgb(240, 245, 255))
                            .min_size(egui::vec2(ui.available_width(), 40.0)),
                    ).clicked() {
                        self.open_chat(id);
                    }
                }
                if self.chats.is_empty() {
                    ui.label("Р СџР С•Р С”Р В° Р Р…Р ВµРЎвЂљ РЎвЂЎР В°РЎвЂљР С•Р Р†.");
                }
            });
        });
    }

    fn open_chat(&mut self, id: Uuid) {
        self.screen = Screen::Chat(id);
        self.messages.clear();
        self.chat_peer_key = None;
        self.chat_is_direct = self.chats.iter()
            .find(|c| c.id == id).map(|c| c.chat_type == "direct").unwrap_or(false);
        self.connect_ws();
        let api = self.clone_api();
        let tx = self.ui_events_tx.clone();
        self.rt.spawn(async move {
            let r = api.messages(id).await
                .map(|l| format!("ok:messages:{}", serde_json::to_string(&l).unwrap_or_default()));
            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
        });
        // Р вЂќР В»РЎРЏ direct: Р Т‘Р С•РЎРѓРЎвЂљР В°РЎвЂР С Р С—РЎС“Р В±Р В»Р С‘РЎвЂЎР Р…РЎвЂ№Р в„– Р С”Р В»РЎР‹РЎвЂЎ РЎРѓР С•Р В±Р ВµРЎРѓР ВµР Т‘Р Р…Р С‘Р С”Р В°.
        if self.chat_is_direct {
            let api = self.clone_api();
            let me_id = self.me_id;
            let tx = self.ui_events_tx.clone();
            self.rt.spawn(async move {
                if let Ok(parts) = api.participants(id).await {
                    if let Some(peer) = parts.iter().find(|p| Some(p.id) != me_id) {
                        if let Ok(Some(pk)) = api.public_key(peer.id).await {
                            let _ = tx.send(format!("ok:peer_key:{pk}"));
                        }
                    }
                }
            });
        }
    }

    fn connect_ws(&mut self) {
        if self.ws_out.is_some() {
            return;
        }
        let Some(token) = self.api.token.read().unwrap().clone() else { return };
        let url = self.api.base.replacen("http", "ws", 1) + "/ws";
        let tx = self.ui_events_tx.clone();
        // std-Р С”Р В°Р Р…Р В°Р В» Р Т‘Р В»РЎРЏ remote-РЎвЂљРЎР‚Р В°Р Р…РЎРѓР С—Р С•РЎР‚РЎвЂљР В° (capture-Р С—Р С•РЎвЂљР С•Р С”/Р С”Р С•Р Р…РЎвЂљРЎР‚Р С•Р В»РЎвЂРЎР‚), Р СР С•РЎРѓРЎвЂљ Р Р† tokio.
        let (r_tx, r_rx) = std::sync::mpsc::channel::<String>();
        self.remote_tx = Some(r_tx);
        self.rt.spawn(async move {
            match ws::connect(&url, &token).await {
                Ok((client, mut rx)) => {
                    let outgoing = client.outgoing.clone();
                    let _ = tx.send("ok:ws_connected:".into());
                    // Р СљР С•РЎРѓРЎвЂљ: std-Р С•РЎвЂљР С—РЎР‚Р В°Р Р†Р С‘РЎвЂљР ВµР В»Р С‘ remote РІвЂ вЂ™ tokio WS.
                    std::thread::spawn(move || {
                        while let Ok(m) = r_rx.recv() {
                            if outgoing.send(m).is_err() {
                                break;
                            }
                        }
                    });
                    while let Some(txt) = rx.recv().await {
                        let _ = tx.send(format!("ok:ws_event:{}", txt.replace('\n', " ")));
                    }
                }
                Err(e) => {
                    let _ = tx.send(format!("err:WS: {e}"));
                }
            }
        });
    }

    // РІвЂќР‚РІвЂќР‚ Remote-Р Т‘Р С•РЎРѓРЎвЂљРЎС“Р С— РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚
    fn handle_remote_event(&mut self, v: &serde_json::Value) {
        match v["type"].as_str().unwrap_or("") {
            "remote:screen-info" => {
                if let Some(HostToController::ScreenInfo { monitors }) =
                    remote::parse_host_msg(&v["payload"])
                {
                    self.remote_screen_info = Some(monitors);
                }
            }
            "remote:frame" => {
                if let Some(HostToController::VideoFrame { data, .. }) =
                    remote::parse_host_msg(&v["payload"])
                {
                    self.remote_frame = Some(data);
                }
            }
            "remote:control" => {
                // Р СљРЎвЂ№ РЎвЂ¦Р С•РЎРѓРЎвЂљ: Р С”Р С•Р СР В°Р Р…Р Т‘Р В° Р С”Р С•Р Р…РЎвЂљРЎР‚Р С•Р В»РЎвЂРЎР‚Р В° РІвЂ вЂ™ Р С•РЎвЂЎР ВµРЎР‚Р ВµР Т‘РЎРЉ РЎРѓР ВµРЎРѓРЎРѓР С‘Р С‘.
                if let (Some(session), Some(cmd)) =
                    (self.host_session.as_ref(), remote::parse_host_command(&v["payload"]))
                {
                    match cmd {
                        cipherchat_remote_host::HostCommand::Input(ev) => session.push_input(ev),
                        cipherchat_remote_host::HostCommand::SelectMonitor(i) => session.select_monitor(i),
                        cipherchat_remote_host::HostCommand::SetClipboard(t) => session.set_clipboard(t),
                        cipherchat_remote_host::HostCommand::RequestKeyframe => session.request_keyframe(),
                    }
                }
            }
            _ => {}
        }
    }

    fn start_host(&mut self, target: Uuid) {
        let Some(tx) = self.remote_tx.clone() else {
            self.remote_status = "WS Р Р…Р Вµ Р С—Р С•Р Т‘Р С”Р В»РЎР‹РЎвЂЎРЎвЂР Р…".into();
            return;
        };
        let sink = remote::HostWsSink { target, out: tx };
        self.host_session = Some(HostSession::start(8, sink));
        self.remote_target = Some(target);
        self.remote_status = "Р В Р В°Р В·Р Т‘Р В°РЎвЂР С РЎРЊР С”РЎР‚Р В°Р Р…".into();
    }

    fn stop_host(&mut self) {
        if let Some(s) = self.host_session.take() {
            s.stop();
        }
        self.remote_status = String::new();
    }

    fn ui_remote(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("remote_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("РІвЂ С’").clicked() {
                    self.stop_host();
                    self.screen = Screen::Chats;
                }
                ui.label(RichText::new("СЂСџвЂ“Тђ Р Р€Р Т‘Р В°Р В»РЎвЂР Р…Р Р…РЎвЂ№Р в„– Р Т‘Р С•РЎРѓРЎвЂљРЎС“Р С—").size(18.0).strong());
                ui.label(RichText::new(&self.remote_status).small().weak());
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Peer (user id):");
                ui.add(egui::TextEdit::singleline(&mut self.remote_target_str)
                    .desired_width(280.0));
            });
            ui.horizontal(|ui| {
                let target = self.remote_target_str.trim().parse::<Uuid>().ok();
                if ui.button("РІвЂ“В¶ Р В Р В°Р В·Р Т‘Р В°Р Р†Р В°РЎвЂљРЎРЉ РЎРЊР С”РЎР‚Р В°Р Р…").clicked() {
                    if let Some(t) = target {
                        self.connect_ws();
                        self.start_host(t);
                    }
                }
                if ui.button("РІвЂ“В  Р РЋРЎвЂљР С•Р С—").clicked() {
                    self.stop_host();
                }
                // Р С™Р С•Р Р…РЎвЂљРЎР‚Р С•Р В»РЎвЂРЎР‚: Р Р†РЎвЂ№Р В±Р С•РЎР‚ Р СР С•Р Р…Р С‘РЎвЂљР С•РЎР‚Р В°.
                let mut sel_monitor = self.remote_selected_monitor;
                let monitors = self.remote_screen_info.clone().unwrap_or_default();
                egui::ComboBox::from_label("Р СљР С•Р Р…Р С‘РЎвЂљР С•РЎР‚")
                    .selected_text(if monitors.is_empty() {
                        "РІР‚вЂќ".into()
                    } else {
                        let m = &monitors[sel_monitor.min(monitors.len() - 1)];
                        format!("#{} {}x{} (DPI {:.2})", m.index, m.width, m.height, m.dpi_scale)
                    })
                    .show_ui(ui, |ui| {
                        for m in &monitors {
                            ui.selectable_value(&mut sel_monitor, m.index, format!("#{}", m.index));
                        }
                    });
                if sel_monitor != self.remote_selected_monitor {
                    self.remote_selected_monitor = sel_monitor;
                    if let (Some(tx), Some(t)) = (self.remote_tx.clone(), self.remote_target) {
                        remote::select_monitor(&tx, t, sel_monitor);
                    }
                }
                if ui.button("СЂСџвЂњвЂ№ Р вЂ™ Р В±РЎС“РЎвЂћР ВµРЎР‚ РЎвЂ¦Р С•РЎРѓРЎвЂљР В°").clicked() {
                    if let (Some(tx), Some(t)) = (self.remote_tx.clone(), target.or(self.remote_target)) {
                        let text = self.remote_clipboard_text.clone();
                        if !text.is_empty() {
                            let ev = json!({
                                "type": "remote:control",
                                "payload": { "toUserId": t,
                                    "msg": { "Clipboard": { "text": text } } }
                            });
                            let _ = tx.send(ev.to_string());
                        }
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.remote_clipboard_text)
                    .hint_text("Р СћР ВµР С”РЎРѓРЎвЂљ Р Р† Р В±РЎС“РЎвЂћР ВµРЎР‚ РЎвЂ¦Р С•РЎРѓРЎвЂљР В°").desired_width(180.0));
            });
            ui.separator();

            // Р вЂ™Р С‘Р Т‘ Р С”Р С•Р Р…РЎвЂљРЎР‚Р С•Р В»РЎвЂРЎР‚Р В°: Р С—Р С•Р С”Р В°Р В·РЎвЂ№Р Р†Р В°Р ВµР С Р С—Р С•РЎРѓР В»Р ВµР Т‘Р Р…Р С‘Р в„– Р С”Р В°Р Т‘РЎР‚ РЎвЂ¦Р С•РЎРѓРЎвЂљР В°.
            if let Some(jpeg) = self.remote_frame.clone() {
                if let Ok(img) = image::load_from_memory(&jpeg) {
                    let rgba = img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let tex = self.remote_frame_tex.get_or_insert_with(|| {
                        ctx.load_texture("remote", color.clone(), egui::TextureOptions::default())
                    });
                    tex.set(color, egui::TextureOptions::default());
                    let tex_id = tex.id();
                    let size_vec = egui::Vec2::new(
                        ui.available_width(),
                        ui.available_width() * size[1] as f32 / size[0] as f32,
                    );
                    let img_resp = ui.add(egui::Image::new((tex_id, size_vec)));
                    // Р Р€Р С—РЎР‚Р В°Р Р†Р В»Р ВµР Р…Р С‘Р Вµ Р СРЎвЂ№РЎв‚¬РЎРЉРЎР‹: Р С”Р С•Р С•РЎР‚Р Т‘Р С‘Р Р…Р В°РЎвЂљРЎвЂ№ РІвЂ вЂ™ Р Р…Р С•РЎР‚Р СР В°Р В»Р С‘Р В·Р С•Р Р†Р В°Р Р…Р Р…РЎвЂ№Р Вµ РІвЂ вЂ™ РЎвЂ¦Р С•РЎРѓРЎвЂљ.
                    if let Some(target) = self.remote_target {
                        let tx_opt = self.remote_tx.clone();
                        if let (Some(tx), Some(rect)) = (tx_opt, Some(img_resp.rect)) {
                            let norm = |pos: egui::Pos2| -> (f32, f32) {
                                (
                                    ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
                                    ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
                                )
                            };
                            ui.input(|i| {
                                for ev in &i.events {
                                    match ev {
                                        egui::Event::PointerButton { pos, button, pressed, .. } => {
                                            let mb = match button {
                                                egui::PointerButton::Secondary =>
                                                    cipherchat_remote_protocol::MouseButton::Right,
                                                egui::PointerButton::Middle =>
                                                    cipherchat_remote_protocol::MouseButton::Middle,
                                                _ => cipherchat_remote_protocol::MouseButton::Left,
                                            };
                                            let (nx, ny) = norm(*pos);
                                            remote::send_input(&tx, target, cipherchat_remote_protocol::InputEvent::MouseButton {
                                                x: nx, y: ny, button: mb, down: *pressed,
                                            });
                                        }
                                        egui::Event::PointerMoved(pos) => {
                                            let (nx, ny) = norm(*pos);
                                            remote::send_input(&tx, target, cipherchat_remote_protocol::InputEvent::MouseMove {
                                                x: nx, y: ny,
                                            });
                                        }
                                        egui::Event::Text(text) => {
                                            remote::send_input(&tx, target, cipherchat_remote_protocol::InputEvent::Text {
                                                text: text.clone(),
                                            });
                                        }
                                        egui::Event::Key { key, pressed, modifiers, .. } => {
                                            if let Some(vk) = remote::egui_key_to_vk(*key) {
                                                remote::send_input(&tx, target, cipherchat_remote_protocol::InputEvent::Key {
                                                    code: vk, down: *pressed,
                                                    modifiers: remote::egui_mods(*modifiers),
                                                });
                                            }
                                        }
                                        egui::Event::MouseWheel { unit, delta, .. } => {
                                            let d = match unit {
                                                egui::MouseWheelUnit::Line => delta.y * 3.0,
                                                _ => delta.y * 30.0,
                                            };
                                            if d.abs() > 0.01 {
                                                remote::send_input(&tx, target, cipherchat_remote_protocol::InputEvent::Scroll { delta_y: d });
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            });
                        }
                    }
                }
            } else {
                ui.label("Р С›Р В¶Р С‘Р Т‘Р В°Р ВµР С Р С”Р В°Р Т‘РЎР‚РЎвЂ№ Р С•РЎвЂљ РЎвЂ¦Р С•РЎРѓРЎвЂљР В°РІР‚В¦");
            }
            if !self.remote_status.is_empty() {
                ui.label(RichText::new(&self.remote_status).small().weak());
            }
        });
    }

    // РІвЂќР‚РІвЂќР‚ Р вЂ”Р Р†Р С•Р Р…Р С”Р С‘ (WebRTC) РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚
    fn ensure_call_transport(&mut self) -> std::sync::mpsc::Sender<String> {
        self.connect_ws();
        self.remote_tx.clone().expect("WS transport")
    }

    /// Р СџР С•Р В»РЎС“РЎвЂЎР С‘РЎвЂљРЎРЉ data channel Р С‘ Р В·Р В°Р С—РЎС“РЎРѓРЎвЂљР С‘РЎвЂљРЎРЉ Р В°РЎС“Р Т‘Р С‘Р С• (Р СР С‘Р С”+Р Т‘Р С‘Р Р…Р В°Р СР С‘Р С”) Р С—РЎР‚Р С‘ Р С—Р С•РЎРЏР Р†Р В»Р ВµР Р…Р С‘Р С‘.
    fn poll_data_channel(&mut self) {
        if let Some(rx) = &self.dc_rx {
            if let Ok(dc) = rx.try_recv() {
                // Р вЂ™РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р Вµ PCM РІвЂ вЂ™ Р С”Р С•Р В»Р С•Р Р…Р С”Р С‘.
                let (sp_tx, sp_rx) = std::sync::mpsc::channel::<Vec<u8>>();
                dc.on_message(Box::new(move |msg| {
                    let sp_tx = sp_tx.clone();
                    let data = msg.data.to_vec();
                    Box::pin(async move {
                        let _ = sp_tx.send(data);
                    })
                }));
                if let Err(e) = crate::audio::start_speaker(sp_rx) {
                    self.call_status = format!("Р В°РЎС“Р Т‘Р С‘Р С•-Р Р†РЎвЂ№РЎвЂ¦Р С•Р Т‘: {e}");
                }
                self.dc = Some(dc);
                self.call_status = "Р РЋР С•Р ВµР Т‘Р С‘Р Р…Р ВµР Р…Р С• СЂСџР‹в„ў".into();
            }
        }
        // Р СљР С‘Р С”РЎР‚Р С•РЎвЂћР С•Р Р…: Р В·Р В°Р С—РЎС“РЎРѓР С”Р В°Р ВµР С Р С•Р Т‘Р С‘Р Р… РЎР‚Р В°Р В·, Р С”Р С•Р С–Р Т‘Р В° Р С”Р В°Р Р…Р В°Р В» Р С•РЎвЂљР С”РЎР‚РЎвЂ№РЎвЂљ.
        if let (Some(dc), None) = (self.dc.clone(), self.audio.as_ref()) {
            let open = dc.ready_state()
                == webrtc::data_channel::data_channel_state::RTCDataChannelState::Open;
            if open {
                let (mic_tx, mic_rx) = std::sync::mpsc::channel::<Vec<u8>>();
                // Р СџР С•РЎвЂљР С•Р С”: mic_rx РІвЂ вЂ™ dc.send (async) РЎвЂЎР ВµРЎР‚Р ВµР В· Р С•РЎвЂљР Т‘Р ВµР В»РЎРЉР Р…РЎвЂ№Р в„– runtime.
                let dc2 = dc.clone();
                std::thread::spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .expect("rt");
                    rt.block_on(async move {
                        while let Ok(chunk) = mic_rx.recv() {
                            if dc2.send(&bytes::Bytes::from(chunk)).await.is_err() {
                                break;
                            }
                        }
                    });
                });
                match crate::audio::start_mic(move |bytes| {
                    let _ = mic_tx.send(bytes);
                }) {
                    Ok(s) => self.audio = Some(s),
                    Err(e) => self.call_status = format!("Р СР С‘Р С”РЎР‚Р С•РЎвЂћР С•Р Р…: {e}"),
                }
            }
        }
    }

    fn handle_call_event(&mut self, v: &serde_json::Value) {
        let from = v["payload"]["fromUserId"]
            .as_str().and_then(|s| Uuid::parse_str(s).ok());
        let sdp = v["payload"]["sdp"].as_str().unwrap_or("");
        let cand = v["payload"]["candidate"].as_str().unwrap_or("");
        match v["type"].as_str().unwrap_or("") {
            "call:offer" => {
                // Р вЂ™РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р в„– Р В·Р Р†Р С•Р Р…Р С•Р С”: РЎРѓР С•РЎвЂ¦РЎР‚Р В°Р Р…РЎРЏР ВµР С offer, Р С—Р С•Р С”Р В°Р В·РЎвЂ№Р Р†Р В°Р ВµР С Р С—РЎР‚Р С‘Р С–Р В»Р В°РЎв‚¬Р ВµР Р…Р С‘Р Вµ.
                if let Some(from) = from {
                    self.incoming_call = Some(from);
                    self.incoming_offer = Some(sdp.to_string());
                    self.call_status = "Р вЂ™РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р в„– Р В·Р Р†Р С•Р Р…Р С•Р С”РІР‚В¦".into();
                }
            }
            "call:answer" => {
                // Р вЂ™РЎвЂ№Р В·РЎвЂ№Р Р†Р В°Р ВµР СР В°РЎРЏ РЎРѓРЎвЂљР С•РЎР‚Р С•Р Р…Р В° Р С•РЎвЂљР Р†Р ВµРЎвЂљР С‘Р В»Р В°.
                let pc = self.call_pc.clone();
                let sdp = sdp.to_string();
                if let Some(pc) = pc {
                    let tx = self.ui_events_tx.clone();
                    self.rt.spawn(async move {
                        let r: Result<String, anyhow::Error> = crate::call::apply_answer(&pc, &sdp).await
                            .map(|_| "ok:call_answered:".to_string());
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:call: {e}")));
                    });
                }
            }
            "call:ice" => {
                if let Some(pc) = self.call_pc.clone() {
                    if !cand.is_empty() {
                        let cand = cand.to_string();
                        self.rt.spawn(async move {
                            let _ = crate::call::add_ice(&pc, &cand).await;
                        });
                    }
                }
            }
            "call:end" => {
                self.call_pc = None;
                self.call_peer = None;
                self.incoming_call = None;
                self.call_status = "Р вЂ”Р Р†Р С•Р Р…Р С•Р С” Р В·Р В°Р Р†Р ВµРЎР‚РЎв‚¬РЎвЂР Р…".into();
            }
            _ => {}
        }
        if let Some(f) = from {
            let _ = f;
        }
    }

    fn start_outgoing_call(&mut self, peer: Uuid) {
        let tx = self.ensure_call_transport();
        self.call_peer = Some(peer);
        self.call_status = "Р вЂ”Р Р†Р С•Р Р…Р С‘Р СРІР‚В¦".into();
        self.screen = Screen::Call(peer);
        let (dtx, drx) = std::sync::mpsc::channel::<Arc<webrtc::data_channel::RTCDataChannel>>();
        self.dc_rx = Some(drx);
        self.rt.spawn(async move {
            let r: Result<String, anyhow::Error> = async {
                let pc = crate::call::new_peer_connection().await?;
                let sdp = crate::call::create_offer(&pc, dtx.clone()).await?;
                crate::call::signal(&tx, "call:offer", peer, &sdp);
                Ok("call_offered".to_string())
            }.await;
            let _ = tx.send(match r {
                Ok(m) => format!("ok:{m}:"),
                Err(e) => format!("err:call: {e}"),
            });
        });
    }

    fn accept_incoming_call(&mut self) {
        let Some(peer) = self.incoming_call.take() else { return };
        let offer_sdp = self.incoming_offer.take();
        let tx = self.ensure_call_transport();
        let (dtx, drx) = std::sync::mpsc::channel::<Arc<webrtc::data_channel::RTCDataChannel>>();
        self.dc_rx = Some(drx);
        self.call_peer = Some(peer);
        self.screen = Screen::Call(peer);
        self.call_status = "Р РЋР С•Р ВµР Т‘Р С‘Р Р…РЎРЏР ВµР СРІР‚В¦".into();
        self.rt.spawn(async move {
            let r = async {
                let pc = crate::call::new_peer_connection().await?;
                let Some(offer) = offer_sdp else {
                    anyhow::bail!("Р Р…Р ВµРЎвЂљ offer");
                };
                let answer = crate::call::accept_offer(&pc, &offer, dtx.clone()).await?;
                crate::call::signal(&tx, "call:answer", peer, &answer);
                Ok("call_accepted".to_string())
            }.await;
            let _ = tx.send(match r {
                Ok(m) => format!("ok:{m}:"),
                Err(e) => format!("err:call: {e}"),
            });
        });
    }

    fn hangup_call(&mut self) {
        if let (Some(tx), Some(peer)) = (self.remote_tx.clone(), self.call_peer) {
            crate::call::signal(&tx, "call:end", peer, "");
        }
        if let Some(a) = self.audio.take() {
            a.stop();
        }
        self.dc = None;
        self.dc_rx = None;
        self.call_pc = None;
        self.call_peer = None;
        self.call_status = "Р вЂ”Р Р†Р С•Р Р…Р С•Р С” Р В·Р В°Р Р†Р ВµРЎР‚РЎв‚¬РЎвЂР Р…".into();
    }

    fn ui_call(&mut self, ctx: &egui::Context, peer: Uuid) {
        egui::TopBottomPanel::top("call_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("РІвЂ С’").clicked() {
                    self.screen = Screen::Chats;
                }
                ui.label(RichText::new("СЂСџвЂњС› Р вЂ”Р Р†Р С•Р Р…Р С•Р С”").size(18.0).strong());
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                if self.call_pc.is_none() && self.incoming_call.is_none() {
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        ui.label("Peer (user id):");
                        ui.add(egui::TextEdit::singleline(&mut self.remote_target_str)
                            .hint_text("user id").desired_width(300.0));
                    });
                    if ui.add_enabled(
                        self.remote_target_str.trim().parse::<Uuid>().is_ok(),
                        egui::Button::new("СЂСџвЂњС› Р СџР С•Р В·Р Р†Р С•Р Р…Р С‘РЎвЂљРЎРЉ"),
                    ).clicked()
                    {
                        self.connect_ws();
                        if let Ok(t) = self.remote_target_str.trim().parse::<Uuid>() {
                            self.start_outgoing_call(t);
                        }
                    }
                    ui.add_space(20.0);
                }
                ui.label(RichText::new(format!("СЂСџвЂВ¤ {}", peer)).size(16.0));
                ui.add_space(16.0);
                ui.label(RichText::new(&self.call_status).size(20.0));
                ui.add_space(24.0);
                if ui.button("СЂСџвЂњВµ Р вЂ”Р В°Р Р†Р ВµРЎР‚РЎв‚¬Р С‘РЎвЂљРЎРЉ").clicked() {
                    self.hangup_call();
                    self.screen = Screen::Chats;
                }
            });
        });
        // Р вЂ™РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р в„– Р В·Р Р†Р С•Р Р…Р С•Р С” РІР‚вЂќ Р СР С•Р Т‘Р В°Р В»РЎРЉР Р…Р С•Р Вµ Р С—РЎР‚Р С‘Р С–Р В»Р В°РЎв‚¬Р ВµР Р…Р С‘Р Вµ.
        if self.incoming_call.is_some() && self.call_pc.is_none() {
            egui::Window::new("СЂСџвЂњС› Р вЂ™РЎвЂ¦Р С•Р Т‘РЎРЏРЎвЂ°Р С‘Р в„– Р В·Р Р†Р С•Р Р…Р С•Р С”").collapsible(false).show(ctx, |ui| {
                ui.label(format!("Р С›РЎвЂљ: {}", self.incoming_call.unwrap()));
                ui.horizontal(|ui| {
                    if ui.button("РІСљвЂ¦ Р СџРЎР‚Р С‘Р Р…РЎРЏРЎвЂљРЎРЉ").clicked() {
                        self.accept_incoming_call();
                    }
                    if ui.button("РІСњРЉ Р С›РЎвЂљР С”Р В»Р С•Р Р…Р С‘РЎвЂљРЎРЉ").clicked() {
                        if let (Some(tx), Some(p)) = (self.remote_tx.clone(), self.incoming_call) {
                            crate::call::signal(&tx, "call:end", p, "");
                        }
                        self.incoming_call = None;
                        self.call_status = String::new();
                    }
                });
            });
        }
    }

    // РІвЂќР‚РІвЂќР‚ Chat РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚РІвЂќР‚
    fn ui_chat(&mut self, ctx: &egui::Context, chat_id: Uuid) {
        let chat_title = self.chats.iter()
            .find(|c| c.id == chat_id)
            .and_then(|c| c.title.clone())
            .unwrap_or_else(|| "Р В§Р В°РЎвЂљ".into());
        egui::TopBottomPanel::top("chat_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("РІвЂ С’").clicked() {
                    self.screen = Screen::Chats;
                }
                ui.label(RichText::new(chat_title).size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(&self.status).small().weak());
                });
            });
        });
        egui::TopBottomPanel::bottom("chat_input").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let send_btn = ui.add_enabled(!self.input.is_empty(), egui::Button::new("РІС›В¤"));
                let input = ui.add(egui::TextEdit::singleline(&mut self.input)
                    .hint_text("Р РЋР С•Р С•Р В±РЎвЂ°Р ВµР Р…Р С‘Р ВµРІР‚В¦").desired_width(ui.available_width()));
                let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ((send_btn.clicked() || enter) && !self.input.is_empty()) {
                    let text = std::mem::take(&mut self.input);
                    // E2E Р Т‘Р В»РЎРЏ direct-РЎвЂЎР В°РЎвЂљР С•Р Р†: РЎв‚¬Р С‘РЎвЂћРЎР‚РЎС“Р ВµР С Р С”Р В»РЎР‹РЎвЂЎР С•Р С РЎРѓР С•Р В±Р ВµРЎРѓР ВµР Т‘Р Р…Р С‘Р С”Р В°.
                    let content = if self.chat_is_direct {
                        match (self.chat_peer_key.as_ref(), self.me_id) {
                            (Some(pk), _) => self.secret.encrypt_b64(pk, text.as_bytes())
                                .unwrap_or(text.clone()),
                            _ => text.clone(), // Р С”Р В»РЎР‹РЎвЂЎ Р Р…Р Вµ Р С—Р С•Р В»РЎС“РЎвЂЎР ВµР Р… РІР‚вЂќ fallback
                        }
                    } else {
                        text.clone()
                    };
                    let ev = serde_json::json!({
                        "type": "message:new",
                        "payload": {
                            "chatId": chat_id,
                            "clientMsgId": Uuid::new_v4().to_string(),
                            "encryptedContent": content,
                        }
                    });
                    if let Some(ws) = &self.ws_out {
                        let _ = ws.outgoing.send(ev.to_string());
                    } else {
                        self.status = "WS Р Р…Р Вµ Р С—Р С•Р Т‘Р С”Р В»РЎР‹РЎвЂЎРЎвЂР Р…".into();
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for m in &self.messages {
                    // E2E-РЎР‚Р В°РЎРѓРЎв‚¬Р С‘РЎвЂћРЎР‚Р С•Р Р†Р С”Р В°: РЎРѓР Р†Р С•РЎвЂ РІР‚вЂќ РЎРѓР Р†Р С•Р С‘Р С Р С—РЎС“Р В±Р В»Р С‘РЎвЂЎР Р…РЎвЂ№Р С, РЎвЂЎРЎС“Р В¶Р С•Р Вµ РІР‚вЂќ Р С”Р В»РЎР‹РЎвЂЎР С•Р С РЎРѓР С•Р В±Р ВµРЎРѓР ВµР Т‘Р Р…Р С‘Р С”Р В°.
                    let raw = m.encryptedContent.clone().unwrap_or_default();
                    let text = if raw.is_empty() { raw } else {
                        let author = m.authorId;
                        let key_b64 = if author.is_some() && self.me_id == author {
                            Some(self.my_pub.clone())
                        } else {
                            self.chat_peer_key.clone()
                        };
                        match key_b64 {
                            Some(k) => self.secret.decrypt_b64(&k, &raw)
                                .map(|b| String::from_utf8_lossy(&b).to_string())
                                .unwrap_or_else(|_| raw),
                            None => raw,
                        }
                    };
                    let body = if m.deleted {
                        RichText::new("РЎРѓР С•Р С•Р В±РЎвЂ°Р ВµР Р…Р С‘Р Вµ РЎС“Р Т‘Р В°Р В»Р ВµР Р…Р С•").weak().italics()
                    } else if m.edited {
                        RichText::new(format!("{text} (Р С‘Р В·Р СР ВµР Р…Р ВµР Р…Р С•)"))
                    } else {
                        RichText::new(text)
                    };
                    ui.label(body);
                    ui.separator();
                }
            });
        });
    }
}

pub type EventTx = Tx;

