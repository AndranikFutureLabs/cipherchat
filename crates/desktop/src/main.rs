//! CipherChat — кроссплатформенный egui-клиент (Windows/Linux/macOS/Android).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "android"))]
use cipherchat_desktop::app::App;

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    // Рендер: glow (OpenGL). На машинах без GPU/RDP работает вместе с
    // bundled Mesa llvmpipe (opengl32.dll + libgallium_wgl.dll + dxil.dll рядом с exe).
    let icon = load_icon(include_bytes!("../icon.png"));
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

#[cfg(not(target_os = "android"))]
fn load_icon(png: &[u8]) -> egui::IconData {
    let img = image::load_from_memory(png).expect("icon.png");
    let rgba = img.to_rgba8();
    egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

// ── Android: native activity через eframe::NativeOptions.android_app ──
#[cfg(target_os = "android")]
use cipherchat_desktop::app::App;
#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android_app: AndroidApp) {
    eframe::run_native(
        "CipherChat",
        eframe::NativeOptions {
            android_app: Some(android_app),
            ..Default::default()
        },
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
    .expect("eframe android");
}
