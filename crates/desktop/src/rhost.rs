//! Совместимость: на Android remote-host (захват экрана/ввод desktop) недоступен —
//! даём заглушку с тем же API, чтобы клиент компилировался (звонки/чаты работают).

#[cfg(not(target_os = "android"))]
pub use cipherchat_remote_host::{HostCommand, HostSession};
#[cfg(not(target_os = "android"))]
pub use cipherchat_remote_host::session::FrameSink;

#[cfg(target_os = "android")]
pub use android_stub::{HostCommand, HostSession};

#[cfg(target_os = "android")]
pub trait FrameSink {
    fn send(&self, msg: &cipherchat_remote_protocol::HostToController);
}
#[cfg(target_os = "android")]
impl<T> FrameSink for T where T: Send + 'static {}
#[cfg(target_os = "android")]
impl android_stub::FrameSinkCompatAlias for () {}

#[cfg(target_os = "android")]
mod android_stub {
    use cipherchat_remote_protocol::InputEvent;

    /// Заглушка: Android-устройство не выступает хостом remote-доступа.
    pub struct HostSession {
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl HostSession {
        pub fn start<S: Send + 'static>(_fps: u32, _sink: S) -> Self {
            Self { stop: Default::default() }
        }
        pub fn push_input(&self, _ev: InputEvent) {}
        pub fn select_monitor(&self, _index: usize) {}
        pub fn set_clipboard(&self, _text: String) {}
        pub fn request_keyframe(&self) {}
        pub fn stop(&self) {}
    }

    #[derive(Debug, Clone)]
    pub enum HostCommand {
        Input(InputEvent),
        SelectMonitor(usize),
        SetClipboard(String),
        RequestKeyframe,
    }
}

#[cfg(target_os = "android")]
mod android_stub {
    use cipherchat_remote_protocol::InputEvent;

    /// Заглушка: Android-устройство не выступает хостом remote-доступа.
    pub struct HostSession {
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl HostSession {
        pub fn start(_fps: u32, _sink: impl Sized + Send + 'static) -> Self {
            Self { stop: Default::default() }
        }
        pub fn push_input(&self, _ev: InputEvent) {}
        pub fn select_monitor(&self, _index: usize) {}
        pub fn set_clipboard(&self, _text: String) {}
        pub fn request_keyframe(&self) {}
        pub fn stop(&self) {}
    }

    #[derive(Debug, Clone)]
    pub enum HostCommand {
        Input(InputEvent),
        SelectMonitor(usize),
        SetClipboard(String),
        RequestKeyframe,
    }
}
