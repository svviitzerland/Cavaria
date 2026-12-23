use super::bank::AMB;
use super::bank::{EFFECT_REF, LOOP_REF, files, loudest, rms};
use super::meter::Meter;
use super::synth::{MAX_PER_GROUP, MAX_SHOTS, Stretch};
use super::*;
use crate::gfx::acts;
use crate::sim::db::db;
use crate::sim::game::DAY_SECS;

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
pub(super) fn mood(depth: f32, night: bool, weather: Weather) -> Mood<'static> {
    Mood {
        title: false,
        life: 1.0,
        biome: &db().biomes[1],
        layer: 0,
        snow: false,
        stir: 0.0,
        danger: false,
        foe: false,
        still: false,
        time: if night { 0.8 } else { 0.1 },
        dusk: 0.68,
        space: 0.5,
        hush: 0.0,
        weather,
        depth,
        water: 0.0,
        home: false,
        fire: (0.0, 0.0),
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
    assert_eq!(n, 81);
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

/// The score is a guest: heard, never louder than the world, and gone when it is turned off.
#[test]
fn the_score_stays_under_the_world() {
    let mut a = Audio::recorder();
    let mut dig = Meter::default();
    dig.hear(&bounce(&digging(&mut a, 6.0), 6.0));
    let dig = dig.loudness()[0];
    // Every piece from its first note to its last, as a player with the usual settings hears it.
    let play = |piece: usize| {
        let set = crate::ui::menu::Settings::default();
        let mut s = Synth::new(48000.0);
        s.obey(Msg::Volumes([set.master, set.sfx, set.music]));
        s.obey(Msg::Score(Cue::Play(piece)));
        let (mut ear, mut top, mut out) = (Meter::default(), 0.0f32, vec![0.0; 9600]);
        while s.score.playing().is_some() {
            s.render(&mut out);
            ear.hear(&out);
            top = top.max(peak(&out));
        }
        (ear.loudness(), 20.0 * top.log10(), ear.parts.len() as f32 / 10.0)
    };
    std::thread::scope(|scope| {
        for (i, (name, _)) in score::PAGES.iter().enumerate() {
            scope.spawn(move || {
                let ([all, most], top, secs) = play(i);
                println!("{name:8} {secs:.0} s, {all:.1} LUFS, at most {most:.1}, peak {top:.1} dB, digging {dig:.1}");
                assert!((-31.0..-25.0).contains(&all), "{name}: {all:.1} LUFS at the usual volume");
                assert!(most < all + 9.0 && top < -10.0, "{name}: too loud a moment: {most:.1} LUFS, {top:.1} dB");
                assert!(all < dig - 6.0 && most < dig + 1.0, "{name} covers the digging");
            });
        }
    });
    let mut s = Synth::new(48000.0);
    s.obey(Msg::Volumes([1.0, 1.0, 0.0]));
    s.obey(Msg::Score(Cue::Play(0)));
    let mut out = vec![0.0; 480_000];
    s.render(&mut out);
    assert!(peak(&out) < 1e-9, "off is off");
}

/// What the band plays comes out of the mixer as it is, only softer.
#[test]
fn the_mixer_leaves_the_band_alone() {
    let mut s = Synth::new(48000.0);
    s.obey(Msg::Volumes([0.8, 1.0, 0.45]));
    s.obey(Msg::Score(Cue::Play(0)));
    let mut band = score::Score::new(48000.0);
    band.play(0);
    let [mut out, mut want] = [vec![0.0; 480_000], vec![0.0; 480_000]];
    s.render(&mut out);
    band.render(&mut want);
    // Once the slider has settled.
    let (out, want) = (&out[96_000..], &want[96_000..]);
    let level = rms(out) / rms(want);
    let rest: Vec<f32> = out.iter().zip(want).map(|(a, b)| a - b * level).collect();
    let db = 20.0 * (rms(&rest) / rms(out)).log10();
    println!("level {level:.3}, difference {db:.0} dB");
    assert!(level < 1.0 && db < -50.0, "{db:.0} dB");
}

/// With a foe in sight or while the deep breathes the score steps back, softly, and comes forward again.
#[test]
fn the_score_steps_back() {
    let (mut a, heard) = Audio::piped();
    let mut back = |secs: usize, m: Mood| {
        (0..secs * 10).for_each(|_| a.tick(0.1, &m));
        heard.try_iter().filter_map(|m| if let Msg::Back(b) = m { Some(b) } else { None }).last()
    };
    let calm = || mood(20.0, false, Weather::default());
    assert_eq!(back(1, calm()), Some(false));
    assert_eq!(back(1, Mood { foe: true, ..calm() }), Some(true));
    assert_eq!(back(5, calm()), Some(true), "not as soon as it is out of sight");
    assert_eq!(back(2, calm()), Some(false));
    assert_eq!(back(1, Mood { stir: 40.0, ..calm() }), Some(true));
    assert_eq!(back(1, Mood { title: true, foe: true, ..calm() }), Some(true), "it was only just uneasy");
    assert_eq!(back(7, Mood { title: true, foe: true, ..calm() }), Some(false), "never on the title screen");
    let mut s = Synth::new(48000.0);
    s.obey(Msg::Score(Cue::Play(1)));
    let mut plain = Synth::new(48000.0);
    plain.obey(Msg::Score(Cue::Play(1)));
    let mut share = |secs: usize, back: bool| {
        s.obey(Msg::Back(back));
        let (mut a, mut b) = (vec![0.0; secs * 96_000], vec![0.0; secs * 96_000]);
        s.render(&mut a);
        plain.render(&mut b);
        let last = |v: &[f32]| rms(&v[v.len() - 96_000..]);
        last(&a) / last(&b)
    };
    assert!((share(4, false) - 1.0).abs() < 0.01);
    assert!((0.5..0.95).contains(&share(1, true)), "not at once");
    assert!(share(5, true) < 0.35);
    assert!(share(2, false) < 0.8, "it takes its time to come back");
    assert!(share(12, false) > 0.9);
}

/// The Call, the ore that answers, the fanfare, a whistled tune and a farewell are notes that can be
/// heard, not squeaks, in every layer, and while a piece plays they are in its key.
#[test]
fn chimes_are_in_tune() {
    let at = Vec2::ZERO;
    let mut a = Audio::recorder();
    let chimes = |a: &mut Audio, b: &'static BiomeDef, time: f32| -> Vec<f32> {
        a.tick(0.1, &Mood { biome: b, time, ..mood(-1.0, false, Weather::default()) });
        a.handle(&Fx::Ring { at, r: 20.0, color: [1.0; 3], ping: true });
        db().tiles.iter().filter(|t| t.ore).for_each(|t| a.answer(at, t.note, 0.0));
        a.fanfare();
        for c in [acts::Cue::Whistle, acts::Cue::Rise, acts::Cue::Motes] {
            (0..6).for_each(|id| a.pose(c, at, id));
        }
        let tone = |s| if let Sound::Tone(v) = s { Some(v.freq) } else { None };
        take_log(a).into_iter().filter_map(tone).collect()
    };
    for b in &db().biomes {
        for f in chimes(&mut a, b, 0.4) {
            assert!((150.0..3200.0).contains(&f), "{}: a chime at {f:.0} Hz", b.label);
        }
    }
    // By day a piece begins within the minute.
    for i in 0..500 {
        chimes(&mut a, &db().biomes[(i % 3) as usize], 0.1);
    }
    let tune = a.director.tune().expect("a piece plays");
    let notes = tune.scale.map(|s| (tune.root + s) % 12);
    for b in &db().biomes {
        for f in chimes(&mut a, b, 0.1) {
            let key = 69.0 + 12.0 * (f / 440.0).log2();
            assert!((key - key.round()).abs() < 0.05);
            assert!(notes.contains(&(key.round() as i32 % 12)), "{}: {key:.1} is not in {tune:?}", b.label);
        }
    }
}

/// Through the whole client: the title has its music, a world begins without it.
#[test]
fn the_title_plays_and_a_world_begins_quietly() {
    use crate::client::{Client, Keys};
    use crate::sim::body::DT;
    use crate::sim::game::Game;
    use crate::ui::menu::Settings;
    let (audio, heard) = Audio::piped();
    let mut c = Client::new(audio, Settings::default());
    c.save_enabled = false;
    let cues = |c: &mut Client, secs: u32| {
        for _ in 0..secs * 60 {
            c.update(DT, &Keys::default(), vec2(1280.0, 720.0));
        }
        let score = |m| if let Msg::Score(c) = m { Some(c) } else { None };
        heard.try_iter().filter_map(score).collect::<Vec<_>>()
    };
    assert_eq!(cues(&mut c, 4), [Cue::Play(0)]);
    c.enter(Game::new(7), None);
    assert!(matches!(cues(&mut c, 7)[..], [Cue::Fade(s)] if s > 3.0));
    // A gong wants to be alone.
    c.audio.director.hush(0.0);
    let day = cues(&mut c, 110);
    assert!(matches!(day[..], [Cue::Play(p)] if p != 0), "{day:?}");
    c.game.fx_at(Sfx::Gong, c.game.player.body.center());
    assert!(matches!(cues(&mut c, 1)[..], [Cue::Fade(_)]));
}

#[test]
fn mix_is_balanced() {
    let mut a = Audio::recorder();
    let dig = digging(&mut a, 6.0);
    let digging = rms(&bounce(&dig, 6.0));
    let day = rms(&bounce_with(&[], ambience(&mood(0.0, false, Weather::default())), 10.0)[96000..]);
    let cave = rms(&bounce_with(&[], ambience(&mood(80.0, false, Weather::default())), 10.0)[96000..]);
    let rain = Weather { rain: 1.0, ..Default::default() };
    let rain = rms(&bounce_with(&[], ambience(&mood(0.0, false, rain)), 10.0)[96000..]);
    println!("rms: digging {digging:.3}, day {day:.3}, cave {cave:.3}, rain {rain:.3}");
    assert!(digging > 0.04 && digging < 0.3, "digging is clearly heard");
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

/// Nightfall is no switch: all day long no loop moves faster than a slow fade, and between the last
/// birds and the crickets there is a quiet moment.
#[test]
fn the_evening_comes_slowly() {
    let at = |s: u32| {
        let time = s as f32 / DAY_SECS;
        let [birds, crickets, ..] =
            ambience(&Mood { time: time.fract(), ..mood(0.0, false, Weather::default()) });
        (birds, crickets)
    };
    for s in 0..DAY_SECS as u32 {
        let (a, b) = (at(s), at(s + 1));
        let step = (a.0 - b.0).abs().max((a.1 - b.1).abs());
        assert!(step < 0.1, "a jump of {step:.2} at {s} s");
    }
    let (birds, crickets) = at(406);
    assert!(birds + crickets < 0.4, "the light is gone: birds {birds:.2}, crickets {crickets:.2}");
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

/// What is heard a thousand times a day neither clicks nor hisses: no peak stands high above the sound
/// it belongs to, and little of it lies where the ear is hurt.
#[test]
fn the_everyday_is_soft() {
    let b = bank();
    for (i, c) in b.clips.iter().enumerate() {
        let (g, name) = (b.group_of[i], b.names[i]);
        let mut ear = Meter::default();
        c.data.iter().for_each(|v| ear.hear(&[*v, *v]));
        let crest = 20.0 * (peak(&c.data) / loudest(c)).log10();
        let hz = ear.brightness() * c.rate as f32 / 48000.0;
        println!("{name:14} crest {crest:4.1} dB, {hz:5.0} Hz");
        if matches!(g, G::Thunder | G::TreeCrack | G::CaveIn | G::Boom) {
            // Rare and great, they may startle.
            continue;
        }
        let most = match g {
            G::GlassHit | G::GlassBreak => 6200.0,
            G::Leaves | G::Bite => 4800.0,
            _ => 3700.0,
        };
        assert!(crest < 14.0, "{name} clicks: its peak is {crest:.1} dB above it");
        assert!(hz < most, "{name} hisses: {hz:.0} Hz");
    }
    // The menu is made of the same wood, and nearly as quiet as a thought.
    let mut a = Audio::recorder();
    a.click(true);
    a.click(false);
    a.hover();
    let log = take_log(&mut a);
    let wood = |s: &&Sound| matches!(s, Sound::Shot(s) if b.group_of[s.clip as usize] == G::WoodHit);
    assert_eq!(log.iter().filter(wood).count(), 3);
    assert!(peak(&bounce(&log[..2], 1.0)) < 0.06);
}

/// The places never come round: whoever stands at a river for a while hears no pattern in it.
#[test]
fn no_place_comes_round() {
    for (i, g) in AMB.iter().enumerate() {
        let mut level = [0.0; AMB.len()];
        level[i] = 1.0;
        // How loud one ear hears each fiftieth of a second.
        let env: Vec<f32> =
            bounce_with(&[], level, 60.0)[8 * 96_000..].chunks(1920).map(|p| rms(p).ln()).collect();
        let mean = env.iter().sum::<f32>() / env.len() as f32;
        let env: Vec<f32> = env.iter().map(|v| v - mean).collect();
        let like = |lag: usize| {
            let (a, b) = (&env[lag..], &env[..env.len() - lag]);
            let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
            dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
        };
        let (most, lag) =
            (60..1500).map(|l| (like(l), l)).max_by(|a, b| a.0.total_cmp(&b.0)).expect("some lags");
        println!("{g:?}: after {:.2} s it is {most:.2} like itself", lag as f32 / 50.0);
        assert!(most < 0.7, "{g:?} comes round after {:.2} s ({most:.2})", lag as f32 / 50.0);
    }
}

/// The latest and fastest stretch ends before its recording does, whatever the rate of the device.
#[test]
fn no_stretch_runs_out() {
    for g in AMB {
        let c = &bank().clips[bank().first(g)];
        for rate in [22050.0, 44100.0, 48000.0, 96000.0, 192_000.0] {
            let mut s = Stretch::new(c, rate, 0.0, [1.0; 3]);
            while s.t < 1.0 {
                s.next(c);
            }
            let left = c.data.len() as f64 - s.pos;
            assert!((1.0..400.0).contains(&left), "{g:?} at {rate} Hz: {left:.0} samples left");
        }
    }
}

/// By night the crickets are the softest place of all, and hands and feet are softer than by day.
#[test]
fn the_night_is_the_softest() {
    let loud = |i: usize| {
        let mut level = [0.0; AMB.len()];
        level[i] = 1.0;
        let mut ear = Meter::default();
        ear.hear(&bounce_with(&[], level, 40.0)[8 * 96_000..]);
        ear.loudness()[0]
    };
    let all: Vec<f32> = (0..AMB.len()).map(loud).collect();
    println!("{AMB:?} {all:.1?} LUFS");
    let crickets = all[1];
    assert!(all.iter().enumerate().all(|(i, v)| i == 1 || *v > crickets + 1.0), "{all:?}");
    let steps = |night: bool| {
        let mut a = Audio::recorder();
        a.tick(0.1, &mood(0.0, night, Weather::default()));
        take_log(&mut a);
        // The same dice by day and by night, so that only the night makes a difference.
        a.rng = Rng::new(9);
        (0..60).for_each(|_| a.effect(Sfx::Footstep(tile::GRASS), Vec2::ZERO));
        let mut ear = Meter::default();
        for s in take_log(&mut a) {
            ear.hear(&bounce(&[s], 0.4));
        }
        (ear.loudness()[0], ear.brightness())
    };
    let (day, dark) = (steps(false), steps(true));
    println!("steps by day {day:.1?}, by night {dark:.1?}");
    assert!(dark.0 < day.0 - 1.5 && dark.1 < day.1 * 0.97);
}

/// Rain on the roof of the mountain is a dull murmur, not the hiss of the open land.
#[test]
fn weather_is_dull_under_the_ground() {
    let rain = |under: f32| {
        let mut s = Synth::new(48000.0);
        let mut level = [0.0; AMB.len()];
        level[2] = 1.0;
        s.ambience(level);
        s.obey(Msg::Stand { under, fire: 0.0 });
        let mut out = vec![0.0; 12 * 96_000];
        out.chunks_mut(1600).for_each(|p| s.render(p));
        let mut ear = Meter::default();
        ear.hear(&out[6 * 96_000..]);
        ear.brightness()
    };
    let (open, deep) = (rain(0.0), rain(1.0));
    println!("rain: {open:.0} Hz in the open, {deep:.0} Hz underneath");
    assert!(deep < open * 0.6);
}

/// A fire is heard near it, from the side where it burns.
#[test]
fn a_fire_crackles_where_it_burns() {
    use crate::client::{Client, Keys};
    use crate::sim::body::DT;
    use crate::sim::game::Game;
    use crate::ui::menu::Settings;
    let (audio, heard) = Audio::piped();
    let mut c = Client::new(audio, Settings::default());
    c.save_enabled = false;
    let mut g = Game::new(7);
    let (hx, hy) = g.world.hearth;
    g.player.teleport(vec2(hx as f32 + 30.0, hy as f32 - 40.0));
    c.enter(g, None);
    let listen = |c: &mut Client| {
        c.update(DT, &Keys::default(), vec2(1280.0, 720.0));
        let side =
            heard.try_iter().filter_map(|m| if let Msg::Stand { fire, .. } = m { Some(fire) } else { None });
        (c.audio.amb[AMB.len() - 1], side.last().expect("where one stands"))
    };
    assert_eq!(listen(&mut c), (0.0, 0.0));
    let at = c.game.player.body.center();
    c.game.world.set(at.x as i32 - 4, at.y as i32, tile::CAMPFIRE);
    let (near, side) = listen(&mut c);
    assert!(near > 0.5 && side < -0.2, "{near:.2} on side {side:.2}");
    let mut s = Synth::new(48000.0);
    let mut level = [0.0; AMB.len()];
    level[AMB.len() - 1] = near;
    s.ambience(level);
    s.obey(Msg::Stand { under: 0.0, fire: side });
    let mut out = vec![0.0; 6 * 96_000];
    out.chunks_mut(1600).for_each(|p| s.render(p));
    let ear = |i: usize| rms(&out[96_000..].iter().skip(i).step_by(2).copied().collect::<Vec<_>>());
    assert!(ear(0) > ear(1) * 1.2 && ear(1) > 0.0, "left {:.4}, right {:.4}", ear(0), ear(1));
}
