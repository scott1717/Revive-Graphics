//! Wasm boundary. DOM input is in logical CSS units even on Retina displays.
use crate::{raster, Adapter, ChartView, Reply};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct CanvasDemo {
    view: ChartView,
    input: Adapter,
    surface: raster::Surface,
    pending: bool,
}

impl CanvasDemo {
    fn accept(&mut self, reply: Reply) -> bool {
        self.pending |= reply.repaint || reply.next_frame;
        reply.handled
    }
}

#[wasm_bindgen]
impl CanvasDemo {
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32, dpr: f64) -> Result<CanvasDemo, JsError> {
        Ok(Self {
            view: ChartView::new().map_err(|e| JsError::new(&e))?,
            input: Adapter::default(),
            surface: raster::Surface::new(width, height, dpr).map_err(|e| JsError::new(&e))?,
            pending: true,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32, dpr: f64) -> Result<(), JsError> {
        self.surface = raster::Surface::new(width, height, dpr).map_err(|e| JsError::new(&e))?;
        self.pending = true;
        Ok(())
    }

    pub fn press(&mut self, x: f64, y: f64) {
        self.input.press(x, y, 1.0);
    }

    pub fn cancel(&mut self) {
        self.input.cancel();
    }

    pub fn release(&mut self, x: f64, y: f64, us: f64) -> bool {
        let reply = self.input.release(&mut self.view, x, y, 1.0, us as u64);
        self.accept(reply)
    }

    pub fn key_z(&mut self, modified: bool, repeat: bool, us: f64) -> bool {
        let reply = self
            .input
            .key_z(&mut self.view, modified, repeat, us as u64);
        self.accept(reply)
    }

    pub fn wheel(&mut self, steps: f64, x: f64, y: f64, us: f64) -> bool {
        let factor = 1.1_f64.powf(steps);
        let reply = self
            .input
            .zoom(&mut self.view, factor, x, y, 1.0, us as u64);
        self.accept(reply)
    }

    pub fn requested(&self) -> bool {
        self.pending
    }

    // Return a byte offset in Wasm linear memory. JS presents these bytes
    // synchronously, before any call that might resize memory or the Surface.
    pub fn render(&mut self, us: f64) -> usize {
        self.pending = self.input.frame(&mut self.view, us as u64).next_frame;
        self.surface.draw(&self.view);
        self.surface.pixels().as_ptr() as usize
    }

    pub fn zoom(&self) -> f64 {
        self.view.zoom()
    }

    pub fn selected(&self) -> bool {
        self.view.selected()
    }

    pub fn opacity(&self) -> f64 {
        self.view.opacity()
    }

    pub fn builds(&self) -> u32 {
        self.view.builds()
    }
}
