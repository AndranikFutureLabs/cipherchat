//! Ручной Android-ивент-луп: egui-winit (winit 0.30) + egui-wgpu.
//! eframe не поддерживает Android — интегрируемся напрямую.

use crate::app::App;
use egui_winit::winit;
use egui_winit::winit::platform::android::activity::AndroidApp;
use egui_winit::winit::platform::android::EventLoopBuilderExtAndroid;
use std::sync::Arc;

pub fn run(android_app: AndroidApp) -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop_builder = winit::event_loop::EventLoop::<()>::with_user_event();
    event_loop_builder.with_android_app(android_app);
    let event_loop = event_loop_builder.build()?;

    let window = Arc::new(event_loop.create_window(
        winit::window::Window::default_attributes()
            .with_title("CipherChat")
            .with_resizable(true),
    )?);

    let egui_ctx = egui::Context::default();
    let mut egui_state = egui_winit::State::new(
        egui_ctx.clone(),
        egui::ViewportId::ROOT,
        &window,
        None,
        None,
        None,
    );

    let instance = wgpu::Instance::default();
    let surface = instance.create_surface(window.clone())?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    }))?
    .ok_or_else(|| anyhow::anyhow!("не найден GPU-адаптер (проверьте Vulkan/OpenGL на устройстве)"))?;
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

    event_loop.run(move |event, elwt| match event {
        winit::event::Event::WindowEvent { window_id, event } => {
            if window_id != window.id() {
                return;
            }
            let _ = egui_state.on_window_event(&window, &event);
            match event {
                winit::event::WindowEvent::Resized(new_size) => {
                    size = new_size;
                    surface_config.width = size.width.max(1);
                    surface_config.height = size.height.max(1);
                    surface.configure(&device, &surface_config);
                }
                winit::event::WindowEvent::CloseRequested => elwt.exit(),
                winit::event::WindowEvent::RedrawRequested => {
                    window.request_redraw();
                }
                _ => {}
            }
        }
        winit::event::Event::AboutToWait => {
            // Кадр: расшифровка/шифрование/WS живут в update_view.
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

            let screen = egui_wgpu::ScreenDescriptor {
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
    })?;
    Ok(())
}
