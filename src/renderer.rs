use crate::dsp::{AudioFrame, NUM_BANDS, WAVEFORM_SIZE};
use crate::state::{AppState, FpsMode, PRESETS, RenderScale, VisualizerMode, PALETTES};
use bytemuck::{Pod, Zeroable};
use egui_wgpu::{Renderer as EguiRenderer, RendererOptions, ScreenDescriptor};
use std::f32::consts::PI;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Uniforms {
    pub res_time: [f32; 4],
    pub audio_a: [f32; 4],
    pub audio_b: [f32; 4],
    pub audio_c: [f32; 4],
    pub params_a: [f32; 4],
    pub params_b: [f32; 4],
    pub modes: [u32; 4],
    pub palette_a: [[f32; 4]; 5],
    pub palette_b: [[f32; 4]; 5],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct AudioBufferUniform {
    pub spectrum: [[f32; 4]; 16], // 64 bands
    pub waveform: [[f32; 4]; 32], // 128 samples
}

impl Uniforms {
    pub fn from_state(state: &AppState, width: u32, height: u32) -> Self {
        let f = &state.last_audio_frame;
        let pal_a = PALETTES[state.active_palette.min(PALETTES.len() - 1)].as_vec4_array();
        let pal_b = PALETTES[state.prev_palette.min(PALETTES.len() - 1)].as_vec4_array();
        let aspect = width.max(1) as f32 / height.max(1) as f32;

        Self {
            res_time: [width as f32, height as f32, state.viz_time, state.beat_time],
            audio_a: [f.sub_bass, f.bass, f.low_mid, f.mid],
            audio_b: [f.high_mid, f.treble, f.rms, f.beat_pulse],
            audio_c: [f.beat_count, f.stereo_balance, f.peak, state.reactivity],
            params_a: [state.speed, state.brightness, state.glow, state.trail_decay],
            params_b: [state.hue_shift, state.smooth_transition(), 0.0, aspect],
            modes: [
                state.active_mode as u32,
                state.prev_mode as u32,
                u32::from(state.low_end_mode),
                0,
            ],
            palette_a: pal_a,
            palette_b: pal_b,
        }
    }
}

impl AudioBufferUniform {
    pub fn from_state(state: &AppState) -> Self {
        let f = &state.last_audio_frame;
        let mut spectrum = [[0.0_f32; 4]; 16];
        for i in 0..16 {
            let base = i * 4;
            spectrum[i] = [
                f.bands[base],
                f.bands[base + 1],
                f.bands[base + 2],
                f.bands[base + 3],
            ];
        }
        let mut waveform = [[0.0_f32; 4]; 32];
        for i in 0..32 {
            let base = i * 4;
            waveform[i] = [
                f.waveform[base],
                f.waveform[base + 1],
                f.waveform[base + 2],
                f.waveform[base + 3],
            ];
        }
        Self { spectrum, waveform }
    }
}

pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_name: String,
}

fn request_adapter_with_fallback(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    let attempts = [
        (wgpu::PowerPreference::HighPerformance, false),
        (wgpu::PowerPreference::None, false),
        (wgpu::PowerPreference::None, true),
    ];
    for (power, fallback) in attempts {
        if let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: power,
            compatible_surface: surface,
            force_fallback_adapter: fallback,
            ..Default::default()
        })) {
            return Ok(adapter);
        }
    }
    Err("Kein kompatibler GPU- oder Software-Adapter gefunden".to_string())
}

impl GpuContext {
    pub fn new_with_window(
        window: Arc<Window>,
        display_handle: Box<dyn wgpu::wgt::WgpuHasDisplayHandle>,
    ) -> Result<(Self, wgpu::Surface<'static>), String> {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(display_handle),
        );
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("Surface creation failed: {e}"))?;

        let adapter = request_adapter_with_fallback(&instance, Some(&surface))?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("visualizer-v3-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|e| format!("GPU Device Error: {e}"))?;

        Ok((
            Self {
                instance,
                adapter,
                device,
                queue,
                adapter_name,
            },
            surface,
        ))
    }

    pub fn create_headless() -> Result<Self, String> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = request_adapter_with_fallback(&instance, None)?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("visualizer-v3-headless"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .map_err(|e| format!("Headless Device Error: {e}"))?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            adapter_name,
        })
    }
}

pub struct UiWindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    egui_renderer: EguiRenderer,
}

impl UiWindowSurface {
    pub fn new(
        gpu: &GpuContext,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Self {
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);

        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else if caps.present_modes.contains(&wgpu::PresentMode::AutoNoVsync) {
            wgpu::PresentMode::AutoNoVsync
        } else if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::AutoVsync
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode,
            desired_maximum_frame_latency: 1,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);

        let egui_renderer = EguiRenderer::new(&gpu.device, format, RendererOptions::default());

        Self {
            surface,
            config,
            egui_renderer,
        }
    }

    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&gpu.device, &self.config);
    }

    pub fn render(
        &mut self,
        gpu: &GpuContext,
        egui_ctx: &egui::Context,
        full_output: egui::FullOutput,
        pixels_per_point: f32,
    ) -> Result<(), bool> {
        let output_frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                return Err(true);
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Err(false);
            }
        };
        let view = output_frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let paint_jobs = egui_ctx.tessellate(full_output.shapes, pixels_per_point);
        let screen_descriptor = ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point,
        };

        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ui-encoder"),
            });

        let user_cmds = self.egui_renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui-render-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.035,
                            g: 0.035,
                            b: 0.043,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pass_static = pass.forget_lifetime();
            self.egui_renderer
                .render(&mut pass_static, &paint_jobs, &screen_descriptor);
        }

        let mut cmd_buffers = user_cmds;
        cmd_buffers.push(encoder.finish());
        gpu.queue.submit(cmd_buffers);
        gpu.queue.present(output_frame);

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        Ok(())
    }
}

struct VizCore {
    uniform_buf: wgpu::Buffer,
    audio_buf: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    viz_pipeline: wgpu::RenderPipeline,
    present_pipeline: wgpu::RenderPipeline,
    trail_views: [wgpu::TextureView; 2],
    trail_bind_groups: [wgpu::BindGroup; 2],
    ping: usize,
    internal_w: u32,
    internal_h: u32,
    needs_clear: bool,
}

impl VizCore {
    fn new(
        device: &wgpu::Device,
        present_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        scale: RenderScale,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("visualizer-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/visualizer.wgsl").into()),
        });

        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("viz-uniforms"),
            contents: bytemuck::bytes_of(&Uniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let audio_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("viz-audio-buf"),
            contents: bytemuck::bytes_of(&AudioBufferUniform::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("viz-linear-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viz-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viz-pipeline-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Use Rgba8Unorm offscreen trails: 50% lower VRAM & bandwidth for low-end GPUs
        let viz_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viz-pass1-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_visualizer"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let present_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viz-pass2-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_present"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: present_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let (internal_w, internal_h) = compute_internal_size(width, height, scale);
        let (trail_views, trail_bind_groups) = create_trail_targets(
            device,
            &bind_group_layout,
            &uniform_buf,
            &audio_buf,
            &sampler,
            internal_w,
            internal_h,
        );

        Self {
            uniform_buf,
            audio_buf,
            bind_group_layout,
            sampler,
            viz_pipeline,
            present_pipeline,
            trail_views,
            trail_bind_groups,
            ping: 0,
            internal_w,
            internal_h,
            needs_clear: true,
        }
    }

    fn clear_trails(&mut self) {
        self.needs_clear = true;
    }

    fn rebuild_trails(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        scale: RenderScale,
    ) {
        let (iw, ih) = compute_internal_size(width, height, scale);
        if iw == self.internal_w && ih == self.internal_h {
            return;
        }
        self.internal_w = iw;
        self.internal_h = ih;
        let (views, bgs) = create_trail_targets(
            device,
            &self.bind_group_layout,
            &self.uniform_buf,
            &self.audio_buf,
            &self.sampler,
            iw,
            ih,
        );
        self.trail_views = views;
        self.trail_bind_groups = bgs;
        self.ping = 0;
        self.needs_clear = true;
    }

    fn encode_passes(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        state: &AppState,
        out_view: &wgpu::TextureView,
        out_w: u32,
        out_h: u32,
    ) {
        if self.needs_clear {
            for view in &self.trail_views {
                let _ = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("viz-clear-trail"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            self.needs_clear = false;
        }

        let uniforms = Uniforms::from_state(state, out_w, out_h);
        let audio_uni = AudioBufferUniform::from_state(state);
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        queue.write_buffer(&self.audio_buf, 0, bytemuck::bytes_of(&audio_uni));

        let write_idx = self.ping;
        let read_idx = 1 - self.ping;

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viz-pass1"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.trail_views[write_idx],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.viz_pipeline);
            pass.set_bind_group(0, &self.trail_bind_groups[read_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viz-pass2"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: out_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.present_pipeline);
            pass.set_bind_group(0, &self.trail_bind_groups[write_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        self.ping = 1 - self.ping;
    }
}

pub struct VisualizerRenderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    core: VizCore,
    current_scale: RenderScale,
    current_fps_mode: FpsMode,
}

impl VisualizerRenderer {
    pub fn new(
        gpu: &GpuContext,
        window: Arc<Window>,
        width: u32,
        height: u32,
        scale: RenderScale,
        fps_mode: FpsMode,
    ) -> Result<Self, String> {
        let surface = gpu
            .instance
            .create_surface(window)
            .map_err(|e| format!("Visualizer-Surface Fehler: {e}"))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .unwrap_or(wgpu::TextureFormat::Bgra8UnormSrgb);

        let present_mode = pick_present_mode(&caps.present_modes, fps_mode);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);

        let core = VizCore::new(&gpu.device, format, config.width, config.height, scale);

        Ok(Self {
            surface,
            config,
            core,
            current_scale: scale,
            current_fps_mode: fps_mode,
        })
    }

    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&gpu.device, &self.config);
        self.core
            .rebuild_trails(&gpu.device, width, height, self.current_scale);
    }

    pub fn sync_settings(&mut self, gpu: &GpuContext, scale: RenderScale, fps_mode: FpsMode) {
        if scale != self.current_scale {
            self.current_scale = scale;
            self.core
                .rebuild_trails(&gpu.device, self.config.width, self.config.height, scale);
        }
        if fps_mode != self.current_fps_mode {
            self.current_fps_mode = fps_mode;
            let caps = self.surface.get_capabilities(&gpu.adapter);
            self.config.present_mode = pick_present_mode(&caps.present_modes, fps_mode);
            self.surface.configure(&gpu.device, &self.config);
        }
    }

    pub fn render(&mut self, gpu: &GpuContext, state: &AppState) -> Result<(), bool> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                return Err(true);
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Err(false);
            }
        };
        let out_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("viz-encoder"),
            });

        self.core.encode_passes(
            &gpu.queue,
            &mut encoder,
            state,
            &out_view,
            self.config.width,
            self.config.height,
        );

        gpu.queue.submit(Some(encoder.finish()));
        gpu.queue.present(frame);
        Ok(())
    }
}

fn pick_present_mode(available: &[wgpu::PresentMode], fps_mode: FpsMode) -> wgpu::PresentMode {
    match fps_mode {
        FpsMode::VSync => wgpu::PresentMode::AutoVsync,
        FpsMode::Cap60 | FpsMode::Eco30 => {
            if available.contains(&wgpu::PresentMode::Mailbox) {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::AutoVsync
            }
        }
    }
}

fn compute_internal_size(width: u32, height: u32, scale: RenderScale) -> (u32, u32) {
    let f = scale.factor();
    let iw = ((width as f32 * f).round() as u32).max(64);
    let ih = ((height as f32 * f).round() as u32).max(64);
    (iw, ih)
}

fn create_trail_targets(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    audio_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    w: u32,
    h: u32,
) -> ([wgpu::TextureView; 2], [wgpu::BindGroup; 2]) {
    let make_tex = |idx: usize| {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(if idx == 0 { "trail-tex-0" } else { "trail-tex-1" }),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    };

    let v0 = make_tex(0);
    let v1 = make_tex(1);

    let make_bg = |view: &wgpu::TextureView, idx: usize| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(if idx == 0 { "trail-bg-0" } else { "trail-bg-1" }),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: audio_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    };

    let bg0 = make_bg(&v0, 0);
    let bg1 = make_bg(&v1, 1);
    ([v0, v1], [bg0, bg1])
}

fn synthetic_audio_frame(time: f32) -> AudioFrame {
    let mut bands = [0.0_f32; NUM_BANDS];
    for (i, b) in bands.iter_mut().enumerate() {
        let t = i as f32 / (NUM_BANDS - 1) as f32;
        let bass_bump = (-t * 4.5).exp() * (0.55 + 0.35 * (time * 4.2).sin().abs());
        let mid_bump = (-((t - 0.42) * 5.0).powi(2)).exp() * (0.45 + 0.25 * (time * 2.7 + 1.0).cos());
        let high_bump = (-((t - 0.82) * 6.0).powi(2)).exp() * (0.35 + 0.20 * (time * 5.3).sin().abs());
        *b = (bass_bump + mid_bump + high_bump + 0.08).clamp(0.0, 1.2);
    }

    let mut waveform = [0.0_f32; WAVEFORM_SIZE];
    for (i, w) in waveform.iter_mut().enumerate() {
        let u = i as f32 / (WAVEFORM_SIZE - 1) as f32;
        *w = ((u * 4.0 * PI + time * 6.0).sin() * 0.55
            + (u * 10.0 * PI - time * 9.0).sin() * 0.25)
            .clamp(-1.0, 1.0);
    }

    let beat_phase = (time * 2.1).fract();
    let beat_pulse = (-beat_phase * 5.0).exp();

    AudioFrame {
        bands,
        waveform,
        sub_bass: 0.72,
        bass: 0.82,
        low_mid: 0.54,
        mid: 0.48,
        high_mid: 0.40,
        treble: 0.34,
        rms: 0.58,
        peak: 0.88,
        beat_pulse,
        beat_count: (time * 2.1).floor(),
        stereo_balance: 0.0,
    }
}

fn write_rgba_png(path: &Path, width: u32, height: u32, data: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("PNG create error ({}): {e}", path.display()))?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("PNG header error: {e}"))?;
    writer
        .write_image_data(data)
        .map_err(|e| format!("PNG write error: {e}"))?;
    Ok(())
}

fn mode_slug(mode: VisualizerMode) -> &'static str {
    match mode {
        VisualizerMode::AuroraVeil => "00_aurora",
        VisualizerMode::LiquidSilk => "01_liquid_silk",
        VisualizerMode::ZenHorizon => "02_zen_horizon",
        VisualizerMode::StarWarp => "03_star_warp",
        VisualizerMode::NeonSpectrum => "04_neon_spectrum",
        VisualizerMode::BassReactor => "05_bass_reactor",
        VisualizerMode::CyberTunnel => "06_cyber_tunnel",
        VisualizerMode::KaleidoscopePrism => "07_kaleidoscope",
        VisualizerMode::ClubLasers => "08_club_lasers",
        VisualizerMode::PlasmaStorm => "09_plasma_storm",
        VisualizerMode::SynthwaveGrid => "10_synthwave_grid",
        VisualizerMode::CosmicMandala => "11_cosmic_mandala",
    }
}

pub fn render_all_modes_validation(export_dir: Option<&Path>) -> Result<String, String> {
    const W: u32 = 640;
    const H: u32 = 360;
    let bytes_per_row = W * 4;
    let buf_size = (bytes_per_row * H) as u64;

    if let Some(dir) = export_dir {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Create preview dir failed ({}): {e}", dir.display()))?;
    }

    let gpu = GpuContext::create_headless()?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut core = VizCore::new(&gpu.device, format, W, H, RenderScale::Native100);

    let out_tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("validation-out"),
        size: wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let out_view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("validation-staging"),
        size: buf_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut report = Vec::new();

    for low_end in [false, true] {
        for mode in VisualizerMode::ALL {
            core.clear_trails();
            let mut state = AppState::default();
            if let Some((idx, _)) = PRESETS.iter().enumerate().find(|(_, p)| p.mode == mode) {
                state.apply_preset(idx);
            } else {
                state.set_mode(mode);
            }
            state.transition = 1.0;
            state.low_end_mode = low_end;

            let frames = if low_end { 10 } else { 40 };
            for frame_i in 0..frames {
                let t = frame_i as f32 / 60.0;
                let frame = synthetic_audio_frame(t + 1.2);
                state.tick(1.0 / 60.0, &frame);

                let mut encoder = gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("validation-encoder"),
                    });
                core.encode_passes(&gpu.queue, &mut encoder, &state, &out_view, W, H);

                if frame_i == frames - 1 {
                    encoder.copy_texture_to_buffer(
                        wgpu::TexelCopyTextureInfo {
                            texture: &out_tex,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyBufferInfo {
                            buffer: &staging,
                            layout: wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(bytes_per_row),
                                rows_per_image: Some(H),
                            },
                        },
                        wgpu::Extent3d {
                            width: W,
                            height: H,
                            depth_or_array_layers: 1,
                        },
                    );
                }

                gpu.queue.submit(Some(encoder.finish()));
            }

            let slice = staging.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            rx.recv()
                .map_err(|e| format!("Map channel error: {e}"))?
                .map_err(|e| format!("Buffer map error: {e:?}"))?;

            let data = slice
                .get_mapped_range()
                .map_err(|e| format!("Mapped range error: {e:?}"))?;
            let pixel_count = (W * H) as usize;
            let mut sum_lum = 0.0_f64;
            let mut sum_sq = 0.0_f64;
            let mut max_rgb = 0_u8;

            for px in data.chunks_exact(4) {
                let lum = px[0] as f64 * 0.2126 + px[1] as f64 * 0.7152 + px[2] as f64 * 0.0722;
                sum_lum += lum;
                sum_sq += lum * lum;
                max_rgb = max_rgb.max(px[0]).max(px[1]).max(px[2]);
            }

            let mean_lum = sum_lum / pixel_count as f64;
            let var = (sum_sq / pixel_count as f64 - mean_lum * mean_lum).max(0.0);
            let std_dev = var.sqrt();

            if !low_end {
                if let Some(dir) = export_dir {
                    let out_path = dir.join(format!("mode_{}.png", mode_slug(mode)));
                    write_rgba_png(&out_path, W, H, &data)?;
                }
            }

            drop(data);
            staging.unmap();

            if !(mean_lum > 3.0 && mean_lum < 235.0 && max_rgb > 45 && std_dev > 3.0) {
                return Err(format!(
                    "Mode {:?} (low_end={low_end}) failed validation: mean={mean_lum:.2}, std={std_dev:.2}, peak={max_rgb}",
                    mode
                ));
            }

            if !low_end {
                report.push(format!(
                    "{}: mean={mean_lum:.1}, std={std_dev:.1}, peak={max_rgb}",
                    mode.name()
                ));
            }
        }
    }

    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    Ok(format!(
        "Validated all 12 modes (normal + low-end) on {}:\n{}",
        gpu.adapter_name,
        report.join("\n")
    ))
}

pub fn self_test_gpu() -> Result<String, String> {
    render_all_modes_validation(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn uniform_structs_are_16_byte_aligned() {
        assert_eq!(size_of::<Uniforms>() % 16, 0);
        assert_eq!(size_of::<AudioBufferUniform>() % 16, 0);
    }

    #[test]
    fn gpu_pipeline_compiles_and_renders_all_modes() {
        let msg = self_test_gpu().expect("GPU pipeline self-test failed");
        println!("{msg}");
    }
}
