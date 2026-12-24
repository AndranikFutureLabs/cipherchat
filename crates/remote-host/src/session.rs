//! Сессия хоста: capture loop → JPEG → callback отправки; ввод/буфер/монитор от контролёра.

use crate::capture::{encode_jpeg, ScreenCapture};
use crate::input::InputExecutor;
use crate::monitors::{default_monitor, enumerate_monitors};
use anyhow::Result;
use cipherchat_remote_protocol::{ControllerToHost, HostToController, InputEvent, MonitorInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Приёмник кадров/отправитель.
pub trait FrameSink: Send + 'static {
    /// Отправить сообщение контролёру.
    fn send(&self, msg: &HostToController);
}

/// Команда от контролёра в очередь сессии.
#[derive(Debug, Clone)]
pub enum HostCommand {
    Input(InputEvent),
    SelectMonitor(usize),
    SetClipboard(String),
    RequestKeyframe,
}

/// Управление сессией хоста.
pub struct HostSession {
    stop: Arc<AtomicBool>,
    cmd_queue: Arc<Mutex<Vec<HostCommand>>>,
}

impl HostSession {
    /// Запустить capture loop в отдельном потоке. fps — целевая частота кадров.
    pub fn start(fps: u32, sink: impl FrameSink) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let queue: Arc<Mutex<Vec<HostCommand>>> = Arc::new(Mutex::new(Vec::new()));
        let stop2 = stop.clone();
        let queue2 = queue.clone();
        std::thread::spawn(move || {
            if let Err(e) = run_capture_loop(fps, sink, &stop2, &queue2) {
                tracing::error!("capture loop завершился: {e}");
            }
        });
        Self { stop, cmd_queue: queue }
    }

    pub fn push_input(&self, ev: InputEvent) {
        self.cmd_queue.lock().unwrap().push(HostCommand::Input(ev));
    }

    pub fn select_monitor(&self, index: usize) {
        self.cmd_queue.lock().unwrap().push(HostCommand::SelectMonitor(index));
    }

    pub fn set_clipboard(&self, text: String) {
        self.cmd_queue.lock().unwrap().push(HostCommand::SetClipboard(text));
    }

    pub fn request_keyframe(&self) {
        self.cmd_queue.lock().unwrap().push(HostCommand::RequestKeyframe);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn run_capture_loop(
    fps: u32,
    sink: impl FrameSink,
    stop: &AtomicBool,
    queue: &Arc<Mutex<Vec<HostCommand>>>,
) -> Result<()> {
    // 1. ScreenInfo с per-monitor DPI — контролёр строит карту координат.
    let monitors = enumerate_monitors()?;
    sink.send(&HostToController::ScreenInfo { monitors: monitors.clone() });

    // 2. Исполнитель ввода (SetCursorPos в физических пикселях — фикс смещения).
    let mut active = default_monitor()?;
    let mut executor = InputExecutor::new(active.clone());
    let mut need_keyframe = false;

    // 3. Захват + JPEG.
    let mut cap = ScreenCapture::new(true)?;
    let frame_dt = std::time::Duration::from_millis((1000 / fps.max(1)) as u64);
    while !stop.load(Ordering::SeqCst) {
        // Исполнить накопленные команды (до 32 за цикл).
        let batch: Vec<HostCommand> = {
            let mut q = queue.lock().unwrap();
            q.drain(..).take(32).collect()
        };
        for cmd in batch {
            match cmd {
                HostCommand::Input(ev) => {
                    if let Err(e) = executor.execute(ev) {
                        tracing::debug!("input exec: {e}");
                    }
                }
                HostCommand::SelectMonitor(index) => {
                    if let Some(m) = monitors.get(index) {
                        active = m.clone();
                        executor.set_monitor(m.clone());
                        // Пересоздаём захват под выбранный монитор.
                        cap = ScreenCapture::new(m.primary)?;
                        need_keyframe = true;
                    }
                }
                HostCommand::SetClipboard(text) => {
                    if let Err(e) = set_clipboard(&text) {
                        tracing::debug!("clipboard set: {e}");
                    }
                }
                HostCommand::RequestKeyframe => need_keyframe = true,
            }
        }

        if need_keyframe {
            // MVP: каждый кадр «ключевой» (JPEG); флаг оставлен для H264-этапа.
            need_keyframe = false;
        }

        match cap.grab() {
            Ok(frame) => {
                if let Ok(jpeg) = encode_jpeg(&frame, 60) {
                    sink.send(&HostToController::VideoFrame {
                        codec: cipherchat_remote_protocol::VideoCodec::H264, // MVP: JPEG в поле
                        data: jpeg,
                        keyframe: true,
                    });
                }
            }
            Err(e) => tracing::debug!("grab: {e}"),
        }
        std::thread::sleep(frame_dt);
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn set_clipboard(text: &str) -> Result<(), arboard::Error> {
    use arboard::Clipboard;
    let mut cb = Clipboard::new()?;
    cb.set_text(text.to_string())
}

#[cfg(not(target_os = "windows"))]
fn set_clipboard(_text: &str) -> Result<(), String> {
    Err("clipboard: platform not implemented".into())
}

// ControllerToHost используется в типах команд.
#[allow(dead_code)]
fn _assert(_c: ControllerToHost) {}
