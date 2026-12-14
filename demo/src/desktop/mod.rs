//! Native host. The drawing Surface is independent from the window's swap buffer.
mod input;
mod probe;

use input::Input;
use probe::Command;
use revive_graphics_demo::{raster, ChartView, Reply};
use std::{
    num::NonZeroU32,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

struct Display {
    window: Arc<Window>,
    target: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    canvas: Option<raster::Surface>,
    pending: bool,
    size: PhysicalSize<u32>,
    scale: f64,
}

impl Display {
    fn new(events: &ActiveEventLoop) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title("Revive Graphics M0")
            .with_inner_size(LogicalSize::new(574., 298.));
        let window = Arc::new(
            events
                .create_window(attributes)
                .map_err(|e| e.to_string())?,
        );
        let context = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        let target =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| e.to_string())?;
        Ok(Self {
            window,
            target,
            canvas: None,
            pending: false,
            size: PhysicalSize::new(0, 0),
            scale: 1.,
        })
    }

    fn present(&mut self, view: &ChartView) -> Result<bool, String> {
        let size = self.window.inner_size();
        let scale = self.window.scale_factor();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(false);
        };
        if size != self.size || scale != self.scale {
            self.target.resize(w, h).map_err(|e| e.to_string())?;
            self.canvas = Some(raster::Surface::new(w.get(), h.get(), scale)?);
            self.size = size;
            self.scale = scale;
        }
        let canvas = self.canvas.as_mut().ok_or("Missing drawing surface")?;
        canvas.draw(view);
        let mut output = self.target.buffer_mut().map_err(|e| e.to_string())?;
        for (dest, pixel) in output.iter_mut().zip(canvas.pixels().chunks_exact(4)) {
            *dest = u32::from_be_bytes([0, pixel[0], pixel[1], pixel[2]]);
        }
        self.window.pre_present_notify();
        output.present().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

struct App {
    view: ChartView,
    input: Input,
    display: Option<Display>,
    started: Instant,
    next: Option<Instant>,
    requests: u64,
    probe: Option<probe::Probe>,
    error: Option<String>,
}

impl App {
    fn now(&self) -> u64 {
        self.started.elapsed().as_micros() as u64
    }

    fn request(&mut self) {
        if let Some(display) = self.display.as_mut().filter(|d| !d.pending) {
            display.pending = true;
            self.requests += 1;
            display.window.request_redraw();
        }
    }

    fn reply(&mut self, reply: Reply, us: u64) {
        if self.probe.is_some() {
            println!("input {us} {}", u8::from(reply.handled));
        }
        if reply.repaint || reply.next_frame {
            self.request();
        }
    }

    fn draw(&mut self) -> Result<(), String> {
        let us = self.now();
        let Some(display) = self.display.as_mut() else {
            return Ok(());
        };
        display.pending = false;
        self.next = None;
        let reply = self.input.adapter.frame(&mut self.view, us);
        if display.present(&self.view)? {
            if reply.next_frame {
                self.next = Some(Instant::now() + Duration::from_micros(16_667));
            }
            if self.probe.is_some() {
                self.report("frame", us);
            }
        }
        Ok(())
    }

    fn fail(&mut self, events: &ActiveEventLoop, error: String) {
        self.error = Some(error);
        events.exit();
    }
}

impl ApplicationHandler<Command> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.display.is_none() {
            match Display::new(events) {
                Ok(display) => {
                    self.display = Some(display);
                    self.request();
                }
                Err(e) => self.fail(events, e),
            }
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.display = None;
        self.next = None;
        self.input.cancel();
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(display) = self.display.as_ref().filter(|d| d.window.id() == id) else {
            return;
        };
        let us = self.now();
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.request(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.fail(events, e);
                }
            }
            _ => {
                let scale = display.window.scale_factor();
                if let Some(reply) = self.input.event(&mut self.view, &event, scale, us) {
                    self.reply(reply, us);
                }
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.next.is_some_and(|deadline| deadline <= Instant::now()) {
            self.next = None;
            self.request();
        }
        events.set_control_flow(self.next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn user_event(&mut self, events: &ActiveEventLoop, command: Command) {
        if let Err(e) = self.probe_event(events, command) {
            self.fail(events, e);
        }
    }
}

pub fn run(view: ChartView, evidence: Option<&Path>) -> Result<(), String> {
    let events = EventLoop::<Command>::with_user_event()
        .build()
        .map_err(|e| e.to_string())?;
    let probe = evidence
        .map(|dir| probe::Probe::start(dir, events.create_proxy()))
        .transpose()?;
    let mut app = App {
        view,
        input: Input::default(),
        display: None,
        started: Instant::now(),
        next: None,
        requests: 0,
        probe,
        error: None,
    };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}
