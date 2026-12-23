//! The camera: where it looks, and how it follows the one you play.
use crate::sim::db::tile_def;
use crate::sim::game::Game;
use crate::sim::world::World;
use glam::{DVec2, Vec2, dvec2};

/// Art pixels in a tile.
pub const PX: f32 = 16.0;

/// A jump is not higher than this, in tiles, not even with the charm for leaping. The picture waits for it to come
/// down again.
const JUMP: f64 = 4.7;
/// So much higher or lower than the picture's level may somebody stand without moving it, in tiles. Uneven ground
/// does not rock the picture then.
const SLACK: [f64; 2] = [2.0, 1.2];
/// How far down the rule looks for the ground under somebody who falls, in tiles.
const DOWN: i32 = 16;

/// What the camera knows about the one it follows. All in tiles.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// The middle of the body.
    pub at: Vec2,
    /// Where the pointer is, seen from the middle of the picture. A jump does not change that.
    pub lean: Vec2,
    /// How fast they go sideways and down, in tiles a second.
    pub run: f32,
    pub fall: f32,
    /// They stand, climb or swim. In the air the picture waits for them.
    pub footing: bool,
    /// How far the ground is below the feet, when it is near.
    pub floor: Option<f32>,
    /// The level of the land around.
    pub ground: f32,
}
impl Seen {
    fn of(g: &Game, at: Vec2, lean: Vec2) -> Self {
        let (p, b, w) = (&g.player, &g.player.body, &g.world);
        let feet = at.y + b.h * 0.5;
        let (x0, x1) = ((at.x - b.w * 0.4).floor() as i32, (at.x + b.w * 0.4).floor() as i32);
        let y0 = feet.floor() as i32;
        // One lands on a platform as well, but passes it from below.
        let stops =
            |x: i32, y: i32| w.solid(x, y) || y as f32 > feet - 0.05 && tile_def(w.get(x, y)).platform;
        let floor =
            (y0..y0 + DOWN).find(|&y| (x0..=x1).any(|x| stops(x, y))).map(|y| (y as f32 - feet).max(0.0));
        Seen {
            at,
            lean,
            run: b.vel.x.abs(),
            fall: b.vel.y,
            footing: b.ground || p.climbing || b.wet,
            floor,
            ground: level(w, f64::from(at.x), 12) as f32,
        }
    }
}

/// The level of the land around `x`, in tiles: a mean over `reach` tiles each way in which near columns count
/// more. It changes evenly with `x`.
pub fn level(w: &World, x: f64, reach: i32) -> f64 {
    let step = (reach / 6).max(1);
    let mid = (x / f64::from(step)).floor() as i32;
    let (mut sum, mut all) = (0.0, 0.0);
    for i in mid - 6..=mid + 7 {
        let at = f64::from(i * step);
        let near = (1.0 - (at - x).abs() / f64::from(step * 7)).max(0.0);
        sum += near * f64::from(w.surface_at(i * step));
        all += near;
    }
    sum / all
}

/// Where the camera is and how it moves.
#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    pos: DVec2,
    vel: DVec2,
    /// How far it leans towards the pointer.
    look: DVec2,
    /// Where they last had footing, or, in a fall, where they are.
    stood: f64,
    /// The level the picture keeps. It gives way when they stand too far above or below it.
    level: f64,
    /// How far ahead of a fall it looks.
    lead: f64,
    /// 1 when the level gives way to a fall at once, 0 when it holds.
    give: f64,
    /// 0 when all is calm, 1 when they go up or down in a hurry: the camera must be quick then.
    haste: f64,
}
impl Glide {
    fn at(pos: DVec2) -> Self {
        Glide { pos, stood: pos.y, level: pos.y, ..Default::default() }
    }
    /// At rest where it belongs for somebody seen like this.
    fn settled(s: &Seen) -> Self {
        let mut c = Glide::at(s.at.as_dvec2());
        c.pos = c.goal(s, 0.0);
        c
    }
    /// Where it wants to be, looking `ahead` of a fall.
    fn goal(&self, s: &Seen, ahead: f64) -> DVec2 {
        // Out in the open the picture shows more sky than ground. Under it, they stand in the middle.
        let lift = 1.8 * smooth(-12.0, -3.0, f64::from(s.ground) - self.level);
        dvec2(f64::from(s.at.x), self.level + ahead - lift) + self.look
    }
}

fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The smaller of two numbers, with the corner rounded off where they come closer than `soft`.
fn least(a: f64, b: f64, soft: f64) -> f64 {
    let t = (0.5 + 0.5 * (b - a) / soft).clamp(0.0, 1.0);
    b + (a - b) * t - soft * t * (1.0 - t)
}

/// One step of the camera's rule. It keeps still while somebody jumps on the spot or walks over uneven ground, takes
/// stairs, ladders and ledges softly, and in a fall runs ahead to the place where it will end, so that it never has to
/// turn back.
fn glide(mut c: Glide, s: &Seen, dt: f64) -> Glide {
    let ease = |v: &mut f64, to: f64, rate: f64| *v += (to - *v) * (1.0 - (-dt * rate).exp());
    let (at, fall) = (s.at.as_dvec2(), f64::from(s.fall));
    c.stood = if s.footing { at.y } else { c.stood.clamp(at.y, at.y + JUMP) };
    // In the air and below the last footing: this is a fall.
    let falls = !s.footing && at.y >= c.stood;
    ease(&mut c.lead, if falls { fall.max(0.0) * 0.29 } else { 0.0 }, 9.0);
    let hurry = if falls || fall < 0.0 { smooth(2.0, 14.0, fall.abs()) } else { 0.0 };
    let quick = if hurry > c.haste { 25.0 } else { 1.6 };
    ease(&mut c.haste, hurry, quick);
    // The deeper the fall the less the picture holds on to its level. A step down is not one, nor is a jump.
    if falls {
        c.give = c.give.max(smooth(6.0, 20.0, fall));
    } else {
        ease(&mut c.give, 0.0, 1.6);
    }
    let [up, down] = SLACK;
    c.level = c.level.clamp(c.stood - down * (1.0 - c.give), c.stood + up);
    // Else it only comes after them while they walk. Who stands and digs has a picture that stands still.
    ease(&mut c.level, c.stood, smooth(1.0, 6.0, f64::from(s.run)));
    let want = (s.lean.as_dvec2() * dvec2(0.12, 0.09)).clamp_length_max(2.4);
    ease(&mut c.look.x, want.x, 3.0);
    ease(&mut c.look.y, want.y, 3.0);
    let floor = s.floor.map_or(f64::from(DOWN), f64::from);
    let goal = c.goal(s, if falls { least(c.lead, floor, 4.0).max(0.0) } else { 0.0 });
    // A spring that never swings past its goal, worked out exactly for the length of the step.
    let mut spring = |i: usize, w: f64| {
        let off = c.pos[i] - goal[i];
        let w = w * (1.0 + (off / 14.0).powi(2).min(0.8));
        let push = (c.vel[i] + w * off) * dt;
        let left = (-w * dt).exp();
        c.pos[i] = goal[i] + (off + push) * left;
        c.vel[i] = (c.vel[i] - w * push) * left;
    };
    spring(0, 10.0);
    spring(1, 5.5 + 6.5 * c.haste);
    c
}

pub struct Camera {
    pub pos: Vec2,
    pub zoom: f32,
    go: Glide,
    /// It has not followed anybody yet.
    fresh: bool,
    pub(super) hue: [f32; 4],
    pub(super) hush: f32,
    /// Backdrop shapes: the one fading out, the one fading in, progress.
    pub(super) cave: [f32; 4],
}
impl Camera {
    pub fn new(pos: Vec2) -> Self {
        Camera {
            pos,
            zoom: 3.0,
            go: Glide::at(pos.as_dvec2()),
            fresh: true,
            hue: [0.3, 0.3, 0.4, 0.0],
            hush: 0.0,
            cave: [0.0, 0.0, 1.0, 0.0],
        }
    }
    /// Follows the one you play, seen with the middle of the body at `at`. `lean` is where the pointer is, seen from the
    /// middle of the picture, in tiles.
    pub fn follow(&mut self, g: &Game, at: Vec2, lean: Vec2, dt: f32) {
        let s = Seen::of(g, at, lean);
        if std::mem::take(&mut self.fresh) || at.distance(self.pos) > 40.0 {
            // They came a long way at once.
            self.go = Glide::settled(&s);
        } else if self.go.pos.as_vec2() != self.pos {
            // Somebody put it elsewhere.
            self.go = Glide { level: f64::from(at.y), ..Glide::at(self.pos.as_dvec2()) };
        }
        self.go = glide(self.go, &s, f64::from(dt));
        self.pos = self.go.pos.as_vec2();
    }
    /// Where it is, finer than an `f32` can say far from home.
    pub fn exact(&self) -> DVec2 {
        if self.go.pos.as_vec2() == self.pos { self.go.pos } else { self.pos.as_dvec2() }
    }
    pub fn view_tiles(&self, win: Vec2) -> Vec2 {
        win / (self.zoom * PX)
    }
    pub fn to_world(&self, screen: Vec2, win: Vec2) -> Vec2 {
        self.pos + (screen - win * 0.5) / (self.zoom * PX)
    }
    pub fn to_screen(&self, world: Vec2, win: Vec2) -> Vec2 {
        (world - self.pos) * self.zoom * PX + win * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::body::GRAVITY;
    use glam::vec2;

    const DT: f64 = 1.0 / 60.0;
    /// Half the height of the picture in tiles, at 1280 x 720.
    const HALF: f64 = 11.25;

    /// Somebody made of numbers who jumps, climbs and falls as people do in the game.
    struct Doll {
        s: Seen,
        /// Level of the floor below the middle of the body.
        floor: f64,
        y: f64,
        v: f64,
        x: f64,
    }
    impl Doll {
        fn new() -> Self {
            let at = vec2(0.0, 40.0);
            let s = Seen {
                at,
                lean: Vec2::ZERO,
                run: 0.0,
                fall: 0.0,
                footing: true,
                floor: Some(0.0),
                ground: 41.0,
            };
            Doll { s, floor: 40.0, y: 40.0, v: 0.0, x: 0.0 }
        }
        /// Falls or stands for one tick.
        fn tick(&mut self, run: f64) {
            self.x += run * DT;
            self.s.run = run as f32;
            self.v = (self.v + f64::from(GRAVITY) * DT).min(30.0);
            self.y += self.v * DT;
            if self.y >= self.floor {
                (self.y, self.v) = (self.floor, 0.0);
            }
            self.tell(self.v == 0.0);
        }
        /// Goes up or down with a hand on something.
        fn climb(&mut self, v: f64) {
            self.y += v * DT;
            self.v = v;
            self.tell(true);
            self.v = 0.0;
        }
        fn tell(&mut self, footing: bool) {
            let at = dvec2(self.x, self.y).as_vec2();
            let far = self.floor - self.y;
            let floor = (far < f64::from(DOWN)).then_some(far as f32);
            self.s = Seen { at, fall: self.v as f32, footing, floor, ..self.s };
        }
    }

    /// What a run of the camera was like, up and down.
    #[derive(Debug, Default)]
    struct Ride {
        /// Farthest the one followed got from the middle of the picture, up and down, share of half of it.
        up: f64,
        down: f64,
        speed: f64,
        push: f64,
        /// How often it turned round.
        turns: usize,
        moved: f64,
    }
    fn ride(d: &mut Doll, c: &mut Glide, ticks: usize, mut go: impl FnMut(&mut Doll, usize)) -> Ride {
        let mut r = Ride::default();
        let start = c.pos.y;
        let mut way = 0.0f64;
        for i in 0..ticks {
            go(d, i);
            let was = c.vel.y;
            *c = glide(*c, &d.s, DT);
            let off = (d.y - c.pos.y) / HALF;
            (r.up, r.down) = (r.up.max(-off), r.down.max(off));
            r.speed = r.speed.max(c.vel.y.abs());
            r.push = r.push.max((c.vel.y - was).abs() / DT);
            r.moved = r.moved.max((c.pos.y - start).abs());
            // A turn is only one if it can be seen: more than a tenth of a tile a second.
            if c.vel.y.abs() > 0.1 {
                if way * c.vel.y < 0.0 {
                    r.turns += 1;
                }
                way = c.vel.y.signum();
            }
        }
        r
    }
    fn settled() -> (Doll, Glide) {
        let (mut d, mut c) = (Doll::new(), Glide::at(dvec2(0.0, 40.0)));
        ride(&mut d, &mut c, 240, |d, _| d.tick(0.0));
        assert!((d.y - c.pos.y - 1.8).abs() < 0.01, "stands a little under the middle: {}", d.y - c.pos.y);
        (d, c)
    }

    #[test]
    fn a_plain_jump_leaves_the_picture_still() {
        let jump = |d: &mut Doll, c: &mut Glide, run: f64| {
            let r = ride(d, c, 240, |d, i| {
                if i % 60 == 0 {
                    d.v = -16.6;
                }
                d.tick(run);
            });
            assert!(r.moved < 0.01, "{r:?}");
            assert!(r.up < 0.6 && r.down < 0.6, "{r:?}");
        };
        let (mut d, mut c) = settled();
        jump(&mut d, &mut c, 8.0);
        // On the spot, a step higher or lower than the level the picture keeps.
        for step in [-1.0, 1.0] {
            let (mut d, mut c) = settled();
            d.floor += step;
            d.y = d.floor;
            ride(&mut d, &mut c, 240, |d, _| d.tick(0.0));
            jump(&mut d, &mut c, 0.0);
        }
    }

    #[test]
    fn uneven_ground_does_not_rock_the_picture() {
        // At a run over ground that goes a tile up and down again, twice a second.
        let (mut d, mut c) = settled();
        let r = ride(&mut d, &mut c, 600, |d, i| {
            d.floor = if i % 30 < 15 { 39.0 } else { 40.0 };
            d.y = d.y.min(d.floor);
            d.tick(8.0);
        });
        assert!(r.speed < 0.8 && r.moved < 0.8, "{r:?}");
        // Somebody who stands a step higher and digs has a picture that stands still.
        let (mut d, mut c) = settled();
        (d.floor, d.y) = (39.0, 39.0);
        let r = ride(&mut d, &mut c, 600, |d, _| d.tick(0.0));
        assert!(r.moved < 0.001, "{r:?}");
        // Some seconds on the way, and they have their place in the picture again.
        ride(&mut d, &mut c, 480, |d, _| d.tick(8.0));
        assert!((d.y - c.pos.y - 1.8).abs() < 0.01, "{}", d.y - c.pos.y);
    }

    #[test]
    fn stairs_ladders_and_digging_are_soft() {
        // Up a stair of a tile a step, at a run.
        let (mut d, mut c) = settled();
        let r = ride(&mut d, &mut c, 180, |d, i| {
            if i % 8 == 0 && i < 160 {
                d.floor -= 1.0;
                d.y = d.floor;
            }
            d.tick(8.0);
        });
        assert!(r.speed < 9.0 && r.push < 45.0 && r.turns == 0, "stair {r:?}");
        assert!(r.up < 0.5 && r.down < 0.5, "stair {r:?}");
        // Up a ladder for twenty tiles, a rest, and down again.
        let (mut d, mut c) = settled();
        let r = ride(&mut d, &mut c, 600, |d, i| match i {
            0..185 => d.climb(-6.5),
            300..432 => d.climb(9.1),
            _ => d.climb(0.0),
        });
        assert!(r.speed < 9.5 && r.push < 60.0 && r.turns == 1, "ladder {r:?}");
        assert!(r.up < 0.5 && r.down < 0.6, "ladder {r:?}");
        // Straight down, a tile every third of a second.
        let (mut d, mut c) = settled();
        let r = ride(&mut d, &mut c, 400, |d, i| {
            if i % 20 == 0 && i < 300 {
                d.floor += 1.0;
            }
            d.tick(0.0);
        });
        assert!(r.speed < 5.5 && r.push < 45.0 && r.turns == 0, "dig {r:?}");
        assert!(r.up < 0.5 && r.down < 0.5, "dig {r:?}");
    }

    #[test]
    fn a_long_fall_shows_where_it_ends_and_never_turns_back() {
        for deep in [4.5, 6.0, 9.0, 12.0, 16.0, 25.0, 80.0] {
            // Off a ledge with the highest jump there is, and with a small one.
            let [_, r] = [-16.6, -10.0].map(|v| {
                let (mut d, mut c) = settled();
                d.floor += deep;
                let r = ride(&mut d, &mut c, 420, |d, i| {
                    if i == 0 {
                        d.v = v;
                    }
                    d.tick(3.0);
                });
                assert!(r.turns == 0 && r.up < 0.5 && r.down < 0.5 && r.push < 275.0, "{deep}, {v}: {r:?}");
                r
            });
            let mut below = f64::MAX;
            assert_eq!(r.turns, 0, "{deep}: {r:?}");
            assert!(r.up < 0.5 && r.down < 0.5, "{deep}: {r:?}");
            assert!(r.push < 190.0, "{deep}: {r:?}");
            // Until the ground is in the picture, there is as much to see below the feet as they fall in a
            // third of a second.
            let (mut d2, mut c2) = settled();
            d2.floor += deep;
            for _ in 0..300 {
                d2.tick(0.0);
                c2 = glide(c2, &d2.s, DT);
                let edge = c2.pos.y + HALF;
                if d2.v > 1.0 && d2.floor + 0.85 > edge {
                    let see = edge - (d2.y + 0.85);
                    below = below.min(see / d2.v);
                }
            }
            assert!(below > 0.33, "{deep}: {below} s of warning");
        }
    }

    #[test]
    fn the_step_of_the_clock_does_not_matter_much() {
        // The same ladder at 30, 60 and 144 pictures a second ends in the same places.
        let run = |hz: f64| {
            let (mut d, mut c) = settled();
            let mut seen = vec![];
            for i in 0..(hz * 3.0) as usize {
                d.y -= 6.5 / hz;
                d.tell(true);
                c = glide(c, &d.s, 1.0 / hz);
                if (i + 1) % (hz as usize / 2) == 0 {
                    seen.push(c.pos.y);
                }
            }
            seen
        };
        let (a, b, c) = (run(30.0), run(60.0), run(144.0));
        for ((a, b), c) in a.iter().zip(&b).zip(&c) {
            assert!((a - b).abs() < 0.25 && (b - c).abs() < 0.25, "{a} {b} {c}");
        }
    }

    #[test]
    fn far_from_home_it_is_as_fine_as_near() {
        let mut c = Camera::new(vec2(1_000_000.0, 40.0));
        c.go = Glide::at(dvec2(1_000_000.0, 40.0));
        c.go.pos.x += 0.0123;
        c.pos = c.go.pos.as_vec2();
        assert!((c.exact().x - 1_000_000.012_3).abs() < 1e-9);
        // Put somewhere by hand, that is where it is.
        c.pos = vec2(5.0, 6.0);
        assert_eq!(c.exact(), dvec2(5.0, 6.0));
    }
}
