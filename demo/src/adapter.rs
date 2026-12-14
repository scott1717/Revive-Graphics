//! Desktop passes physical pixels with the current window scale. Browser passes
//! CSS coordinates at scale 1. Neither path rounds or queues pointer samples.
use revive_graphics::{Event, Point, Reply, View};

#[derive(Default)]
pub struct Adapter {
    pressed: bool,
}

fn logical(x: f64, y: f64, scale: f64) -> Option<Point> {
    let p = Point::new(x / scale, y / scale);
    (scale > 0. && scale.is_finite() && p.finite()).then_some(p)
}

impl Adapter {
    pub fn press(&mut self, x: f64, y: f64, device_scale: f64) {
        self.pressed = logical(x, y, device_scale).is_some();
    }
    pub fn cancel(&mut self) {
        self.pressed = false;
    }
    pub fn release(
        &mut self,
        view: &mut dyn View,
        x: f64,
        y: f64,
        device_scale: f64,
        us: u64,
    ) -> Reply {
        if !std::mem::take(&mut self.pressed) {
            return Reply::default();
        }
        logical(x, y, device_scale).map_or_else(Reply::default, |p| view.input(Event::Click(p), us))
    }
    pub fn key_z(&mut self, view: &mut dyn View, modified: bool, repeat: bool, us: u64) -> Reply {
        view.input(
            Event::Key {
                key: 'z',
                modified,
                repeat,
            },
            us,
        )
    }
    pub fn zoom(
        &mut self,
        view: &mut dyn View,
        factor: f64,
        x: f64,
        y: f64,
        device_scale: f64,
        us: u64,
    ) -> Reply {
        logical(x, y, device_scale).map_or_else(Reply::default, |anchor| {
            view.input(Event::Zoom { factor, anchor }, us)
        })
    }
    pub fn frame(&mut self, view: &mut dyn View, us: u64) -> Reply {
        view.input(Event::Frame, us)
    }
}
