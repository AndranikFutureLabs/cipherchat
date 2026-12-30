//! Приложение CipherChat: экраны Auth → Chats → Chat.

use egui::{Color32, RichText, TextureHandle};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{Api, Chat, Message};
use cipherchat_crypto::SecretKey;
use crate::remote;
use crate::ws;
use crate::rhost::HostSession;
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
    pub last_error: String,
    pub about_open: bool,
    pub logo_tex: Option<egui::TextureHandle>,
    pub log_path: std::path::PathBuf,
    pub me_name: String,
    pub me_email: String,
    pub discover: Vec<Chat>,
    pub joined_chat_ids: Vec<Uuid>,

    // chat
    pub messages: Vec<Message>,
    pub input: String,
    pub attach_path: Option<String>,
    pub attach_name: String,
    pub attach_uploading: bool,
    pub ws_out: Option<ws::WsClient>,
    pub ui_events: std::sync::mpsc::Receiver<String>,
    pub ui_events_tx: std::sync::mpsc::Sender<String>,

    // remote
    pub host_session: Option<HostSession>,
    /// WS-отправитель для remote (транспорт).
    pub remote_tx: Option<std::sync::mpsc::Sender<String>>,
    pub remote_target: Option<Uuid>,
    pub remote_target_str: String,
    pub remote_frame: Option<Vec<u8>>, // последний JPEG
    pub remote_frame_tex: Option<TextureHandle>,
    pub remote_screen_info: Option<Vec<cipherchat_remote_protocol::MonitorInfo>>,
    pub remote_selected_monitor: usize,
    pub remote_clipboard_text: String,
    pub remote_status: String,

    // ai studio
    pub ai: crate::ai::AiStudio,

    // E2E: РС”РВ»РЎР‹РЎвЂЎ РЎРѓРС•РВ±РВµРЎРѓРВµРТ‘РР…РС‘РС”РВ° РТ‘РВ»РЎРЏ РЎвЂљРВµРС”РЎС“РЎвЂ°РВµРС–РС• direct-РЎвЂЎРВ°РЎвЂљРВ°, Р СР С•Рв„– РС—РЎС“РВ±РВ»РС‘РЎвЂЎРР…РЎвЂ№Рв„–, Р СР С•Рв„– id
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
    /// Data channel активного звонка.
    pub dc: Option<Arc<webrtc::data_channel::RTCDataChannel>>,
    /// РСџРЎР‚РС‘РЎвЂР С data channel РС•РЎвЂљ webrtc-rs.
    pub dc_rx: Option<std::sync::mpsc::Receiver<Arc<webrtc::data_channel::RTCDataChannel>>>,
    /// Аудио-потоки текущего звонка.
    pub audio: Option<crate::audio::AudioStreams>,
}

type Tx = std::sync::mpsc::Sender<String>;

/// POST с авторизацией, ответ — serde_json::Value.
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
    /// Диалог выбора файла: только desktop (на Android — недоступно).
    fn log_line(&self, msg: &str) {
        use std::io::Write;
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.log_path) {
            let _ = writeln!(f, "[{ts}] {msg}");
        }
        eprintln!("[{ts}] {msg}");
    }

    #[cfg(not(target_os = "android"))]
    fn pick_file_dialog() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new().pick_file()
    }

    #[cfg(target_os = "android")]
    fn pick_file_dialog() -> Option<std::path::PathBuf> {
        None
    }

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
        // E2E-РС”РВ»РЎР‹РЎвЂЎ: РР†РС•РЎРѓРЎРѓРЎвЂљРВ°РР…РВ°РР†РВ»РС‘РР†РВ°РВµР С РС‘РВ»РС‘ РЎРѓРС•РВ·РТ‘РВ°РЎвЂР С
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
            last_error: String::new(),
            about_open: false,
            logo_tex: None,
            log_path: { let mut d = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from(".")); d.push("CipherChat"); d.push("logs"); let _ = std::fs::create_dir_all(&d); d.join("cipherchat.log") },
            me_name: String::new(),
            me_email: String::new(),
            discover: Vec::new(),
            joined_chat_ids: Vec::new(),
            messages: Vec::new(),
            input: String::new(),
            attach_path: None,
            attach_name: String::new(),
            attach_uploading: false,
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
        // РвЂ™РС•РЎРѓРЎРѓРЎвЂљРВ°РР…РС•РР†РВ»РВµРР…РС‘РВµ РЎРѓРВµРЎРѓРЎРѓРС‘РС‘ Р СР ВµРВ¶РТ‘РЎС“ РВ·РВ°РС—РЎС“РЎРѓРС”РВ°Р СР С‘.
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

#[cfg(not(target_os = "android"))]
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_view(ctx);
    }
}

impl App {
    /// Общая отрисовка кадра: используется eframe (desktop) и ручным
    /// winit-лупом на Android.
    pub fn update_view(&mut self, ctx: &egui::Context) {
        // Логотип: грузим один раз
        if self.logo_tex.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../icon.png")) {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let tex = ctx.load_texture("logo",
                    egui::ColorImage::from_rgba_unmultiplied(size, &rgba.into_raw()),
                    egui::TextureOptions::default());
                self.logo_tex = Some(tex);
            }
        }
        if self.about_open {
            self.draw_about(ctx);
        }
        // РСћРЎвЂР СР Р…РВ°РЎРЏ РЎвЂљРВµР СР В° + РЎвЂћРС‘РЎР‚Р СР ВµРР…РР…РЎвЂ№Рв„– РВ°РС”РЎвЂ РВµРР…РЎвЂљ.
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
            Screen::Chats => self.ui_sidebar(ctx),
            Screen::Chat(id) => self.ui_chat(ctx, id),
            Screen::Remote => self.ui_remote(ctx),
            Screen::Ai => {
                if self.ai.back {
                    self.ai.back = false;
                    self.screen = Screen::Chats;
                }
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
            "err" => {
                self.auth_error = payload.to_string();
                self.last_error = payload.to_string();
                self.log_line(&format!("ОШИБКА: {}", payload));
                if payload.contains("401") {
                    self.screen = Screen::Auth;
                    self.auth_error = "Сессия истекла — войдите заново".into();
                }
            }
            "ok" => self.handle_ok(payload),
            _ => {}
        }
    }

    fn handle_ok(&mut self, payload: &str) {
        let Some((tag, data)) = payload.split_once(':') else { return };
        self.auth_error.clear();
        match tag {
                        "code" => {
                self.pending_code = true;
                self.status = "Код отправлен на вашу почту. Проверьте письмо и введите код.".into();
            }
            "authed" => {
                self.status.clear();
                self.screen = Screen::Chats;
                self.save_session();
                // РСџРЎС“РВ±РВ»РС‘РС”РЎС“РВµР С E2E-РС—РЎС“РВ±РВ»РС‘РЎвЂЎРР…РЎвЂ№Рв„– РС”РВ»РЎР‹РЎвЂЎ.
                let api = self.clone_api();
                let pk = self.secret.public_b64();
                self.my_pub = pk.clone();
                self.rt.spawn(async move {
                    let _ = api.publish_key(&pk).await;
                });
                // Свой id (для расшифровки своих сообщений).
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
                let api = self.clone_api();
                let tx = self.ui_events_tx.clone();
                self.rt.spawn(async move {
                    if let Ok(me) = api.me().await {
                        let name = me.displayName.clone().unwrap_or_else(|| me.email.clone().unwrap_or_default());
                        let _ = tx.send(format!("ok:me_info:{}|{}", name, me.email.clone().unwrap_or_default()));
                    }
                });
            }
            "me_info" => {
                let mut parts = data.splitn(2, '|');
                self.me_name = parts.next().unwrap_or_default().to_string();
                self.me_email = parts.next().unwrap_or_default().to_string();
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
            "attach_uploaded" => {
                self.attach_uploading = false;
                self.attach_path = None;
                self.input = data.to_string();
            }
            "search" => {
                if let Ok(list) = serde_json::from_str::<Vec<crate::api::User>>(data) {
                    self.search_results = list;
                    let found = self.search_results.len();
                    self.last_error.clear();
                    self.log_line(&format!("поиск \"{}\": найдено {}", self.search_query, found));
                }
            }
            "direct_created" => {
                // Открываем созданный/существующий диалог сразу
                if let Ok(id) = serde_json::from_str::<uuid::Uuid>(data) {
                    self.chat_is_direct = true;
                    self.screen = Screen::Chat(id);
                    self.messages.clear();
                    self.connect_ws();
                    let api = self.clone_api();
                    let tx = self.ui_events_tx.clone();
                    self.rt.spawn(async move {
                        let r = api.messages(id).await
                            .map(|l| format!("ok:messages:{}", serde_json::to_string(&l).unwrap_or_default()));
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                    });
                }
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
                self.status = "WS подключён".into();
                // remote-транспорт использует тот же WS-канал событий,
                // но требует собственный mpsc для capture-потока.
            }
            "ws_event" => self.handle_ws_event(data),
            "remote_started" => {
                self.remote_status = "Раздаём экран".into();
            }
            _ => {}
        }
    }

    fn handle_ws_event(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return };
        // Remote-РЎРѓРС•РВ±РЎвЂ№РЎвЂљРС‘РЎРЏ РС‘РТ‘РЎС“РЎвЂљ РС•РЎвЂљРТ‘РВµРВ»РЎРЉРР…РЎвЂ№Р С РС—РС•РЎвЂљРС•РС”РС•Р С РС•РВ±РЎР‚РВ°РВ±РС•РЎвЂљРС”РС‘.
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
    fn draw_about(&mut self, ctx: &egui::Context) {
        egui::Window::new("ℹ О программе")
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(tex) = &self.logo_tex {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), tex.size_vec2()))
                                    .rounding(20.0));
                    }
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(format!(
                        "CipherChat v{}",
                        env!("CARGO_PKG_VERSION")
                    )).size(20.0).strong());
                    ui.label("E2E-мессенджер на Rust");
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Разработчик:").weak());
                    ui.label("Алавердян Андраник Аршикович");
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Telegram: @AndranikFutureLabs")
                        .color(Color32::from_rgb(91, 140, 255)));
                    ui.label(egui::RichText::new("© 2026 AndranikFutureLabs").weak().small());
                    ui.add_space(8.0);
                    if ui.button("Закрыть").clicked() {
                        self.about_open = false;
                    }
                });
            });
    }

    fn logout(&mut self) {
        self.log_line("выход из аккаунта");
        *self.api.token.write().unwrap() = None;
        *self.api.refresh_token.write().unwrap() = None;
        self.screen = Screen::Auth;
        self.chats.clear();
        self.messages.clear();
        self.search_results.clear();
        self.me_name.clear();
        self.me_email.clear();
        self.save_session();
    }

    fn ui_auth(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(13, 18, 32)))
            .show(ctx, |ui| {
                ui.add_space(40.0);
                egui::Frame::none()
                    .fill(Color32::from_rgb(23, 30, 48))
                    .rounding(18.0)
                    .inner_margin(egui::Margin::symmetric(32.0, 28.0))
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(55, 71, 104)))
                    .show(ui, |ui| {
                        ui.set_width(340.0);
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.logo_tex {
                                ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), tex.size_vec2()))
                                    
                                    .rounding(16.0));
                                ui.add_space(6.0);
                            }
                            ui.label(egui::RichText::new("Cipher")
                                .size(32.0).strong()
                                .color(Color32::from_rgb(91, 140, 255)));
                            ui.label(egui::RichText::new("CHAT")
                                .size(32.0).strong().color(Color32::WHITE));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("E2E-мессенджер на Rust").small()
                                .color(Color32::from_rgb(154, 167, 189)));
                            ui.add_space(22.0);
                        });

                        let w = 276.0;
                        ui.add(egui::TextEdit::singleline(&mut self.email)
                            .hint_text("Email").desired_width(w));
                        ui.add_space(8.0);
                        if self.pending_code {
                            ui.add(egui::TextEdit::singleline(&mut self.code)
                                .hint_text("Код из письма").desired_width(w));
                            ui.add_space(8.0);
                        } else {
                            ui.add(egui::TextEdit::singleline(&mut self.display_name)
                                .hint_text("Имя (если регистрируетесь впервые)").desired_width(w));
                            ui.add_space(8.0);
                        }

                        let tx = self.ui_events_tx.clone();
                        let accent = Color32::from_rgb(91, 140, 255);

                        if !self.pending_code {
                            let btn = egui::Button::new(
                                RichText::new("📩 Получить код на почту").strong())
                                .fill(accent).min_size(egui::vec2(w, 38.0)).rounding(10.0);
                            if ui.add_enabled(!self.busy, btn).clicked() && !self.email.is_empty() {
                                self.busy = true;
                                self.auth_error.clear();
                                let api = self.clone_api();
                                let (email, name) = (self.email.clone(), self.display_name.clone());
                                let tx = tx.clone();
                                self.rt.spawn(async move {
                                    // Если аккаунт есть — код для входа; если нет — регистрация.
                                    let r = match api.login(&email).await {
                                        Ok(code) => Ok(code),
                                        Err(_) => api.register(&email, &name).await,
                                    };
                                    let _ = tx.send(match r {
                                        Ok(code) => format!("ok:code:{}", code.unwrap_or_default()),
                                        Err(e) => format!("err:{e}"),
                                    });
                                });
                            }
                        } else {
                            let btn = egui::Button::new(
                                RichText::new("Войти по коду").strong())
                                .fill(accent).min_size(egui::vec2(w, 38.0)).rounding(10.0);
                            if ui.add_enabled(!self.busy, btn).clicked() && !self.code.is_empty() {
                                self.busy = true;
                                let api = self.clone_api();
                                let (email, code) = (self.email.clone(), self.code.clone());
                                let tx = tx.clone();
                                self.rt.spawn(async move {
                                    let r = match api.login_verify(&email, &code).await {
                                        Ok(()) => Ok("ok:authed:".to_string()),
                                        Err(_) => api.register_verify(&email, &code).await
                                            .map(|_| "ok:authed:".to_string()),
                                    };
                                    let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                });
                            }
                            ui.add_space(6.0);
                            if ui.small_button("◀ Изменить email").clicked() {
                                self.pending_code = false;
                                self.code.clear();
                            }
                        }

                        ui.add_space(14.0);
                        if !self.status.is_empty() {
                            ui.label(egui::RichText::new(&self.status)
                                .color(Color32::from_rgb(120, 220, 140)).small());
                        }
                        if !self.auth_error.is_empty() {
                            ui.label(egui::RichText::new(&self.auth_error)
                                .color(Color32::from_rgb(255, 110, 110)).small());
                        }
                    });
                ui.add_space(30.0);
            });
    }

    fn ui_sidebar(&mut self, ctx: &egui::Context) {
        // ── Верхняя панель: логотип, аккаунт, кнопки ──
        egui::TopBottomPanel::top("chats_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(2.0);
                if let Some(tex) = &self.logo_tex {
                    ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), tex.size_vec2()))
                        .rounding(6.0));
                }
                ui.label(RichText::new("Чаты").size(18.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⎋ Выйти").clicked() {
                        self.logout();
                    }
                    if ui.button("ℹ").clicked() {
                        self.about_open = !self.about_open;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(
                    if self.me_name.is_empty() { "Аккаунт не выбран" } else { &self.me_name }
                ).strong());
                ui.label(egui::RichText::new(&self.me_email).small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✨ AI Studio").clicked() {
                        self.screen = Screen::Ai;
                    }
                    if ui.button("🖥 Remote").clicked() {
                        self.screen = Screen::Remote;
                    }
                });
            });
        });

        // ── Левая панель: чаты ──
        egui::SidePanel::left("chats_panel")
            .default_width(320.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("🔍 Поиск людей:");
                    ui.add(egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("имя, @username или email").desired_width(200.0));
                    if ui.button("Найти").clicked() && !self.search_query.is_empty() {
                        let api = self.clone_api();
                        let q = self.search_query.clone();
                        self.log_line(&format!("ПОИСК: запрос '{}'", q));
                        let tx = self.ui_events_tx.clone();
                        self.rt.spawn(async move {
                            let r = api.search_users(&q).await
                                .map(|l| format!("ok:search:{}", serde_json::to_string(&l).unwrap_or_default()));
                            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                        });
                    }
                });
                ui.separator();

                // Результаты поиска
                for u in self.search_results.clone() {
                    ui.horizontal(|ui| {
                        let name = u.displayName.clone().unwrap_or_else(|| u.id.to_string()[..8].into());
                        ui.label(RichText::new(format!("👤 {name}")));
                        if ui.small_button("💬 Диалог").clicked() {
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
                if self.search_results.is_empty() && !self.search_query.is_empty() {
                    ui.label(egui::RichText::new("Ничего не найдено — проверьте email или имя собеседника").weak().small());
                }
                if !self.last_error.is_empty() {
                    ui.label(egui::RichText::new(&self.last_error).color(Color32::from_rgb(255, 110, 110)).small());
                }

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("＋ Создать канал:").strong());
                    ui.add(egui::TextEdit::singleline(&mut self.new_chat_title)
                        .hint_text("Название канала").desired_width(140.0));
                    if ui.button("Создать").clicked() && !self.new_chat_title.is_empty() {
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
                });

                ui.separator();
                ui.label(RichText::new("🗂 Каталог каналов:").strong());
                ui.horizontal(|ui| {
                    if ui.small_button("Обновить каталог").clicked() || self.discover.is_empty() {
                        let api = self.clone_api();
                        let tx = self.ui_events_tx.clone();
                        self.rt.spawn(async move {
                            let r = api.discover().await
                                .map(|l| format!("ok:discover:{}", serde_json::to_string(&l).unwrap_or_default()));
                            let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                        });
                    }
                });
                for chat in self.discover.clone() {
                    ui.horizontal(|ui| {
                        let title = chat.title.clone().unwrap_or_else(|| "Без названия".into());
                        ui.label(title);
                        let joined = self.joined_chat_ids.contains(&chat.id);
                        if !joined {
                            if ui.small_button("➕ Подписаться").clicked() {
                                let api = self.clone_api();
                                let cid = chat.id;
                                let tx = self.ui_events_tx.clone();
                                self.rt.spawn(async move {
                                    let r = api.join_chat(cid).await
                                        .map(|_| "ok:joined".to_string());
                                    let _ = tx.send(r.unwrap_or_else(|e| format!("err:{e}")));
                                });
                            }
                        }
                    });
                }

                ui.separator();
                ui.label(RichText::new("Мои чаты:").strong());
                for chat in self.chats.clone() {
                    let title = chat.title.clone().unwrap_or_else(|| "Чат".into());
                    if ui.button(format!("💬 {title}")).clicked() {
                        self.open_chat(chat.id);
                    }
                }
                if self.chats.is_empty() {
                    ui.label(egui::RichText::new("Пока нет чатов.").weak());
                }
                ui.add_space(6.0);
                if !self.last_error.is_empty() {
                    ui.label(egui::RichText::new(&self.last_error).color(Color32::from_rgb(255, 110, 110)).small());
                }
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
        // РвЂќРВ»РЎРЏ direct: РТ‘РС•РЎРѓРЎвЂљРВ°РЎвЂР С РС—РЎС“РВ±РВ»РС‘РЎвЂЎРР…РЎвЂ№Рв„– РС”РВ»РЎР‹РЎвЂЎ РЎРѓРС•РВ±РВµРЎРѓРВµРТ‘РР…РС‘РС”РВ°.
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
        // std-РС”РВ°РР…РВ°РВ» РТ‘РВ»РЎРЏ remote-РЎвЂљРЎР‚РВ°РР…РЎРѓРС—РС•РЎР‚РЎвЂљРВ° (capture-РС—РС•РЎвЂљРС•РС”/РС”РС•РР…РЎвЂљРЎР‚РС•РВ»РЎвЂРЎР‚), Р СР С•РЎРѓРЎвЂљ РР† tokio.
        let (r_tx, r_rx) = std::sync::mpsc::channel::<String>();
        self.remote_tx = Some(r_tx);
        self.rt.spawn(async move {
            match ws::connect(&url, &token).await {
                Ok((client, mut rx)) => {
                    let outgoing = client.outgoing.clone();
                    let _ = tx.send("ok:ws_connected:".into());
                    // Мост: std-отправители remote → tokio WS.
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

    // в”Ђв”Ђ Remote-РґРѕСЃС‚СѓРї в”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђ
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
                // РСљРЎвЂ№ РЎвЂ¦РС•РЎРѓРЎвЂљ: РС”РС•Р СР В°РР…РТ‘РВ° РС”РС•РР…РЎвЂљРЎР‚РС•РВ»РЎвЂРЎР‚РВ° РІвЂ вЂ™ РС•РЎвЂЎРВµРЎР‚РВµРТ‘РЎРЉ РЎРѓРВµРЎРѓРЎРѓРС‘РС‘.
                if let (Some(session), Some(cmd)) =
                    (self.host_session.as_ref(), remote::parse_host_command(&v["payload"]))
                {
                    match cmd {
                        crate::rhost::HostCommand::Input(ev) => session.push_input(ev),
                        crate::rhost::HostCommand::SelectMonitor(i) => session.select_monitor(i),
                        crate::rhost::HostCommand::SetClipboard(t) => session.set_clipboard(t),
                        crate::rhost::HostCommand::RequestKeyframe => session.request_keyframe(),
                    }
                }
            }
            _ => {}
        }
    }

    fn start_host(&mut self, target: Uuid) {
        let Some(tx) = self.remote_tx.clone() else {
            self.remote_status = "WS не подключён".into();
            return;
        };
        let sink = remote::HostWsSink { target, out: tx };
        self.host_session = Some(HostSession::start(8, sink));
        self.remote_target = Some(target);
        self.remote_status = "Раздаём экран".into();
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
                if ui.button("◀ К чатам").clicked() {
                    self.stop_host();
                    self.screen = Screen::Chats;
                }
                ui.label(RichText::new("🖥 Удалённый доступ").size(18.0).strong());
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
                if ui.button("▶ Раздавать экран").clicked() {
                    if let Some(t) = target {
                        self.connect_ws();
                        self.start_host(t);
                    }
                }
                if ui.button("■ Стоп").clicked() {
                    self.stop_host();
                }
                // РС™РС•РР…РЎвЂљРЎР‚РС•РВ»РЎвЂРЎР‚: РР†РЎвЂ№РВ±РС•РЎР‚ Р СР С•РР…РС‘РЎвЂљРС•РЎР‚РВ°.
                let mut sel_monitor = self.remote_selected_monitor;
                let monitors = self.remote_screen_info.clone().unwrap_or_default();
                egui::ComboBox::from_label("Монитор")
                    .selected_text(if monitors.is_empty() {
                        "—".into()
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
                if ui.button("📋 В буфер хоста").clicked() {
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
                    .hint_text("Текст в буфер хоста").desired_width(180.0));
            });
            ui.separator();

            // РвЂ™РС‘РТ‘ РС”РС•РР…РЎвЂљРЎР‚РС•РВ»РЎвЂРЎР‚РВ°: РС—РС•РС”РВ°РВ·РЎвЂ№РР†РВ°РВµР С РС—РС•РЎРѓРВ»РВµРТ‘РР…РС‘Рв„– РС”РВ°РТ‘РЎР‚ РЎвЂ¦РС•РЎРѓРЎвЂљРВ°.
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
                    // РР€РС—РЎР‚РВ°РР†РВ»РВµРР…РС‘РВµ Р СРЎвЂ№РЎв‚¬РЎРЉРЎР‹: РС”РС•РС•РЎР‚РТ‘РС‘РР…РВ°РЎвЂљРЎвЂ№ РІвЂ вЂ™ РР…РС•РЎР‚Р СР В°РВ»РС‘РВ·РС•РР†РВ°РР…РР…РЎвЂ№РВµ РІвЂ вЂ™ РЎвЂ¦РС•РЎРѓРЎвЂљ.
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
                ui.label("Ожидаем кадры от хоста…");
            }
            if !self.remote_status.is_empty() {
                ui.label(RichText::new(&self.remote_status).small().weak());
            }
        });
    }

    // в”Ђв”Ђ Р—РІРѕРЅРєРё (WebRTC) в”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђв”Ђ
    fn ensure_call_transport(&mut self) -> std::sync::mpsc::Sender<String> {
        self.connect_ws();
        self.remote_tx.clone().expect("WS transport")
    }

    /// РСџРС•РВ»РЎС“РЎвЂЎРС‘РЎвЂљРЎРЉ data channel РС‘ РВ·РВ°РС—РЎС“РЎРѓРЎвЂљРС‘РЎвЂљРЎРЉ РВ°РЎС“РТ‘РС‘РС• (Р СР С‘РС”+РТ‘РС‘РР…РВ°Р СР С‘РС”) РС—РЎР‚РС‘ РС—РС•РЎРЏРР†РВ»РВµРР…РС‘РС‘.
    fn poll_data_channel(&mut self) {
        if let Some(rx) = &self.dc_rx {
            if let Ok(dc) = rx.try_recv() {
                // Входящие PCM → колонки.
                let (sp_tx, sp_rx) = std::sync::mpsc::channel::<Vec<u8>>();
                dc.on_message(Box::new(move |msg| {
                    let sp_tx = sp_tx.clone();
                    let data = msg.data.to_vec();
                    Box::pin(async move {
                        let _ = sp_tx.send(data);
                    })
                }));
                if let Err(e) = crate::audio::start_speaker(sp_rx) {
                    self.call_status = format!("аудио-выход: {e}");
                }
                self.dc = Some(dc);
                self.call_status = "Соединено 🎙".into();
            }
        }
        // РСљРС‘РС”РЎР‚РС•РЎвЂћРС•РР…: РВ·РВ°РС—РЎС“РЎРѓРС”РВ°РВµР С РС•РТ‘РС‘РР… РЎР‚РВ°РВ·, РС”РС•РС–РТ‘РВ° РС”РВ°РР…РВ°РВ» РС•РЎвЂљРС”РЎР‚РЎвЂ№РЎвЂљ.
        if let (Some(dc), None) = (self.dc.clone(), self.audio.as_ref()) {
            let open = dc.ready_state()
                == webrtc::data_channel::data_channel_state::RTCDataChannelState::Open;
            if open {
                let (mic_tx, mic_rx) = std::sync::mpsc::channel::<Vec<u8>>();
                // Поток: mic_rx → dc.send (async) через отдельный runtime.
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
                    Err(e) => self.call_status = format!("микрофон: {e}"),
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
                // Входящий звонок: РЎРѓРС•РЎвЂ¦РЎР‚РВ°РР…РЎРЏРВµР С offer, РС—РС•РС”РВ°РВ·РЎвЂ№РР†РВ°РВµР С РС—РЎР‚РС‘РС–РВ»РВ°РЎв‚¬РВµРР…РС‘РВµ.
                if let Some(from) = from {
                    self.incoming_call = Some(from);
                    self.incoming_offer = Some(sdp.to_string());
                    self.call_status = "Входящий звонок…".into();
                }
            }
            "call:answer" => {
                // РвЂ™РЎвЂ№РВ·РЎвЂ№РР†РВ°РВµР СР В°РЎРЏ РЎРѓРЎвЂљРС•РЎР‚РС•РР…РВ° РС•РЎвЂљРР†РВµРЎвЂљРС‘РВ»РВ°.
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
                self.call_status = "Звонок завершён".into();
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
        self.call_status = "Звоним…".into();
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
        self.call_status = "Соединяем…".into();
        self.rt.spawn(async move {
            let r = async {
                let pc = crate::call::new_peer_connection().await?;
                let Some(offer) = offer_sdp else {
                    anyhow::bail!("нет offer");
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
        self.call_status = "Звонок завершён".into();
    }

    fn ui_call(&mut self, ctx: &egui::Context, peer: Uuid) {
        egui::TopBottomPanel::top("call_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("в†ђ").clicked() {
                    self.screen = Screen::Chats;
                }
                ui.label(RichText::new("📞 Звонок").size(18.0).strong());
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
                        egui::Button::new("📞 Позвонить"),
                    ).clicked()
                    {
                        self.connect_ws();
                        if let Ok(t) = self.remote_target_str.trim().parse::<Uuid>() {
                            self.start_outgoing_call(t);
                        }
                    }
                    ui.add_space(20.0);
                }
                ui.label(RichText::new(format!("👤 {}", peer)).size(16.0));
                ui.add_space(16.0);
                ui.label(RichText::new(&self.call_status).size(20.0));
                ui.add_space(24.0);
                if ui.button("📵 Завершить").clicked() {
                    self.hangup_call();
                    self.screen = Screen::Chats;
                }
            });
        });
        // Входящий звонок РІР‚вЂќ Р СР С•РТ‘РВ°РВ»РЎРЉРР…РС•РВµ РС—РЎР‚РС‘РС–РВ»РВ°РЎв‚¬РВµРР…РС‘РВµ.
        if self.incoming_call.is_some() && self.call_pc.is_none() {
            egui::Window::new("📞 Входящий звонок").collapsible(false).show(ctx, |ui| {
                ui.label(format!("От: {}", self.incoming_call.unwrap()));
                ui.horizontal(|ui| {
                    if ui.button("✅ Принять").clicked() {
                        self.accept_incoming_call();
                    }
                    if ui.button("❌ Отклонить").clicked() {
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
            .unwrap_or_else(|| "Чат".into());
        egui::TopBottomPanel::top("chat_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("в†ђ").clicked() {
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
                let send_btn = ui.add_enabled(!self.input.is_empty(), egui::Button::new("➤"));
                let input = ui.add(egui::TextEdit::singleline(&mut self.input)
                    .hint_text("Сообщение…").desired_width(ui.available_width().min(430.0)));
                    if ui.button("📎").clicked() {
                        if let Some(path) = Self::pick_file_dialog() {
                            self.attach_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            self.attach_path = Some(path.display().to_string());
                        }
                    }
                    if self.attach_uploading {
                        ui.spinner();
                    }
                let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ((send_btn.clicked() || enter) && !self.input.is_empty() && self.attach_path.is_none()) {
                    let text = std::mem::take(&mut self.input);
                    // E2E РТ‘РВ»РЎРЏ direct-РЎвЂЎРВ°РЎвЂљРС•РР†: РЎв‚¬РС‘РЎвЂћРЎР‚РЎС“РВµР С РС”РВ»РЎР‹РЎвЂЎРС•Р С РЎРѓРС•РВ±РВµРЎРѓРВµРТ‘РР…РС‘РС”РВ°.
                    let content = if self.chat_is_direct {
                        match (self.chat_peer_key.as_ref(), self.me_id) {
                            (Some(pk), _) => self.secret.encrypt_b64(pk, text.as_bytes())
                                .unwrap_or(text.clone()),
                            _ => text.clone(), // ключ не получен — fallback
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
                        self.status = "WS не подключён".into();
                    }
                }
                if (send_btn.clicked() || enter) && self.attach_path.is_some() && !self.attach_uploading {
                    let api = self.clone_api();
                    let path = self.attach_path.clone().unwrap();
                    let name = self.attach_name.clone();
                    let tx = self.ui_events_tx.clone();
                    self.attach_uploading = true;
                    self.rt.spawn(async move {
                        let r = api.upload_tg_file(&path, &name).await
                            .map(|v| {
                                let id = v["id"].as_str().unwrap_or_default();
                                let n = v["name"].as_str().unwrap_or(&name).to_string();
                                format!("ok:attach_uploaded:📎 {}\nhttps://cipherchat.ru/files/tg/{}", n, id)
                            });
                        let _ = tx.send(r.unwrap_or_else(|e| format!("err:загрузка файла: {e}")));
                    });
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for m in &self.messages {
                    // E2E-РЎР‚РВ°РЎРѓРЎв‚¬РС‘РЎвЂћРЎР‚РС•РР†РС”РВ°: РЎРѓРР†РС•РЎвЂ РІР‚вЂќ РЎРѓРР†РС•РС‘Р С РС—РЎС“РВ±РВ»РС‘РЎвЂЎРР…РЎвЂ№Р С, РЎвЂЎРЎС“РВ¶РС•РВµ РІР‚вЂќ РС”РВ»РЎР‹РЎвЂЎРС•Р С РЎРѓРС•РВ±РВµРЎРѓРВµРТ‘РР…РС‘РС”РВ°.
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
                        RichText::new("сообщение удалено").weak().italics()
                    } else if m.edited {
                        RichText::new(format!("{text} (изменено)"))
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


