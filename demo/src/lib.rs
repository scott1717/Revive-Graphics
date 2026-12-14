#![forbid(unsafe_code)]
//! M0 chart. Only this crate knows the lyric, notation and interaction policy.
mod adapter;
mod fonts;
pub mod raster;

#[cfg(not(target_arch = "wasm32"))]
pub mod pdf;
#[cfg(target_arch = "wasm32")]
mod web;

pub use adapter::Adapter;
use fonts::{Faces, MONO, MUSIC};
pub use revive_graphics::Reply;
use revive_graphics::{Color, Event, FontId, Glyph, Painter, Point, Rect, Transform, View};
use std::{collections::BTreeMap, rc::Rc};

const INK: Color = Color(23, 36, 56, 255);
const WHITE: Color = Color(255, 255, 255, 255);
const CHORD: Color = Color(0, 100, 95, 255);
const WORD: Rect = Rect::new(192., 108., 264., 140.);
const FADE_US: f64 = 200_000.;

/// Static runs are built together once, before the first draw.
struct Layout {
    chords: Vec<Glyph>,
    lyric: Vec<Glyph>,
    heads: Vec<Glyph>,
}

impl Layout {
    fn build(builds: &mut u32) -> Result<Self, String> {
        let faces = Faces::load()?;
        let mut ids = BTreeMap::new();
        let mut run = |font: FontId,
                       text: &str,
                       x: f64,
                       y: f64,
                       advance: f64,
                       dy: f64|
         -> Result<Vec<Glyph>, String> {
            text.chars()
                .enumerate()
                .map(|(i, ch)| {
                    let id = ids
                        .entry((font, ch))
                        .or_insert_with(|| faces.resolve(font, ch))
                        .clone()?;
                    let origin = Point::new(x + i as f64 * advance, y + i as f64 * dy);
                    Ok(Glyph { id, origin })
                })
                .collect()
        };
        *builds += 1;
        Ok(Self {
            chords: run(MONO, "GC", 48., 88., 144., 0.)?,
            lyric: run(MONO, "We lift our voices together", 48., 128., 12., 0.)?,
            heads: run(MUSIC, "\u{E0A4}\u{E0A3}", 144., 180., 120., -24.)?,
        })
    }

    fn music(&self, painter: &mut dyn Painter) {
        const SPACE: f64 = 8.;
        for i in 0..5 {
            let y = 152. + f64::from(i) * SPACE;
            painter.line(Point::new(48., y), Point::new(372., y), 1., INK);
        }
        painter.glyphs(MUSIC, 4. * SPACE, &self.heads, INK);
        // Bravura glyphsWithAnchors uses staff spaces, with y pointing up.
        // stemUpSE = (1.18, .168), stemDownNW = (0, -.168).
        let up = self.heads[0].origin;
        let down = self.heads[1].origin;
        let right = up.x + 1.18 * SPACE;
        let inset = 0.168 * SPACE;
        let width = 0.14 * SPACE;
        painter.fill_rect(
            Rect::new(right - width, up.y - 3.5 * SPACE, right, up.y - inset),
            INK,
        );
        painter.fill_rect(
            Rect::new(down.x, down.y + inset, down.x + width, down.y + 3.5 * SPACE),
            INK,
        );
    }
}

#[derive(Clone, Copy)]
struct Fade {
    start: u64,
    from: f64,
    selected: bool,
}

impl Fade {
    fn value(self, now: u64) -> f64 {
        let delta = now.saturating_sub(self.start) as f64 / FADE_US;
        if self.selected {
            (self.from + delta).min(1.)
        } else {
            (self.from - delta).max(0.)
        }
    }
}

#[derive(Clone)]
pub struct ChartView {
    layout: Rc<Layout>,
    builds: u32,
    placement: Transform,
    fade: Fade,
    opacity: f64,
}

impl ChartView {
    pub fn new() -> Result<Self, String> {
        let mut builds = 0;
        let layout = Rc::new(Layout::build(&mut builds)?);
        Ok(Self {
            layout,
            builds,
            placement: Transform {
                offset: Point::new(24., 24.),
                scale: 1.,
            },
            fade: Fade {
                start: 0,
                from: 0.,
                selected: false,
            },
            opacity: 0.,
        })
    }
    pub fn builds(&self) -> u32 {
        self.builds
    }
    pub fn zoom(&self) -> f64 {
        self.placement.scale
    }
    pub fn selected(&self) -> bool {
        self.fade.selected
    }
    pub fn opacity(&self) -> f64 {
        self.opacity
    }
    pub fn page_point(&self, x: f64, y: f64) -> Point {
        self.placement.inverse(Point::new(x, y))
    }

    /// Place two independent snapshots of the same layout. Ignore screen state.
    pub fn render_print_sheet(&self, painter: &mut dyn Painter) {
        let mut sample = self.clone();
        for (x, y, scale, selected) in [(96., 114., 1., false), (43.5, 428., 1.25, true)] {
            sample.placement = Transform {
                offset: Point::new(x, y),
                scale,
            };
            sample.fade = Fade {
                start: 0,
                from: 0.,
                selected,
            };
            sample.opacity = sample.fade.value(200_000);
            sample.render(painter);
        }
    }

    fn zoom_at(&mut self, factor: f64, anchor: Point) -> bool {
        let scale = self.zoom() * factor;
        let page = self.placement.inverse(anchor);
        let offset = Point::new(anchor.x - page.x * scale, anchor.y - page.y * scale);
        if !scale.is_finite() || scale <= 0. || !offset.finite() {
            return false;
        }
        self.placement = Transform { offset, scale };
        true
    }
}

impl View for ChartView {
    fn render(&self, p: &mut dyn Painter) {
        p.save();
        p.translate(self.placement.offset);
        p.scale(self.placement.scale);
        p.fill_rect(Rect::new(0., 0., 420., 200.), WHITE);
        p.save();
        p.clip(Rect::new(48., 44., 372., 52.));
        p.line(Point::new(24., 48.), Point::new(396., 48.), 1.5, INK);
        p.restore();
        p.glyphs(MONO, 22., &self.layout.chords, CHORD);
        if self.opacity > 0. {
            p.fill_rect(
                WORD,
                Color(255, 184, 32, (130. * self.opacity).round() as u8),
            );
        }
        p.glyphs(MONO, 19., &self.layout.lyric, INK);
        self.layout.music(p);
        p.restore();
    }

    fn input(&mut self, event: Event, now: u64) -> Reply {
        let last = self.opacity;
        match event {
            Event::Click(point) if WORD.contains(self.placement.inverse(point)) => {
                self.fade = Fade {
                    start: now,
                    from: self.fade.value(now),
                    selected: !self.selected(),
                };
            }
            Event::Key {
                key: 'z' | 'Z',
                modified: false,
                repeat: false,
            } => {
                self.placement.scale = if self.zoom() == 1. { 1.25 } else { 1. };
            }
            Event::Zoom { factor, anchor } => {
                if !self.zoom_at(factor, anchor) {
                    return Reply::default();
                }
            }
            Event::Frame => {}
            _ => return Reply::default(),
        }
        self.opacity = self.fade.value(now);
        let next_frame = self.opacity != if self.selected() { 1. } else { 0. };
        Reply {
            handled: true,
            repaint: event != Event::Frame || self.opacity != last,
            next_frame,
        }
    }
}
