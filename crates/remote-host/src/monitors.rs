//! Перечисление мониторов с физическими метриками и per-monitor DPI (Windows).
//! Данные идут контролёру в `ScreenInfo` — по ним он рисует кадры и
//! отправляет нормализованные координаты; хост пересчитывает их в пиксели.

#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{BOOL, LPARAM, POINT, RECT};
#[cfg(target_os = "windows")]
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
#[cfg(target_os = "windows")]
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MONITOR_DPI_TYPE};

use cipherchat_remote_protocol::MonitorInfo;

#[cfg(target_os = "windows")]
struct EnumCtx {
    monitors: Vec<MonitorInfo>,
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn enum_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let index = ctx.monitors.len();

    // Физический размер и origin.
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO);
    if ok.as_bool() {
        let rc = info.monitorInfo.rcMonitor;
        // Per-monitor DPI (96 = 100%).
        let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
        let dpi = if GetDpiForMonitor(hmon, MONITOR_DPI_TYPE(0), &mut dpi_x, &mut dpi_y).is_ok() {
            dpi_x
        } else {
            96
        };
        let scale = dpi as f32 / 96.0;
        ctx.monitors.push(MonitorInfo {
            index,
            width: (rc.right - rc.left).unsigned_abs(),
            height: (rc.bottom - rc.top).unsigned_abs(),
            origin_x: rc.left,
            origin_y: rc.top,
            dpi_scale: scale,
            primary: info.monitorInfo.dwFlags & 1 != 0, // MONITORINFOF_PRIMARY
        });
    }
    BOOL(1) // продолжать перечисление
}

/// Все мониторы с DPI-метриками. Физические пиксели: процесс должен быть
/// DPI-aware (manifest per-monitor v2), иначе координаты будут логическими.
#[cfg(target_os = "windows")]
pub fn enumerate_monitors() -> anyhow::Result<Vec<MonitorInfo>> {
    let mut ctx = EnumCtx { monitors: Vec::new() };
    let ctx_ptr = &mut ctx as *mut EnumCtx as isize;
    unsafe {
        EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_proc),
            LPARAM(ctx_ptr),
        )
        .ok()
        .map_err(|e| anyhow::anyhow!("EnumDisplayMonitors: {e}"))?;
    }
    Ok(ctx.monitors)
}

#[cfg(not(target_os = "windows"))]
pub fn enumerate_monitors() -> anyhow::Result<Vec<MonitorInfo>> {
    anyhow::bail!("перечисление мониторов: только Windows в этой сборке (Linux — Этап 3+)")
}

/// Монитор по умолчанию (primary, иначе первый).
#[cfg(target_os = "windows")]
pub fn default_monitor() -> anyhow::Result<MonitorInfo> {
    let monitors = enumerate_monitors()?;
    monitors
        .iter()
        .find(|m| m.primary)
        .cloned()
        .or_else(|| monitors.first().cloned())
        .ok_or_else(|| anyhow::anyhow!("мониторы не найдены"))
}

#[cfg(not(target_os = "windows"))]
pub fn default_monitor() -> anyhow::Result<MonitorInfo> {
    anyhow::bail!("default_monitor: только Windows")
}

// Тест смещения мыши: нормализованные координаты → физические пиксели.
#[cfg(test)]
mod tests {
    use super::*;
    use cipherchat_remote_protocol::MonitorInfo;

    fn mon(scale: f32) -> MonitorInfo {
        MonitorInfo {
            index: 0,
            width: 2560,
            height: 1440,
            origin_x: 0,
            origin_y: 0,
            dpi_scale: scale,
            primary: true,
        }
    }

    #[test]
    fn normalized_to_physical_independent_of_dpi() {
        // Ключевой инвариант фикса: при любом DPI нормализованная (0.5, 0.5)
        // попадает в центр ФИЗИЧЕСКОГО экрана.
        let m125 = crate::map_normalized_to_pixels(0.5, 0.5, &mon(1.25));
        let m150 = crate::map_normalized_to_pixels(0.5, 0.5, &mon(1.5));
        assert_eq!(m125, (1280, 720));
        assert_eq!(m150, (1280, 720));
    }

    #[test]
    fn clamped_to_monitor_bounds() {
        let m = mon(1.0);
        let (x, y) = crate::map_normalized_to_pixels(1.5, -0.5, &m);
        assert_eq!((x, y), (2559, 0));
    }
}
