//! Coloured flood-fill light over the visible tiles.
use super::renderer::LightMap;
use crate::sim::db::{tile, tile_def};
use crate::sim::world::World;

/// Extra tiles around the view so off-screen lamps still reach in.
pub const MARGIN: i32 = 20;

#[derive(Default)]
pub struct Light {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    cells: Vec<[f32; 3]>,
    /// Transmission per tile for straight and diagonal steps.
    pass: Vec<[f32; 2]>,
}

pub struct Lamp {
    pub x: f32,
    pub y: f32,
    pub color: [f32; 3],
}

/// f32 to IEEE half, enough for finite positive values.
fn half(v: f32) -> u16 {
    let b = v.clamp(0.0, 60000.0).to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { 0 } else { ((e as u32) << 10 | (b >> 13) & 0x3ff) as u16 }
}

impl Light {
    /// `sky` is the colour of open daylight. `t` animates flames.
    pub fn compute(
        &mut self,
        w: &World,
        view: (i32, i32, i32, i32),
        sky: [f32; 3],
        lamps: &[Lamp],
        t: f32,
    ) -> LightMap {
        (self.x, self.y) = (view.0 - MARGIN, view.1 - MARGIN);
        (self.w, self.h) = (view.2 + MARGIN * 2, view.3 + MARGIN * 2);
        let n = (self.w * self.h) as usize;
        self.cells.clear();
        self.cells.resize(n, [0.0; 3]);
        self.pass.clear();
        self.pass.resize(n, [0.0; 2]);
        let mut tiles = vec![[0u8; 4]; n];
        let mut solid = vec![0.0f32; n];
        for j in 0..self.h {
            for i in 0..self.w {
                let (x, y) = (self.x + i, self.y + j);
                let k = (j * self.w + i) as usize;
                let f = w.get(x, y);
                let d = tile_def(f);
                let (liq, lava) = w.liquid(x, y);
                let p: f32 = if d.opaque {
                    0.60
                } else if liq > 40 {
                    0.83
                } else {
                    0.895
                };
                self.pass[k] = [p, p.powf(1.414)];
                solid[k] = f32::from(u8::from(d.opaque));
                let open = y <= w.surface_at(x) + 3 && w.wall(x, y) == 0;
                tiles[k] = [(f32::from(liq) * 2.55) as u8, u8::from(lava) * 255, u8::from(open) * 255, 0];
                let mut c = [0.0f32; 3];
                if open && !d.opaque && y <= w.surface_at(x) + 1 {
                    c = sky;
                }
                if d.light != [0.0; 3] {
                    let flame = matches!(f, tile::TORCH | tile::HEARTH | tile::FORGE | tile::KITCHEN);
                    let ph = (x * 37 + y * 91) as f32;
                    let m = if flame {
                        1.0 + 0.07 * (t * 9.0 + ph).sin() + 0.05 * (t * 23.0 + ph * 1.7).sin()
                    } else {
                        1.0
                    };
                    let spent = f == tile::ECHOSTONE && w.meta(x, y) != 0;
                    let m = if spent { 0.15 } else { m };
                    for q in 0..3 {
                        c[q] = c[q].max(d.light[q] * m);
                    }
                }
                if lava && liq > 10 {
                    let m = 1.0 + 0.1 * (t * 1.3 + x as f32 * 0.4).sin();
                    for (q, v) in [1.15, 0.42, 0.09].into_iter().enumerate() {
                        c[q] = c[q].max(v * m);
                    }
                }
                self.cells[k] = c;
            }
        }
        for l in lamps {
            // Split between the four nearest cells so moving lights glide.
            let (fx, fy) = (l.x - 0.5 - self.x as f32, l.y - 0.5 - self.y as f32);
            let (ix, iy) = (fx.floor(), fy.floor());
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (cx, cy) = (ix as i32 + dx, iy as i32 + dy);
                if cx < 0 || cy < 0 || cx >= self.w || cy >= self.h {
                    continue;
                }
                let d = (fx - cx as f32).hypot(fy - cy as f32);
                let m = 0.895f32.powf(d);
                let c = &mut self.cells[(cy * self.w + cx) as usize];
                for q in 0..3 {
                    c[q] = c[q].max(l.color[q] * m);
                }
            }
        }
        self.spread();
        let light = self
            .cells
            .iter()
            .zip(&solid)
            .map(|(c, s)| {
                // Squaring gives a natural falloff from the exponential flood.
                let f = |v: f32| half(v * v.min(1.0) * 1.15);
                [f(c[0]), f(c[1]), f(c[2]), half(*s)]
            })
            .collect();
        LightMap { w: self.w as u32, h: self.h as u32, light, tiles }
    }

    /// Four alternating sweeps carry light around corners.
    fn spread(&mut self) {
        let (w, h) = (self.w as isize, self.h as isize);
        let fwd = [(-1isize, 0usize), (-w, 0), (-w - 1, 1), (-w + 1, 1)];
        for _ in 0..3 {
            for rev in [false, true] {
                for j in 1..h - 1 {
                    let j = if rev { h - 1 - j } else { j };
                    for i in 1..w - 1 {
                        let i = if rev { w - 1 - i } else { i };
                        let k = j * w + i;
                        let mut c = self.cells[k as usize];
                        for (o, diag) in fwd {
                            let n = (if rev { k - o } else { k + o }) as usize;
                            let p = self.pass[n][diag];
                            let v = self.cells[n];
                            c[0] = c[0].max(v[0] * p);
                            c[1] = c[1].max(v[1] * p);
                            c[2] = c[2].max(v[2] * p);
                        }
                        self.cells[k as usize] = c;
                    }
                }
            }
        }
    }

    /// Brightness of a tile after the last compute, used to mark the map as seen.
    pub fn seen(&self, x: i32, y: i32) -> f32 {
        let (i, j) = (x - self.x, y - self.y);
        if i < 0 || j < 0 || i >= self.w || j >= self.h {
            return 0.0;
        }
        let c = self.cells[(j * self.w + i) as usize];
        c[0].max(c[1]).max(c[2])
    }
}
