//! CipherChat Desktop — egui-клиент.
//! Экраны: Auth → Chats → Chat (E2E), Remote, AI Studio, звонки.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cipherchat_desktop::app::App;

fn main() -> eframe::Result<()> {
    // Рендер: glow (OpenGL). На машинах без GPU/RDP работает вместе с
    // bundled Mesa llvmpipe (opengl32.dll + libgallium_wgl.dll + dxil.dll
    // кладутся установщиком рядом с exe).
    let img = image::load_from_memory(include_bytes!("../icon.png")).expect("icon.png");
    let rgba = img.to_rgba8();
    let icon = egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([420.0, 420.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "CipherChat",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}
