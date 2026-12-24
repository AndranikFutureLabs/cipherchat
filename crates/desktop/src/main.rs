//! CipherChat Desktop — egui-клиент.
//! Экраны: Auth → Chats → Chat (E2E). Remote-доступ — Этап 3.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cipherchat_desktop::app::App;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([420.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "CipherChat",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}
