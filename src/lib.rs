#![forbid(unsafe_code)]
//! Small, host-independent drawing and interaction contracts.
//!
//! Coordinates increase right and down. Time is monotonic microseconds in the
//! host's clock domain. A host can coalesce repaints, but must deliver inputs
//! immediately or in source order with their original timestamps.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Half-open on the right and bottom. An inverted rectangle is empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub const fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn contains(self, p: Point) -> bool {
        self.left <= p.x && p.x < self.right && self.top <= p.y && p.y < self.bottom
    }

    pub fn intersect(self, r: Rect) -> Self {
        Self::new(
            self.left.max(r.left),
            self.top.max(r.top),
            self.right.min(r.right),
            self.bottom.min(r.bottom),
        )
    }
}

/// Uniform positive scale followed by translation. This is also useful for
/// routing host input through the inverse of the displayed transformation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub offset: Point,
    pub scale: f64,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        offset: Point::new(0., 0.),
        scale: 1.,
    };

    pub fn map(self, p: Point) -> Point {
        Point::new(
            self.offset.x + self.scale * p.x,
            self.offset.y + self.scale * p.y,
        )
    }

    pub fn inverse(self, p: Point) -> Point {
        Point::new(
            (p.x - self.offset.x) / self.scale,
            (p.y - self.offset.y) / self.scale,
        )
    }

    pub fn map_rect(self, r: Rect) -> Rect {
        let a = self.map(Point::new(r.left, r.top));
        let b = self.map(Point::new(r.right, r.bottom));
        Rect::new(a.x, a.y, b.x, b.y)
    }

    pub fn compose(self, child: Self) -> Self {
        Self {
            offset: self.map(child.offset),
            scale: self.scale * child.scale,
        }
    }
}

/// Unpremultiplied sRGB and alpha.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

/// A resource key agreed between application and backend.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FontId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u16,
    pub origin: Point,
}

/// Draw into a borrowed concrete surface. Transform changes act on subsequent
/// geometry in local coordinates, composing as parent(child(point)).
pub trait Painter {
    fn save(&mut self);
    fn restore(&mut self);
    fn translate(&mut self, offset: Point);
    fn scale(&mut self, factor: f64);
    /// Intersect with the current clip in target coordinates. Later changes
    /// to the transform must leave this clip fixed until restored.
    fn clip(&mut self, rect: Rect);
    fn fill_rect(&mut self, rect: Rect, color: Color);
    fn line(&mut self, from: Point, to: Point, width: f64, color: Color);
    fn glyphs(&mut self, font: FontId, size: f64, glyphs: &[Glyph], color: Color);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Click(Point),
    Key {
        key: char,
        modified: bool,
        repeat: bool,
    },
    Zoom {
        factor: f64,
        anchor: Point,
    },
    Frame,
}

impl Event {
    /// Route target-space input through a clipped parent. The clip is already
    /// in target coordinates, like the one retained by the painter.
    pub fn through(self, parent: Transform, clip: Rect) -> Option<Self> {
        let local = |p| clip.contains(p).then(|| parent.inverse(p));
        Some(match self {
            Self::Click(p) => Self::Click(local(p)?),
            Self::Zoom { factor, anchor } => Self::Zoom {
                factor,
                anchor: local(anchor)?,
            },
            other => other,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Reply {
    pub handled: bool,
    pub repaint: bool,
    pub next_frame: bool,
}

pub trait View {
    fn render(&self, painter: &mut dyn Painter);

    fn input(&mut self, _event: Event, _time_us: u64) -> Reply {
        Reply::default()
    }
}
