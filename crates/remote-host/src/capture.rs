//! Захват экрана: scrap (DXGI) → BGRx кадр → JPEG для MVP-транспорта.
//! Этап 3+: аппаратное кодирование H264/VP9 и адаптивный битрейт.

use anyhow::Result;
use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, ImageEncoder};

/// Кадр захвата.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// BGRx (4 байта/пиксель), как отдаёт scrap.
    pub data: Vec<u8>,
}

/// Кэптер первичного монитора.
pub struct ScreenCapture {
    width: u32,
    height: u32,
    capturer: Option<scrap::Capturer>,
}

impl ScreenCapture {
    pub fn new(primary: bool) -> Result<Self> {
        let _ = primary; // выбор конкретного монитора — Этап 3+
        let display = scrap::Display::all()?
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("нет дисплеев"))?;
        let (w, h) = (display.width() as u32, display.height() as u32);
        let capturer = scrap::Capturer::new(display)?;
        Ok(Self { width: w, height: h, capturer: Some(capturer) })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Захватить кадр (блокируется до появления нового кадра).
    pub fn grab(&mut self) -> Result<Frame> {
        let c = self.capturer.as_mut().ok_or_else(|| anyhow::anyhow!("capturer закрыт"))?;
        let buf = c.frame()?;
        Ok(Frame {
            width: self.width,
            height: self.height,
            data: buf.to_vec(),
        })
    }
}

/// BGRx → JPEG (для MVP-канала; низкий приоритет качества, целевой размер ≤ 100 КБ/кадр).
pub fn encode_jpeg(frame: &Frame, quality: u8) -> Result<Vec<u8>> {
    // BGRx → RGB
    let px = frame.width as usize * frame.height as usize;
    let mut rgb = Vec::with_capacity(px * 3);
    for i in 0..px {
        let b = frame.data[i * 4];
        let g = frame.data[i * 4 + 1];
        let r = frame.data[i * 4 + 2];
        rgb.push(r);
        rgb.push(g);
        rgb.push(b);
    }
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality).encode(
        &rgb,
        frame.width,
        frame.height,
        ColorType::Rgb8.into(),
    )?;
    Ok(out)
}
