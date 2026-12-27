//! The Almanac (L): the game's own wiki. Every answer is here, worked out from the same data the
//! rules use, so nobody has to leave the game to find out how something works.
use super::hud::{forecast, item_tip, next_season, season_icon};
use super::lang::Lang;
use super::lore::{self, CATS, PLACE_KINDS, category, place_color, place_text, sources};
use super::menu::CONTROLS;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, Rgb, TEAL, WARN, rect};
use super::screens::Panels;
use crate::gfx::renderer::Look;
use crate::sim::db::{Ai, BiomeId, CreatureDef, ItemId, ItemKind, Trick, When, db, item_def};
use crate::sim::game::Game;
use crate::sim::season::{Season, table};
use crate::sim::words::{self, May};
use crate::sim::world::PlaceKind;
use glam::Vec2;
use std::fmt::Write as _;

pub const PAGES: [&str; 8] = [
    "Getting Started",
    "Items",
    "Creatures",
    "Places",
    "Dangers",
    "The Year",
    "Chat and commands",
    "Controls",
];

const START: [(&str, &str); 25] = [
    (
        "How do I make a workbench?",
        "Hold the left mouse button on a tree: bare hands are enough for the first Wood. Open the Pack (C). 1 Wood makes 2 Planks, by hand. 12 Planks and 4 Wood make a Workbench. Choose it on the hotbar and click the ground near the campfire, then stand close to it to make a Wooden Pick. The Next step card in the Pack always shows what to do now.",
    ),
    (
        "How do I get more people?",
        "Reach goals to earn renown. Each new level of renown brings someone new, as long as a bed is free in a room. The Kin panel (K) shows who is on the road, and the top right shows the next goals. Silk Cocoons deep underground hold people to cut free with E.",
    ),
    (
        "When do the villains come, and what do they do?",
        "The Dimmers, thieves who hate light, first raid on the afternoon of Day 2 and then about every 3 days. They run to the Stores, grab what they can and flee. Kill a thief to get its loot back. Madam Snuff leads every third raid from the fourth on. The Hush rises on night 3 and every 4th night after: shadows that come for your homes and drain colour. The top-right corner always says when the next of each comes.",
    ),
    (
        "How do I command the Kin?",
        "Press K. Each Kin has five jobs: Dig, Build, Farm, Cook and Wood. Click a job to raise it from off to low, normal and high. Right-click lowers it. A role sets them all at once, and Guards patrol instead. Mark digging and building with B. Hold a tool, weapon or garb and click Give to hand it over. Follow brings up to three along. Lead lets you steer one yourself. Rally calls everyone home.",
    ),
    (
        "Where do I find things?",
        "Every recipe in the Pack lists what is missing and where each part comes from. The Items page here knows every item: how to get it and what it is for. Press Q underground: ore answers your Call and glows.",
    ),
    (
        "How do I blow things up?",
        "Make TNT at the Forge and put it where you want a hole. Lay Fuse away from it, stand at the far end and press E with a Lighter or a Torch in your pack. Lit TNT goes off after 3 seconds. It breaks everything within 5 blocks, also homes, beds and chests, and it lights other TNT. Stone and ore you could dig yourself drop. Only seals, shrines and the first campfire stay. The Kin run when TNT is lit. Dig it out in time and nothing happens. A Bomb is the small one you throw.",
    ),
    (
        "How do machines work?",
        "A signal starts at a Lever, a Pressure Plate, a Sound Sensor that hears a noise or a Day Sensor by day. Wire carries it. It opens doors, lights Signal Lamps, runs Drills, stops Belts and sets off TNT. An Inverter turns a signal round, so quiet becomes a signal. Point at a Belt, Drill or Inverter and press E to turn it. A Drill sends what it digs out behind it. Put a Belt there and a Hopper at the end, and the stone goes to the Stores by itself.",
    ),
    (
        "How do I mix things?",
        "Make a Mixing Table at the Forge. Hold something and press E to put it on, then do the same with a second thing. If they fit they become something new. If not, both come off again and nothing is lost. Try fire, salt, gears and thorns on what you fight and dig with. Things that fall on the table from a Belt are mixed too.",
    ),
    (
        "How do I travel fast?",
        "Portals come in pairs. Put one at home and one far away, and press E to go through. Your company comes along. Portals of the same colour are joined. Hold Quartz and press E to change the colour. What a Belt drops into one comes out at the other.",
    ),
    (
        "Homes and rooms",
        "Build a home anywhere, on the hill or deep in the mountain. A room needs walls, a floor and a roof, a door, ladder or platform as the way in, and a light. Its furniture names it: a bed makes a Bedroom, a Kitchen a Kitchen, a Workbench, Forge or Loom a Workshop, a Store Chest a Storeroom, a table a Hall. Each kind helps, and size, light and nice things make it better. Press B to see your rooms. Each Kin takes a bed in a room as their home, and Kin who live deep work deep. Press E on a bed to make it yours. Any other bed you put down is free for whoever needs one, and somebody far from home sleeps in the nearest free one.",
    ),
    (
        "Renown and perks",
        "Goals bring renown. Each level brings a newcomer, room for one more Kin, and a choice of three perks. A perk taken again goes up a rank, and each rank adds a little less than the one before. Goals and levels never run out. When the colony is as big as it can be, a level brings goods instead of a newcomer. Press T for the Colony panel.",
    ),
    (
        "What do the Kin do on their own?",
        "They dig or raise simple rooms when beds are missing, then a storeroom and a hall. The Workbench, Forge, Kitchen and Loom are yours to build. The Kin find them wherever they stand and make what they need there. They work into the night and sleep when they are tired or have nothing to do. What they plan to dig has a small grey dot, not a frame like your marks, and you can clear it. They dig small mines for stone close to home, lay paths of platforms where a cliff shuts them in, light the way near home, carry for a digger with full pockets and tend the hurt. When you left one underground, they look around there. The Kin panel (K) says why each one does what they do. In the Colony panel (T), under Plans, you can switch building and expeditions off.",
    ),
    (
        "Expeditions",
        "With five Kin and food for five days in the Stores, two or three go out on a quiet morning, and only with an aim: ore the Stores are short of, a place somebody found, or land nobody has seen. When one of their own is lost, two or more go to fetch them at any hour that leaves time before dark. They take food and torches, light the way, and bring back ore and news. Without six torches in the Stores they only go over the hills. They turn back when hurt, hungry, full or late. They never pass a closed seal and never go deeper than their pick is good for. Rally calls them home at once.",
    ),
    (
        "Seals",
        "A seal of stillstone shuts each layer below the first. Make its key at the Forge from the riches of the layer above, set it in the shrine, and hold the shrine while the Hush and a Warden come. Kin who follow you help you hold it. Then the seal breaks. Under the last one the Below opens.",
    ),
    (
        "The Below",
        "There is no bottom. Under the last seal lies one stratum after another, each with its own stone, ore, creatures and a rule or two of its own. The rule shows when you enter. Every fourth stratum ends at a gate: make its key from what the strata above hold, and beat its Warden. Everyone grows a little tougher with each gate. Creatures get stronger the deeper you go, and leave more behind.",
    ),
    (
        "Tempering",
        "Harkstone is found only in the Below. Bring it to the Forge to temper a tool, a weapon or a garb to +1, +2 and on without limit. Each step makes it a tenth better and costs one Harkstone more. It counts for every one the colony owns, in packs, Stores and the hands of your Kin.",
    ),
    (
        "What if everyone falls?",
        "The world goes on. After a while a wanderer finds the fire and takes up the Lantern. Homes, Stores, seals and renown stay as they were. Only the people and what they had learned are gone. The first days after are quiet.",
    ),
    (
        "Bodies, sleep and illness",
        "No two Kin are built alike. The Kin panel shows strength, stamina and health, and each grows with use. Tired Kin slow down, yawn and stumble, so let them sleep. Illness has a cause: cold and wet, doubtful food, spores, a wound left alone, the Hush, or no sleep. You can tell which it is by how they carry themselves: shaking, doubled over, coughing, on a stick, staring or drooping. Rest in a warm room, tea or soup, and a friend at the bedside mend it. Stand beside them with something that helps and press E to give it. Only long neglect can kill, and never without warning.",
    ),
    (
        "Cold and heat",
        "Everybody feels the weather, you as well. A sign under the day tells you when you are cold or hot. Below that the cold only shows: breath in the air, stamping feet. Really cold or hot, people work slower and tire sooner, and Kin left out in the cold for long fall ill. It never hurts you. A fire or a room warms, shade and water cool, and hard work keeps you warm. Make a warm coat, a warm hat or a straw hat at a Workbench and keep it in your pack: you put it on when it is time. Kin take theirs from the Stores and make some before winter if they have hide or fibre. In a blizzard they stay near a fire.",
    ),
    (
        "Before the winter",
        "From the last days of autumn until spring nothing grows under the open sky. Your Kin see it coming. They lay in food and wood, bring in the harvest, sew coats and close holes in the roofs they sleep under. The Colony panel tells you how far they are. You help most with what lasts: a cellar or a lit room where crops grow all year, a roof for everyone, and a hunt before the snow.",
    ),
    (
        "Friends and quarrels",
        "Kin remember what others did. Sharp words, a lost thing or a hard day can start a quarrel, and a sulk slows shared work. Most make up on their own. Stand between two who are quarrelling and press E to help them along. Friends seek each other out and work faster side by side.",
    ),
    (
        "When a Kin asks",
        "Now and then a Kin comes over with something to ask: food, a walk, a race, a better bed, help for a friend. Press E beside them to agree, or X for not now. They remember a promise kept, and a promise forgotten. Some say thanks with a gift.",
    ),
    (
        "Fishing",
        "Cast with a rod and click when the float dips. Small fish come straight in. A big one fights: hold the mouse to reel, ease off before the line turns red, and watch the fish. It shows what it will do. A wave at its nose means a run, so lean the other way with A or D. The wrong way can snap the line. Nose down, hold on. In a cloud of mud, wiggle the rod. When the water swells it will jump, so let go of everything until it is back in the water. White water needs short pulls. A loose line means it swims at you, so reel fast. On its side it is tired, so bring it in before it gets its breath back. A dark shape below it is something bigger on its way up: land yours quickly, or fight that one. Every fish has its own temper and may change it. A heavy one knocks you over when it lands. Friends nearby come to haul. Bait, hour, rain and depth decide what bites.",
    ),
    (
        "Fishing through the ice",
        "Make a hole first: any tool does it, an Ice Auger in two seconds. A cast on closed ice only slides. Bites are slow and quiet down there. A float that trembles has a fish on it, and so has one that lies too still. Look into the hole: a shadow comes before the bite. Every fish has its own hour and its own place, by the bank or far out. In a fight the edge of the hole wears the line, so lean against a run. A big fish needs a wider hole. Hold the right mouse button to widen it while the fish hangs there, or let a friend do it. When the hole freezes over, click to break it.",
    ),
    (
        "The Stir",
        "Noise underground raises the Stir bar. When it is high, things come looking, and the Listener hunts by ear: stand still. Quiet lets it settle.",
    ),
];

/// What stands above the list of commands.
const TALK: [&str; 3] = [
    "Enter opens a line, and what you write there is read by everybody who plays here. The Kin close by hear it too.",
    "A line that begins with / is a command: first the word, then what, how many and who. Leave out how many and it is 1, leave out who and it is you.",
    "The beginning of a name is enough, like /give cop pick 2. While you type, the game shows what fits, and Tab takes it.",
];

const DANGERS: [(&str, &str); 6] = [
    (
        "Dimmer raids",
        "Start on Day 2 in the afternoon, then come about every 3 days, never on a Hush night. A horn sounds and you hear from which side. They go for a storeroom or a home near the surface, take up to a quarter of a pile from the Stores and run. A raid lasts about two minutes. Kill a thief before it gets away to win back what it carried. The first campfire burns raiders that come close, harder for each Kin standing by it. Raids grow as days pass and seals break. Emptying Dimmer Warrens makes them smaller.",
    ),
    (
        "Hush Tides",
        "Start on night 3 and come every 4 nights (every 3 under the Thin Veil). A gong warns you at dusk. Hushlings and Mufflers come for the first campfire and anyone in the dark. The Hush drains colour and dazes whoever it touches. Stay home with light, walls and company, and hold until dawnlight.",
    ),
    (
        "Madam Snuff",
        "The Dimmers' captain, tall and fast. Leads every third raid from the fourth one on. Slips away twice when badly hurt, laughing, and comes back tougher. The third fall is for good and leaves the Snuffer's Hook, a fine blade.",
    ),
    (
        "Defences",
        "Bolt Posts shoot raiders and beasts by themselves, using arrows from the Stores. Spike Traps hurt whatever walks over them. Bulwark blocks take raiders a long time to break. Doors hold them a while. Chatterstones draw anything that hunts by ear. Give Guards a bow or blade: they patrol and stand in front. Light keeps the Hush back. Rally (K) brings everyone to the fire.",
    ),
    (
        "When someone dies",
        "Their light says goodbye to a friend and goes back to the land. What grows there belongs to that land. A stone with their name stands near the first campfire. Press E beside it to read who they were and to take back what they carried. Friends grieve for a while and visit. It passes, sooner in good company.",
    ),
    (
        "The deep",
        "Wardens guard the old seals. Lures made from rare things call great beasts on the surface. The further down, the harder the stone and the stronger what lives there. The same goes for land far from home, east or west.",
    ),
];

/// Draws a small icon for a kind of place, centred on `c`.
pub fn place_icon(p: &mut Pen, c: Vec2, k: PlaceKind, s: f32) {
    let col = place_color(k);
    let dark = super::theme::OUTLINE;
    let r = |x: f32, y: f32, w: f32, h: f32| rect(c.x + x * s, c.y + y * s, w * s, h * s);
    p.solid(r(-4.0, -4.0, 8.0, 8.0), dark);
    match k {
        PlaceKind::Seal | PlaceKind::LastSeal => {
            p.solid(r(-1.5, -3.5, 3.0, 1.0), col);
            p.solid(r(-2.5, -2.5, 5.0, 3.0), col);
            p.solid(r(-3.5, 0.5, 7.0, 1.5), col);
            p.solid(r(-0.5, 2.0, 1.0, 1.0), col);
        }
        PlaceKind::Hold | PlaceKind::Hut => {
            p.solid(r(-0.5, -3.5, 1.0, 1.0), col);
            p.solid(r(-1.5, -2.5, 3.0, 1.0), col);
            p.solid(r(-2.5, -1.5, 5.0, 1.0), col);
            p.solid(r(-2.0, -0.5, 4.0, 3.5), col);
            p.solid(r(-0.5, 1.0, 1.0, 2.0), dark);
        }
        PlaceKind::Warren => {
            p.solid(r(-3.5, -0.5, 7.0, 3.5), col);
            p.solid(r(-2.5, -2.0, 5.0, 1.5), col);
            p.solid(r(-1.0, 0.5, 2.0, 2.5), dark);
        }
        PlaceKind::Hearth => {
            p.solid(r(-2.0, -1.0, 4.0, 4.0), col);
            p.solid(r(-1.0, -3.0, 2.0, 2.0), [255, 230, 140]);
        }
        PlaceKind::Lake => {
            p.solid(r(-3.5, -1.0, 7.0, 3.5), col);
            p.solid(r(-2.0, -1.0, 1.5, 1.0), [200, 230, 255]);
        }
        PlaceKind::Vault | PlaceKind::Camp => {
            p.solid(r(-3.0, -2.0, 6.0, 5.0), col);
            p.solid(r(-3.0, -0.5, 6.0, 1.0), dark);
            p.solid(r(-0.5, -0.5, 1.0, 2.0), [255, 240, 190]);
        }
        _ => {
            p.solid(r(-0.5, -3.0, 1.0, 6.0), col);
            p.solid(r(-3.0, -0.5, 6.0, 1.0), col);
            p.solid(r(-1.5, -1.5, 3.0, 3.0), col);
        }
    }
}

/// Where a creature lives or comes from, in words.
fn habitat(lang: Lang, c: &CreatureDef) -> String {
    let when = match c.when {
        When::Day => ", by day",
        When::Night => ", at night",
        When::Any => "",
    };
    if !c.biomes.is_empty() {
        let mut s = lang.list(c.biomes.iter().map(|b| crate::sim::db::biome_def(*b).label.as_str()));
        if c.biomes.contains(&BiomeId::Surface) && !c.climates.is_empty() {
            let lands = lang.list(c.climates.iter().map(|c| lore::climate_name(*c)));
            let _ = write!(s, " ({lands})");
        }
        return s + lang.tr(when);
    }
    let lure =
        db().items.iter().find(|i| matches!(&i.kind, ItemKind::Use(Trick::Lure(n, _)) if *n == c.name));
    match (c.ai, lure) {
        (_, Some(l)) => lang.fill("Called with a {thing}", &[("thing", &lang.tr(&l.label))]),
        (Ai::Raider, _) => "Comes with Dimmer raids".into(),
        (Ai::Hush, _) => "Comes with Hush Tides".into(),
        (Ai::Listener, _) => "Comes when the Stir runs high".into(),
        (Ai::Warden, _) => "Guards an old seal".into(),
        (Ai::Giant, _) => "Asleep in a great hollow".into(),
        _ => "Somewhere deep".into(),
    }
}
/// What the year does to a creature, in words. None: it is the same all year.
fn through_the_year(lang: Lang, c: &CreatureDef) -> Option<String> {
    let name = |s: usize| lang.season(&Season::ALL[s].def().name);
    let by = |a: &usize, b: &usize| c.year[*a].total_cmp(&c.year[*b]);
    let (most, least) = ((0..4).max_by(by)?, (0..4).min_by(by)?);
    let mut s = String::new();
    if c.year[most] > c.year[least] * 1.4 {
        s += &lang.fill(
            "Most of them in {most}, few in {least}.",
            &[("most", &name(most)), ("least", &name(least))],
        );
        s.push(' ');
    }
    if !c.roams.is_empty() {
        let lands = lang.list(c.roams.iter().map(|l| lore::climate_name(*l)));
        s += &lang.fill("In winter it also hunts here: {lands}.", &[("lands", &lands)]);
        s.push(' ');
    }
    if c.coat.is_some() {
        s += lang.tr("Wears a pale coat in winter.");
    }
    (!s.is_empty()).then(|| s.trim_end().to_string())
}

/// The year: where it stands now, and what each season brings.
fn year(p: &mut Pen, g: &Game, v: Rect) {
    let now = &g.world.now;
    p.text(v.x, v.y, 30.0, "The Year", GOLD);
    if g.ext.year.still {
        p.para(v.x, v.y + 46.0, v.w, "This world has no seasons. Every day is like every other.", INK);
        return;
    }
    // The whole year as a band, a field for each day, with a mark for today.
    let days = table().year();
    let (y, step) = (v.y + 46.0, (v.w / days as f32).floor());
    for d in 0..days {
        let def = Season::ALL[(d / table().days) as usize].def();
        let gone = d < now.date();
        let r = rect(v.x + d as f32 * step, y, step - 2.0, 12.0);
        p.fill(r, [def.color[0], def.color[1], def.color[2], if gone { 90 } else { 210 }]);
        if d == now.date() {
            p.border(r.inset(-3.0), 2.0, [255, 255, 255, 255]);
        }
    }
    let air = table().air_name(g.world.now.air[usize::from(g.world.climate)]);
    let today = p.lang.fill(
        "{season}, day {day} of {days}, year {year}. At home the air is {air}. {next}",
        &[
            ("season", &p.lang.season(&now.title())),
            ("day", &now.day),
            ("days", &table().days),
            ("year", &now.year),
            ("air", &air),
            ("next", &next_season(p.lang, now)),
        ],
    );
    let top = p.para(v.x, y + 26.0, v.w, &today, INK) + 12.0;
    let (w, h) = ((v.w - 14.0) * 0.5, (v.y + v.h - top - 14.0) * 0.5);
    for (i, s) in Season::ALL.into_iter().enumerate() {
        let r = rect(v.x + (i % 2) as f32 * (w + 14.0), top + (i / 2) as f32 * (h + 14.0), w, h);
        let def = s.def();
        p.card(r);
        if s == now.season {
            p.border(r, 2.0, [def.color[0], def.color[1], def.color[2], 255]);
        }
        let (x, w) = (r.x + 16.0, r.w - 32.0);
        p.icon(season_icon(s), x, r.y + 14.0, 22.0, [def.color[0], def.color[1], def.color[2], 255]);
        p.text(x + 32.0, r.y + 10.0, 30.0, &p.lang.season(&def.name), def.color);
        let mut y = r.y + 48.0;
        for (t, c) in [(&def.news, INK), (&def.good, GOOD), (&def.risk, WARN)] {
            y = p.para(x, y, w, t, c) + 6.0;
        }
    }
}
fn temper(c: &CreatureDef) -> &'static str {
    match c.ai {
        Ai::Graze => "Peaceful. Food and hide.",
        Ai::Boar => "Peaceful until struck. Then it charges.",
        Ai::Raider => "A thief. Robs the Stores and runs.",
        Ai::Hush => "Drains colour and voice. Hates light.",
        Ai::Listener => "Hunts by ear. Stand still.",
        Ai::Warden => "A great beast. Bring friends and a good blade.",
        Ai::Caster => "Hostile. Casts from a distance.",
        Ai::Swim => "Lives in water.",
        Ai::Tether => "Hangs from the ceiling and reels you in. Hit it to cut the thread.",
        Ai::Shell => "Nothing hurts it while it is shut. Strike after it lunges.",
        Ai::Lurk => "Looks like part of the land until you are close.",
        Ai::Thief => "Takes from your pack and runs. Catch it to get everything back.",
        Ai::Trail => "Walks where you walked, a little later. Keep moving.",
        Ai::Burrow => "Moves through rock and comes up under you. Then it lies winded.",
        Ai::Guide => "Peaceful. Follow it to something nobody has found.",
        Ai::Giant => "Asleep until something is loud. Be quiet, or be ready.",
        Ai::Ghost => "Hostile. Passes through walls.",
        _ => "Hostile.",
    }
}

impl Panels {
    pub(super) fn almanac(&mut self, p: &mut Pen, g: &Game) {
        let (w, h) = (1140.0f32.min(p.w - 40.0), 620.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.panel(f);
        p.title(f, "Almanac");
        for (i, n) in PAGES.iter().enumerate() {
            if p.chip(rect(f.x + 20.0, f.y + 74.0 + i as f32 * 42.0, 190.0, 34.0), n, self.page == i) {
                self.page = i;
                self.entry = 0;
                self.scroll = [0.0; 4];
            }
        }
        let v = rect(f.x + 230.0, f.y + 74.0, f.w - 250.0, f.h - 92.0);
        match self.page {
            0 => self.doc(p, v, &START, &[]),
            1 => self.items(p, g, v),
            2 => self.creatures(p, g, v),
            3 => self.places(p, g, v),
            4 => {
                let live: Vec<(String, Rgb)> =
                    forecast(p.lang, g).into_iter().map(|(t, c, _)| (t, c)).collect();
                self.doc(p, v, &DANGERS, &live);
            }
            5 => year(p, g, v),
            6 => self.commands(p, g, v),
            _ => {
                p.text(v.x, v.y, 30.0, "Controls", GOLD);
                let row = ((v.h - 40.0) / CONTROLS.len() as f32).min(26.0);
                for (i, (k, d)) in CONTROLS.iter().enumerate() {
                    let y = v.y + 44.0 + i as f32 * row;
                    p.text(v.x, y, 20.0, k, TEAL);
                    p.text(v.x + 180.0, y, 20.0, d, INK);
                }
            }
        }
    }

    /// How one talks and gives commands, and every command of the table (sim/words.rs).
    fn commands(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        const ROW: f32 = 24.0;
        let head = |s: &str| vec![(0.0, s.to_string(), GOLD)];
        let mut rows = vec![(0.0, vec![(0.0, "Chat and commands".to_string(), GOLD)])];
        for s in TALK {
            rows.extend(p.wrap(s, v.w - 24.0, 20.0).into_iter().map(|l| (0.0, vec![(0.0, l, INK)])));
        }
        let yours =
            if g.keeps() { "For you, who keep this world" } else { "Only for whoever keeps this world" };
        for (who, title) in [(May::Anyone, "For everybody"), (May::Keeper, yours)] {
            rows.push((12.0, head(title)));
            for r in words::table().rows.iter().filter(|r| r.who == who) {
                rows.push((0.0, vec![(0.0, r.say.clone(), TEAL), (264.0, r.help.clone(), INK)]));
            }
        }
        let total: f32 = rows.iter().map(|r| r.0 + ROW).sum::<f32>() + 10.0;
        let mut sc = self.scroll[1];
        p.scroll(v, total, &mut sc);
        self.scroll[1] = sc;
        let mut y = v.y - sc;
        for (i, (gap, parts)) in rows.into_iter().enumerate() {
            y += gap;
            if y >= v.y - 1.0 && y + ROW <= v.y + v.h + 1.0 {
                for (x, s, c) in parts {
                    p.text(v.x + x, y, if i == 0 { 30.0 } else { 20.0 }, &s, c);
                }
            }
            y += ROW + if i == 0 { 10.0 } else { 0.0 };
        }
    }

    /// Headed paragraphs, scrolled.
    fn doc(&mut self, p: &mut Pen, v: Rect, parts: &[(&str, &str)], live: &[(String, Rgb)]) {
        let mut rows: Vec<(String, Rgb, f32)> = vec![];
        for (t, c) in live {
            rows.push((t.clone(), *c, 20.0));
        }
        if !live.is_empty() {
            rows.push((String::new(), INK, 10.0));
        }
        for (h, b) in parts {
            rows.push((h.to_string(), GOLD, 30.0));
            rows.extend(p.wrap(b, v.w - 24.0, 20.0).into_iter().map(|l| (l, INK, 20.0)));
            rows.push((String::new(), INK, 14.0));
        }
        let total: f32 = rows.iter().map(|r| if r.2 > 20.0 { 34.0 } else { r.2 }).sum();
        let mut sc = self.scroll[1];
        p.scroll(v, total, &mut sc);
        self.scroll[1] = sc;
        let mut y = v.y - sc;
        for (t, c, pt) in rows {
            let hgt = if pt > 20.0 { 34.0 } else { pt };
            if y >= v.y - 1.0 && y + hgt <= v.y + v.h + 1.0 && !t.is_empty() {
                p.text(v.x, y, pt.min(30.0), &t, c);
            }
            y += hgt;
        }
    }

    /// A list on the left with a search box; returns the list view and the detail box.
    fn split(&mut self, p: &mut Pen, v: Rect, hint: &str) -> (Rect, Rect) {
        let lw = 320.0;
        let before = self.search.clone();
        p.field(rect(v.x, v.y, lw - 10.0, 34.0), &self.search, hint, &mut self.focus);
        if before != self.search {
            self.scroll[0] = 0.0;
            self.entry = 0;
        }
        (rect(v.x, v.y + 44.0, lw, v.h - 44.0), rect(v.x + lw + 10.0, v.y, v.w - lw - 10.0, v.h))
    }
    fn list_rows(&mut self, p: &mut Pen, lv: Rect, rows: &[(Option<ItemId>, String, Rgb)]) {
        let rh = 32.0;
        let mut sc = self.scroll[0];
        p.scroll(lv, rows.len() as f32 * rh, &mut sc);
        self.scroll[0] = sc;
        self.entry = self.entry.min(rows.len().saturating_sub(1));
        for (i, (icon, name, c)) in rows.iter().enumerate() {
            let y = lv.y + i as f32 * rh - sc;
            if y < lv.y - 1.0 || y + rh > lv.y + lv.h + 1.0 {
                continue;
            }
            let r = rect(lv.x, y, lv.w - 14.0, rh - 2.0);
            let (_, clk) = p.row(r, self.entry == i);
            if clk {
                self.entry = i;
            }
            let mut x = r.x + 8.0;
            if let Some(id) = icon {
                p.sprite(p.at.items[*id as usize], rect(x, r.y + 3.0, 24.0, 24.0), Look::default());
                x += 32.0;
            }
            let n = p.clip(name, r.x + r.w - x - 6.0);
            p.text(x, r.y + 4.0, 20.0, &n, *c);
        }
    }

    fn items(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let (lv, dv) = self.split(p, v, "Search items…");
        let q = self.search.trim().to_lowercase();
        let mut ids: Vec<ItemId> = (0..db().items.len() as ItemId)
            .filter(|i| {
                q.is_empty()
                    || item_def(*i).label.to_lowercase().contains(&q)
                    || p.lang.tr(&item_def(*i).label).to_lowercase().contains(&q)
            })
            .collect();
        ids.sort_by_key(|i| (category(*i), p.lang.tr(&item_def(*i).label).to_lowercase()));
        let rows: Vec<_> = ids.iter().map(|i| (Some(*i), item_def(*i).label.clone(), INK)).collect();
        self.list_rows(p, lv, &rows);
        let Some(&id) = ids.get(self.entry) else {
            p.text(dv.x + 10.0, dv.y + 10.0, 20.0, "Nothing by that name.", DIM);
            return;
        };
        let d = item_def(id);
        p.card(dv);
        let (x, w) = (dv.x + 16.0, dv.w - 32.0);
        p.sprite(p.at.items[id as usize], rect(x, dv.y + 14.0, 48.0, 48.0), Look::default());
        p.text(x + 62.0, dv.y + 12.0, 30.0, &d.label, GOLD);
        let have = g.player.bag.count(id) + g.stores.get(id);
        p.text(
            x + 62.0,
            dv.y + 44.0,
            20.0,
            &p.lang
                .fill("{category} · you have {have}", &[("category", &CATS[category(id)]), ("have", &have)]),
            DIM,
        );
        let ic = rect(x, dv.y + 14.0, 48.0, 48.0);
        if p.hover(ic) {
            item_tip(p, g, id);
        }
        let mut y = p.para(x, dv.y + 76.0, w, &d.desc, INK) + 10.0;
        if let Some((t, _, tier)) = d.kind.tool() {
            for l in lore::tool_lines(p.lang, t, tier) {
                y = p.para(x, y, w, &l, TEAL);
            }
            y += 10.0;
        }
        p.text(x, y, 20.0, "How to get it", GOLD);
        y += 22.0;
        for s in sources(p.lang, id) {
            y = p.para(x + 12.0, y, w - 12.0, &format!("• {s}"), INK);
        }
        let uses = lore::uses(id);
        if !uses.is_empty() {
            y += 10.0;
            p.text(x, y, 20.0, "Used to make", GOLD);
            y += 22.0;
            let mut cx = x + 12.0;
            for u in uses {
                let n = &item_def(u).label;
                let tw = p.width(n, 20.0) + 36.0;
                if cx + tw > x + w {
                    cx = x + 12.0;
                    y += 26.0;
                }
                if y + 24.0 > dv.y + dv.h {
                    break;
                }
                p.sprite(p.at.items[u as usize], rect(cx, y, 22.0, 22.0), Look::default());
                p.text(cx + 26.0, y, 20.0, n, INK);
                if p.hover(rect(cx, y, tw, 24.0)) {
                    item_tip(p, g, u);
                }
                cx += tw + 8.0;
            }
        }
    }

    fn creatures(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let (lv, dv) = self.split(p, v, "Search creatures…");
        let q = self.search.trim().to_lowercase();
        let all: Vec<&CreatureDef> = db()
            .creatures
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.label.to_lowercase().contains(&q)
                    || p.lang.tr(&c.label).to_lowercase().contains(&q)
            })
            .collect();
        let rows: Vec<_> = all
            .iter()
            .map(|c| {
                let col = match c.ai {
                    Ai::Graze | Ai::Boar => GOOD,
                    Ai::Warden | Ai::Listener => GOLD,
                    Ai::Raider | Ai::Hush => BAD,
                    _ => INK,
                };
                (None, c.label.clone(), col)
            })
            .collect();
        self.list_rows(p, lv, &rows);
        let Some(c) = all.get(self.entry) else { return };
        p.card(dv);
        let (x, w) = (dv.x + 16.0, dv.w - 32.0);
        p.text(x, dv.y + 12.0, 30.0, &c.label, GOLD);
        let mut y = dv.y + 52.0;
        for (h, t, col) in [
            ("Where", habitat(p.lang, c), INK),
            ("Nature", temper(c).to_string(), INK),
            (
                "Strength",
                p.lang.fill(
                    "{hp} health · {dmg} damage · hears from {hear} tiles",
                    &[
                        ("hp", &format!("{:.0}", c.hp)),
                        ("dmg", &format!("{:.0}", c.dmg)),
                        ("hear", &format!("{:.0}", c.hear)),
                    ],
                ),
                INK,
            ),
        ] {
            p.text(x, y, 20.0, h, DIM);
            y = p.para(x + 100.0, y, w - 100.0, &t, col) + 6.0;
        }
        if let Some(t) = through_the_year(p.lang, c) {
            p.text(x, y, 20.0, "Year", DIM);
            y = p.para(x + 100.0, y, w - 100.0, &t, INK) + 6.0;
        }
        y += 6.0;
        p.text(x, y, 20.0, "Drops", GOLD);
        y += 24.0;
        for (id, n, chance) in &c.drop_ids {
            p.sprite(p.at.items[*id as usize], rect(x, y, 22.0, 22.0), Look::default());
            let t = format!("{n} {} · {:.0}%", p.lang.tr(&item_def(*id).label), chance * 100.0);
            p.text(x + 30.0, y, 20.0, &t, INK);
            if p.hover(rect(x, y, w, 24.0)) {
                item_tip(p, g, *id);
            }
            y += 26.0;
        }
    }

    fn places(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let mut sc = self.scroll[1];
        let rh = 78.0;
        p.scroll(v, PLACE_KINDS.len() as f32 * rh, &mut sc);
        self.scroll[1] = sc;
        for (i, k) in PLACE_KINDS.iter().enumerate() {
            let y = v.y + i as f32 * rh - sc;
            if y < v.y - 1.0 || y + rh > v.y + v.h + 1.0 {
                continue;
            }
            let r = rect(v.x, y, v.w - 14.0, rh - 6.0);
            p.solid(r, super::theme::ROW);
            place_icon(p, Vec2::new(r.x + 26.0, r.y + 26.0), *k, 3.0);
            let (n, t) = place_text(*k);
            p.text(r.x + 56.0, r.y + 4.0, 20.0, n, GOLD);
            let found = g.world.places.iter().filter(|q| q.kind == *k && q.found).count();
            if *k != PlaceKind::Hearth {
                p.right(
                    r.x + r.w - 12.0,
                    r.y + 4.0,
                    20.0,
                    &p.lang.fill("{found} found", &[("found", &found)]),
                    DIM,
                );
            }
            let lines = p.wrap(t, r.w - 70.0, 20.0);
            for (j, l) in lines.iter().take(2).enumerate() {
                p.text(r.x + 56.0, r.y + 26.0 + j as f32 * 20.0, 20.0, l, INK);
            }
            if lines.len() > 2 && p.hover(r) {
                p.tip(n, GOLD);
                p.tip(t, INK);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::START;
    use crate::sim::db::{db, item, item_def};

    #[test]
    fn the_first_page_tells_what_a_workbench_takes() {
        let r = db().recipes.iter().find(|r| r.out == item::WORKBENCH).expect("a recipe");
        for (i, n) in &r.needs {
            let want = format!("{n} {}", item_def(*i).label);
            assert!(START[0].1.contains(&want), "the first page does not say {want}");
        }
    }
}
