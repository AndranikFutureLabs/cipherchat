//! Совместимость remote-host: на Android — заглушка, на desktop — реальный хост.

#[cfg(not(target_os = "android"))]
pub use cipherchat_remote_host::{HostCommand, HostSession};
#[cfg(not(target_os = "android"))]
pub use cipherchat_remote_host::session::FrameSink;

#[cfg(target_os = "android")]
pub mod android_stub {
    use cipherchat_remote_protocol::{HostToController, InputEvent};

    pub trait FrameSink {
        fn send(&self, msg: &HostToController);
    }

    /// Заглушка: Android не выступает хостом remote-доступа.
    pub struct HostSession;

    impl HostSession {
        pub fn start<S: Send + 'static>(_fps: u32, _sink: S) -> Self {
            Self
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
pub use android_stub::{FrameSink, HostCommand, HostSession};
