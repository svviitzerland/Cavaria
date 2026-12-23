use super::bank::AMB;
use super::bank::{EFFECT_REF, LOOP_REF, files, loudest, rms};
use super::synth::{MAX_PER_GROUP, MAX_SHOTS};
use super::*;
use crate::gfx::acts::Cue;
use crate::sim::db::db;

const ALL: [Sfx; 37] = [
    Sfx::Step,
    Sfx::Jump,
    Sfx::Land,
    Sfx::Swing,
    Sfx::Hurt,
    Sfx::MobHurt,
    Sfx::MobDie,
    Sfx::Pickup,
    Sfx::Eat,
    Sfx::Bow,
    Sfx::Horn,
    Sfx::Boom,
    Sfx::Splash,
    Sfx::Door,
    Sfx::Craft,
    Sfx::Deny,
    Sfx::Whisper,
    Sfx::Gong,
    Sfx::Crumble,
    Sfx::Chatter,
    Sfx::Growl,
    Sfx::Chest,
    Sfx::Roar,
    Sfx::Welcome,
    Sfx::TreeCrack,
    Sfx::TreeFall,
    Sfx::Footstep(tile::GRASS),
    Sfx::Footstep(tile::DIRT),
    Sfx::Footstep(tile::STONE),
    Sfx::Footstep(tile::PLANKS),
    Sfx::Footstep(tile::SNOW),
    Sfx::Footstep(tile::SAND),
    Sfx::Footstep(tile::ICE),
    Sfx::Footstep(tile::AIR),
    Sfx::Cast,
    Sfx::Nibble,
    Sfx::Taunt,
];

fn peak(s: &[f32]) -> f32 {
    s.iter().fold(0.0f32, |a, b| a.max(b.abs()))
}
fn check(name: &str, s: &[f32]) {
    let pk = peak(s);
    assert!(s.iter().all(|v| v.is_finite()), "{name} is not finite");
    assert!(pk > 0.01 && pk <= 1.0, "{name} peaks at {pk}");
    let tail = peak(&s[s.len() - 4800..]);
    assert!(tail < pk * 0.5, "{name} never dies away");
}
fn take_log(a: &mut Audio) -> Vec<Sound> {
    std::mem::take(a.log.as_mut().expect("recording"))
}
fn mood(depth: f32, night: bool, weather: Weather) -> Mood<'static> {
    Mood {
        biome: &db().biomes[1],
        stir: 0.0,
        danger: false,
        night,
        space: 0.5,
        hush: 0.0,
        weather,
        depth,
        water: 0.0,
        home: false,
    }
}
/// Where `CAVARIA_AUDIO_DUMP` points, test mixes are written as WAV files for analysis.
fn dump(name: &str, s: &[f32]) {
    if let Ok(dir) = std::env::var("CAVARIA_AUDIO_DUMP") {
        write_wav(&std::path::Path::new(&dir).join(name), s, 48000).expect("write wav");
    }
}

#[test]
fn every_recording_decodes() {
    let mut n = 0;
    for (name, bytes) in files() {
        let c = adpcm::decode(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let fact = adpcm::fact(bytes).expect("a fact chunk");
        if let Ok(dir) = std::env::var("CAVARIA_AUDIO_DUMP") {
            let raw: Vec<u8> = c.data.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.f32")), raw).expect("write");
        }
        assert_eq!(c.data.len(), fact, "{name}: length matches the fact chunk");
        assert!(c.rate == 44100 || c.rate == 22050, "{name}: {} Hz", c.rate);
        let pk = peak(&c.data);
        let clipped = c.data.iter().filter(|v| v.abs() >= 32767.0 / 32768.0).count();
        assert!(rms(&c.data) > 0.002 && pk > 0.05, "{name} is silent (peak {pk})");
        assert!(clipped * 1000 <= c.data.len(), "{name}: {clipped} samples clipped");
        n += 1;
    }
    assert_eq!(n, 80);
}

#[test]
fn groups_are_levelled() {
    let b = bank();
    for (i, c) in b.clips.iter().enumerate() {
        let g = b.group_of[i];
        let (have, want) = if g.is_loop() { (rms(&c.data), LOOP_REF) } else { (loudest(c), EFFECT_REF) };
        // Group levels only shade the reference by a few dB.
        let db = 20.0 * (have / want).log10();
        assert!((-12.0..=5.0).contains(&db), "{}: {db:.1} dB from the reference", b.names[i]);
        assert!(peak(&c.data) < 2.0, "{} peaks at {}", b.names[i], peak(&c.data));
    }
}

#[test]
fn takes_vary_without_repeats() {
    let mut a = Audio::recorder();
    let mut prev = u16::MAX;
    for _ in 0..40 {
        a.hit(Vec2::ZERO, Mat::Stone, 1.0, false);
        let log = take_log(&mut a);
        let Some(Sound::Shot(s)) = log.first() else { panic!("stone sounds a recording") };
        assert_ne!(s.clip, prev, "the same take twice in a row");
        assert!((0.94..=1.06).contains(&s.rate), "pitch jitter stays small");
        assert!(s.vol > 0.8 && s.vol <= 1.0);
        prev = s.clip;
    }
}

#[test]
fn every_effect_sounds_and_fades() {
    for s in ALL {
        let mut a = Audio::recorder();
        a.effect(s, Vec2::ZERO);
        let log = take_log(&mut a);
        assert!(!log.is_empty(), "{s:?} is silent");
        check(&format!("{s:?}"), &bounce(&log, 8.0));
    }
    // Everything physical is a recording.
    for s in
        [Sfx::Step, Sfx::Footstep(tile::STONE), Sfx::Land, Sfx::Door, Sfx::Boom, Sfx::TreeFall, Sfx::Crumble]
    {
        let mut a = Audio::recorder();
        a.effect(s, Vec2::ZERO);
        assert!(take_log(&mut a).iter().all(|v| matches!(v, Sound::Shot(_))), "{s:?} is synthesised");
    }
}

#[test]
fn every_material_has_a_voice() {
    for (id, t) in db().tiles.iter().enumerate().skip(1) {
        for broke in [false, true] {
            let mut a = Audio::recorder();
            let (at, tile, flow, mine) = (Vec2::ZERO, id as TileId, 7, true);
            a.handle(&if broke {
                Fx::Break { at, tile, flow, mine }
            } else {
                Fx::Strike { at, tile, flow, mine }
            });
            a.handle(&Fx::Placed { at, tile });
            let log = take_log(&mut a);
            assert!(log.iter().all(|v| matches!(v, Sound::Shot(_))), "{}: digging plays notes", t.name);
            check(&t.name, &bounce(&log, 6.0));
        }
    }
}

#[test]
fn digging_follows_material() {
    let b = bank();
    let groups = |tile: TileId, broke: bool| {
        let mut a = Audio::recorder();
        let (at, flow, mine) = (Vec2::ZERO, 0, true);
        a.handle(&if broke {
            Fx::Break { at, tile, flow, mine }
        } else {
            Fx::Strike { at, tile, flow, mine }
        });
        take_log(&mut a)
            .into_iter()
            .map(|s| match s {
                Sound::Shot(s) => b.group_of[s.clip as usize],
                Sound::Tone(_) => panic!("a tone"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(groups(tile::DIRT, false), [G::DirtHit]);
    assert_eq!(groups(tile::DIRT, true), [G::DirtBreak]);
    assert_eq!(groups(tile::STONE, false), [G::StoneHit]);
    assert_eq!(groups(tile::SAND, false), [G::Sand]);
    assert_eq!(groups(tile::SNOW, false), [G::StepSnow, G::StepSnow]);
    assert_eq!(groups(tile::LEAVES, false), [G::Leaves]);
    assert_eq!(groups(tile::TALLGRASS, true), [G::Leaves]);
    assert_eq!(groups(tile::TRUNK, false), [G::Chop]);
    assert_eq!(groups(tile::STUMP, false), [G::Chop]);
    assert_eq!(groups(tile::PLANKS, false), [G::WoodHit]);
    assert_eq!(groups(tile::COPPER, false), [G::StoneHit, G::MetalHit]);
    assert_eq!(groups(tile::GLASS, true), [G::GlassBreak]);
    assert_eq!(groups(tile::STILLSTONE, false), [G::MetalHit, G::DirtHit], "a dull clank");
}

#[test]
fn crowds_do_not_clip() {
    let b = bank();
    let mut s = Synth::new(48000.0);
    for i in 0..90 {
        s.play(Voice { freq: 100.0 + i as f32, dec: 1.0, vol: 0.9, ..Default::default() });
        s.shot(Shot { clip: b.first(G::StoneBreak) as u16, vol: 1.5, ..Default::default() });
        s.shot(Shot { clip: (b.first(G::DirtHit) + i % 4) as u16, vol: 1.5, ..Default::default() });
    }
    let mut out = vec![0.0; 48000 * 2];
    s.render(&mut out[..9600]);
    assert!(s.shots() <= MAX_SHOTS, "{} clips at once", s.shots());
    assert!(s.shots() <= MAX_PER_GROUP * 2, "{} clips of two sounds", s.shots());
    s.render(&mut out[9600..]);
    check("crowd", &out);
}

/// Strikes every 0.2 s through dirt into stone, breaking a tile every fifth blow.
fn digging(a: &mut Audio, secs: f32) -> Vec<Sound> {
    let mut out = vec![];
    for i in 0..(secs / 0.2) as u32 {
        let tile = if i < 15 { tile::DIRT } else { tile::STONE };
        let (at, flow, mine) = (vec2(1.0, 0.5), i, true);
        a.handle(&Fx::Strike { at, tile, flow, mine });
        if i % 5 == 4 {
            a.handle(&Fx::Break { at, tile, flow, mine });
        }
        for mut s in take_log(a) {
            *s.delay_mut() += i as f32 * 0.2;
            out.push(s);
        }
    }
    out
}
use glam::vec2;

/// The Call, the ore that answers, the fanfare, a whistled tune and a farewell can be heard as notes in
/// every layer. None of them is a squeak.
#[test]
fn chimes_are_in_tune() {
    let at = Vec2::ZERO;
    let mut a = Audio::recorder();
    for b in &db().biomes {
        a.tick(0.1, &Mood { biome: b, ..mood(-1.0, false, Weather::default()) });
        a.handle(&Fx::Ring { at, r: 20.0, color: [1.0; 3], ping: true });
        db().tiles.iter().filter(|t| t.ore).for_each(|t| a.answer(at, t.note, 0.0));
        a.fanfare();
        for c in [Cue::Whistle, Cue::Rise, Cue::Motes] {
            (0..6).for_each(|id| a.cue(c, at, id));
        }
        for s in take_log(&mut a) {
            let Sound::Tone(v) = s else { continue };
            assert!((150.0..3200.0).contains(&v.freq), "{}: a chime at {:.0} Hz", b.label, v.freq);
        }
    }
}

#[test]
fn mix_is_balanced() {
    // The score at the Hearth over two minutes: a phrase or two at most.
    let mut home = mood(-1.0, false, Weather::default());
    home.home = true;
    let mut score = vec![];
    let mut a = Audio::recorder();
    a.phrase_cd = 0.0;
    for f in 0..120 * 60 {
        a.tick(1.0 / 60.0, &home);
        for mut v in take_log(&mut a) {
            *v.delay_mut() += f as f32 / 60.0;
            score.push(v);
        }
    }
    assert!(!score.is_empty(), "the Hearth still hears a phrase");
    let music = rms(&bounce(&score, 120.0));
    // Out digging there is no score at all.
    let mut a = Audio::recorder();
    let away = mood(20.0, false, Weather::default());
    for _ in 0..120 * 60 {
        a.tick(1.0 / 60.0, &away);
    }
    assert!(take_log(&mut a).is_empty(), "no music while digging");

    let mut a = Audio::recorder();
    let dig = digging(&mut a, 6.0);
    let digging = rms(&bounce(&dig, 6.0));
    let day = rms(&bounce_with(&[], ambience(&mood(0.0, false, Weather::default())), 10.0)[96000..]);
    let cave = rms(&bounce_with(&[], ambience(&mood(80.0, false, Weather::default())), 10.0)[96000..]);
    let rain = Weather { rain: 1.0, ..Default::default() };
    let rain = rms(&bounce_with(&[], ambience(&mood(0.0, false, rain)), 10.0)[96000..]);
    println!("rms: score {music:.4}, digging {digging:.3}, day {day:.3}, cave {cave:.3}, rain {rain:.3}");
    assert!(digging > 0.04 && digging < 0.3, "digging is clearly heard");
    assert!(music < digging * 0.1, "the score is a whisper");
    for (name, v) in [("day", day), ("cave", cave), ("rain", rain)] {
        assert!(v > digging * 0.1 && v < digging * 0.6, "{name} ambience sits in the background");
    }
}

#[test]
fn busy_mix_stays_clean() {
    let mut a = Audio::recorder();
    let mut all = digging(&mut a, 12.0);
    for i in 0..24 {
        a.effect(Sfx::Footstep(if i < 12 { tile::GRASS } else { tile::STONE }), vec2(0.0, 1.0));
        a.effect(Sfx::Pickup, vec2(0.5, 0.0));
        for mut s in take_log(&mut a) {
            *s.delay_mut() += i as f32 * 0.5;
            all.push(s);
        }
    }
    for (t, s, at) in [
        (2.0, Sfx::TreeCrack, 6.0),
        (3.0, Sfx::TreeFall, 7.0),
        (6.0, Sfx::Boom, 10.0),
        (9.0, Sfx::Crumble, 4.0),
    ] {
        a.effect(s, vec2(at, 0.0));
        for mut x in take_log(&mut a) {
            *x.delay_mut() += t;
            all.push(x);
        }
    }
    let storm = Weather { rain: 0.8, wind: 0.6, storm: true, ..Default::default() };
    let out = bounce_with(&all, ambience(&mood(0.0, false, storm)), 12.0);
    dump("busy.wav", &out);
    let (pk, r) = (peak(&out), rms(&out));
    println!("busy mix: peak {pk:.3}, rms {r:.3}");
    let over = out.iter().filter(|v| v.abs() > 0.9).count();
    assert!(pk < 1.0 && over < 10, "the limiter holds (peak {pk}, {over} samples over 0.9)");
    assert!(r > 0.03 && r < 0.25, "busy but not a wall ({r})");
    let mut a = Audio::recorder();
    let calm = digging(&mut a, 6.0);
    dump("dig.wav", &bounce(&calm, 6.0));
    dump("cave.wav", &bounce_with(&[], ambience(&mood(120.0, false, Weather::default())), 8.0));
}

#[test]
fn ambience_follows_place_and_weather() {
    let dry = Weather::default();
    let idx = |g: G| AMB.iter().position(|a| *a == g).expect("an ambience loop");
    let day = ambience(&mood(0.0, false, dry));
    assert!(day[idx(G::AmbDay)] > 0.9 && day[idx(G::AmbNight)] == 0.0);
    assert!(day[idx(G::AmbCave)] < 0.01 && day[idx(G::AmbRain)] == 0.0);
    let night = ambience(&mood(0.0, true, dry));
    assert!(night[idx(G::AmbNight)] > 0.9 && night[idx(G::AmbDay)] == 0.0);
    for r in [0.2, 0.5, 0.9] {
        let a = ambience(&mood(0.0, false, Weather { rain: r, ..dry }));
        assert!((a[idx(G::AmbRain)] - r).abs() < 0.01, "rain follows the weather");
    }
    let shallow = ambience(&mood(15.0, false, dry));
    let deep = ambience(&mood(150.0, false, Weather { rain: 1.0, ..dry }));
    assert!(shallow[idx(G::AmbDay)] < 0.01 && shallow[idx(G::AmbCave)] > 0.5);
    assert!(
        deep[idx(G::AmbCave)] > shallow[idx(G::AmbCave)] && deep[idx(G::AmbDrip)] > shallow[idx(G::AmbDrip)]
    );
    assert!(deep[idx(G::AmbRain)] == 0.0, "no rain deep down");
    let high = ambience(&mood(-30.0, false, dry));
    let storm = ambience(&mood(0.0, false, Weather { storm: true, rain: 0.7, ..dry }));
    assert!(high[idx(G::AmbWind)] > 0.7 && storm[idx(G::AmbWind)] > 0.6 && day[idx(G::AmbWind)] < 0.1);
    let mut wet = mood(0.0, false, dry);
    wet.water = 0.8;
    assert!(ambience(&wet)[idx(G::AmbWater)] > 0.7);
}

#[test]
fn thunder_follows_lightning() {
    let mut a = Audio::recorder();
    let mut thunder = 0;
    for f in 0..600 {
        let flash = 3.0 - (f % 300) as f32 / 60.0;
        a.tick(
            1.0 / 60.0,
            &mood(0.0, false, Weather { storm: true, rain: 1.0, flash, ..Default::default() }),
        );
        thunder += take_log(&mut a)
            .iter()
            .filter(|s| matches!(s, Sound::Shot(x) if bank().group_of[x.clip as usize] == G::Thunder))
            .count();
    }
    assert_eq!(thunder, 2, "one roll per strike");
    a.tick(1.0 / 60.0, &mood(0.0, false, Weather { flash: 2.0, ..Default::default() }));
    a.tick(1.0 / 60.0, &mood(0.0, false, Weather { flash: -1.0, ..Default::default() }));
    assert!(take_log(&mut a).is_empty(), "no thunder without a storm");
}

/// The rain another part of the game sets is heard through the client.
#[test]
fn rain_from_the_simulation() {
    use crate::client::{Client, Keys};
    use crate::sim::body::DT;
    use crate::sim::game::Game;
    use crate::ui::menu::Settings;
    let mut c = Client::new(Audio::recorder(), Settings::default());
    c.save_enabled = false;
    c.enter(Game::new(7), None);
    let k = Keys::default();
    let rain = AMB.iter().position(|g| *g == G::AmbRain).expect("rain loop");
    c.game.ext.nature.weather.rain = 0.9;
    for _ in 0..5 {
        c.update(DT, &k, vec2(1280.0, 720.0));
    }
    assert!(c.audio.amb[rain] > 0.5, "rain heard at the surface: {:?}", c.audio.amb);
    c.game.ext.nature.weather.rain = 0.0;
    for _ in 0..5 {
        c.update(DT, &k, vec2(1280.0, 720.0));
    }
    assert_eq!(c.audio.amb[rain], 0.0);
}

#[test]
fn materials_strike_alike() {
    let mut levels = vec![];
    for (name, t) in [
        ("dirt", tile::DIRT),
        ("sand", tile::SAND),
        ("snow", tile::SNOW),
        ("leaves", tile::LEAVES),
        ("trunk", tile::TRUNK),
        ("planks", tile::PLANKS),
        ("stone", tile::STONE),
        ("copper", tile::COPPER),
        ("chime", tile::CHIME),
        ("crystal", tile::CRYSTAL),
        ("glass", tile::GLASS),
        ("hush", tile::HUSHSTONE),
    ] {
        for broke in [false, true] {
            let mut a = Audio::recorder();
            let (at, tile, flow, mine) = (Vec2::ZERO, t, 0, true);
            a.handle(&if broke {
                Fx::Break { at, tile, flow, mine }
            } else {
                Fx::Strike { at, tile, flow, mine }
            });
            let out = bounce(&take_log(&mut a), 1.0);
            let mono: Vec<f32> = out.chunks(2).map(|f| f32::midpoint(f[0], f[1])).collect();
            let db = 20.0 * loudest(&adpcm::Clip { rate: 48000, data: mono }).log10();
            levels.push((name, broke, db));
        }
    }
    let loud = levels.iter().map(|l| l.2).fold(f32::MIN, f32::max);
    for (name, broke, db) in &levels {
        println!("{name:8} {} {db:6.1} dB", if *broke { "break " } else { "strike" });
        // The Hush swallows blows on purpose; everything else stays within a few dB.
        let floor = if *name == "hush" { 16.0 } else { 9.0 };
        assert!(loud - db < floor, "{name} is {:.1} dB quieter than the loudest", loud - db);
    }
}
