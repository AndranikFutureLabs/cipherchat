//! Ручной Android-ивент-луп: egui + egui-winit + egui-wgpu + winit (native activity).
//! eframe не поддерживает Android — интегрируемся напрямую.

use crate::app::App;
use std::sync::Arc;
use winit::event::{Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoopBuilder};
use winit::platform::android::EventLoopBuilderExtAndroid;

pub fn run(android_app: winit::platform::android::activity::AndroidApp) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::with_android_app(android_app).build()?;

    let window = Arc::new(
        winit::window::WindowBuilder::new()
            .with_title("CipherChat")
            .with_resizable(true)
            .build(&event_loop)?,
    );

    let egui_ctx = egui::Context::default();
    let mut egui_state = egui_winit::State::new(
        egui_ctx.clone(),
        egui::ViewportId::ROOT,
        &window,
        None,
        None,
        Some(egui::FontDefinitions::default()),
    );

    let mut painter = egui_wgpu::Renderer::new(
        window.as_ref(),
        egui_wgpu::WgpuConfiguration::default(),
        None,
        1,
        None,
    )?;

    let mut app = App::new();

    event_loop.run(move |event, _elwt| {
        match event {
            Event::WindowEvent { window_id, event } if window_id == window.id() => {
                let _resp = egui_state.on_window_event(&window, &event);
                if let WindowEvent::Resized(size) = event {
                    painter.on_window_resize(window_id, size.width, size.height);
                }
                if let WindowEvent::CloseRequested = event {
                    _elwt.exit();
                }
            }
            Event::RedrawRequested(id) if id == window.id() => {
                let raw_input = egui_state.egui_input(&window);
                let full_output = egui_ctx.run(raw_input, |ctx| {
                    app.update_view(ctx);
                });
                egui_state.handle_platform_output(&window, full_output.platform_output);
                let clipped = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
                painter.paint_and_update_textures(
                    window.as_ref(),
                    full_output.pixels_per_point,
                    &clipped,
                    &full_output.textures_delta,
                );
                // Непрерывная перерисовка (live-события чатов).
                window.request_redraw();
            }
            _ => {}
        }
        ControlFlow::Poll
    })?;
    Ok(())
}
