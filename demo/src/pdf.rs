//! A headless, single-sheet PDF destination with vector outlines.
//! The document stream uses PDF's native graphics-state stack and clip.
use crate::{fonts::Outlines, ChartView};
use pdf_writer::{Content, Finish, Name, Pdf, Ref};
use revive_graphics::{Color, FontId, Glyph, Painter, Point, Rect};
use std::{collections::BTreeSet, fs::File, io::Write, path::Path};
use tiny_skia::{PathSegment, Point as Vector};

pub fn export(view: &ChartView, path: &Path) -> Result<(), String> {
    let mut surface = Surface::new()?;
    {
        let mut painter = surface.painter();
        view.render_print_sheet(&mut painter);
    }
    let bytes = surface.finish();
    let save = || -> std::io::Result<()> {
        let mut file = File::create(path)?;
        file.write_all(&bytes)?;
        file.flush()?;
        file.sync_all()
    };
    save().map_err(|error| format!("cannot export {}: {error}", path.display()))
}

struct Surface {
    stream: Content,
    fonts: Outlines,
    alphas: BTreeSet<u8>,
}

fn state(alpha: u8) -> Ref {
    Ref::new(5 + i32::from(alpha))
}
fn channel(c: u8) -> f32 {
    f32::from(c) / 255.
}

impl Surface {
    fn new() -> Result<Self, String> {
        let mut stream = Content::new();
        stream.transform([1., 0., 0., -1., 0., 792.]);
        Ok(Self {
            stream,
            fonts: Outlines::new()?,
            alphas: BTreeSet::new(),
        })
    }
    fn painter(&mut self) -> Pass<'_> {
        Pass(self)
    }

    fn finish(self) -> Vec<u8> {
        let mut pdf = Pdf::new();
        let (root, pages, id, contents) = (Ref::new(1), Ref::new(2), Ref::new(3), Ref::new(4));
        pdf.catalog(root).pages(pages);
        pdf.pages(pages).kids([id]).count(1);
        let mut page = pdf.page(id);
        page.parent(pages)
            .media_box(pdf_writer::Rect::new(0., 0., 612., 792.))
            .contents(contents);
        {
            let mut resources = page.resources();
            let mut states = resources.ext_g_states();
            for &a in &self.alphas {
                states.pair(Name(format!("A{a}").as_bytes()), state(a));
            }
        }
        page.finish();
        for a in self.alphas {
            pdf.ext_graphics(state(a))
                .stroking_alpha(channel(a))
                .non_stroking_alpha(channel(a));
        }
        pdf.stream(contents, &self.stream.finish());
        pdf.finish()
    }
}

struct Pass<'a>(&'a mut Surface);

impl Pass<'_> {
    fn color(&mut self, Color(r, g, b, a): Color) {
        self.0.alphas.insert(a);
        self.0
            .stream
            .set_parameters(Name(format!("A{a}").as_bytes()))
            .set_fill_rgb(channel(r), channel(g), channel(b))
            .set_stroke_rgb(channel(r), channel(g), channel(b));
    }
    fn rect(&mut self, r: Rect) -> &mut Content {
        self.0.stream.rect(
            r.left as f32,
            r.top as f32,
            (r.right - r.left).max(0.) as f32,
            (r.bottom - r.top).max(0.) as f32,
        )
    }
}

impl Painter for Pass<'_> {
    fn save(&mut self) {
        self.0.stream.save_state();
    }
    fn restore(&mut self) {
        self.0.stream.restore_state();
    }
    fn translate(&mut self, p: Point) {
        self.0
            .stream
            .transform([1., 0., 0., 1., p.x as f32, p.y as f32]);
    }
    fn scale(&mut self, s: f64) {
        self.0
            .stream
            .transform([s as f32, 0., 0., s as f32, 0., 0.]);
    }
    fn clip(&mut self, r: Rect) {
        self.rect(r).clip_nonzero().end_path();
    }
    fn fill_rect(&mut self, r: Rect, c: Color) {
        self.color(c);
        self.rect(r).fill_nonzero();
    }
    fn line(&mut self, a: Point, b: Point, w: f64, c: Color) {
        self.color(c);
        self.0
            .stream
            .set_line_width(w as f32)
            .move_to(a.x as f32, a.y as f32)
            .line_to(b.x as f32, b.y as f32)
            .stroke();
    }
    fn glyphs(&mut self, font: FontId, size: f64, glyphs: &[Glyph], c: Color) {
        self.color(c);
        for glyph in glyphs {
            let Some(path) = self.0.fonts.path(font, glyph.id) else {
                continue;
            };
            let at = |p: Vector| {
                Vector::from_xy(
                    glyph.origin.x as f32 + p.x * size as f32,
                    glyph.origin.y as f32 + p.y * size as f32,
                )
            };
            let stream = &mut self.0.stream;
            let mut last = Vector::from_xy(0., 0.);
            for segment in path.segments() {
                match segment {
                    PathSegment::MoveTo(p) => {
                        last = at(p);
                        stream.move_to(last.x, last.y);
                    }
                    PathSegment::LineTo(p) => {
                        last = at(p);
                        stream.line_to(last.x, last.y);
                    }
                    PathSegment::QuadTo(control, p) => {
                        // PDF has cubic curves. Degree elevation preserves the exact quadratic.
                        let c = at(control);
                        let lift = |v: Vector| {
                            Vector::from_xy((v.x + 2. * c.x) / 3., (v.y + 2. * c.y) / 3.)
                        };
                        let a = lift(last);
                        last = at(p);
                        let b = lift(last);
                        stream.cubic_to(a.x, a.y, b.x, b.y, last.x, last.y);
                    }
                    PathSegment::CubicTo(a, b, p) => {
                        let (a, b) = (at(a), at(b));
                        last = at(p);
                        stream.cubic_to(a.x, a.y, b.x, b.y, last.x, last.y);
                    }
                    PathSegment::Close => {
                        stream.close_path();
                    }
                }
            }
        }
        self.0.stream.fill_nonzero();
    }
}
