//! Retain geometry and the active target-space clip at each drawing operation.
use revive_graphics::{Color, FontId, Glyph, Painter, Point, Rect, Transform, View};

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start: Point,
    pub end: Point,
    pub width: f64,
    pub clip: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub font: FontId,
    pub size: f64,
    pub glyphs: Vec<Glyph>,
    pub clip: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub bounds: Rect,
    pub color: Color,
    pub clip: Option<Rect>,
}

#[derive(Default, Debug, PartialEq)]
pub struct Surface {
    pub lines: Vec<Line>,
    pub runs: Vec<Run>,
    pub fills: Vec<Fill>,
}

pub struct Pass<'a> {
    out: &'a mut Surface,
    transform: Transform,
    clip: Option<Rect>,
    saved: Vec<(Transform, Option<Rect>)>,
}

impl Surface {
    pub fn painter(&mut self) -> Pass<'_> {
        Pass {
            out: self,
            transform: Transform::IDENTITY,
            clip: None,
            saved: vec![],
        }
    }
    pub fn record(view: &dyn View) -> Self {
        let mut out = Self::default();
        {
            let mut pass = out.painter();
            view.render(&mut pass);
            pass.assert_balanced();
        }
        out
    }
}

impl Pass<'_> {
    pub fn assert_balanced(&self) {
        assert_eq!(self.transform, Transform::IDENTITY);
        assert!(self.saved.is_empty());
        assert!(self.clip.is_none());
    }
}

impl Painter for Pass<'_> {
    fn save(&mut self) {
        self.saved.push((self.transform, self.clip));
    }
    fn restore(&mut self) {
        (self.transform, self.clip) = self.saved.pop().expect("extra restore");
    }
    fn translate(&mut self, p: Point) {
        self.transform = self.transform.compose(Transform {
            offset: p,
            scale: 1.,
        });
    }
    fn scale(&mut self, s: f64) {
        self.transform.scale *= s;
    }
    fn clip(&mut self, r: Rect) {
        let target = self.transform.map_rect(r);
        self.clip = Some(self.clip.map_or(target, |prior| prior.intersect(target)));
    }
    fn fill_rect(&mut self, r: Rect, color: Color) {
        self.out.fills.push(Fill {
            bounds: self.transform.map_rect(r),
            color,
            clip: self.clip,
        });
    }
    fn line(&mut self, a: Point, b: Point, width: f64, _: Color) {
        self.out.lines.push(Line {
            start: self.transform.map(a),
            end: self.transform.map(b),
            width: width * self.transform.scale,
            clip: self.clip,
        });
    }
    fn glyphs(&mut self, font: FontId, size: f64, glyphs: &[Glyph], _: Color) {
        let glyphs = glyphs
            .iter()
            .map(|g| Glyph {
                id: g.id,
                origin: self.transform.map(g.origin),
            })
            .collect();
        self.out.runs.push(Run {
            font,
            size: size * self.transform.scale,
            glyphs,
            clip: self.clip,
        });
    }
}
