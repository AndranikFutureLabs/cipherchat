//! РђСѓРґРёРѕ Р·РІРѕРЅРєРѕРІ: desktop (cpal). РќР° Android вЂ” Р·Р°РіР»СѓС€РєР° (Р°СѓРґРёРѕ Р·РІРѕРЅРєРѕРІ РґРѕР±Р°РІРёРј С‡РµСЂРµР· oboe).

#[cfg(not(target_os = "android"))]
mod real {
    use anyhow::Result;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    const SAMPLE_RATE: u32 = 48000;

    pub struct AudioStreams {
        stop: Arc<AtomicBool>,
    }

    impl AudioStreams {
        pub fn stop(&self) {
            self.stop.store(true, Ordering::SeqCst);
        }
    }

    pub fn start_mic(sink: impl Fn(Vec<u8>) + Send + 'static) -> Result<AudioStreams> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let stop_cb = stop2.clone();
        std::thread::spawn(move || {
            let host = cpal::default_host();
            let device = match host.default_input_device() {
                Some(d) => d,
                None => {
                    tracing::warn!("РЅРµС‚ РјРёРєСЂРѕС„РѕРЅР°");
                    return;
                }
            };
            let config = cpal::StreamConfig {
                channels: 1,
                sample_rate: cpal::SampleRate(SAMPLE_RATE),
                buffer_size: cpal::BufferSize::Fixed(960),
            };
            let err_fn = |e| tracing::warn!("mic stream error: {e}");
            let stop_input = stop2.clone();
            let stream = match device.build_input_stream(
                &config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    if stop_input.load(Ordering::SeqCst) {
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
            let _stream = stream;
            while !stop2.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        });
        Ok(AudioStreams { stop })
    }

    pub fn start_speaker(source: std::sync::mpsc::Receiver<Vec<u8>>) -> Result<AudioStreams> {
        let ring: Arc<Mutex<VecDeque<i16>>> = Arc::new(Mutex::new(VecDeque::new()));
        let stop = Arc::new(AtomicBool::new(false));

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

        let stop_out = stop.clone();
        std::thread::spawn(move || {
            let host = cpal::default_host();
            let Some(device) = host.default_output_device() else {
                tracing::warn!("РЅРµС‚ Р°СѓРґРёРѕРІС‹С…РѕРґР°");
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
}

#[cfg(not(target_os = "android"))]
pub use real::{start_mic, start_speaker, AudioStreams};

#[cfg(target_os = "android")]
mod stub {
    use anyhow::Result;
    use std::sync::atomic::AtomicBool;

    pub struct AudioStreams {
        stop: std::sync::Arc<AtomicBool>,
    }

    impl AudioStreams {
        pub fn stop(&self) {
            self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    pub fn start_mic(_sink: impl Fn(Vec<u8>) + Send + 'static) -> Result<AudioStreams> {
        // РђСѓРґРёРѕ Р·РІРѕРЅРєРѕРІ РЅР° Android вЂ” С‡РµСЂРµР· oboe (СЃР»РµРґСѓСЋС‰Р°СЏ РёС‚РµСЂР°С†РёСЏ).
        anyhow::bail!("Р°СѓРґРёРѕ Р·РІРѕРЅРєРѕРІ РЅР° Android РїРѕРєР° РЅРµ РїРѕРґРґРµСЂР¶РёРІР°РµС‚СЃСЏ")
    }

    pub fn start_speaker(_source: std::sync::mpsc::Receiver<Vec<u8>>) -> Result<AudioStreams> {
        anyhow::bail!("Р°СѓРґРёРѕ Р·РІРѕРЅРєРѕРІ РЅР° Android РїРѕРєР° РЅРµ РїРѕРґРґРµСЂР¶РёРІР°РµС‚СЃСЏ")
    }
}

#[cfg(target_os = "android")]
pub use stub::{start_mic, start_speaker, AudioStreams};

