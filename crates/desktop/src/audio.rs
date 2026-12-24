//! Аудио звонков: микрофон → PCM-чанки (sink), входящий PCM → колонки.
//! MVP: mono 48kHz i16, без кодеков (~96 КБ/с по data channel).
//! cpal Stream не Send — устройство и поток живут в одном выделенном потоке.

use anyhow::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const SAMPLE_RATE: u32 = 48000;

/// Дескриптор запущенных потоков.
pub struct AudioStreams {
    stop: Arc<AtomicBool>,
}

impl AudioStreams {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Захват микрофона: каждый чанк → sink(bytes).
pub fn start_mic(sink: impl Fn(Vec<u8>) + Send + 'static) -> Result<AudioStreams> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let stop_cb = stop2.clone();
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let device = match host.default_input_device() {
            Some(d) => d,
            None => {
                tracing::warn!("нет микрофона");
                return;
            }
        };
        let config = cpal::StreamConfig {
            channels: 1,
            sample_rate: cpal::SampleRate(SAMPLE_RATE),
            buffer_size: cpal::BufferSize::Fixed(960), // 20 мс
        };
        let err_fn = |e| tracing::warn!("mic stream error: {e}");
        let stream = match device.build_input_stream(
            &config,
            move |data: &[i16], _: &cpal::InputCallbackInfo| {
                if stop_cb.load(Ordering::SeqCst) {
                    return;
                }
                let mut bytes = Vec::with_capacity(data.len() * 2);
                for s in data {
                    bytes.extend_from_slice(&s.to_le_bytes());
                }
                sink(bytes);
            },
            err_fn,
            None,
        ) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("mic open: {e}");
                return;
            }
        };
        let _ = stream.play();
        let _stream = stream; // RAII: живёт до конца потока
        while !stop2.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });
    Ok(AudioStreams { stop })
}

/// Воспроизведение входящего PCM: source-канал → кольцевой буфер → колонки.
pub fn start_speaker(source: std::sync::mpsc::Receiver<Vec<u8>>) -> Result<AudioStreams> {
    let ring: Arc<Mutex<VecDeque<i16>>> = Arc::new(Mutex::new(VecDeque::new()));
    let stop = Arc::new(AtomicBool::new(false));

    // Питающий поток: bytes → i16 → ring.
    let ring_feed = ring.clone();
    let stop_feed = stop.clone();
    std::thread::spawn(move || {
        while let Ok(chunk) = source.recv() {
            if stop_feed.load(Ordering::SeqCst) {
                break;
            }
            let mut q = ring_feed.lock().unwrap();
            for b in chunk.chunks_exact(2) {
                q.push_back(i16::from_le_bytes([b[0], b[1]]));
            }
            while q.len() > SAMPLE_RATE as usize {
                q.pop_front();
            }
        }
    });

    // Поток воспроизведения.
    let stop_out = stop.clone();
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            tracing::warn!("нет аудиовыхода");
            return;
        };
        let config = cpal::StreamConfig {
            channels: 1,
            sample_rate: cpal::SampleRate(SAMPLE_RATE),
            buffer_size: cpal::BufferSize::Fixed(960),
        };
        let ring_out = ring.clone();
        let err_fn = |e| tracing::warn!("speaker stream error: {e}");
        let stream = match device.build_output_stream(
            &config,
            move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                let mut q = ring_out.lock().unwrap();
                for s in out.iter_mut() {
                    *s = q.pop_front().unwrap_or(0);
                }
            },
            err_fn,
            None,
        ) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("speaker open: {e}");
                return;
            }
        };
        let _ = stream.play();
        let _stream = stream;
        while !stop_out.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });

    Ok(AudioStreams { stop })
}
