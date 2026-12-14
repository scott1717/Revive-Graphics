//! Optional bounded diagnostic protocol for scripts/live.py. Normal launches
//! neither read commands nor record window state. The probe captures only the
//! demo's own presented RGBA buffer, never the desktop or another window.
use super::App;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    event_loop::{ActiveEventLoop, EventLoopProxy},
};

pub(super) struct Probe(PathBuf);

pub(super) enum Command {
    Click(f64, f64),
    Z,
    Resize,
    Capture(&'static str),
    Status,
    Quit,
}

impl Probe {
    pub fn start(dir: &Path, proxy: EventLoopProxy<Command>) -> Result<Self, String> {
        fs::create_dir(dir).map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            for line in io::stdin().lines().map_while(Result::ok) {
                let command = match line.as_str() {
                    "old" => Command::Click(252., 148.),
                    "new" => Command::Click(309., 179.),
                    "z" => Command::Z,
                    "resize" => Command::Resize,
                    "100" => Command::Capture("100.rgba"),
                    "125" => Command::Capture("125.rgba"),
                    "status" => Command::Status,
                    _ => break,
                };
                if proxy.send_event(command).is_err() {
                    return;
                }
            }
            let _ = proxy.send_event(Command::Quit);
        });
        Ok(Self(dir.to_owned()))
    }
}

impl App {
    pub(super) fn report(&self, kind: &str, us: u64) {
        if let Some(d) = &self.display {
            let pos = d.window.inner_position().unwrap_or_default();
            println!(
                "{kind} {us} {} {} {} {} {} {} {} {} {} {} {}",
                self.requests,
                self.view.builds(),
                self.view.zoom(),
                self.view.opacity(),
                u8::from(self.view.selected()),
                d.size.width,
                d.size.height,
                d.scale,
                pos.x,
                pos.y,
                u8::from(self.next.is_some() || d.pending)
            );
        }
    }

    pub(super) fn probe_event(
        &mut self,
        events: &ActiveEventLoop,
        command: Command,
    ) -> Result<(), String> {
        let us = self.now();
        if matches!(command, Command::Quit) {
            events.exit();
            return Ok(());
        }
        let (Some(d), Some(probe)) = (&self.display, &self.probe) else {
            return Ok(());
        };
        match command {
            Command::Click(x, y) => {
                let p = LogicalPosition::new(x, y).to_physical(d.scale);
                if let Some(reply) = self.input.simulated_click(&mut self.view, p, d.scale, us) {
                    self.reply(reply, us);
                }
            }
            Command::Z => {
                let reply = self.input.z(&mut self.view, false, us);
                self.reply(reply, us);
            }
            Command::Resize => {
                let _ = d.window.request_inner_size(LogicalSize::new(601., 331.));
                self.request();
            }
            Command::Capture(file) => {
                let canvas = d.canvas.as_ref().ok_or("Missing surface")?;
                fs::File::create_new(probe.0.join(file))
                    .and_then(|mut f| f.write_all(canvas.pixels()))
                    .map_err(|e| e.to_string())?;
                self.report("capture", us);
            }
            Command::Status => self.report("status", us),
            Command::Quit => unreachable!(),
        }
        Ok(())
    }
}
