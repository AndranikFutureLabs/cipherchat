//! CipherChat — бинарный протокол удалённого доступа (подход RustDesk).
//!
//! Ключевые решения:
//! - Координаты мыши передаются нормализованными (0..1): пересчёт в пиксели
//!   делает ХОСТ с учётом per-monitor DPI. Это устраняет смещение курсора
//!   при масштабе 125–150%.
//! - Курсор передаётся отдельными сообщениями (спрайт + hotspot) и рендерится
//!   локально у контролёра; в видеопоток он не попадает.

use serde::{Deserialize, Serialize};

/// Сообщение хост → контролёр.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HostToController {
    /// Метаданные экрана: физический размер монитора и его DPI-масштаб.
    ScreenInfo { monitors: Vec<MonitorInfo> },
    /// Кадр видео (уже закодированный кодеком).
    VideoFrame { codec: VideoCodec, data: Vec<u8>, keyframe: bool },
    /// Текущий курсор (спрайт PNG + hotspot в пикселях монитора).
    Cursor { shape: CursorShape, png: Vec<u8>, hotspot_x: i32, hotspot_y: i32 },
    /// Содержимое буфера обмена хоста.
    Clipboard { text: String },
    /// Подтверждение исполнения ввода (для сквозной задержки/диагностики).
    InputAck { seq: u64 },
}

/// Сообщение контролёр → хост.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ControllerToHost {
    /// Ввод. Координаты нормализованы 0..1 в пределах выбранного монитора.
    Input { seq: u64, event: InputEvent },
    /// Выбранный контролёром монитор (index из ScreenInfo).
    SelectMonitor { index: usize },
    /// Запросить ключевой кадр (после потери пакетов).
    RequestKeyframe,
    /// Текст для буфера обмена хоста.
    Clipboard { text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub index: usize,
    /// Физические пиксели (без логического масштабирования).
    pub width: u32,
    pub height: u32,
    /// Origin в виртуальном экране (физ. пиксели).
    pub origin_x: i32,
    pub origin_y: i32,
    /// DPI-масштаб, например 1.0 / 1.25 / 1.5.
    pub dpi_scale: f32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum VideoCodec {
    H264,
    Vp9,
    Av1,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CursorShape {
    Arrow,
    Ibeam,
    Hand,
    Wait,
    Cross,
    SizeAll,
    No,
}

/// Событие ввода. Координаты — нормализованные 0..1.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InputEvent {
    MouseMove { x: f32, y: f32 },
    MouseButton { x: f32, y: f32, button: MouseButton, down: bool },
    DoubleClick { x: f32, y: f32, button: MouseButton },
    Scroll { delta_y: f32 },
    Key { code: u32, down: bool, modifiers: Modifiers },
    /// Ввод текста Unicode (минуя раскладки — как RustDesk text input).
    Text { text: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

/// Сериализация/десериализация postcard (компактный бинарный формат).
pub fn encode<T: serde::Serialize>(msg: &T) -> Vec<u8> {
    postcard::to_allocvec(msg).expect("postcard encode")
}

pub fn decode<'a, T: serde::Deserialize<'a>>(bytes: &'a [u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}
