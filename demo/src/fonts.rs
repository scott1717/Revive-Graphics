//! No system lookup. Raster and PDF consume the very same paths in em units.
use revive_graphics::FontId;
use std::collections::BTreeMap;
use tiny_skia::{Path, PathBuilder};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

pub(crate) const MONO: FontId = FontId(0);
pub(crate) const MUSIC: FontId = FontId(1);

pub(crate) struct Faces([Face<'static>; 2]);

impl Faces {
    pub fn load() -> Result<Self, String> {
        let parse = |data, name| {
            Face::parse(data, 0).map_err(|error| format!("invalid embedded {name}: {error}"))
        };
        Ok(Self([
            parse(
                include_bytes!("../../fonts/DejaVuSansMono.ttf"),
                "DejaVu Sans Mono",
            )?,
            parse(include_bytes!("../../fonts/Bravura.otf"), "Bravura")?,
        ]))
    }

    pub fn resolve(&self, font: FontId, ch: char) -> Result<u16, String> {
        let face = &self.0[font.0 as usize];
        let id = face
            .glyph_index(ch)
            .filter(|id| id.0 != 0)
            .ok_or_else(|| format!("missing U+{:04X} in {font:?}", ch as u32))?;
        if ch != ' ' && face.glyph_bounding_box(id).is_none() {
            return Err(format!(
                "missing outline for U+{:04X} in {font:?}",
                ch as u32
            ));
        }
        Ok(id.0)
    }
}

pub(crate) struct Outlines {
    faces: Faces,
    cache: BTreeMap<(FontId, u16), Option<Path>>,
}

impl Outlines {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            faces: Faces::load()?,
            cache: BTreeMap::new(),
        })
    }

    pub fn path(&mut self, font: FontId, id: u16) -> Option<&Path> {
        self.cache
            .entry((font, id))
            .or_insert_with(|| {
                let face = self.faces.0.get(font.0 as usize).expect("unknown font");
                let mut outline = Outline {
                    path: PathBuilder::new(),
                    em: f32::from(face.units_per_em()),
                };
                if face.outline_glyph(GlyphId(id), &mut outline).is_none() {
                    assert_eq!(
                        face.glyph_index(' '),
                        Some(GlyphId(id)),
                        "missing outline: {font:?}/{id}"
                    );
                    return None;
                }
                Some(outline.path.finish().expect("empty glyph"))
            })
            .as_ref()
    }
}

struct Outline {
    path: PathBuilder,
    em: f32,
}

// Font coordinates are Cartesian. Convert once, keeping the origin on the baseline.
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(x / self.em, -y / self.em);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(x / self.em, -y / self.em);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path
            .quad_to(x1 / self.em, -y1 / self.em, x / self.em, -y / self.em);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path.cubic_to(
            x1 / self.em,
            -y1 / self.em,
            x2 / self.em,
            -y2 / self.em,
            x / self.em,
            -y / self.em,
        );
    }
    fn close(&mut self) {
        self.path.close();
    }
}
