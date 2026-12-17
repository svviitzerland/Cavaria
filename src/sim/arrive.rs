//! Arrivals: how someone appears in the world instead of just being there. The first person drops from
//! the sky like a falling ember, Kin hatch from pods, the rescued burst out of their cocoons.
//!
//! The simulation only keeps the short hold while someone lands: the body already stands where
//! it will land and never moves through anything, so an arrival can not tunnel or break tiles.
//! Everything seen and heard is drawn from `Fx::Arrive` on each screen (gfx/arrive.rs).
use super::game::{Fx, Game};
use super::world::World;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// How someone arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// The one you steer: an ember falling from above, a three-point landing, a puff of dust.
    Hero,
    /// Another player joining: the same landing with a trail in their colour and a name tag.
    Guest,
    /// A newcomer Kin: a pod drops, bounces, wobbles, cracks, and out they pop.
    Pod,
    /// Freed from a Silk Cocoon: it wobbles and bursts.
    Cocoon,
    /// Taking the Lantern: a small hop where they stand.
    Hop,
}

/// Longest fall in seconds, from the full height.
pub const FALL: f32 = 0.55;
/// Highest an arrival starts above its landing spot, in tiles.
pub const HEIGHT: f32 = 14.0;
/// Room a figure needs between its feet and a ceiling, in tiles.
const HEAD: f32 = 1.3;

impl Style {
    /// Whether this style falls from above.
    pub fn falls(self) -> bool {
        matches!(self, Style::Hero | Style::Guest | Style::Pod)
    }
    /// Seconds after the fall until whoever arrived may move on their own.
    pub fn hold(self) -> f32 {
        match self {
            Style::Hero | Style::Guest => 0.08,
            Style::Pod => 0.5,
            Style::Cocoon => 0.45,
            Style::Hop => 0.0,
        }
    }
    /// Seconds after the fall until the whole show is over.
    pub fn after(self) -> f32 {
        match self {
            Style::Hero | Style::Guest => 0.75,
            Style::Pod => 1.05,
            Style::Cocoon => 1.15,
            Style::Hop => 0.4,
        }
    }
}

/// One arrival in progress. Not saved: a world loaded mid-landing simply has them standing.
#[derive(Clone, Debug)]
pub struct Arriving {
    /// The Kin id of whoever arrives (the player's is `ext.me`).
    pub id: u32,
    pub style: Style,
    /// Seconds since it began; negative while waiting its turn.
    pub t: f32,
    /// Where the feet land.
    pub at: Vec2,
    /// Seconds of falling; 0 for arrivals that do not fall.
    pub fall: f32,
}
impl Arriving {
    /// Still held in place: no steering and no wandering off.
    pub fn held(&self) -> bool {
        self.t < self.fall + self.style.hold()
    }
    pub fn done(&self) -> bool {
        self.t >= self.fall + self.style.after()
    }
}

/// Where a fall onto `at` (feet) starts: up to `HEIGHT` tiles above, but never above a ceiling,
/// so the figure is never drawn inside rock. Returns the feet height at the start.
pub fn drop_top(w: &World, at: Vec2) -> f32 {
    let x = at.x.floor() as i32;
    let feet = at.y;
    // Scan upward from the head; the first solid tile is the ceiling.
    let head = (feet - HEAD).floor() as i32;
    let mut top = feet - HEIGHT;
    for y in (head - HEIGHT as i32..=head).rev() {
        if w.solid(x, y) {
            top = (y + 1) as f32 + HEAD;
            break;
        }
    }
    top.min(feet)
}

/// Seconds to fall from `top` to `feet`: like a dropped stone, a short drop is quick.
pub fn fall_secs(top: f32, feet: f32) -> f32 {
    let h = (feet - top).max(0.0);
    if h < 0.5 { 0.0 } else { FALL * (h / HEIGHT).sqrt().max(0.35) }
}

/// A guest's colour, chosen by their Kin id so every screen agrees.
pub fn guest_color(id: u32) -> [u8; 3] {
    const C: [[u8; 3]; 6] =
        [[110, 200, 255], [150, 236, 120], [255, 128, 190], [190, 150, 255], [255, 214, 90], [96, 232, 210]];
    C[id as usize % C.len()]
}

impl Game {
    /// Starts an arrival for the person with Kin id `id`: the one you steer, a guest's person, or
    /// a Kin of the colony. Returns false if nobody has that id. Network joins call this right
    /// after `add_guest` with the guest's Kin id and `Style::Guest`.
    pub fn arrive(&mut self, id: u32, style: Style) -> bool {
        self.arrive_after(id, style, 0.0)
    }

    /// The same, after `wait` seconds. Whoever waits is hidden and held until their turn.
    pub fn arrive_after(&mut self, id: u32, style: Style, wait: f32) -> bool {
        let Some((at, name)) = self.who(id) else { return false };
        let top = if style.falls() { drop_top(&self.world, at) } else { at.y };
        let fall = if style.falls() { fall_secs(top, at.y) } else { 0.0 };
        self.ext.arrivals.retain(|a| a.id != id);
        self.ext.arrivals.push(Arriving { id, style, t: -wait.max(0.0), at, fall });
        let color = match style {
            Style::Guest => guest_color(id),
            Style::Pod => [236, 226, 206],
            Style::Cocoon => [226, 226, 244],
            Style::Hero | Style::Hop => [255, 176, 84],
        };
        let tag = if style == Style::Guest { name } else { String::new() };
        self.fx.push(Fx::Arrive { id, style, at, top, fall, wait: wait.max(0.0), color, tag });
        true
    }

    /// The start of a new world: the first person drops in by the campfire, then the first Kin hatch.
    /// `wait` leaves time for the screen to fade in.
    pub fn arrive_start(&mut self, wait: f32) {
        if let Some(me) = self.ext.me.as_ref().map(|m| m.id) {
            self.arrive_after(me, Style::Hero, wait);
        }
        let ids: Vec<u32> = self.kin.iter().map(|k| k.id).take(4).collect();
        for (i, id) in ids.into_iter().enumerate() {
            self.arrive_after(id, Style::Pod, wait + 0.7 + i as f32 * 0.3);
        }
    }

    /// Whether whoever is steered now (the first Lantern or a swapped-in guest) is still landing.
    pub fn landing(&self) -> bool {
        let Some(me) = &self.ext.me else { return false };
        self.ext.arrivals.iter().any(|a| a.id == me.id && a.held())
    }

    /// Feet and name of the person with this Kin id.
    fn who(&self, id: u32) -> Option<(Vec2, String)> {
        if self.ext.me.as_ref().is_some_and(|m| m.id == id) {
            return Some((self.player.body.pos, self.player.name.clone()));
        }
        if let Some(k) = self.kin.iter().find(|k| k.id == id) {
            return Some((k.body.pos, k.name.clone()));
        }
        self.ext
            .guests
            .iter()
            .find(|g| g.me.as_ref().is_some_and(|m| m.id == id))
            .map(|g| (g.player.body.pos, g.player.name.clone()))
    }

    /// Once a tick: Kin still landing stay on their spot; finished arrivals end.
    pub(super) fn arrivals_tick(&mut self) {
        if self.ext.arrivals.is_empty() {
            return;
        }
        for a in &mut self.ext.arrivals {
            a.t += super::body::DT;
            if !a.held() {
                continue;
            }
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == a.id) {
                k.body.pos = a.at;
                k.body.vel = vec2(0.0, 0.0);
                k.wait = k.wait.max(0.2);
            }
        }
        self.ext.arrivals.retain(|a| !a.done());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::body::DT;
    use crate::sim::db::tile;
    use crate::sim::player::Input;

    /// A world with the player standing still by the campfire.
    fn ready() -> (Game, u32) {
        let mut g = Game::new(11);
        for _ in 0..60 {
            g.step(&Input::default());
        }
        g.fx.clear();
        let me = g.ext.me.as_ref().map(|m| m.id).expect("someone carries the Lantern");
        (g, me)
    }

    /// Every tile the figure covers on the way down is open.
    fn clear_path(g: &Game, at: Vec2, top: f32) {
        let x = at.x.floor() as i32;
        let mut y = top;
        while y <= at.y {
            for k in 0..=2 {
                let head = (y - HEAD + k as f32 * 0.6).floor() as i32;
                assert!(!g.world.solid(x, head), "the fall passes through ({x}, {head})");
            }
            y += 0.25;
        }
    }

    fn tiles(g: &Game, at: Vec2) -> Vec<crate::sim::db::TileId> {
        let (x, y) = (at.x as i32, at.y as i32);
        (y - 16..y + 4)
            .flat_map(|ty| (x - 10..=x + 10).map(move |tx| (tx, ty)))
            .map(|(x, y)| g.world.get(x, y))
            .collect()
    }

    #[test]
    fn a_landing_holds_the_controls_briefly_then_lets_go() {
        let (mut g, me) = ready();
        assert!(g.arrive(me, Style::Hero));
        let a = g.ext.arrivals[0].clone();
        assert!(a.fall > 0.0 && a.fall <= FALL + 1e-4);
        let start = g.player.body.pos;
        let right = Input { x: 1.0, ..Input::default() };
        let mut ticks = 0;
        while g.landing() {
            g.step(&right);
            ticks += 1;
            assert!(ticks < 120, "still landing after two seconds");
        }
        let held = ticks as f32 * DT;
        assert!(held <= FALL + Style::Hero.hold() + 2.0 * DT, "held {held}s");
        assert!((g.player.body.pos.x - start.x).abs() < 0.01, "moved while landing");
        for _ in 0..20 {
            g.step(&right);
        }
        assert!(g.player.body.pos.x > start.x + 0.1, "free to run once landed");
    }

    #[test]
    fn a_fall_never_passes_through_tiles_or_breaks_them() {
        let (mut g, me) = ready();
        let at = g.player.body.pos;
        let before = tiles(&g, at);
        g.arrive(me, Style::Hero);
        let top = drop_top(&g.world, at);
        clear_path(&g, at, top);
        for _ in 0..120 {
            g.step(&Input::default());
        }
        assert!(g.ext.arrivals.is_empty(), "the arrival ends");
        assert_eq!(before, tiles(&g, at), "an arrival never changes the ground");
        assert!(g.player.body.pos.distance(at) < 0.05, "landed where it stood");
    }

    #[test]
    fn under_a_roof_the_fall_starts_below_it() {
        let (mut g, me) = ready();
        let at = g.player.body.pos;
        let (x, y) = (at.x as i32, at.y as i32);
        for dx in -3..=3 {
            g.world.set(x + dx, y - 4, tile::GRANITE);
        }
        let top = drop_top(&g.world, at);
        assert!(top >= (y - 3) as f32 + HEAD - 1e-4, "starts under the roof: {top}");
        assert!(top < at.y, "still falls a little");
        clear_path(&g, at, top);
        g.arrive(me, Style::Hero);
        let fall = g.ext.arrivals[0].fall;
        assert!(fall < FALL, "a short drop is quick: {fall}");
        // A roof right on the head: no fall at all.
        for dx in -3..=3 {
            g.world.set(x + dx, y - 2, tile::GRANITE);
        }
        assert!((drop_top(&g.world, at) - at.y).abs() < 1e-4);
    }

    #[test]
    fn newcomers_stay_put_in_their_pod_then_go_on() {
        let (mut g, _) = ready();
        let id = g.kin[0].id;
        let at = g.kin[0].body.pos;
        assert!(g.arrive(id, Style::Pod));
        let a = g.ext.arrivals[0].clone();
        let mut t = 0.0;
        while t < a.fall + Style::Pod.hold() - DT {
            g.step(&Input::default());
            t += DT;
            let k = g.kin.iter().find(|k| k.id == id).expect("still here");
            assert!(k.body.pos.distance(at) < 1e-3, "held in the pod");
        }
        for _ in 0..90 {
            g.step(&Input::default());
        }
        assert!(g.ext.arrivals.is_empty());
        assert!(!g.arrive(999_999, Style::Pod), "nobody has that id");
    }

    #[test]
    fn a_guest_lands_with_their_colour_and_name() {
        let (mut g, _) = ready();
        let i = g.add_guest(3);
        let id = g.ext.guests[i].me.as_ref().map(|m| m.id).expect("the guest steers someone");
        g.fx.clear();
        assert!(g.arrive(id, Style::Guest));
        let found = g.fx.iter().any(|f| {
            matches!(f, Fx::Arrive { style: Style::Guest, color, tag, .. }
                if *color == guest_color(id) && !tag.is_empty())
        });
        assert!(found);
        // Their own controls wait too while they land.
        g.swap_guest(i);
        assert!(g.landing());
        g.swap_guest(i);
        assert!(!g.landing(), "the host is not landing");
    }

    #[test]
    fn a_new_world_staggers_the_first_arrivals() {
        let (mut g, me) = ready();
        g.arrive_start(0.5);
        let mine = g.ext.arrivals.iter().find(|a| a.id == me).expect("the player arrives").t;
        assert!(mine < 0.0);
        assert!(g.ext.arrivals.iter().filter(|a| a.style == Style::Pod).all(|a| a.t < mine));
        for _ in 0..60 * 4 {
            g.step(&Input::default());
        }
        assert!(g.ext.arrivals.is_empty());
    }
}
