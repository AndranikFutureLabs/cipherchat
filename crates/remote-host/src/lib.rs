//! CipherChat — хост удалённого доступа: захват экрана + исполнение ввода.
//!
//! ⚠ Ключевая часть фикса смещения мыши (баг v0.1):
//! 1. Процесс помечается DPI-aware (per-monitor v2) — см. manifest/windows.manifest
//! 2. `map_normalized_to_pixels` переводит нормализованные координаты контролёра
//!    в ФИЗИЧЕСКИЕ пиксели монитора.
//! 3. Мышь двигается через SetCursorPos (физ. пиксели виртуального экрана),
//!    а не через enigo Coordinate::Abs (который логический и зависит от DPI).

pub mod capture;
pub mod input;
pub mod monitors;
pub mod session;

pub use input::map_normalized_to_pixels;
pub use monitors::{default_monitor, enumerate_monitors};
pub use session::{HostCommand, HostSession};
