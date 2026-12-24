//! Исполнение ввода на хосте — DPI-корректное (фикс бага v0.1).
//!
//! В v0.1 контролёр слал физические пиксели, а enigo Coordinate::Abs на Windows
//! двигает мышь в ЛОГИЧЕСКИХ пикселях → при масштабе 125–150% курсор смещался.
//! Теперь: контролёр шлёт нормализованные (0..1) координаты, хост сам
//! пересчитывает в физические пиксели и вызывает SetCursorPos напрямую.

use cipherchat_remote_protocol::{InputEvent, Modifiers, MouseButton, MonitorInfo};

/// Нормализованные (0..1) координаты контролёра → физические пиксели монитора.
pub fn map_normalized_to_pixels(nx: f32, ny: f32, monitor: &MonitorInfo) -> (i32, i32) {
    let x = monitor.origin_x + (nx.clamp(0.0, 1.0) * monitor.width as f32).round() as i32;
    let y = monitor.origin_y + (ny.clamp(0.0, 1.0) * monitor.height as f32).round() as i32;
    (x.clamp(monitor.origin_x, monitor.origin_x + monitor.width as i32 - 1),
     y.clamp(monitor.origin_y, monitor.origin_y + monitor.height as i32 - 1))
}

/// Исполнитель ввода (Windows: enigo кнопки/клавиши + SetCursorPos для позиции).
pub struct InputExecutor {
    pub active_monitor: MonitorInfo,
}

impl InputExecutor {
    pub fn new(active_monitor: MonitorInfo) -> Self {
        Self { active_monitor }
    }

    pub fn set_monitor(&mut self, monitor: MonitorInfo) {
        self.active_monitor = monitor;
    }

    /// Исполнить событие ввода от контролёра.
    pub fn execute(&mut self, ev: InputEvent) -> anyhow::Result<()> {
        match ev {
            InputEvent::MouseMove { x, y } => self.move_cursor(x, y)?,
            InputEvent::MouseButton { x, y, button, down } => {
                self.move_cursor(x, y)?;
                exec_button(button, down)?;
            }
            InputEvent::DoubleClick { x, y, button } => {
                self.move_cursor(x, y)?;
                exec_button(button, true)?;
                exec_button(button, false)?;
                exec_button(button, true)?;
                exec_button(button, false)?;
            }
            InputEvent::Scroll { delta_y } => exec_scroll(delta_y)?,
            InputEvent::Key { code, down, modifiers } => exec_key(code, down, modifiers)?,
            InputEvent::Text { text } => exec_text(&text)?,
        }
        Ok(())
    }

    fn move_cursor(&self, nx: f32, ny: f32) -> anyhow::Result<()> {
        let (px, py) = map_normalized_to_pixels(nx, ny, &self.active_monitor);
        set_cursor_pos_physical(px, py)
    }
}

/// Windows Virtual-Key коды для протокольного `code` (VK-коды Windows).
#[cfg(target_os = "windows")]
fn vk_from_code(code: u32) -> Option<u16> {
    let vk = code as u16;
    if (0x01..=0xFE).contains(&vk) {
        Some(vk)
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn set_cursor_pos_physical(px: i32, py: i32) -> anyhow::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
    // Процесс DPI-aware (per-monitor v2) → координаты физические.
    unsafe { SetCursorPos(px, py) }.map_err(|e| anyhow::anyhow!("SetCursorPos: {e}"))
}

#[cfg(target_os = "windows")]
fn send_vk(vk: u16, down: bool) -> anyhow::Result<()> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL, VK_MENU, VK_SHIFT,
        VK_LWIN,
    };
    // keybd_event устарел в пользу SendInput, но для VK-ввода надёжен и прост.
    let _ = KEYBDINPUT::default();
    let flags = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
    unsafe { keybd_event(vk as u8, 0, flags, 0) };
    let _ = (VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN);
    Ok(())
}

#[cfg(target_os = "windows")]
fn press_modifiers(mods: Modifiers, down: bool) -> anyhow::Result<()> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT};
    if mods.ctrl {
        send_vk(VK_CONTROL.0, down)?;
    }
    if mods.shift {
        send_vk(VK_SHIFT.0, down)?;
    }
    if mods.alt {
        send_vk(VK_MENU.0, down)?;
    }
    if mods.meta {
        send_vk(VK_LWIN.0, down)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn exec_key(code: u32, down: bool, mods: Modifiers) -> anyhow::Result<()> {
    let Some(vk) = vk_from_code(code) else {
        anyhow::bail!("неизвестный key code: {code}");
    };
    // Модификаторы держим только при down (упрощение: down=press, up=release).
    if down && (mods.ctrl || mods.shift || mods.alt || mods.meta) {
        press_modifiers(mods, true)?;
    }
    send_vk(vk, down)?;
    if !down && (mods.ctrl || mods.shift || mods.alt || mods.meta) {
        press_modifiers(mods, false)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn exec_scroll(delta_y: f32) -> anyhow::Result<()> {
    use enigo::{Axis, Enigo, Mouse, Settings};
    let mut e = Enigo::new(&Settings::default())?;
    e.scroll(delta_y.round() as i32, Axis::Vertical)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn exec_text(text: &str) -> anyhow::Result<()> {
    use enigo::{Enigo, Keyboard, Settings};
    let mut e = Enigo::new(&Settings::default())?;
    e.text(text)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn exec_button(button: MouseButton, down: bool) -> anyhow::Result<()> {
    use enigo::{Button, Direction, Enigo, Mouse, Settings};
    let mut e = Enigo::new(&Settings::default())?;
    let b = match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
    };
    e.button(b, if down { Direction::Press } else { Direction::Release })?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn set_cursor_pos_physical(_px: i32, _py: i32) -> anyhow::Result<()> {
    anyhow::bail!("set_cursor_pos_physical: platform not implemented yet (Linux — Этап 3+)")
}

#[cfg(not(target_os = "windows"))]
fn exec_button(_button: MouseButton, _down: bool) -> anyhow::Result<()> {
    anyhow::bail!("exec_button: platform not implemented yet (Linux — Этап 3+)")
}

#[cfg(not(target_os = "windows"))]
fn exec_scroll(_delta_y: f32) -> anyhow::Result<()> {
    anyhow::bail!("exec_scroll: platform not implemented yet (Linux — Этап 3+)")
}

#[cfg(not(target_os = "windows"))]
fn exec_text(_text: &str) -> anyhow::Result<()> {
    anyhow::bail!("exec_text: platform not implemented yet (Linux — Этап 3+)")
}

#[cfg(not(target_os = "windows"))]
fn exec_key(_code: u32, _down: bool, _mods: Modifiers) -> anyhow::Result<()> {
    anyhow::bail!("exec_key: platform not implemented yet (Linux — Этап 3+)")
}
