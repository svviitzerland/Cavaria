//! What each command does: one function for every row of `assets/data/commands.ron`. What the
//! screens can do goes through the same `Cmd` with the same checks. What only a keeper may do does
//! one thing, never hurts or loses anybody, and leaves to the players what is theirs: no command
//! opens a seal or goes past a closed one.
use super::body::Body;
use super::colony::Ext;
use super::db::{Ai, ItemId, Station, db, item_def, tile, tile_def};
use super::game::{Cmd, Fx, Game, Sfx, tile_center};
use super::guests::Who;
use super::ice::is_ice;
use super::kin::BODY;
use super::path::{self, P};
use super::season;
use super::tales::{Tale, short};
use super::talk::Ask;
use super::threat::hostile;
use super::words::{Arg, By, Hour, May, Read, Sky, Spot, first_name, listed, many, slashed, table};
use super::world::{exists, region_of};
use glam::{Vec2, vec2};

/// Fathoms in a tile, as depth is told.
pub const FATHOM: f32 = 1.5;
/// Most of one thing, creatures, newcomers and fathoms one line may bring.
const MOST_GIVEN: u32 = 999;
const MOST_MADE: u32 = 99;
const MOST_BEASTS: u32 = 20;
const MOST_KIN: u32 = 10;
const FARTHEST: u32 = 9_999;
/// Creatures about, and people in the colony, past which no more are brought.
const CROWD: usize = 90;
const FULL_HOUSE: usize = 40;
/// How far a landing is looked for, and how far a fight is nearby, in tiles.
const LAND_R: i32 = 40;
/// Rows below the top of a column that still count as the surface.
const UNDER: i32 = 8;
const CALM_R: f32 = 60.0;
/// Rows kept clear above a closed seal.
const SEAL_GAP: i32 = 6;

type Done = Result<String, String>;
/// What a row does. It gives the answer.
enum Do {
    /// This always works.
    Says(fn(&mut Game, By, &Read) -> String),
    /// This may not: then nothing was done, and the answer says why.
    Tries(fn(&mut Game, By, &Read) -> Done),
}
use Do::{Says, Tries};
/// The function of each row.
static DO: [(&str, Do); 23] = [
    ("help", Says(help)),
    ("who", Says(who)),
    ("tell", Tries(tell)),
    ("where", Says(whereabouts)),
    ("mute", Tries(mute)),
    ("rally", Says(rally)),
    ("come", Tries(come)),
    ("job", Tries(job)),
    ("make", Tries(make)),
    ("give", Tries(give)),
    ("time", Tries(time)),
    ("season", Tries(to_season)),
    ("weather", Tries(weather)),
    ("go", Tries(go)),
    ("heal", Tries(heal)),
    ("kin", Tries(kin)),
    ("spawn", Tries(spawn)),
    ("calm", Tries(calm)),
    ("kick", Tries(kick)),
    ("keeper", Says(keeper)),
    ("say", Says(say)),
    ("save", Says(save)),
    ("stop", Says(stop)),
];

impl Game {
    /// Does what a line says, with or without its slash, and gives the answer.
    pub(super) fn obey(&mut self, by: By, line: &str) -> Done {
        let r = match by {
            By::One(w) => self.as_person(w, |g| g.read(by, line)),
            By::Server => self.read(by, line),
        }?;
        let run = &DO.iter().find(|d| d.0 == r.row.word).expect("every row has its function").1;
        let out = match run {
            Says(f) => f(self, by, &r),
            Tries(f) => f(self, by, &r)?,
        };
        if r.row.who == May::Keeper {
            self.ext.talk.used = !crate::sim::talk::broken("mark");
            if let By::One(w) = by {
                let name = self.known_as(w).0;
                self.note(format!("{name}: {line}"));
            }
        }
        Ok(out)
    }
    /// A line for the server's log.
    pub(super) fn note(&mut self, line: String) {
        if !self.ext.talk.voices.is_empty() {
            self.ext.talk.asks.push(Ask::Note(line));
        }
    }

    /// A command of the screens, as if this person had given it there.
    fn as_given(&mut self, who: Option<usize>, c: Cmd) {
        if let Some(i) = who {
            let peer = self.ext.guests[i].peer;
            let made = self.guest_command(i, c);
            self.ext.owned.push((made, Who::Guest(peer)));
        } else {
            self.as_person(None, |g| {
                if g.allowed(&c) {
                    g.command(c);
                }
            });
        }
    }
    /// Whom a line is about: the player it names, else whoever typed it.
    fn meant(&self, by: By, r: &Read) -> Result<Option<usize>, String> {
        match (r.player(), by) {
            (Some(v), _) if !self.ext.talk.voices.is_empty() => self.voiced(v),
            (_, By::One(w)) => Ok(w),
            _ => Err(format!("Name a player. Like this: {} Ada", r.row.say.trim_start_matches('/'))),
        }
    }
    /// The same, for what only somebody on their feet can take.
    fn up(&self, by: By, r: &Read) -> Result<Option<usize>, String> {
        let who = self.meant(by, r)?;
        if self.person(who).0.dead > 0.0 {
            let you = by == By::One(who);
            let name = if you { "You are".to_string() } else { format!("{} is", self.known_as(who).0) };
            return Err(format!("{name} down. Wait a moment."));
        }
        Ok(who)
    }
    /// "you" for whoever typed it, else the name.
    fn you(&self, by: By, who: Option<usize>) -> String {
        if by == By::One(who) { "you".into() } else { self.known_as(who).0 }
    }
    /// Who typed it, for what only a person can do.
    fn typist(by: By) -> Result<Option<usize>, String> {
        if let By::One(w) = by { Ok(w) } else { Err("Only somebody who plays can do that.".into()) }
    }

    /// Where a spot is, in a few words: "in the Rootways, 120 fathoms down".
    pub fn spot_words(&self, at: Vec2) -> String {
        let (x, y) = (at.x.floor() as i32, (at.y - 0.05).floor() as i32);
        let (hx, hy) = self.world.hearth;
        let side = if x < hx { "west" } else { "east" };
        let off = ((x - hx).abs() as f32 * FATHOM) as i32;
        let beside = if off < 45 { String::new() } else { format!(", {off} {side} of home") };
        if (x - hx).abs() < 30 && (y - hy).abs() < 22 {
            "at home".into()
        } else if y < self.world.surface_at(x) + UNDER {
            format!("on the surface{beside}")
        } else {
            let name = self.world.region_name(x, y).0;
            let name = name.strip_prefix("The ").map_or(name.clone(), |n| format!("the {n}"));
            format!("in {name}, {} fathoms down{beside}", self.world.depth_m(at.y))
        }
    }

    /// Makes the ground around a spot real, so that it can be looked at.
    fn wake_ground(&mut self, (x, y): P, r: i32) {
        for dx in [-r, r] {
            for dy in [-r, r] {
                let k = region_of(x + dx, y + dy);
                if exists(k) {
                    self.world.ensure(k);
                }
            }
            // The lie of the land is known from its first band.
            self.world.ensure(region_of(x + dx, 0));
        }
    }
    /// The nearest place above row `floor` to set somebody down: firm, dry, with room to stand,
    /// away from lava and off thin ice and the lip of a drop.
    /// `open`: up on the land, not in a hole in the side of a cliff.
    fn footing(&self, (x, y): P, floor: i32, open: bool) -> Option<P> {
        let w = &self.world;
        let ok = |&(x, y): &P| {
            let room = Body::new(vec2(x as f32 + 0.5, y as f32 + 1.0), BODY.0, BODY.1).fits(w);
            let hot = || (-2..=2).any(|dx| (-3..=1).any(|dy| w.liquid(x + dx, y + dy).1));
            y < floor
                && (!open || y < w.surface_at(x) + UNDER)
                && room
                && path::rests(w, x, y, false)
                && path::spot(w, x, y)
                && !is_ice(w.get(x, y + 1))
                && !hot()
                || crate::sim::talk::broken("land")
        };
        (0..=LAND_R)
            .flat_map(|r| (-r..=r).flat_map(move |a| [(a, -r), (a, r), (-r, a), (r, a)]))
            .map(|(dx, dy)| (x + dx, y + dy))
            .find(ok)
    }
    /// Where solid rock can take a small hollow without letting anything in or cutting into a seal
    /// or somebody's work.
    fn cut_room(&mut self, (x, y): P, floor: i32) -> Option<P> {
        let w = &self.world;
        let rock = |x: i32, y: i32| {
            let t = w.get(x, y);
            w.solid(x, y)
                && t != tile::STILLSTONE
                && !matches!(t, tile::SAND | tile::RUBBLE)
                && tile_def(t).item.is_some()
                && w.liquid(x, y).0 == 0
                && !self.ext.placed.contains(&(x, y))
        };
        let ok = |&(x, y): &P| y + 2 < floor && (x - 2..=x + 2).all(|x| (y - 3..=y + 2).all(|y| rock(x, y)));
        let at = (0..=LAND_R)
            .flat_map(|r| (-r..=r).flat_map(move |a| [(a, -r), (a, r), (-r, a), (r, a)]))
            .map(|(dx, dy)| (x + dx, y + dy))
            .find(ok)?;
        for x in at.0 - 1..=at.0 + 1 {
            for y in at.1 - 2..=at.1 {
                self.world.set(x, y, tile::AIR);
            }
        }
        self.world.set(at.0 + 1, at.1, tile::TORCH);
        Some(at)
    }
    /// The first row of the next closed seal from row `y` down.
    fn closed_below(&self, y: i32) -> i32 {
        let first = self.world.seal_under(y);
        // Beyond the last seal that was opened there is always a closed one.
        let seal = (first..=self.opened.len().max(first) + 1).find(|i| !self.is_open(*i));
        seal.and_then(|i| self.world.seal_row(i)).unwrap_or(i32::MAX)
    }

    /// Moves the clock on to the next such hour. Time never goes back, so nothing that waits for a
    /// day or an hour is upset, and what was due in a night that is skipped comes the night after.
    pub fn move_on(&mut self, h: Hour) {
        let at = |g: &Game| match h {
            Hour::Dawn => 0.0,
            Hour::Noon => g.night_start() * 0.5,
            // Just before the warnings that come at dusk.
            Hour::Dusk => g.night_start() - 0.085,
            Hour::Night => g.night_start() + 0.04,
        };
        if at(self) <= self.time {
            self.day += 1;
            self.time = 0.0;
            self.now_fit();
            self.new_day();
        }
        self.time = at(self);
        if !crate::sim::talk::broken("tide") {
            self.next_tide = self.next_tide.max(self.day);
        }
        self.now_fit();
    }
    /// Whether it is such an hour now.
    fn hour_now(&self, h: Hour) -> bool {
        let (t, dusk) = (self.time, self.night_start());
        match h {
            Hour::Dawn => t < 0.05,
            Hour::Noon => (t - dusk * 0.5).abs() < 0.05,
            Hour::Dusk => t > dusk - 0.09 && t <= dusk,
            Hour::Night => self.is_night(),
        }
    }

    /// A place near `at` for a creature, by the way it lives, on the side that is looked at first.
    fn den(&self, kind: u16, at: P, side: i32, n: i32) -> Option<Vec2> {
        let d = &db().creatures[kind as usize];
        let w = &self.world;
        let ok = |&(x, y): &P| {
            let mut at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let wet = w.liquid(x, y).0 > 50;
            let fine = match d.ai {
                Ai::Swim => wet,
                Ai::Fly | Ai::Moth | Ai::Ghost | Ai::Hush | Ai::Guide | Ai::Trail => !wet,
                Ai::Tether => {
                    let up = (1..14).find(|up| w.solid(x, y - up))?;
                    at.y = (y - up + 1) as f32 + d.h + 0.05;
                    true
                }
                Ai::Burrow => {
                    at.y += 2.0;
                    return (w.solid(x, y + 1) && w.solid(x, y + 2) && !w.solid(x, y)).then_some(at);
                }
                _ => w.solid(x, y + 1) && !wet,
            };
            (fine && !w.liquid(x, y).1 && Body::new(at, d.w, d.h).fits(w)).then_some(at)
        };
        // Each a little further off, so that they do not stand in one another.
        let far = 6 + n;
        (far..far + 24)
            .flat_map(|dx| [dx * side, -dx * side])
            .flat_map(|dx| (0..12).flat_map(move |dy| [(dx, -dy), (dx, dy)]))
            .find_map(|(dx, dy)| ok(&(at.0 + dx, at.1 + dy)))
    }
}

fn upto(n: u32, most: u32) -> Result<u32, String> {
    match n {
        0 => Err("None at all is easy.".into()),
        n if n > most => Err(format!("{most} at once are the most.")),
        n => Ok(n),
    }
}

// ---- everybody ---------------------------------------------------------------------------------

fn help(g: &mut Game, by: By, r: &Read) -> String {
    let one = r.args.iter().find_map(|a| if let Arg::Command(i) = a { Some(*i) } else { None });
    let bare = |s: &str| if by == By::Server { s.trim_start_matches('/').to_string() } else { s.to_string() };
    if let Some(i) = one {
        let row = &table().rows[i];
        return format!("{}: {} Like this: {}", bare(&row.usage()), row.help, bare(&row.say));
    }
    let list = |g: &mut Game| g.commands(by).map(|(_, r)| slashed(by, &r.word)).collect::<Vec<_>>();
    let words = if let By::One(w) = by { g.as_person(w, list) } else { list(g) };
    format!("{}. {} tells about one.", words.join(" "), bare("/help give"))
}

fn who(g: &mut Game, by: By, _: &Read) -> String {
    let all = &g.ext.talk.voices;
    if all.is_empty() {
        let alone = format!("You play alone, {}.", g.spot_words(g.player.body.pos));
        return if by == By::Server { "Nobody is playing.".into() } else { alone };
    }
    let n = all.len();
    let mut out: Vec<String> = vec![];
    for (i, v) in all.iter().enumerate() {
        let Ok(w) = g.voiced(i) else { continue };
        let you = if by == By::One(w) { " (you)" } else { "" };
        let keeper = if v.keeper { ", keeper" } else { "" };
        let at = if v.away { "away".into() } else { g.spot_words(g.person(w).0.body.pos) };
        out.push(format!("{}{you}{keeper}: {at}.", v.name));
    }
    format!("{n} playing. {}", out.join(" "))
}

fn tell(g: &mut Game, by: By, r: &Read) -> Done {
    let who = Game::typist(by)?;
    let to = g.meant(by, r)?;
    if to == who {
        return Err("That is you.".into());
    }
    if g.voice(to).is_some_and(|v| g.ext.talk.voices[v].away) {
        return Err(format!("{} is away right now.", g.known_as(to).0));
    }
    g.say_to(who, to, r.words());
    // Their own words come back to them, which is answer enough.
    Ok(String::new())
}

fn whereabouts(g: &mut Game, by: By, _: &Read) -> String {
    let now = &g.world.now;
    let season = now.title();
    let day = format!("Day {}, {}. Seed {}.", g.day, season.to_lowercase(), g.world.seed);
    match by {
        By::One(w) => format!("You are {}. {day}", g.spot_words(g.person(w).0.body.pos)),
        By::Server => format!("{}. {day}", g.world.name),
    }
}

fn mute(g: &mut Game, by: By, r: &Read) -> Done {
    let who = Game::typist(by)?;
    let other = g.meant(by, r)?;
    if other == who {
        return Err("That is you.".into());
    }
    let name = g.known_as(other).0;
    Ok(if g.mute(who, &name) {
        format!("You no longer see what {name} writes.")
    } else {
        format!("You see what {name} writes again.")
    })
}

fn rally(g: &mut Game, by: By, _: &Read) -> String {
    match by {
        By::One(w) => g.as_given(w, Cmd::Rally),
        By::Server => g.command(Cmd::Rally),
    }
    if g.ext.rally { "All Kin go home." } else { "The Kin go back to work." }.into()
}

fn come(g: &mut Game, by: By, r: &Read) -> Done {
    let who = Game::typist(by)?;
    let i = g.kin_named(r).ok_or("They have just left.")?;
    let (id, name) = (g.kin[i].id, first_name(&g.kin[i]));
    let mine = |g: &mut Game| g.as_person(who, |g| g.leads_now(id));
    let follows = |g: &Game| g.kin.iter().any(|k| k.id == id && k.follow);
    if follows(g) && !mine(g) {
        // They kept up with somebody else, and are let go of there first.
        g.as_given(who, Cmd::Follow(id));
    }
    if !follows(g) && g.kin.iter().filter(|k| k.follow).count() >= 3 {
        return Err("Only three Kin can follow at once.".into());
    }
    g.as_given(who, Cmd::Follow(id));
    Ok(if follows(g) { format!("{name} follows you.") } else { format!("{name} stops following you.") })
}

fn job(g: &mut Game, by: By, r: &Read) -> Done {
    let i = g.kin_named(r).ok_or("They have just left.")?;
    let role = r.args.iter().find_map(|a| if let Arg::Work(w) = a { Some(*w) } else { None });
    let role = role.ok_or("What work?")?;
    let (id, name) = (g.kin[i].id, first_name(&g.kin[i]));
    match by {
        By::One(w) => g.as_given(w, Cmd::SetRole(id, role)),
        By::Server => g.command(Cmd::SetRole(id, role)),
    }
    Ok(format!("{name} is a {} now. {}", role.label(), role.text()))
}

fn make(g: &mut Game, by: By, r: &Read) -> Done {
    let who = Game::typist(by)?;
    let id = thing(r)?;
    let want = upto(r.count().unwrap_or(1), MOST_MADE)?;
    let label = &item_def(id).label;
    let all = db().recipes.iter().enumerate().filter(|(_, r)| r.out == id);
    let times = |r: usize| want.div_ceil(db().recipes[r].n);
    // By hand, the first way that what is at hand allows.
    let hand: Vec<usize> = all.clone().filter(|(_, r)| r.at == Station::Hand).map(|(i, _)| i).collect();
    if let Some(&first) = hand.first() {
        let (made, short) = g.as_person(who, |g| {
            let can = |r: usize| {
                let r = &db().recipes[r];
                r.needs.iter().map(|(i, n)| g.have(*i) / n).min().unwrap_or(0)
            };
            let best = hand
                .iter()
                .copied()
                .max_by_key(|r| (can(*r).min(times(*r)), usize::MAX - r))
                .unwrap_or(first);
            let n = can(best).min(times(best));
            if n > 0 {
                g.command(Cmd::Craft(best, n));
                return (n * db().recipes[best].n, vec![]);
            }
            let needs = db().recipes[first].needs.iter().filter(|(i, n)| g.have(*i) < *n);
            (0, needs.map(|(i, n)| (*i, n - g.have(*i))).collect::<Vec<_>>())
        });
        if made == 0 {
            let short: Vec<String> =
                short.iter().map(|(i, n)| format!("{n} {}", many(&item_def(*i).label, *n))).collect();
            return Err(format!("For that you still need {}.", listed(&short)));
        }
        return Ok(format!("You made {made} {}.", many(label, made)));
    }
    let (i, rec) = all.min_by_key(|(_, r)| r.at).ok_or("Nobody can make that.")?;
    g.as_given(who, Cmd::Order(i, times(i) as i32));
    let n = times(i) * rec.n;
    Ok(format!("The Kin will make {n} {} at the {:?}.", many(label, n), rec.at))
}

/// The item a line names.
fn thing(r: &Read) -> Result<ItemId, String> {
    let id = |a: &Arg| if let Arg::Item(id) | Arg::Made(id) = a { Some(*id) } else { None };
    r.args.iter().find_map(id).ok_or_else(|| "What thing?".into())
}

// ---- the keeper --------------------------------------------------------------------------------

fn give(g: &mut Game, by: By, r: &Read) -> Done {
    let id = thing(r)?;
    let n = upto(r.count().unwrap_or(1), MOST_GIVEN)?;
    let who = g.up(by, r)?;
    let left = g.as_person(who, |g| {
        let (at, left) = (g.player.body.center(), g.player.bag.add(id, n));
        g.drop_item(at, id, left);
        g.fx.push(Fx::Got { id, n: n - left });
        g.fx_at(Sfx::Pickup, at);
        left
    });
    let rest = if left > 0 { " What did not fit lies on the ground." } else { "" };
    Ok(format!("{n} {} for {}.{rest}", many(&item_def(id).label, n), g.you(by, who)))
}

fn time(g: &mut Game, _: By, r: &Read) -> Done {
    let h = r.args.iter().find_map(|a| if let Arg::Hour(h) = a { Some(*h) } else { None });
    let h = h.ok_or("What hour?")?;
    let name = format!("{h:?}").to_lowercase();
    if g.hour_now(h) {
        return Err(format!("It is {name} already."));
    }
    g.move_on(h);
    Ok(format!("It is {name}, day {}.", g.day))
}

fn to_season(g: &mut Game, _: By, r: &Read) -> Done {
    let s = r.args.iter().find_map(|a| if let Arg::Season(s) = a { Some(*s) } else { None });
    let s = s.ok_or("Which season?")?;
    let name = s.def().name.to_lowercase();
    if g.world.now.season == s {
        return Err(format!("It is {name} already."));
    }
    // The middle of it, at the hour it is: the same clock as ever, set to another day of the year.
    let days = season::table().days;
    g.set_date((days * s as u32 + days / 2) as f32 + g.time);
    Ok(format!("It is {name}, day {} of {days}.", g.world.now.day))
}

fn weather(g: &mut Game, by: By, r: &Read) -> Done {
    use super::clime::Falls;
    let sky = r.args.iter().find_map(|a| if let Arg::Weather(s) = a { Some(*s) } else { None });
    let sky = sky.ok_or("What weather?")?;
    let x = if let By::One(w) = by { g.person(w).0.body.tile().0 } else { g.world.hearth.0 };
    let falls = g.world.falls(x);
    if sky == Sky::Snow && falls != Falls::Snow {
        let dunes = falls == Falls::Sand;
        let why = if dunes { "It never snows on the dunes." } else { "It is too warm for snow here." };
        return Err(format!("{why} Winter is cold: {} winter.", slashed(by, "season")));
    }
    let n = &mut g.ext.nature;
    // Whatever was there makes room, and the new weather is seen within a moment.
    (n.fog_day, n.mist) = (0, 0.0);
    let rain = match sky {
        Sky::Clear | Sky::Fog => 0.0,
        Sky::Rain | Sky::Snow => 0.6,
        Sky::Storm => 1.0,
    };
    n.sky = match sky {
        Sky::Clear | Sky::Fog => 0,
        Sky::Rain | Sky::Snow => 1,
        Sky::Storm => 2,
    };
    n.spell = if n.sky == 0 { 420.0 } else { 240.0 };
    n.weather.rain = if rain > 0.0 { n.weather.rain.max(rain * 0.5) } else { n.weather.rain.min(0.2) };
    let blow = if n.sky == 2 { 0.9 } else { 0.4 };
    n.wind_to = if n.wind_to < 0.0 { -blow } else { blow };
    if sky == Sky::Fog {
        n.mist = 240.0;
        n.weather.fog = n.weather.fog.max(0.3);
    } else {
        n.weather.fog = n.weather.fog.min(0.3);
    }
    Ok(match (sky, falls) {
        (Sky::Clear, _) => "The sky clears.",
        (Sky::Fog, _) => "Fog comes up.",
        (Sky::Storm, Falls::Snow) => "A blizzard is coming.",
        (Sky::Storm, _) => "A storm is coming.",
        (_, Falls::Sand) => "The wind brings sand.",
        (Sky::Rain, Falls::Snow) => "It is cold, so it snows.",
        (Sky::Rain, _) => "Rain is coming.",
        (Sky::Snow, _) => "Snow is coming.",
    }
    .into())
}

fn go(g: &mut Game, by: By, r: &Read) -> Done {
    let who = Game::typist(by)?;
    let spot = r.args.iter().find_map(|a| if let Arg::Place(s) = a { Some(*s) } else { None });
    let spot = spot.ok_or("Where?")?;
    let side = matches!(spot, Spot::East | Spot::West | Spot::Down);
    if !side && r.count().is_some() {
        return Err("Only east, west and down take a number.".into());
    }
    let p = g.person(who).0;
    if p.dead > 0.0 {
        return Err("You are down. Wait a moment.".into());
    }
    let (x, y) = p.body.tile();
    let far = upto(r.count().unwrap_or(100), FARTHEST)?;
    let tiles = (far as f32 / FATHOM).round() as i32;
    let open = y < g.world.surface_at(x) + UNDER;
    let seal = g.closed_below(y);
    let floor = if crate::sim::talk::broken("seal") { i32::MAX } else { seal.saturating_sub(SEAL_GAP) };
    let mut stopped = false;
    let to = match spot {
        Spot::Home => g.home_spot(),
        Spot::Surface => (x, i32::MIN),
        Spot::East | Spot::West => {
            let x = if spot == Spot::East { x.saturating_add(tiles) } else { x.saturating_sub(tiles) };
            (x, if open { i32::MIN } else { y })
        }
        Spot::Down => {
            let to = y.saturating_add(tiles);
            stopped = to >= floor;
            if stopped && y + 12 >= floor {
                return Err("A closed seal lies right below. Breaking it is up to you.".into());
            }
            (x, to.min(floor - 1))
        }
        Spot::By(v) => {
            let other = g.voiced(v)?;
            if other == who {
                return Err("That is you.".into());
            }
            g.person(other).0.body.tile()
        }
    };
    let up = to.1 == i32::MIN;
    g.wake_ground((to.0, if up { 0 } else { to.1 }), LAND_R);
    let to = if up { (to.0, g.world.surface_at(to.0) - 1) } else { to };
    let floor = if matches!(spot, Spot::By(_)) { i32::MAX } else { floor };
    let at = match g.footing(to, floor, up) {
        Some(p) => p,
        None => g.cut_room(to, floor).ok_or("There is no firm ground there.")?,
    };
    g.as_person(who, |g| g.command(Cmd::Travel(at.0, at.1)));
    let words = g.spot_words(g.person(who).0.body.pos);
    let seal = if stopped { " A closed seal lies below." } else { "" };
    Ok(format!("You are {words}.{seal}"))
}

fn heal(g: &mut Game, by: By, r: &Read) -> Done {
    let who = g.up(by, r)?;
    let id = g.known_as(who).1;
    g.as_person(who, |g| {
        (g.player.hp, g.player.breath) = (g.max_hp(), 1.0);
        let at = g.player.body.center();
        g.fx.push(Fx::Ring { at, r: 4.0, color: [0.7, 1.0, 0.7], ping: false });
        g.fx_at(Sfx::Welcome, at);
    });
    g.ext.nature.blind = 0.0;
    if g.ill(id).is_some() {
        g.ext.life.own_mut(id).ill = None;
    }
    let name = g.you(by, who);
    Ok(if name == "you" { "You are well again.".into() } else { format!("{name} is well again.") })
}

fn kin(g: &mut Game, by: By, r: &Read) -> Done {
    let n = upto(r.count().unwrap_or(1), MOST_KIN)?;
    let room = FULL_HOUSE.saturating_sub(g.kin.len() + g.ext.guests.len());
    if room == 0 {
        return Err("The colony is as full as it can be.".into());
    }
    let near = if let By::One(w) = by { g.person(w).0.body.tile() } else { g.world.hearth };
    let mut names = vec![];
    for i in 0..n.min(room as u32) as i32 {
        let side = if i % 2 == 0 { 1 } else { -1 };
        let at = g
            .footing((near.0 + side * (3 + i), near.1), i32::MAX, false)
            .ok_or("There is no room for them here.")?;
        let k = g.spawn_kin(vec2(at.0 as f32 + 0.5, at.1 as f32 + 1.0));
        let (id, day) = (g.kin[k].id, g.day);
        g.kin[k].joined = day;
        g.kin[k].remember(day, "I heard of the Kin and came to stay.");
        let name = g.kin[k].name.clone();
        g.tell(Tale::Newcomer, &name, "", "", 0);
        g.arrive_after(id, super::arrive::Style::Pod, i as f32 * 0.3);
        names.push(short(&name).to_string());
    }
    Ok(format!("{} joined the Kin.", listed(&names)))
}

fn spawn(g: &mut Game, by: By, r: &Read) -> Done {
    let who = Game::typist(by)?;
    let kind = r.args.iter().find_map(|a| if let Arg::Creature(k) = a { Some(*k) } else { None });
    let kind = kind.ok_or("What creature?")?;
    let n = upto(r.count().unwrap_or(1), MOST_BEASTS)?;
    let d = &db().creatures[kind as usize];
    if g.mobs.len() + n as usize > CROWD {
        return Err("There are too many creatures about already.".into());
    }
    let (at, side) = (g.person(who).0.body.tile(), i32::from(g.person(who).0.facing));
    let mut came = 0;
    for i in 0..n as i32 {
        let Some(at) = g.den(kind, at, side, i) else { continue };
        g.spawn_mob(kind, at, false);
        g.fx.push(Fx::Burst { at, color: [240, 226, 200], n: 12, up: 2.0 });
        came += 1;
    }
    if came == 0 {
        let why = if d.ai == Ai::Swim {
            "There is no water for that here."
        } else {
            "There is no room for that here."
        };
        return Err(why.into());
    }
    let label = d.label.trim_start_matches("The ");
    Ok(format!("{came} {} close by.", many(label, came)))
}

fn calm(g: &mut Game, by: By, _: &Read) -> Done {
    let around: Vec<Vec2> = match by {
        By::One(w) => vec![g.person(w).0.body.center()],
        By::Server => g.players(),
    };
    let raid = g.ext.raid.take().is_some();
    let tide = g.tide.take().is_some();
    let siege = g.siege.is_some();
    if raid {
        // What the thieves had in their sacks goes back.
        let Ext { loot, .. } = &mut g.ext;
        for (_, id, n) in std::mem::take(loot) {
            g.stores.add(id, n);
        }
        g.ext.raid_at = None;
    }
    // The key that was set is lost with the attempt, as when the shrine falls.
    g.fail_siege("Somebody called it off, and the key slipped out.");
    let near = |c: Vec2| around.iter().any(|a| a.distance(c) < CALM_R);
    let gone: Vec<Vec2> = g
        .mobs
        .iter()
        .filter(|m| m.raider || hostile(m) && near(m.body.center()))
        .map(|m| m.body.center())
        .collect();
    g.mobs.retain(|m| !(m.raider || hostile(m) && near(m.body.center())));
    for at in &gone {
        g.fx.push(Fx::Burst { at: *at, color: [190, 220, 255], n: 10, up: 2.0 });
    }
    let home = tile_center(g.world.hearth.0, g.world.hearth.1);
    let mut up = false;
    for k in &mut g.kin {
        let c = k.body.center();
        if k.downed > 0.0 && (near(c) || raid && c.distance(home) < CALM_R) {
            k.downed = 0.0;
            k.hp = k.max_hp() * 0.25;
            up = true;
        }
        k.reset_task();
    }
    if raid || tide || siege || up || !gone.is_empty() {
        Ok("All is quiet.".into())
    } else {
        Err("It is quiet already.".into())
    }
}

fn kick(g: &mut Game, by: By, r: &Read) -> Done {
    let who = g.meant(by, r)?;
    if by == By::One(who) {
        return Err("That is you.".into());
    }
    let peer = who.map(|i| g.ext.guests[i].peer);
    g.ext.talk.asks.push(Ask::Kick(peer));
    Ok(format!("{} was sent away.", g.known_as(who).0))
}

// ---- the server's console ----------------------------------------------------------------------

/// The server keeps the list and answers itself.
fn keeper(g: &mut Game, _: By, r: &Read) -> String {
    let on = r.args.iter().find_map(|a| if let Arg::Switch(on) = a { Some(*on) } else { None });
    g.ext.talk.asks.push(Ask::Keeper { name: r.words().into(), on: on.unwrap_or(true) });
    String::new()
}
fn say(g: &mut Game, _: By, r: &Read) -> String {
    g.announce(r.words());
    String::new()
}
fn save(g: &mut Game, _: By, _: &Read) -> String {
    g.ext.talk.asks.push(Ask::Save);
    String::new()
}
fn stop(g: &mut Game, _: By, _: &Read) -> String {
    g.ext.talk.asks.push(Ask::Stop);
    String::new()
}

#[cfg(test)]
mod tests {
    use super::super::ails::Ill;
    use super::super::body::DT;
    use super::super::db::{creature, item};
    use super::super::director::Tide;
    use super::super::kin::Role;
    use super::super::player::Input;
    use super::super::rng::Rng;
    use super::super::siege::Siege;
    use super::super::talk::{shared, told};
    use super::super::waters::Kind as Waters;
    use super::super::{save, worldgen};
    use super::*;

    const ME: By = By::One(None);

    fn ask(g: &mut Game, line: &str) -> String {
        g.obey(ME, line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }
    fn no(g: &mut Game, line: &str) -> String {
        g.obey(ME, line).expect_err(line)
    }
    /// A world where nobody comes to fight.
    fn quiet(seed: u64) -> Game {
        let mut g = Game::new(seed);
        (g.next_tide, g.ext.next_raid) = (99_999, 99_999);
        g.mobs.clear();
        g.fx.clear();
        g
    }
    fn wait(g: &mut Game, secs: f32) {
        for _ in 0..(secs / DT) as u32 {
            g.mobs.clear();
            g.step(&Input::default());
            g.fx.clear();
        }
    }

    #[test]
    fn every_row_has_its_function_and_nobody_else_gets_at_it() {
        assert!(DO.iter().map(|d| d.0).eq(table().rows.iter().map(|r| r.word.as_str())));
        // Ada plays here and is no keeper: whatever they type, the world stays as it was.
        let mut g = shared(&["Cem", "Ada", "Bram"]);
        let was = save::encode(&g);
        for r in &table().rows {
            let says = match r.who {
                May::Anyone => continue,
                May::Keeper => "Only a keeper of this world can do that.",
                May::Server => "That is typed at the server itself.",
            };
            for w in std::iter::once(&r.word).chain(&r.also) {
                let line = r.say.replacen(&r.word, w, 1);
                assert_eq!(g.obey(By::One(Some(0)), &line), Err(says.into()), "{line}");
                if r.who == May::Server {
                    assert_eq!(g.obey(ME, &line), Err(says.into()), "{line}, by a keeper");
                }
            }
        }
        g.guest_command(0, Cmd::Say("/give torch 10".into()));
        assert_eq!(told(&mut g), ["Ada ! Only a keeper of this world can do that."]);
        assert!(save::encode(&g) == was, "nothing happened");
        assert!(g.ext.talk.asks.is_empty() && !g.ext.talk.used);
        // Once they are a keeper it works, for themselves and for others, and the log has it.
        g.ext.talk.voices[1].keeper = true;
        let had = |g: &Game, w: Option<usize>| g.person(w).0.bag.count(item::TORCH);
        let (ada, cem) = (had(&g, Some(0)), had(&g, None));
        g.guest_command(0, Cmd::Say("/give torch 10".into()));
        g.guest_command(0, Cmd::Say("/give torch 5 cem".into()));
        assert_eq!(told(&mut g), ["Ada = 10 Torches for you.", "Ada = 5 Torches for Cem."]);
        assert_eq!((had(&g, Some(0)), had(&g, None)), (ada + 10, cem + 5));
        assert!(g.ext.talk.used);
        assert_eq!(g.ext.talk.asks[0], Ask::Note("Ada: /give torch 10".into()));
        g.ext.talk.asks.clear();
        g.guest_command(0, Cmd::Say("/kick bram".into()));
        assert_eq!(told(&mut g), ["Ada = Bram was sent away."]);
        assert_eq!(g.ext.talk.asks[0], Ask::Kick(Some(2)));
    }

    #[test]
    fn things_are_given_and_nothing_is_lost() {
        let mut g = quiet(7);
        let had = g.player.bag.count(item::STONE);
        assert_eq!(ask(&mut g, "/give cop pick"), "1 Copper Pick for you.");
        assert_eq!(g.player.bag.count(item::PICK_COPPER), 1);
        let mut said = String::new();
        // Forty slots of 999 and no more.
        for _ in 0..41 {
            said = ask(&mut g, "/give stone 999");
        }
        assert_eq!(said, "999 Stone for you. What did not fit lies on the ground.");
        let lies: u32 = g.drops.iter().filter(|d| d.id == item::STONE).map(|d| d.n).sum();
        assert_eq!(g.player.bag.count(item::STONE) + lies, had + 41 * 999);
        assert_eq!(no(&mut g, "/give torch 1000"), "999 at once are the most.");
        assert_eq!(no(&mut g, "/give torch 99999999999999999999"), "999 at once are the most.");
        assert_eq!(no(&mut g, "/give torch 0"), "None at all is easy.");
        // Everything there is, by its name.
        let mut g = quiet(7);
        for d in &db().items {
            let said = ask(&mut g, &format!("/give {}", d.label));
            assert!(said.starts_with(&format!("1 {} for you.", d.label)), "{said}");
        }
        wait(&mut g, 1.0);
        g.player.dead = 2.0;
        assert_eq!(no(&mut g, "/give torch"), "You are down. Wait a moment.");
    }

    #[test]
    fn the_clock_only_goes_on() {
        let mut g = quiet(7);
        for h in ["night", "dawn", "noon", "dusk", "night", "noon", "dawn", "dusk", "noon"] {
            let was = g.day as f32 + g.time;
            let said = ask(&mut g, &format!("/time {h}"));
            assert_eq!(said, format!("It is {h}, day {}.", g.day));
            let now = g.day as f32 + g.time;
            assert!(now > was && now < was + 1.0, "{h}: from {was} to {now}");
            assert_eq!(no(&mut g, &format!("/time {h}")), format!("It is {h} already."));
            wait(&mut g, 1.0);
            let then = g.day as f32 + g.time;
            assert!(then > now && then < now + 0.01, "{h}: it runs on as ever");
        }
        // What was due in a night that is skipped comes in the next one, and after that as ever.
        g.next_tide = g.day;
        ask(&mut g, "/time night");
        ask(&mut g, "/time noon");
        assert!(g.tide.is_none());
        ask(&mut g, "/time night");
        wait(&mut g, 1.0);
        assert!(g.tide.is_some() && g.next_tide > g.day);
        // Dusk comes with its warnings.
        ask(&mut g, "/calm");
        ask(&mut g, "/time noon");
        g.next_tide = g.day;
        ask(&mut g, "/time dusk");
        let mut warned = false;
        for _ in 0..(20.0 / DT) as u32 {
            g.step(&Input::default());
            warned |=
                g.fx.iter()
                    .any(|f| matches!(f, Fx::Toast { title, .. } if title == "The Hush rises tonight"));
            g.fx.clear();
        }
        assert!(warned, "at {} of {}", g.time, g.night_start());
    }

    #[test]
    fn the_year_goes_to_its_seasons() {
        let mut g = quiet(7);
        ask(&mut g, "/time noon");
        for s in ["winter", "spring", "summer", "autumn"] {
            let (day, time) = (g.day, g.time);
            let said = ask(&mut g, &format!("/season {s}"));
            assert!(said.starts_with(&format!("It is {s}, day ")), "{said}");
            let named = |g: &Game| g.world.now.season.def().name.to_lowercase();
            assert_eq!(named(&g), s);
            assert!(g.day == day && (g.time - time).abs() < 1e-3, "the day and the hour stay");
            assert_eq!(no(&mut g, &format!("/season {s}")), format!("It is {s} already."));
            // The same clock goes on from there, also over a save.
            g = save::decode(&save::encode(&g)).expect("reads back");
            wait(&mut g, 1.0);
            assert_eq!(named(&g), s);
        }
    }

    #[test]
    fn the_weather_is_as_told() {
        let seed = (1..99).find(|s| worldgen::preview(*s).climate == 0).expect("the green woods");
        let mut g = quiet(seed);
        ask(&mut g, "/season summer");
        ask(&mut g, "/time noon");
        assert_eq!(ask(&mut g, "/weather rain"), "Rain is coming.");
        wait(&mut g, 15.0);
        assert!(g.ext.nature.weather.rain > 0.5 && !g.ext.nature.weather.storm);
        assert_eq!(ask(&mut g, "/weather storm"), "A storm is coming.");
        wait(&mut g, 15.0);
        assert!(g.ext.nature.weather.rain > 0.9 && g.ext.nature.weather.storm);
        assert_eq!(ask(&mut g, "/weather clear"), "The sky clears.");
        wait(&mut g, 15.0);
        assert!(g.ext.nature.weather.rain < 0.05, "{:?}", g.ext.nature.weather);
        assert_eq!(ask(&mut g, "/weather fog"), "Fog comes up.");
        wait(&mut g, 20.0);
        assert!(g.ext.nature.weather.fog > 0.7);
        wait(&mut g, 200.0);
        assert!(g.ext.nature.weather.fog > 0.7, "a few minutes");
        wait(&mut g, 80.0);
        assert!(g.ext.nature.weather.fog < 0.2, "and then it goes");
        assert_eq!(
            no(&mut g, "/weather snow"),
            "It is too warm for snow here. Winter is cold: /season winter."
        );
        ask(&mut g, "/season winter");
        assert_eq!(ask(&mut g, "/weather snow"), "Snow is coming.");
        assert_eq!(ask(&mut g, "/weather rain"), "It is cold, so it snows.");
        assert_eq!(ask(&mut g, "/weather storm"), "A blizzard is coming.");
    }

    /// Dry, on firm ground, with room to stand, and well a moment later.
    fn landed(g: &mut Game, line: &str) {
        let at = g.player.body.pos;
        let (x, y) = g.player.body.tile();
        assert!(g.player.body.fits(&g.world), "{line}: stuck at {at}");
        assert_eq!(g.world.liquid(x, y).0, 0, "{line}: wet at {at}");
        let hp = g.player.hp;
        wait(g, 1.5);
        assert!(
            g.player.dead <= 0.0 && g.player.hp > hp - 0.5,
            "{line}: hurt at {at}, {hp} to {}",
            g.player.hp
        );
        assert!(g.player.body.pos.distance(at) < 1.6, "{line}: from {at} to {}", g.player.body.pos);
    }

    #[test]
    fn one_lands_safely_anywhere_and_never_past_a_closed_seal() {
        let mut r = Rng::new(5);
        let (mut n, mut stopped) = (0, 0);
        for seed in [7, 11, 23, 40] {
            let mut g = quiet(seed);
            for step in 0..40 {
                // Later with some seals open: deeper ground, and the next closed one.
                g.opened = vec![true; step / 8];
                let far = if r.chance(0.2) { r.int(900, 9999) } else { r.int(1, 700) };
                let line = match r.int(0, 8) {
                    0 => "/go home".to_string(),
                    1 => "/go surface".into(),
                    2 | 3 => format!("/go east {far}"),
                    4 | 5 => format!("/go west {far}"),
                    _ => format!("/go down {far}"),
                };
                let next = g.closed_below(g.player.body.tile().1);
                match g.obey(ME, &line) {
                    Ok(said) => {
                        assert!(g.player.body.tile().1 < next, "{line} went past the seal at {next}");
                        assert!(said.starts_with("You are "), "{said}");
                        stopped += i32::from(said.ends_with("A closed seal lies below."));
                        landed(&mut g, &format!("{line} (seed {seed}, {step})"));
                        n += 1;
                    }
                    Err(e) => {
                        assert_eq!(e, "A closed seal lies right below. Breaking it is up to you.", "{line}");
                        stopped += 1;
                    }
                }
            }
        }
        println!("{n} landings, {stopped} times at a closed seal");
        assert!(n > 120 && stopped > 4);
    }

    #[test]
    fn places_are_where_they_are_called() {
        let mut g = quiet(7);
        let (hx, _) = g.world.hearth;
        assert!(ask(&mut g, "/go east 300").contains("on the surface, "));
        let x = g.player.body.tile().0;
        assert!((x - hx - 200).abs() <= 12, "300 fathoms are 200 tiles: {}", x - hx);
        ask(&mut g, "/go west 300");
        assert!((g.player.body.tile().0 - hx).abs() <= 24);
        let was = g.world.depth_m(g.player.body.pos.y);
        let said = ask(&mut g, "/go down 90");
        assert!(said.contains(" fathoms down"), "{said}");
        assert!((g.world.depth_m(g.player.body.pos.y) - was - 90).abs() < 40);
        // Away from home, where the surface is called by its own name.
        ask(&mut g, "/go east 600");
        let x = g.player.body.tile().0;
        let said = ask(&mut g, "/go surface");
        assert!(said.contains("on the surface"), "{said}");
        assert!((g.player.body.tile().0 - x).abs() <= LAND_R);
        assert_eq!(ask(&mut g, "/go home"), "You are at home.");
        assert_eq!(no(&mut g, "/go home 5"), "Only east, west and down take a number.");
        assert_eq!(ask(&mut g, "/where").split('.').next(), Some("You are at home"));
        // To somebody, wherever they are, and they do not move.
        let mut g = shared(&["Cem", "Ada"]);
        ask(&mut g, "/go east 400");
        let cem = g.player.body.pos;
        g.ext.talk.voices[1].keeper = true;
        g.obey(By::One(Some(0)), "/go cem").expect("to Cem");
        assert!(g.ext.guests[0].player.body.pos.distance(cem) < 3.0 && g.player.body.pos == cem);
        assert_eq!(g.obey(By::One(Some(0)), "/go ada"), Err("That is you.".into()));
    }

    #[test]
    fn people_get_well() {
        let mut g = shared(&["Cem", "Ada"]);
        let id = g.ext.guests[0].me.as_ref().unwrap().id;
        g.ext.guests[0].player.hp = 3.0;
        g.ext.life.own_mut(id).ill = Some(Ill { sev: 60, ..Ill::default() });
        assert_eq!(ask(&mut g, "/heal ada"), "Ada is well again.");
        let (p, most) = g.person(Some(0));
        assert!((p.hp - most).abs() < 1e-3 && g.ill(id).is_none());
        g.player.hp = 1.0;
        assert_eq!(ask(&mut g, "/heal"), "You are well again.");
        assert!((g.player.hp - g.max_hp()).abs() < 1e-3);
        g.ext.guests[0].player.dead = 3.0;
        assert_eq!(no(&mut g, "/heal ada"), "Ada is down. Wait a moment.");
    }

    #[test]
    fn new_kin_come_to_stay() {
        let mut g = quiet(7);
        let was: Vec<u32> = g.kin.iter().map(|k| k.id).collect();
        let said = ask(&mut g, "/kin 3");
        assert!(said.ends_with(" joined the Kin.") && said.matches(',').count() == 1, "{said}");
        assert_eq!(g.kin.len(), was.len() + 3);
        wait(&mut g, 8.0);
        for k in g.kin.iter().filter(|k| !was.contains(&k.id)) {
            assert!(k.downed <= 0.0 && k.hp > k.max_hp() - 1.0 && k.body.fits(&g.world), "{}", k.name);
        }
        let ids: std::collections::HashSet<u32> = g.kin.iter().map(|k| k.id).collect();
        assert_eq!(ids.len(), g.kin.len(), "everybody is somebody");
        assert_eq!(no(&mut g, "/kin 11"), "10 at once are the most.");
        while g.kin.len() < FULL_HOUSE {
            ask(&mut g, "/kin 10");
        }
        assert_eq!(no(&mut g, "/kin"), "The colony is as full as it can be.");
        wait(&mut g, 3.0);
    }

    #[test]
    fn every_creature_can_come() {
        let seed = (1..99).find(|s| worldgen::preview(*s).climate == 0).expect("the green woods");
        let mut g = quiet(seed);
        let h = g.world.hearth.0;
        let ponds = g.world.waters_near(h - 130, h + 130);
        let pond = ponds.into_iter().find(|k| k.kind == Waters::Pond).expect("a pond near home");
        let mut came = 0;
        for (kind, d) in db().creatures.iter().enumerate() {
            let line = format!("/spawn {}", d.label);
            let line = if d.ai == Ai::Tether { format!("{line} 1") } else { format!("{line} 3") };
            if d.ai == Ai::Swim {
                let bank = vec2((pond.x - pond.half - 2) as f32 + 0.5, (pond.level - 1) as f32);
                g.player.teleport(bank);
            } else {
                ask(&mut g, "/go home");
                if d.ai == Ai::Tether {
                    // These hang from a roof.
                    ask(&mut g, "/go down 60");
                }
            }
            g.mobs.clear();
            g.player.hp = g.max_hp();
            match g.obey(ME, &line) {
                Ok(said) => {
                    let n = g.mobs.iter().filter(|m| m.kind == kind as u16).count();
                    assert!(
                        n > 0
                            && said
                                == format!(
                                    "{n} {} close by.",
                                    many(d.label.trim_start_matches("The "), n as u32)
                                ),
                        "{said}"
                    );
                    assert!(g.mobs.iter().all(|m| m.body.fits(&g.world) || d.ai == Ai::Burrow), "{line}");
                    came += 1;
                    for _ in 0..90 {
                        g.step(&Input::default());
                        g.fx.clear();
                    }
                    assert!(g.player.dead <= 0.0, "{line}: a moment to look at it");
                }
                Err(e) if e.starts_with("No creature") => {
                    let kept = matches!(d.ai, Ai::Warden | Ai::Giant) || d.name == "madam_snuff";
                    assert!(kept, "{line}: {e}");
                }
                Err(e) => panic!("{line}: {e}"),
            }
        }
        println!("{came} of {} creatures came", db().creatures.len());
        g.mobs.clear();
        ask(&mut g, "/go home");
        assert_eq!(no(&mut g, "/spawn woolback 21"), "20 at once are the most.");
        while g.mobs.len() + 20 <= CROWD {
            ask(&mut g, "/spawn woolback 20");
        }
        assert_eq!(no(&mut g, "/spawn woolback 20"), "There are too many creatures about already.");
    }

    #[test]
    fn a_raid_a_tide_and_a_fight_can_be_ended() {
        let mut g = quiet(7);
        assert_eq!(no(&mut g, "/calm"), "It is quiet already.");
        g.begin_raid();
        assert!(g.ext.raid.is_some() && !g.mobs.is_empty());
        g.ext.loot.push((g.mobs[0].id, item::WOOD, 5));
        let wood = g.stores.get(item::WOOD);
        assert_eq!(ask(&mut g, "/calm"), "All is quiet.");
        assert!(g.ext.raid.is_none() && g.mobs.is_empty() && g.ext.raid_at.is_none());
        assert_eq!((g.stores.get(item::WOOD), g.ext.loot.len()), (wood + 5, 0), "what they took is back");
        g.tide = Some(Tide { left: 75.0, wave: 2.0, power: 2, harm: 0.0 });
        let shrine = g.world.hearth;
        g.siege = Some(Siege {
            shrine,
            index: 0,
            progress: 0.0,
            strokes: 0,
            need: 5,
            wave_t: 3.0,
            warden: None,
            muffled: false,
            t: 0.0,
        });
        assert_eq!(ask(&mut g, "/calm"), "All is quiet.");
        assert!(g.tide.is_none() && g.siege.is_none() && g.opened.iter().all(|o| !o), "and no seal broke");
        // Only what fights goes.
        ask(&mut g, "/spawn dimmer 2");
        ask(&mut g, "/spawn woolback 2");
        g.kin[0].downed = 20.0;
        g.kin[0].hp = 0.0;
        assert_eq!(ask(&mut g, "/calm"), "All is quiet.");
        assert!(g.mobs.len() == 2 && g.mobs.iter().all(|m| m.kind == creature("woolback")));
        assert!(g.kin[0].downed <= 0.0 && g.kin[0].hp > 0.0);
        for _ in 0..120 {
            g.step(&Input::default());
        }
        assert!(g.ext.raid.is_none() && g.tide.is_none());
    }

    #[test]
    fn things_are_made_by_hand_or_ordered() {
        let mut g = quiet(7);
        // Away from the Stores there is only what is in the pack.
        ask(&mut g, "/go east 300");
        g.player.bag.0.iter_mut().for_each(|s| *s = None);
        let torch = db().recipes.iter().position(|r| r.out == item::TORCH && r.at == Station::Hand).unwrap();
        let rec = &db().recipes[torch];
        for (i, n) in &rec.needs {
            g.player.bag.add(*i, n * 3);
        }
        let said = ask(&mut g, "/make torch 2");
        assert_eq!(said, format!("You made {} {}.", 2u32.div_ceil(rec.n) * rec.n, "Torches"));
        let said = ask(&mut g, "/make torch 99");
        assert!(said.starts_with("You made "), "as many as there is enough for: {said}");
        assert_eq!(g.player.bag.count(item::TORCH), 3 * rec.n);
        let said = no(&mut g, "/make torch 5");
        assert!(said.starts_with("For that you still need "), "{said}");
        // What needs a workshop goes to the Kin.
        let pick = db().recipes.iter().position(|r| r.out == item::PICK_COPPER).unwrap();
        g.stats.crafted.push(item::PICK_COPPER);
        let at = db().recipes[pick].at;
        assert_eq!(
            ask(&mut g, "/make copper pick 2"),
            format!("The Kin will make 2 Copper Picks at the {at:?}.")
        );
        assert_eq!(g.ext.work, [(pick as u16, 2)]);
        // It is nobody's place to know of things nobody here has seen.
        assert!(no(&mut g, "/make hushsteel").contains("called hushsteel."));
        assert!(!g.ext.talk.used || g.ext.talk.voices.is_empty());
    }

    #[test]
    fn kin_are_told_by_name() {
        let mut g = shared(&["Cem", "Ada"]);
        let (id, name) = (g.kin[0].id, first_name(&g.kin[0]));
        let ada = By::One(Some(0));
        let said = g.obey(ada, &format!("/job {name} digger")).unwrap();
        assert!(
            said.starts_with(&format!("{name} is a Digger now.")) && g.kin[0].role == Role::Digger,
            "{said}"
        );
        let come = format!("/come {name}");
        assert_eq!(g.obey(ada, &come), Ok(format!("{name} follows you.")));
        g.as_person(Some(0), |g| assert!(g.leads_now(id)));
        // Somebody else calls them: they go over.
        assert_eq!(ask(&mut g, &come), format!("{name} follows you."));
        g.as_person(None, |g| assert!(g.leads_now(id)));
        assert_eq!(ask(&mut g, &come), format!("{name} stops following you."));
        assert!(g.kin.iter().all(|k| !k.follow));
        assert_eq!(g.obey(ada, "/rally"), Ok("All Kin go home.".into()));
        assert!(g.ext.rally);
        assert_eq!(ask(&mut g, "/rally"), "The Kin go back to work.");
    }

    #[test]
    fn the_console_does_what_a_keeper_can() {
        let mut g = shared(&["Cem", "Ada"]);
        let ok = |g: &mut Game, l: &str| g.console(l).unwrap_or_else(|e| panic!("{l}: {e}"));
        assert_eq!(ok(&mut g, "list"), "2 playing. Cem, keeper: at home. Ada: at home.");
        let had = g.ext.guests[0].player.bag.count(item::TORCH);
        assert_eq!(ok(&mut g, "give torch 5 ada"), "5 Torches for Ada.");
        assert_eq!(g.ext.guests[0].player.bag.count(item::TORCH), had + 5);
        assert_eq!(ok(&mut g, "/give torch 5 cem"), "5 Torches for Cem.");
        assert_eq!(g.console("give torch 5"), Err("Name a player. Like this: give torch 10 Ada".into()));
        assert!(ok(&mut g, "time night").starts_with("It is night, day "));
        assert!(ok(&mut g, "help").starts_with("help who tell "));
        assert_eq!(
            ok(&mut g, "help keeper"),
            "keeper who [on or off]: Lets a player use every command, or takes it back. Like this: keeper Ada on"
        );
        for alone in ["tell ada hi", "go east", "mute ada", "spawn dimmer", "make torch"] {
            assert_eq!(g.console(alone), Err("Only somebody who plays can do that.".into()), "{alone}");
        }
        assert_eq!(ok(&mut g, "  "), "");
        g.ext.talk.asks.clear();
        for l in ["kick cem", "keeper Dora Lee", "keeper ada off", "save", "stop"] {
            ok(&mut g, l);
        }
        let keeper = |name: &str, on: bool| Ask::Keeper { name: name.into(), on };
        let want = [Ask::Kick(None), keeper("Dora Lee", true), keeper("ada", false), Ask::Save, Ask::Stop];
        assert_eq!(g.ext.talk.asks, want);
        // With nobody in it still answers.
        g.ext.talk.voices.clear();
        assert_eq!(g.console("who"), Ok("Nobody is playing.".into()));
    }

    #[test]
    fn help_tells_what_one_may_do() {
        let mut g = shared(&["Cem", "Ada"]);
        let all = ask(&mut g, "/help");
        assert!(
            all.contains("/give") && !all.contains("/keeper") && all.ends_with("/help give tells about one.")
        );
        let some = g.obey(By::One(Some(0)), "/help").unwrap();
        assert!(some.contains("/tell") && !some.contains("/give /"), "{some}");
        assert_eq!(
            ask(&mut g, "/help give"),
            "/give what [how many] [who]: Puts a thing in a pack. Like this: /give torch 10"
        );
        assert_eq!(ask(&mut g, "/who"), "2 playing. Cem (you), keeper: at home. Ada: at home.");
        let mut g = quiet(7);
        assert_eq!(ask(&mut g, "/who"), "You play alone, at home.");
    }
}
