//! Ручной Android-ивент-луп: winit (native activity) + egui-wgpu + egui-winit.
//! eframe не поддерживает Android — интегрируемся напрямую.

use crate::app::App;
use egui_wgpu::ScreenDescriptor;
use std::sync::Arc;
use winit::event::{Event, WindowEvent};
use winit::event_loop::EventLoopBuilder;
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
        None, // native_pixels_per_point
        None, // theme
        Some(egui::FontDefinitions::default()),
    );

    let instance = wgpu::Instance::default();
    let surface = instance.create_surface(window.clone())?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    }))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))?;

    let mut size = window.inner_size();
    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| f.is_srgb())
        .unwrap_or(caps.formats[0]);
    let mut surface_config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };
    surface.configure(&device, &surface_config);

    let mut egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);

    let mut app = App::new();

    event_loop.run(move |event, elwt| {
        match event {
            Event::WindowEvent { window_id, event } if window_id == window.id() => {
                let _ = egui_state.on_window_event(&window, &event);
                if let WindowEvent::Resized(new_size) = event {
                    size = *new_size;
                    surface_config.width = size.width.max(1);
                    surface_config.height = size.height.max(1);
                    surface.configure(&device, &surface_config);
                }
                if let WindowEvent::CloseRequested = event {
                    elwt.exit();
                }
                // Запрос перерисовки после ввода.
                window.request_redraw();
            }
            Event::RedrawRequested(id) if id == window.id() => {
                let raw = egui_state.take_egui_input(&window);
                let out = egui_ctx.run(raw, |ctx| {
                    app.update_view(ctx);
                });
                egui_state.handle_platform_output(&window, out.platform_output);

                for (id, delta) in &out.textures_delta.set {
                    egui_renderer.update_texture(&device, &queue, *id, delta);
                }
                for id in &out.textures_delta.free {
                    egui_renderer.free_texture(id);
                }

                let screen = ScreenDescriptor {
                    size_in_pixels: [size.width, size.height],
                    pixels_per_point: out.pixels_per_point,
                };
                let clipped = egui_ctx.tessellate(out.shapes, out.pixels_per_point);

                if let Ok(frame) = surface.get_current_texture() {
                    let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
                    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("egui_frame"),
                    });
                    {
                        // RenderPass<'pass> продлеваем до 'static (как внутри egui_wgpu).
                        let rp = &mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("egui_main"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color {
                                        r: 13.0 / 255.0,
                                        g: 18.0 / 255.0,
                                        b: 32.0 / 255.0,
                                        a: 1.0,
                                    }),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: None,
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        });
                        let rp: &mut wgpu::RenderPass<'static> = unsafe { std::mem::transmute(rp) };
                        egui_renderer.render(rp, &clipped, &screen);
                    }
                    queue.submit(Some(encoder.finish()));
                    frame.present();
                }
            }
            _ => {}
        }
    })?;
    Ok(())
}
