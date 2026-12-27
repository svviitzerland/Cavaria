//! Packs every generated sprite and glyph into one texture pair.
use super::canvas::Canvas;
use super::{art, terrain};
use crate::sim::db::{ItemId, TileId, db, tile};
use std::collections::HashMap;

pub const SIZE: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spr {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}
impl Spr {
    pub fn sub(self, x: u16, y: u16, w: u16, h: u16) -> Spr {
        Spr { x: self.x + x, y: self.y + y, w, h }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub spr: Spr,
    pub ox: f32,
    pub oy: f32,
    pub adv: f32,
}
pub struct Font {
    pub size: f32,
    pub glyphs: HashMap<char, Glyph>,
    pub ascent: f32,
}

pub struct Atlas {
    pub color: Vec<u8>,
    /// rg: normal, b: echo mask, a: glow.
    pub normal: Vec<u8>,
    shelf: (usize, usize, usize),
    pub white: Spr,
    pub soft: Spr,
    /// The picture of each ground tile, and its mean colour for the walls behind.
    pub sheets: Vec<Spr>,
    pub means: Vec<[u8; 4]>,
    pub ores: Vec<[Spr; 4]>,
    pub objects: Vec<Vec<Spr>>,
    pub leaves: [[Spr; 4]; 3],
    pub saplings: [super::saplings::Steps; super::saplings::LANDS],
    pub cracks: [Spr; 4],
    pub items: Vec<Spr>,
    pub mobs: Vec<[Spr; 4]>,
    /// The same creatures shut, asleep or in disguise, for those that do that.
    pub rests: Vec<Vec<Spr>>,
    /// Some change their coat for the winter: halfway through, and all of it.
    pub coats: Vec<Option<[[Spr; 4]; 2]>>,
    pub parts: HashMap<&'static str, Spr>,
    /// Tools and weapons as held in hand, by item; empty where the icon is used instead.
    pub held: Vec<Option<Spr>>,
    /// Soft cone of headlamp light, apex at the left middle.
    pub beam: Spr,
    /// The Cavaria wordmark, for the title screen.
    pub logo: Spr,
    pub fonts: Vec<Font>,
}

pub const FONT_SIZES: [f32; 4] = [20.0, 30.0, 40.0, 70.0];

/// Covers that mark what lives and turns with the year: what is green, and petals. The sprite shader knows them.
const GREEN: u8 = 230;
const PETAL: u8 = 204;
/// Marks the green of herbs and bushes, and the petals of flowers.
pub(super) fn living(t: TileId, mut c: Canvas) -> Canvas {
    if matches!(t, tile::TALLGRASS | tile::FLOWER | tile::BERRYBUSH | tile::SAPLING | tile::REED) {
        for p in c.rgba.iter_mut().filter(|p| p[3] == 255) {
            let [r, g, b] = [p[0], p[1], p[2]].map(i32::from);
            if g * 10 > r * 11 && g * 10 > b * 11 {
                p[3] = GREEN;
            } else if t == tile::FLOWER {
                p[3] = PETAL;
            }
        }
    }
    c
}

impl Atlas {
    pub fn build() -> Self {
        let mut a = Atlas {
            color: vec![0; SIZE * SIZE * 4],
            normal: vec![0; SIZE * SIZE * 4],
            shelf: (0, 0, 0),
            white: Spr::default(),
            soft: Spr::default(),
            sheets: vec![],
            means: vec![],
            ores: vec![],
            objects: vec![],
            leaves: Default::default(),
            saplings: Default::default(),
            cracks: Default::default(),
            items: vec![],
            mobs: vec![],
            rests: vec![],
            coats: vec![],
            parts: HashMap::new(),
            held: vec![],
            beam: Spr::default(),
            logo: Spr::default(),
            fonts: vec![],
        };
        // First of all, so that the shader knows where it lies: noise in place of slopes (sprite.wgsl).
        let grain = super::stones::grain();
        let (ox, oy) = a.alloc(256, grain.len() / 256);
        for (y, row) in grain.chunks(256).enumerate() {
            let o = ((oy + y) * SIZE + ox) * 4;
            a.normal[o..o + 1024].copy_from_slice(row.as_flattened());
        }
        let mut w = Canvas::new(4, 4);
        w.rect(0, 0, 4, 4, [255, 255, 255]);
        a.white = a.add(&w).sub(1, 1, 2, 2);
        let mut soft = Canvas::new(32, 32);
        for y in 0..32 {
            for x in 0..32 {
                let d = ((x as f32 - 15.5).hypot(y as f32 - 15.5) / 16.0).min(1.0);
                let v = ((1.0 - d).powi(2) * 255.0) as u8;
                soft.rgba[(y * 32 + x) as usize] = [255, 255, 255, v];
            }
        }
        a.soft = a.add(&soft);
        a.logo = a.add(&super::logo::wordmark());
        let mut stones = super::stones::all();
        for (i, d) in db().tiles.iter().enumerate() {
            let t = i as TileId;
            let terrain = d.solid && !d.ore && t != tile::DOOR;
            let ground = terrain.then(|| stones[i].take().unwrap_or_else(|| terrain::sheet(t)));
            let sheet = ground.as_ref().map_or(Spr::default(), |c| a.add(c));
            a.sheets.push(sheet);
            a.means.push(ground.map_or([0; 4], |c| c.mean()));
            let o = if d.ore {
                std::array::from_fn(|v| a.add(&terrain::ore(t, v as i32)))
            } else {
                Default::default()
            };
            a.ores.push(o);
            let mut v = vec![];
            if !terrain && !d.ore {
                while v.len() < 8
                    && let Some(c) = art::object(t, v.len() as i32)
                {
                    v.push(a.add(&living(t, c)));
                }
            }
            if !terrain && !d.ore && v.is_empty() && i >= tile::NAMES.len() {
                // Something only the server knows.
                v.push(a.add(&art::unknown(d.color)));
            }
            a.objects.push(v);
        }
        a.leaves = std::array::from_fn(|c| std::array::from_fn(|v| a.add(&art::leaves(v as i32, c as u8))));
        a.saplings = super::saplings::build(&mut |c| a.add(c));
        for s in 0..4usize {
            let mut c = Canvas::new(16, 16);
            for k in 0..(s + 1) * 2 {
                let h = crate::sim::rng::hash2(k as i32, 99);
                let ang = k as f32 * 2.1 + (h % 100) as f32 * 0.01;
                let len = 3.5 + s as f32 * 1.4;
                let mid = (8.0 + ang.cos() * len * 0.5 + (h >> 8 & 1) as f32, 8.0 + ang.sin() * len * 0.5);
                c.line((8.0, 8.0), mid, 0.9, [16, 10, 26]);
                c.line(
                    mid,
                    (8.0 + (ang + 0.3).cos() * len, 8.0 + (ang + 0.3).sin() * len),
                    0.9,
                    [16, 10, 26],
                );
            }
            a.cracks[s] = a.add(&c);
        }
        for i in 0..db().items.len() {
            let s = a.add(&art::icon(i as ItemId));
            a.items.push(s);
        }
        for d in &db().creatures {
            let f = std::array::from_fn(|f| a.add(&art::mob(&d.name, f as i32)));
            a.mobs.push(f);
            let r = (0..super::far_art::rests(&d.name)).map(|f| a.add(&art::mob(&d.name, f + 4)));
            let r = r.collect();
            a.rests.push(r);
            let coat = d.coat.map(|coat| {
                [0.5, 1.0].map(|k| {
                    std::array::from_fn(|f| a.add(&super::season::coat(art::mob(&d.name, f as i32), coat, k)))
                })
            });
            a.coats.push(coat);
        }
        for p in art::PARTS {
            let s = a.add(&art::part(p));
            a.parts.insert(p, s);
        }
        for p in super::cover::ICICLES {
            let s = super::cover::icicles(p).map(|c| a.add(&c)).unwrap_or_default();
            a.parts.insert(p, s);
        }
        for p in super::clothes::PARTS {
            let s = super::clothes::part(p).map(|c| a.add(&c)).unwrap_or_default();
            a.parts.insert(p, s);
        }
        for p in super::season::PARTS {
            let s = super::season::part(p).map(|c| a.add(&c)).unwrap_or_default();
            a.parts.insert(p, s);
        }
        for i in 0..db().items.len() {
            let s = art::held(i as ItemId).map(|c| a.add(&c));
            a.held.push(s);
        }
        a.beam = a.add(&art::beam());
        a.load_fonts();
        // Keep only the rows in use: about half the sheet, so half the memory here and on the GPU.
        let n = a.rows() * SIZE * 4;
        for v in [&mut a.color, &mut a.normal] {
            v.truncate(n);
            v.shrink_to_fit();
        }
        a
    }
    /// Rows of the sheet holding sprites, rounded up a little. Always `SIZE` wide.
    pub fn rows(&self) -> usize {
        (self.shelf.1 + self.shelf.2 + 2).next_multiple_of(64).min(SIZE)
    }

    fn alloc(&mut self, w: usize, h: usize) -> (usize, usize) {
        let (mut x, mut y, mut row) = self.shelf;
        if x + w + 2 > SIZE {
            x = 0;
            y += row + 2;
            row = 0;
        }
        assert!(y + h + 2 <= SIZE, "atlas is full");
        self.shelf = (x + w + 2, y, row.max(h));
        (x + 1, y + 1)
    }

    pub fn add(&mut self, c: &Canvas) -> Spr {
        let (ox, oy) = self.alloc(c.w as usize, c.h as usize);
        for y in 0..c.h {
            for x in 0..c.w {
                let i = (y * c.w + x) as usize;
                let o = ((oy + y as usize) * SIZE + ox + x as usize) * 4;
                self.color[o..o + 4].copy_from_slice(&c.rgba[i]);
                let (nx, ny) = c.slope(x, y);
                let enc = |v: f32| (v * 127.0 + 128.0) as u8;
                self.normal[o..o + 4].copy_from_slice(&[enc(nx), enc(ny), c.echo[i], c.glow[i]]);
            }
        }
        Spr { x: ox as u16, y: oy as u16, w: c.w as u16, h: c.h as u16 }
    }

    fn load_fonts(&mut self) {
        let faces = faces();
        let more = crate::sim::talk::MORE_LETTERS.chars();
        let more = more.chain(crate::ui::lang::letters());
        let chars: std::collections::BTreeSet<char> = (32u8..127).map(|c| c as char).chain(more).collect();
        for size in FONT_SIZES {
            let mut glyphs = HashMap::new();
            for &ch in &chars {
                let has = |f: &&fontdue::Font| f.lookup_glyph_index(ch) != 0;
                let face = if ch == ' ' { faces.first() } else { faces.iter().find(has) };
                let Some(font) = face else { continue };
                let (m, bits) = font.rasterize(ch, size);
                let mut c = Canvas::new(m.width.max(1) as i32, m.height.max(1) as i32);
                for (i, b) in bits.iter().enumerate() {
                    // The face is a pixel font: snap coverage so it stays crisp.
                    c.rgba[i] = [255, 255, 255, if *b > 110 { 255 } else { 0 }];
                }
                let spr = self.add(&c);
                let oy = -(m.height as f32 + m.ymin as f32);
                glyphs.insert(ch, Glyph { spr, ox: m.xmin as f32, oy, adv: m.advance_width.round() });
            }
            let ascent = faces[0].horizontal_line_metrics(size).map_or(size * 0.8, |l| l.ascent);
            self.fonts.push(Font { size, glyphs, ascent });
        }
    }
    pub fn fill(&self) -> f32 {
        self.shelf.1 as f32 / SIZE as f32
    }
    /// Frees the pixels once the GPU holds its own copy. Where each sprite sits is kept,
    /// which is all drawing needs.
    pub fn release_pixels(&mut self) {
        self.color = Vec::new();
        self.normal = Vec::new();
    }
}

/// The game's font, and the one that lends it the Cyrillic letters it lacks.
pub fn faces() -> [fontdue::Font; 2] {
    let read = |b: &[u8]| {
        fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).expect("bundled font is valid")
    };
    [
        read(include_bytes!("../../assets/fonts/Jersey10-Regular.ttf")),
        read(include_bytes!("../../assets/fonts/Handjet-Cyrillic.ttf")),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn atlas_has_room_to_spare() {
        let a = super::Atlas::build();
        assert!(a.fill() < 0.85, "atlas {:.0}% full", a.fill() * 100.0);
        assert!(a.held[crate::sim::db::item::PICK_FLINT as usize].is_some());
    }

    #[test]
    fn every_item_has_a_picture_of_its_own() {
        let mut seen = std::collections::HashMap::new();
        for (i, d) in crate::sim::db::db().items.iter().enumerate() {
            let c = crate::gfx::art::icon(i as crate::sim::db::ItemId);
            if let Some(other) = seen.insert(c.rgba, &d.name) {
                panic!("{} looks like {other}", d.name);
            }
        }
    }
}
