use std::{collections::HashMap, num::NonZeroU32, sync::Arc, time::Instant};

use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize, PhysicalSize},
    event::WindowEvent,
    event_loop::EventLoop,
    window::Window,
};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub const WHITE: Self = Self {
        h: 0.0,
        s: 0.0,
        v: 1.0,
    };

    pub const BLACK: Self = Self {
        h: 0.0,
        s: 0.0,
        v: 0.0,
    };

    pub fn into_rgb(self) -> Rgb {
        let Self { h, s, v } = self;
        let h = (h * 360.0).rem_euclid(360.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (r0, g0, b0) = match h {
            0.0..60.0 => (c, x, 0.0),
            60.0..120.0 => (x, c, 0.0),
            120.0..180.0 => (0.0, c, x),
            180.0..240.0 => (0.0, x, c),
            240.0..300.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        let map = |c: f32| ((c + m) * 255.0).round() as u8;
        Rgb([map(r0), map(g0), map(b0)])
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rgb(pub [u8; 3]);

impl From<(u8, u8, u8)> for Rgb {
    fn from((r, g, b): (u8, u8, u8)) -> Self {
        Self([r, g, b])
    }
}

impl From<[u8; 3]> for Rgb {
    fn from([r, g, b]: [u8; 3]) -> Self {
        Self([r, g, b])
    }
}

pub struct Buffer<'a> {
    pub buf: &'a mut [u8],
    pub width: u32,
    pub height: u32,
}

impl<'a> Buffer<'a> {
    #[track_caller]
    pub fn as_slices_mut(&mut self) -> &mut [[u8; 3]] {
        let (buf, &mut []) = self.buf.as_chunks_mut() else {
            unreachable!()
        };
        buf
    }

    pub fn as_slices(&self) -> &[[u8; 3]] {
        let (buf, &[]) = self.buf.as_chunks() else {
            unreachable!()
        };
        buf
    }

    pub fn fill(&mut self, color: impl Into<Rgb>) {
        let Rgb([r, g, b]) = color.into();
        for [r0, g0, b0] in self.as_slices_mut() {
            *r0 = r;
            *g0 = g;
            *b0 = b;
        }
    }

    #[track_caller]
    pub fn put(&mut self, x: u32, y: u32, color: impl Into<Rgb>) {
        let index = (y * self.width + x) as usize;
        let buf = self.as_slices_mut();
        if buf.len() <= index {
            return;
        }

        let [r0, g0, b0] = &mut buf[index];
        let Rgb([r, g, b]) = color.into();
        *r0 = r;
        *g0 = g;
        *b0 = b;
    }

    fn new(buffer: &'a mut [u8], width: u32, height: u32) -> Self {
        Self {
            buf: buffer,
            width,
            height,
        }
    }
}

pub fn create<S>(state: S, draw: fn(f32, &S, Buffer<'_>)) -> App<S> {
    App::new(Config::default(), state, draw)
}

struct Ctx {
    window: Arc<Window>,
    context: softbuffer::Context<Arc<Window>>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
}

pub struct Keybinds<S = ()> {
    map: HashMap<String, fn(&mut S)>,
}

impl<S> Default for Keybinds<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> Keybinds<S> {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    pub fn with(mut self, key: impl Into<String>, func: fn(&mut S)) -> Self {
        self.bind(key, func);
        self
    }

    pub fn bind(&mut self, key: impl Into<String>, func: fn(&mut S)) {
        self.map.insert(key.into(), func);
    }

    fn eval(&self, data: &mut S, key: &str) {
        let Some(func) = self.map.get(key) else {
            return;
        };
        func(data);
    }
}

pub struct App<S = ()> {
    pub time: f32,
    pub start: Instant,
    pub frame_count: u32,
    pub mouse_position: (f32, f32),

    state: S,

    size: PhysicalSize<u32>,

    update: Option<fn(f32, u32, u32, &mut S)>,
    draw: fn(f32, &S, Buffer<'_>),
    keybinds: Keybinds<S>,

    buffer: Vec<u8>,
    config: Config,

    ctx: Option<Ctx>,

    window_geometry: Option<WindowGeometry>,
}

impl<S> App<S> {
    fn new(config: Config, state: S, draw: fn(f32, &S, Buffer<'_>)) -> Self {
        // TODO configure this
        let window_geometry = std::fs::read_to_string("something.json")
            .ok()
            .and_then(|data| serde_json::from_str::<WindowGeometry>(&data).ok());

        Self {
            time: 0.0,
            start: Instant::now(),
            frame_count: 0,
            mouse_position: (0.0, 0.0),
            update: None,
            draw,
            keybinds: Keybinds::new(),
            size: PhysicalSize::new(0, 0),
            state,
            buffer: vec![0; (config.width * config.height * 3) as usize],
            config,
            ctx: None,
            window_geometry,
        }
    }

    pub fn bindings(mut self, keybinds: Keybinds<S>) -> Self {
        self.keybinds = keybinds;
        self
    }

    pub fn bind(mut self, key: impl Into<String>, key_press: fn(&mut S)) -> Self {
        self.keybinds.bind(key, key_press);
        self
    }

    pub fn update(mut self, update: fn(f32, u32, u32, &mut S)) -> Self {
        self.update = Some(update);
        self
    }

    pub fn run(&mut self) -> anyhow::Result<()> {
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
        let now = Instant::now();
        event_loop.run_app(self)?;
        Ok(())
    }
}

impl<S> ApplicationHandler for App<S> {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let size = LogicalSize::new(
            // should these overwrite the previous size?
            self.window_geometry
                .map_or(self.config.width as f64, |geom| geom.w as f64),
            self.window_geometry
                .map_or(self.config.height as f64, |geom| geom.h as f64),
        );

        self.ctx.get_or_insert_with(|| {
            let attr = Window::default_attributes()
                .with_title(&self.config.title)
                .with_inner_size(size)
                .with_min_inner_size(LogicalSize::new(
                    self.config.width as f64,
                    self.config.height as f64,
                ));

            let window = Arc::new(event_loop.create_window(attr).unwrap());

            self.size = window.inner_size();

            if let Some(geom) = self.window_geometry {
                window.set_outer_position(LogicalPosition::new(geom.x, geom.y));
            }

            let context = softbuffer::Context::new(Arc::clone(&window)).unwrap();
            let mut surface = softbuffer::Surface::new(&context, Arc::clone(&window)).unwrap();
            surface
                .resize(
                    NonZeroU32::new(size.width as u32).unwrap(),
                    NonZeroU32::new(size.height as u32).unwrap(),
                )
                .unwrap();

            Ctx {
                window,
                context,
                surface,
            }
        });
    }

    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        self.time = self.start.elapsed().as_secs_f32();

        let Some(mut ctx) = self.ctx.take() else {
            unreachable!("ctx must be created at this point");
        };

        let window_size = ctx.window.inner_size();

        match event {
            WindowEvent::CloseRequested => {
                if let Ok(pos) = ctx.window.outer_position() {
                    let size = ctx.window.inner_size();

                    // TODO configure this
                    if let Err(err) = std::fs::write(
                        "something.json",
                        serde_json::to_string(&WindowGeometry {
                            x: pos.x,
                            y: pos.y,
                            w: size.width,
                            h: size.height,
                        })
                        .unwrap(),
                    ) {
                        eprintln!("cannot serialize state: {err}")
                    };
                };
                event_loop.exit()
            }
            WindowEvent::Resized(size) => {
                if self.size != size {
                    self.buffer
                        .resize(size.width as usize * size.height as usize * 3, 0);
                    ctx.surface
                        .resize(
                            NonZeroU32::new(size.width as u32).unwrap(),
                            NonZeroU32::new(size.height as u32).unwrap(),
                        )
                        .unwrap();
                };
                self.size = size;
            }
            WindowEvent::ModifiersChanged(modifiers) => {}

            WindowEvent::KeyboardInput {
                event:
                    winit::event::KeyEvent {
                        logical_key: winit::keyboard::Key::Character(key),
                        state: winit::event::ElementState::Pressed,
                        repeat: false,
                        ..
                    },
                ..
            } => {
                self.keybinds.eval(&mut self.state, &*key);
            }

            WindowEvent::MouseInput { state, button, .. } => {}
            WindowEvent::CursorMoved { position, .. } => {}
            WindowEvent::CursorEntered { .. } => {}
            WindowEvent::CursorLeft { .. } => {}
            WindowEvent::RedrawRequested => {
                let size = ctx.window.inner_size();

                (self.draw)(
                    self.time,
                    &self.state,
                    Buffer::new(
                        &mut self.buffer, //
                        size.width,
                        size.height,
                    ),
                );

                let Ok(mut buffer) = ctx.surface.buffer_mut() else {
                    unreachable!("buffer should be obtainable");
                };

                // TODO bytemuck or whats that other one
                // buffer.copy_from_slice(&mut self.buffer);

                let (head, &[]) = self.buffer.as_chunks() else {
                    unreachable!("buffer length must be a multiple of 3");
                };

                for (back, front) in head
                    .into_iter()
                    .map(|&[r, g, b]| (b as u32) | ((g as u32) << 8) | ((r as u32) << 16))
                    .zip(buffer.iter_mut())
                {
                    *front = back
                }

                buffer.present().unwrap();

                if let Some(update) = self.update {
                    update(self.time, size.width, size.height, &mut self.state)
                }

                ctx.window.request_redraw();

                self.frame_count += 1;
            }

            _ => {}
        }

        self.ctx = Some(ctx)
    }
}

pub struct Config {
    width: u32,
    height: u32,
    title: String,
}

impl Config {
    pub fn width(mut self, width: u32) -> Self {
        self.width = width;
        self
    }

    pub fn height(mut self, height: u32) -> Self {
        self.height = height;
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: 800,
            height: 600,
            title: env!("CARGO_PKG_NAME").to_string(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct WindowGeometry {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}
