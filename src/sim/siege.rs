//! Performing at a bell: the song must be sung to the end while the Hush tries to silence it.
use super::body::DT;
use super::db::{Ai, creature, db, tile};
use super::game::{Fx, Game, Sfx, tile_center};
use super::songs::{DeedKind, Song, Theme};
use super::world::{PlaceKind, R};
use glam::vec2;
use serde::{Deserialize, Serialize};

/// Seconds of undisturbed singing between strokes of the bell.
pub const STROKE: f32 = 9.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Siege {
    pub bell: (i32, i32),
    pub index: usize,
    pub song: usize,
    pub progress: f32,
    pub strokes: u32,
    pub need: u32,
    pub wave_t: f32,
    pub warden: Option<u32>,
    /// Attackers are touching the bell right now.
    pub muffled: bool,
    pub t: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shatter {
    pub x: i32,
    pub y: i32,
    pub r: f32,
}

const WARDENS: [&str; 5] = ["mother_root", "chimeking", "cantor_drowned", "cinderstag", "silence"];

impl Game {
    pub fn bell_index(&self, x: i32, y: i32) -> usize {
        let p = self
            .world
            .places
            .iter()
            .filter(|p| matches!(p.kind, PlaceKind::Bell | PlaceKind::Heartbell))
            .min_by_key(|p| (p.x - x).pow(2) + (p.y - y).pow(2));
        p.map_or(0, |p| self.world.layer_index(p.y))
    }
    /// Index and position of the closest bell the player stands beside.
    pub fn bell_here(&self) -> Option<(usize, (i32, i32))> {
        let (px, py) = self.player.body.tile();
        self.world
            .places
            .iter()
            .filter(|p| matches!(p.kind, PlaceKind::Bell | PlaceKind::Heartbell))
            .find(|p| (p.x - px).abs() < 8 && (p.y - py).abs() < 7)
            .map(|p| (self.world.layer_index(p.y), (p.x, p.y)))
    }
    /// What a bell wants to hear: accepted themes (empty means any) and least power.
    pub fn bell_wants(&self, index: usize) -> (Vec<Theme>, u32) {
        let power = [4, 8, 11, 14, 17][index];
        if index == 0 || index == 4 {
            return (vec![], power);
        }
        let h = super::rng::hash2(self.world.seed as i32, index as i32) as usize;
        let a = h % 6;
        let b = (a + 1 + (h / 7) % 5) % 6;
        (vec![Theme::ALL[a], Theme::ALL[b]], power)
    }
    pub fn song_fits(&self, s: &Song, index: usize) -> bool {
        let (themes, power) = self.bell_wants(index);
        s.power >= power && (themes.is_empty() || themes.contains(&s.theme))
    }

    pub fn begin_siege(&mut self, song: usize) {
        let Some((index, bell)) = self.bell_here() else { return };
        let Some(s) = self.songs.get(song) else { return };
        if self.siege.is_some() || self.rung[index] || !self.song_fits(s, index) {
            self.fx_at(Sfx::Deny, self.player.body.center());
            return;
        }
        let title = s.title.clone();
        let color = s.theme.color();
        self.bring_followers();
        self.mobs.clear();
        self.siege = Some(Siege {
            bell,
            index,
            song,
            progress: 0.0,
            strokes: 0,
            need: 5 + index as u32,
            wave_t: 3.0,
            warden: None,
            muffled: false,
            t: 0.0,
        });
        let at = tile_center(bell.0, bell.1);
        self.fx.push(Fx::SongStart(song));
        self.fx.push(Fx::Ring { at, r: 30.0, color: [1.0, 0.85, 0.5], ping: true });
        self.toast(format!("\"{title}\""), "Keep the Hush off the bell until the song is done.", color);
    }

    pub fn fail_siege(&mut self, why: &str) {
        if self.siege.take().is_some() {
            self.mobs.retain(|m| !m.raider);
            self.fx.push(Fx::SongStop);
            self.toast("The song broke off", why, [200, 140, 150]);
        }
    }

    pub(super) fn siege_tick(&mut self) {
        self.shatter_tick();
        let Some(mut s) = self.siege.take() else { return };
        let at = tile_center(s.bell.0, s.bell.1);
        s.t += DT;
        // Checked here, not at the moment of death, because creatures are mid-turn then.
        if self.player.dead > 0.0 {
            self.siege = Some(s);
            self.fail_siege("The Cantor fell, and the song stopped.");
            return;
        }
        if self.player.body.center().distance(at) > 42.0 {
            self.siege = Some(s);
            self.fail_siege("You went too far from the bell.");
            return;
        }
        let touching =
            self.mobs.iter().filter(|m| m.def().ai == Ai::Hush && m.body.center().distance(at) < 2.6).count();
        s.muffled = touching > 0;
        let choir = 1.0 + self.kin.iter().filter(|k| k.follow && k.downed <= 0.0).count() as f32 * 0.08;
        s.progress += if s.muffled { -0.5 } else { choir } * DT;
        s.progress = s.progress.max(s.strokes as f32 * STROKE);

        s.wave_t -= DT;
        let crowd = self.mobs.iter().filter(|m| m.raider).count();
        if s.wave_t <= 0.0 && crowd < 6 + s.index * 2 {
            s.wave_t = 7.5 - s.index as f32 * 0.6;
            let n = 2 + s.index as i32 / 2 + (s.strokes as i32) / 3;
            let (name, n) = match s.index {
                4 => ("shade", 1 + s.strokes as i32 / 4),
                3 if s.strokes % 3 == 2 => ("muffler", 1),
                _ => ("hushling", n),
            };
            self.spawn_raid(name, n, at - vec2(0.0, 3.0), 17.0);
        }
        // The Warden answers the second stroke.
        if s.strokes >= 2 && s.warden.is_none() {
            let name = WARDENS[s.index];
            let side = if self.rng.chance(0.5) { 9.0 } else { -9.0 };
            let i = self.spawn_mob(creature(name), at + vec2(side, -1.5), true);
            s.warden = Some(self.mobs[i].id);
            let label = db().creatures[creature(name) as usize].label.clone();
            self.toast(label, "The Warden wakes.", [240, 130, 110]);
            self.fx.push(Fx::Shake(0.9));
            self.fx_at(Sfx::Roar, at);
        }
        let due = ((s.progress / STROKE) as u32).min(s.need);
        if due > s.strokes {
            let warden_up = s.warden.is_some_and(|w| self.mobs.iter().any(|m| m.id == w));
            if due == s.need && warden_up {
                // The last stroke waits until the Warden is down.
                s.progress = s.need as f32 * STROKE - 0.5;
            } else {
                s.strokes = due;
                self.toll(at, s.index);
                if due == s.need {
                    self.siege = None;
                    self.bell_rings(&s);
                    return;
                }
            }
        }
        self.siege = Some(s);
    }

    fn toll(&mut self, at: glam::Vec2, index: usize) {
        self.fx_at(Sfx::Gong, at);
        self.fx.push(Fx::Ring { at, r: 34.0, color: [1.0, 0.86, 0.5], ping: true });
        self.fx.push(Fx::Shake(0.45));
        for i in 0..self.mobs.len() {
            if self.mobs[i].body.center().distance(at) < 18.0 {
                self.hurt_mob(i, 14.0 + index as f32 * 12.0, at, 12.0, true);
                self.mobs[i].stun = self.mobs[i].stun.max(0.5);
            }
        }
        self.player.hp = (self.player.hp + 8.0).min(self.max_hp());
    }

    fn bell_rings(&mut self, s: &Siege) {
        let at = tile_center(s.bell.0, s.bell.1);
        self.rung[s.index] = true;
        self.stir = 0.0;
        for i in 0..self.mobs.len() {
            self.hurt_mob(i, 9999.0, at, 0.0, false);
        }
        let who = self.songs[s.song].singer.clone();
        let name = self
            .world
            .places
            .iter()
            .find(|p| (p.x, p.y) == s.bell)
            .map_or("The bell".to_string(), |p| p.name.clone());
        self.record(DeedKind::Bell, &who, "", &name, 0);
        let bottom = self.world.layers[s.index].bottom;
        if let Some(w) = self.world.woken.get_mut(s.index) {
            *w = true;
        }
        self.shatter = Some(Shatter { x: s.bell.0, y: bottom, r: 0.0 });
        self.fx.push(Fx::Ring { at, r: 60.0, color: [1.0, 0.9, 0.6], ping: true });
        self.fx.push(Fx::Shake(1.2));
        for k in &mut self.kin {
            k.spirits = 100.0;
            k.muted = 0.0;
        }
        if s.index == 4 {
            self.ended = true;
            self.fx.push(Fx::Ending);
            self.chronicle.push((
                self.day,
                "The Heartbell rang, and Cavaria remembered its song.".into(),
                Theme::Wonder,
            ));
            return;
        }
        let gift = [
            "The seal below is broken. One more song may be kept in heart.",
            "The seal is broken. Water remembers how to move.",
            "The seal is broken. You can feel heat from below.",
            "The last seal is broken. Below it, there is no sound at all.",
        ][s.index];
        self.toast(format!("{name} rings"), gift, [255, 220, 140]);
        self.arrive_newcomer("heard the bell");
    }

    /// The seal breaks outwards from the bell across the whole world.
    fn shatter_tick(&mut self) {
        let Some(mut s) = self.shatter.take() else { return };
        let before = s.r;
        s.r += 55.0 * DT;
        let regions = self.world.hot_regions();
        let (lo, hi) =
            (regions.first().copied().unwrap_or(0) * R, (regions.last().copied().unwrap_or(0) + 1) * R);
        for x in lo..hi {
            let d = (x - s.x).abs() as f32;
            if d >= before && d < s.r {
                for y in s.y - 5..s.y + 6 {
                    if self.world.get(x, y) == tile::STILLSTONE {
                        self.world.set(x, y, tile::WOKENSTONE);
                        self.world.put_wall(x, y, tile::STONE);
                        if x % 2 == 0 {
                            let at = tile_center(x, y);
                            self.fx.push(Fx::Burst { at, color: [190, 170, 255], n: 2, up: 2.0 });
                        }
                    }
                }
            }
        }
        if s.r < (hi - lo) as f32 {
            self.shatter = Some(s);
        }
    }
}
