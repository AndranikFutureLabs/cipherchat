//! Библиотека клиента: REST API, WS, приложение, remote-доступ, AI Studio, звонки.
pub mod ai;
pub mod api;
pub mod app;
pub mod audio;
pub mod call;
#[cfg(target_os = "android")]
pub mod android;
pub mod remote;
pub mod rhost;
pub mod ws;

// ── Desktop entry (eframe, glow; на машинах без GPU — bundled Mesa dlls) ──
#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> eframe::Result<()> {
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
        Box::new(|_cc| Ok(Box::new(app::App::new()))),
    )
}

// ── Android entry (cargo-apk вызывает android_main) ──
#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(android_app: egui_winit::winit::platform::android::activity::AndroidApp) {
    android::run(android_app);
}
