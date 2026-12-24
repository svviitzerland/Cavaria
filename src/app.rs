//! The window: forwards events to the client and presents frames.
use crate::audio::Audio;
use crate::client::{Client, Keys};
use crate::gfx::renderer::Gpu;
use crate::ui::menu::Settings;
use glam::vec2;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wgpu::CurrentSurfaceTexture as Cst;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Fullscreen, Window, WindowId};

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    adapter: wgpu::Adapter,
}
struct App {
    client: Client,
    keys: Keys,
    live: Option<Live>,
    last: Instant,
    full: bool,
    /// Self-test: play for this many seconds, report timings and quit.
    smoke: Option<f32>,
    /// Processing time of each frame, in milliseconds.
    work: Vec<f32>,
    /// Minimised or fully covered: the world goes on but nothing is drawn.
    hidden: bool,
    /// Another window has the keyboard: frames come at a gentler pace.
    focused: bool,
}

/// Frame pace while the player is in another window. The world still moves, just less often.
const AWAY: Duration = Duration::from_micros(33_333);
/// Update pace while nothing can be seen: enough for music and the world to carry on.
const HIDDEN: Duration = Duration::from_millis(100);

impl App {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let attr = Window::default_attributes()
            .with_title("Cavaria")
            .with_window_icon(window_icon())
            .with_min_inner_size(LogicalSize::new(1180.0, 700.0))
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(el.create_window(attr).map_err(|e| e.to_string())?);
        let inst = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = inst.create_surface(window.clone()).map_err(|e| e.to_string())?;
        // The game asks little of the GPU, so a laptop's integrated one is enough and saves the
        // battery. WGPU_POWER_PREF=high picks the discrete one.
        let opts = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower),
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter = pollster::block_on(inst.request_adapter(&opts)).map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("this GPU cannot draw to the window")?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(f) = formats.iter().find(|f| **f != f.remove_srgb_suffix()) {
            config.format = *f;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        let gpu = Gpu::new(&adapter, config.format, &self.client.atlas);
        self.client.atlas.release_pixels();
        surface.configure(&gpu.device, &config);
        self.live = Some(Live { window, surface, config, gpu, adapter });
        Ok(())
    }

    fn redraw(&mut self, el: &ActiveEventLoop) {
        let Some(l) = &mut self.live else { return };
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let win = vec2(l.config.width as f32, l.config.height as f32);
        let start = Instant::now();
        self.client.update(dt, &self.keys, win);
        self.keys.end_frame();
        if self.client.settings.fullscreen != self.full {
            self.full = self.client.settings.fullscreen;
            l.window.set_fullscreen(self.full.then_some(Fullscreen::Borderless(None)));
        }
        if self.client.quit {
            el.exit();
            return;
        }
        if std::mem::take(&mut self.client.repaint) {
            // A world with other blocks and items: every picture goes to the GPU again.
            l.gpu = Gpu::new(&l.adapter, l.config.format, &self.client.atlas);
            self.client.atlas.release_pixels();
            l.surface.configure(&l.gpu.device, &l.config);
        }
        match l.surface.get_current_texture() {
            Cst::Success(t) | Cst::Suboptimal(t) => {
                let v = t.texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.client.render(&mut l.gpu, &v, win, self.keys.mouse, dt.min(0.1));
                l.window.pre_present_notify();
                l.gpu.queue.present(t);
            }
            Cst::Outdated | Cst::Lost => l.surface.configure(&l.gpu.device, &l.config),
            // Hidden or busy: try again shortly without spinning.
            _ => std::thread::sleep(Duration::from_millis(30)),
        }
        self.client.work_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.schedule(el);
        if let Some(s) = &mut self.smoke {
            self.work.push(start.elapsed().as_secs_f32() * 1000.0);
            *s -= dt;
            if *s <= 0.0 {
                self.work.sort_by(f32::total_cmp);
                let n = self.work.len();
                println!(
                    "{n} frames at {}x{}, work per frame: median {:.2} ms, p99 {:.2} ms, worst {:.2} ms",
                    win.x,
                    win.y,
                    self.work[n / 2],
                    self.work[n * 99 / 100],
                    self.work[n - 1]
                );
                el.exit();
            }
        }
    }

    /// Asks for the next frame: straight away (the display's vsync sets the pace), or later when
    /// the window is out of sight or out of focus, so the event loop sleeps in between.
    fn schedule(&mut self, el: &ActiveEventLoop) {
        let Some(l) = &self.live else { return };
        let wait = if self.hidden {
            Some(HIDDEN)
        } else if !self.focused && self.smoke.is_none() {
            Some(AWAY)
        } else {
            None
        };
        if let Some(w) = wait {
            el.set_control_flow(ControlFlow::WaitUntil(self.last + w));
        } else {
            el.set_control_flow(ControlFlow::Wait);
            l.window.request_redraw();
        }
    }
    /// A step of the world with nothing drawn, while the window cannot be seen.
    fn unseen(&mut self, el: &ActiveEventLoop) {
        let Some(l) = &self.live else { return };
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let win = vec2(l.config.width as f32, l.config.height as f32);
        self.client.update(dt, &self.keys, win);
        self.keys.end_frame();
        if self.client.quit {
            el.exit();
            return;
        }
        self.schedule(el);
    }
}

impl ApplicationHandler for App {
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            if self.hidden {
                self.unseen(el);
            } else if let Some(l) = &self.live {
                l.window.request_redraw();
            }
        }
    }
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none() {
            if let Err(e) = self.open(el) {
                eprintln!("Cavaria could not start: {e}");
                el.exit();
            }
            self.last = Instant::now();
            self.schedule(el);
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => {
                self.client.save();
                el.exit();
            }
            WindowEvent::Resized(s) => {
                if let Some(l) = &mut self.live {
                    (l.config.width, l.config.height) = (s.width.max(1), s.height.max(1));
                    l.surface.configure(&l.gpu.device, &l.config);
                    l.window.request_redraw();
                }
            }
            WindowEvent::Focused(on) => {
                if !on {
                    // Keys released elsewhere would otherwise stick.
                    self.keys.held.clear();
                    (self.keys.left, self.keys.right) = (false, false);
                }
                self.focused = on;
                self.schedule(el);
            }
            WindowEvent::Occluded(hidden) => {
                self.hidden = hidden;
                self.schedule(el);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.keys.mouse = vec2(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let on = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => {
                        self.keys.left = on;
                        self.keys.left_hit |= on;
                    }
                    MouseButton::Right => {
                        self.keys.right = on;
                        self.keys.right_hit |= on;
                    }
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.keys.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        if event.repeat {
                            self.keys.again.push(k);
                        } else {
                            self.keys.held.insert(k);
                            self.keys.hit.push(k);
                        }
                        self.keys.text.extend(event.text.iter().map(winit::keyboard::SmolStr::as_str));
                    } else {
                        self.keys.held.remove(&k);
                    }
                }
            }
            WindowEvent::RedrawRequested => self.redraw(el),
            _ => {}
        }
    }
}

/// Opens the window. `connect` is a server address and player name to join straight away.
pub fn run(smoke: Option<f32>, connect: Option<(String, String)>) -> Result<(), String> {
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    // Frames are asked for one at a time (see `schedule`), so between them the loop sleeps
    // instead of spinning.
    el.set_control_flow(ControlFlow::Wait);
    let mut client = Client::new(Audio::new(), Settings::load());
    if smoke.is_some() {
        client.save_enabled = false;
        client.enter(crate::sim::game::Game::new(7), None);
    } else {
        crate::net::remote::keep_tokens_in(crate::sim::save::dir().join("tokens.ron"));
    }
    if let Some((addr, name)) = connect {
        client.join(&addr, &name).map_err(|e| e.to_string())?;
    }
    let mut app = App {
        client,
        keys: Keys::default(),
        live: None,
        last: Instant::now(),
        full: false,
        smoke,
        work: vec![],
        hidden: false,
        focused: true,
    };
    el.run_app(&mut app).map_err(|e| e.to_string())
}

/// The same "C" logo icon as the exe, the Mac app and the Linux image, for the title bar and taskbar.
/// macOS ignores it and uses the app bundle's icon.
fn window_icon() -> Option<winit::window::Icon> {
    let png = image::load_from_memory(include_bytes!("../docs/img/logo/cavaria-icon-64.png")).ok()?;
    let rgba = png.into_rgba8();
    let (w, h) = rgba.dimensions();
    winit::window::Icon::from_rgba(rgba.into_raw(), w, h).ok()
}
