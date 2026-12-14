//! A CPU drawing surface shared by native windows, Wasm and pixel tests.
//! Every pass starts fresh. Outlines and the framebuffer survive between passes.
use crate::fonts::Outlines;
use revive_graphics::{Color, FontId, Glyph, Painter, Point, Rect, Transform, View};
use std::rc::Rc;
use tiny_skia::{FillRule, Mask, Paint, PathBuilder, Pixmap, Stroke, Transform as Matrix};

pub struct Surface {
    image: Pixmap,
    scale: f64,
    fonts: Outlines,
}

impl Surface {
    pub fn new(w: u32, h: u32, device_scale: f64) -> Result<Self, String> {
        if !device_scale.is_finite() || device_scale <= 0. {
            return Err("invalid device scale".into());
        }
        Ok(Self {
            image: Pixmap::new(w, h).ok_or_else(|| format!("invalid target: {w} x {h}"))?,
            scale: device_scale,
            fonts: Outlines::new()?,
        })
    }

    pub fn painter(&mut self) -> impl Painter + '_ {
        let transform = Transform {
            offset: Point::default(),
            scale: self.scale,
        };
        Pass {
            surface: self,
            state: State {
                transform,
                clip: None,
            },
            stack: vec![],
        }
    }

    pub fn draw(&mut self, view: &dyn View) {
        self.image
            .fill(tiny_skia::Color::from_rgba8(229, 231, 235, 255));
        let mut painter = self.painter();
        view.render(&mut painter);
    }

    pub fn pixels(&self) -> &[u8] {
        self.image.data()
    }
}

#[derive(Clone)]
struct State {
    transform: Transform,
    clip: Option<Rc<Clip>>,
}

struct Clip {
    rect: Rect,
    mask: Mask,
}

impl State {
    fn mask(&self) -> Option<&Mask> {
        self.clip.as_ref().map(|clip| &clip.mask)
    }
}

struct Pass<'a> {
    surface: &'a mut Surface,
    state: State,
    stack: Vec<State>,
}

fn paint(Color(r, g, b, a): Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(r, g, b, a);
    p
}

fn bounds(r: Rect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_ltrb(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32)
}

impl Painter for Pass<'_> {
    fn save(&mut self) {
        self.stack.push(self.state.clone());
    }
    fn restore(&mut self) {
        self.state = self.stack.pop().expect("unbalanced restore");
    }
    fn translate(&mut self, offset: Point) {
        self.state.transform.offset = self.state.transform.map(offset);
    }
    fn scale(&mut self, factor: f64) {
        self.state.transform.scale *= factor;
    }

    fn clip(&mut self, rect: Rect) {
        // Intersect in target space *before* rasterization. Disjoint clips
        // can touch the same pixel without sharing any area.
        let mut rect = self.state.transform.map_rect(rect);
        if let Some(parent) = &self.state.clip {
            rect = rect.intersect(parent.rect);
        }
        let image = &self.surface.image;
        let mut mask = Mask::new(image.width(), image.height()).expect("matching mask dimensions");
        if let Some(area) = bounds(rect) {
            mask.fill_path(
                &PathBuilder::from_rect(area),
                FillRule::Winding,
                true,
                Matrix::identity(),
            );
        }
        self.state.clip = Some(Rc::new(Clip { rect, mask }));
    }

    fn fill_rect(&mut self, rect: Rect, color: Color) {
        if let Some(area) = bounds(self.state.transform.map_rect(rect)) {
            // Use the general path rasterizer. tiny-skia 0.11's rectangle fast
            // path asserts for narrow subpixel fills straddling two columns.
            self.surface.image.fill_path(
                &PathBuilder::from_rect(area),
                &paint(color),
                FillRule::Winding,
                Matrix::identity(),
                self.state.mask(),
            );
        }
    }

    fn line(&mut self, from: Point, to: Point, width: f64, color: Color) {
        let transform = self.state.transform;
        let a = transform.map(from);
        let b = transform.map(to);
        let mut path = PathBuilder::new();
        path.move_to(a.x as f32, a.y as f32);
        path.line_to(b.x as f32, b.y as f32);
        if let Some(path) = path.finish() {
            let stroke = Stroke {
                width: (width * transform.scale) as f32,
                ..Stroke::default()
            };
            self.surface.image.stroke_path(
                &path,
                &paint(color),
                &stroke,
                Matrix::identity(),
                self.state.mask(),
            );
        }
    }

    fn glyphs(&mut self, font: FontId, size: f64, glyphs: &[Glyph], color: Color) {
        let mut run = PathBuilder::new();
        let scale = (size * self.state.transform.scale) as f32;
        for glyph in glyphs {
            let Some(path) = self.surface.fonts.path(font, glyph.id) else {
                continue;
            };
            let p = self.state.transform.map(glyph.origin);
            let matrix = Matrix::from_row(scale, 0., 0., scale, p.x as f32, p.y as f32);
            if let Some(placed) = path.clone().transform(matrix) {
                run.push_path(&placed);
            }
        }
        if let Some(path) = run.finish() {
            self.surface.image.fill_path(
                &path,
                &paint(color),
                FillRule::Winding,
                Matrix::identity(),
                self.state.mask(),
            );
        }
    }
}
