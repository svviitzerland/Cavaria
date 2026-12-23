//! The desk: it seats the band in one hall, gives everybody their level, their colour and their distance, and puts the
//! sum on tape. `Band` holds all of it and plays a page.

use super::band::{BLOCK, Block, Voice, gain};
use super::hall::{self, Room, between};
use super::page::{PARTS, Piece, glide};
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// How one instrument stands in the picture.
#[derive(Clone, Copy)]
pub struct Strip {
    /// dB against what it gives by itself.
    pub level: f32,
    /// Side from -1 (left) to 1 (right), and how wide it is there: 0 is a point, 1 as the microphones took it.
    pub place: f32,
    pub width: f32,
    /// Below so many Hz there is nothing to hear but rumble.
    pub cut: f32,
    /// Two hills or dents: Hz, dB, and how narrow.
    pub hills: [(f32, f32, f32); 2],
    /// dB for all that lies above so many Hz.
    pub shelf: (f32, f32),
    /// dB of it that go to the small room and to the hall, and the ms before they answer. Who sits near gets
    /// little of it and late, who sits far much and soon.
    pub room: f32,
    pub hall: f32,
    pub gap: f32,
}

/// Who sits in the band.
pub struct Seat {
    pub name: &'static str,
    pub make: fn(f32) -> Box<dyn Voice>,
    /// Ms from the call of a note to its tone: the hammer has to come up first. So it is called that much early.
    pub early: f32,
    pub strip: Strip,
}

/// The sum on tape: dB before it, and the edge above which tape grows dull, in Hz.
const DRIVE: f32 = 8.5;
const DULL: f32 = 9500.0;

/// One filter for both sides, of the kind that stays exact with deep tones.
#[derive(Clone, Copy)]
struct Filter {
    take: [f32; 3],
    give: [f32; 3],
    held: [[f32; 2]; 2],
}
impl Filter {
    fn new(hz: f32, wide: f32, rate: f32, give: impl Fn(f32) -> [f32; 3]) -> Self {
        let g = (PI * hz.min(rate * 0.45) / rate).tan();
        let a = 1.0 / (1.0 + g * (g + wide));
        Filter { take: [a, g * a, g * g * a], give: give(wide), held: [[0.0; 2]; 2] }
    }
    fn low_cut(hz: f32, rate: f32) -> Self {
        Self::new(hz, 2f32.sqrt(), rate, |k| [1.0, -k, -1.0])
    }
    fn high_cut(hz: f32, rate: f32) -> Self {
        Self::new(hz, 1.6, rate, |_| [0.0, 0.0, 1.0])
    }
    fn hill((hz, db, narrow): (f32, f32, f32), rate: f32) -> Self {
        let a = gain(db / 2.0);
        Self::new(hz, 1.0 / (narrow * a), rate, |k| [1.0, k * (a * a - 1.0), 0.0])
    }
    fn shelf((hz, db): (f32, f32), rate: f32) -> Self {
        let a = gain(db / 2.0);
        // The edge is moved so that `hz` is half way up.
        let hz = (PI * hz / rate).tan() * a.sqrt();
        Self::new(hz.atan() * rate / PI, 1.6, rate, |k| [a * a, k * (1.0 - a) * a, 1.0 - a * a])
    }
    fn pass(&mut self, sound: &mut Block) {
        let ([a, b, c], [m, n, o]) = (self.take, self.give);
        for frame in sound {
            for (v, held) in frame.iter_mut().zip(&mut self.held) {
                let rest = *v - held[1];
                let x = a * held[0] + b * rest;
                let y = held[1] + b * held[0] + c * rest;
                *held = [2.0 * x - held[0], 2.0 * y - held[1]];
                *v = m * *v + n * x + o * y;
            }
        }
    }
}

/// The last frames of a sound, both sides, a power of two of them.
struct Past {
    frames: Vec<[f32; 2]>,
    at: usize,
}
impl Past {
    fn new(frames: usize) -> Self {
        Past { frames: vec![[0.0; 2]; (frames + BLOCK).next_power_of_two()], at: 0 }
    }
    fn put(&mut self, frame: [f32; 2]) {
        self.at = (self.at + 1) & (self.frames.len() - 1);
        self.frames[self.at] = frame;
    }
    fn get(&self, back: usize) -> [f32; 2] {
        self.frames[self.at.wrapping_sub(back) & (self.frames.len() - 1)]
    }
}

/// The way of one instrument over the desk.
struct Channel {
    filters: Vec<Filter>,
    /// Level of what both sides share for left and right, and of what they do not.
    middle: [f32; 2],
    sides: f32,
    /// The ear further away hears it a little later.
    past: Past,
    late: [usize; 2],
    room: f32,
    hall: f32,
    gap: usize,
}
impl Channel {
    fn new(s: &Strip, rate: f32) -> Self {
        let place = s.place.clamp(-1.0, 1.0);
        let turn = (place + 1.0) * FRAC_PI_4;
        let level = gain(s.level);
        let late = |side: f32| ((side * place).max(0.0) * 0.000_3 * rate).round() as usize;
        let mut filters = vec![Filter::low_cut(s.cut, rate)];
        filters.extend(s.hills.iter().filter(|b| b.1 != 0.0).map(|b| Filter::hill(*b, rate)));
        filters.push(Filter::shelf(s.shelf, rate));
        Channel {
            filters,
            middle: [turn.cos(), turn.sin()].map(|v| v * level * 2f32.sqrt()),
            sides: s.width * level,
            past: Past::new((rate * 0.001) as usize),
            late: [late(1.0), late(-1.0)],
            room: gain(s.room),
            hall: gain(s.hall),
            gap: (s.gap / 1000.0 * rate) as usize,
        }
    }
    fn pass(&mut self, sound: &mut Block) {
        for f in &mut self.filters {
            f.pass(sound);
        }
        for frame in sound {
            let (middle, side) =
                (f32::midpoint(frame[0], frame[1]), (frame[0] - frame[1]) / 2.0 * self.sides);
            self.past.put([middle * self.middle[0] + side, middle * self.middle[1] - side]);
            *frame = [self.past.get(self.late[0])[0], self.past.get(self.late[1])[1]];
        }
    }
}

/// Holds the sum together: it takes a dB or two off when many play, so slowly that nobody hears it work.
struct Glue {
    /// Strength of the sound as the glue feels it, and the level it gives now.
    felt: f32,
    level: f32,
    deep: [f32; 2],
}
impl Glue {
    /// It begins to work near this level (dB), and then takes this share of what is above.
    const FROM: f32 = -23.0;
    const SHARE: f32 = 0.33;
    /// Seconds in which it follows a sound that grows, and one that fades.
    const UP: f32 = 0.12;
    const DOWN: f32 = 0.9;

    fn pass(&mut self, sound: &mut Block, rate: f32) {
        let (block, low) = (BLOCK as f32 / rate, 1.0 - (-TAU * 110.0 / rate).exp());
        let mut power = 0.0;
        for frame in sound.iter() {
            for (v, deep) in frame.iter().zip(&mut self.deep) {
                *deep += (v - *deep) * low;
                power += (v - *deep) * (v - *deep);
            }
        }
        power /= 2.0 * BLOCK as f32;
        let secs = if power > self.felt { Self::UP } else { Self::DOWN };
        self.felt += (power - self.felt) * (1.0 - (-block / secs).exp());
        let over = 10.0 * (self.felt + 1e-9).log10() - Self::FROM;
        let to = gain(-Self::SHARE * 3.0 * (over / 3.0).exp().ln_1p());
        let step = (to - self.level) / BLOCK as f32;
        for frame in sound {
            self.level += step;
            *frame = frame.map(|v| v * self.level);
        }
    }
}

/// An old tape in good order: it gives way softly to what is loud, takes the edge off the highest tones, and its
/// reel does not turn quite evenly.
struct Tape {
    past: Past,
    dull: Filter,
    /// Turns of the two slow waves of the reel.
    turn: [f32; 2],
}
impl Tape {
    /// Turns in a second, and how far (in seconds) each moves the sound: about one cent.
    const REEL: [(f32, f32); 2] = [(0.37, 0.000_16), (0.83, 0.000_04)];
    /// It never gets louder than this.
    const MOST: f32 = 0.62;

    fn late(&self) -> f32 {
        self.turn.iter().zip(Self::REEL).map(|(t, (_, far))| far * (1.0 + (TAU * t).sin())).sum::<f32>()
    }
    fn pass(&mut self, sound: &mut Block, rate: f32) {
        let from = self.late() * rate + 2.0;
        for (t, (hz, _)) in self.turn.iter_mut().zip(Self::REEL) {
            *t = (*t + hz * BLOCK as f32 / rate).fract();
        }
        let step = (self.late() * rate + 2.0 - from) / BLOCK as f32;
        for (t, frame) in sound.iter_mut().enumerate() {
            self.past.put(frame.map(|v| v / (1.0 + (v / Self::MOST).powi(2)).sqrt()));
            let back = from + step * t as f32;
            let (n, part) = (back as usize, back.fract());
            let near = [n - 1, n, n + 1, n + 2].map(|n| self.past.get(n));
            *frame = [0, 1].map(|side| between(near.map(|f| f[side]), part));
        }
        self.dull.pass(sound);
    }
}

struct Chair {
    voice: Box<dyn Voice>,
    channel: Channel,
}

/// The whole band with its hall, playing one page after the other.
pub struct Band {
    rate: f32,
    seats: &'static [Seat],
    chairs: Vec<Chair>,
    room: Room,
    hall: Room,
    glue: Glue,
    tape: Tape,
    piece: Piece,
    /// Frames since the piece began, and the next note of it.
    now: usize,
    next: usize,
    pedal: f32,
    /// Level of the last block.
    loud: f32,
}
impl Band {
    pub fn new(rate: f32, seats: &'static [Seat]) -> Self {
        let chair = |s: &Seat| Chair { voice: (s.make)(rate), channel: Channel::new(&s.strip, rate) };
        Band {
            rate,
            seats,
            chairs: seats.iter().map(chair).collect(),
            room: Room::new(&hall::ROOM, rate),
            hall: Room::new(&hall::HALL, rate),
            glue: Glue { felt: 0.0, level: 1.0, deep: [0.0; 2] },
            tape: Tape {
                past: Past::new((rate * 0.001) as usize),
                dull: Filter::high_cut(DULL, rate),
                turn: [0.0, 0.3],
            },
            piece: Piece::default(),
            now: 0,
            next: 0,
            pedal: 0.0,
            loud: 0.0,
        }
    }
    /// Puts a piece on the stands and begins it, at this second of it.
    pub fn open(&mut self, piece: Piece, from: f32) -> Result<(), String> {
        for (seat, chair) in self.seats.iter().zip(&mut self.chairs) {
            let mut strip = seat.strip;
            for (_, what, by) in piece.mix.iter().filter(|m| m.0 == seat.name || m.0 == "all") {
                match what.as_str() {
                    "level" => strip.level += by,
                    "room" => strip.room += by,
                    "hall" => strip.hall += by,
                    "place" => strip.place = by / 100.0,
                    "width" => strip.width = by / 100.0,
                    "high" => strip.shelf.1 += by,
                    _ => {
                        return Err(format!(
                            "mix {}: no \"{what}\", only level room hall place width high",
                            seat.name
                        ));
                    }
                }
            }
            chair.channel = Channel::new(&strip, self.rate);
        }
        if let Some(m) = piece.mix.iter().find(|m| m.0 != "all" && self.seats.iter().all(|s| s.name != m.0)) {
            return Err(format!("mix: who is {}?", m.0));
        }
        let mut piece = piece;
        for e in &mut piece.events {
            e.secs -= self.seat(e.part).map_or(0.0, |s| self.seats[s].early / 1000.0);
        }
        piece.events.sort_by(|a, b| a.secs.total_cmp(&b.secs));
        let foot = self.seats.iter().find(|s| s.name == "piano").map_or(0.0, |s| s.early / 1000.0);
        piece.pedal.iter_mut().for_each(|p| p.0 -= foot);
        self.now = (from * self.rate) as usize;
        self.next = piece.events.partition_point(|e| e.secs < from - 0.03);
        self.piece = piece;
        Ok(())
    }
    fn seat(&self, part: usize) -> Option<usize> {
        self.seats.iter().position(|s| s.name == PARTS[part].seat)
    }
    /// Nothing more comes, and nothing can be heard any more.
    pub fn over(&self) -> bool {
        self.next == self.piece.events.len()
            && self.loud < 3e-5
            && self.chairs.iter().all(|c| c.voice.still())
    }
    /// The next block, finished.
    pub fn play(&mut self, out: &mut Block) {
        self.notes();
        *out = [[0.0; 2]; BLOCK];
        for chair in &mut self.chairs {
            if chair.voice.still() {
                continue;
            }
            let mut sound = [[0.0; 2]; BLOCK];
            chair.voice.play(&mut sound);
            chair.channel.pass(&mut sound);
            self.room.send(&sound, chair.channel.room, chair.channel.gap / 2);
            self.hall.send(&sound, chair.channel.hall, chair.channel.gap);
            for (o, s) in out.iter_mut().zip(&sound) {
                *o = [o[0] + s[0], o[1] + s[1]];
            }
        }
        self.room.play(out);
        self.hall.play(out);
        for v in out.iter_mut().flatten() {
            *v *= gain(DRIVE);
        }
        self.glue.pass(out, self.rate);
        self.tape.pass(out, self.rate);
        self.loud = out.iter().flatten().fold(0.0, |m, v| v.abs().max(m));
        self.now += BLOCK;
    }
    /// Hands out the notes of this block, and moves the pedal.
    fn notes(&mut self) {
        while let Some(e) = self.piece.events.get(self.next) {
            let wait = ((e.secs * self.rate) as usize).saturating_sub(self.now);
            if wait >= BLOCK {
                break;
            }
            if let Some(i) = self.seat(e.part) {
                self.chairs[i].voice.note(&e.note, wait);
            }
            self.next += 1;
        }
        let pedal = glide(&self.piece.pedal, self.now as f32 / self.rate).unwrap_or(0.0);
        if (pedal - self.pedal).abs() > 0.001 {
            for chair in &mut self.chairs {
                chair.voice.pedal(pedal);
            }
            self.pedal = pedal;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::band::{BLOCK, Block};
    use super::super::desk::Band;
    use super::super::hall::{HALL, ROOM, Room};
    use super::super::page::{PARTS, Piece};
    use super::super::seats::SEATS;

    const PAGE: &str = "name A test\nbeats 4\npace 1=60\nphrase 1=0\nuneven 0 0\nlead 0
bar 1
right | D4+F#4+A4:2@40 E5:2/3@50 | _:4 | -:1 'B4 C5:1t C5 C5 E5:1 |
violin1 | (A4:4@20-40-30 | B4:2@30 C5:2@50) | (E5:2@20 F5:2@40) |
bar 4
left | C2:4@30 |
";

    #[test]
    fn a_page_is_played_as_it_is_written() {
        let p = Piece::read(PAGE).unwrap();
        let of =
            |name: &str| p.events.iter().filter(|e| PARTS[e.part].name == name).copied().collect::<Vec<_>>();
        let right = of("right");
        // The chord is rolled from below and its highest note carries it.
        assert_eq!(right[..3].iter().map(|e| e.note.key).collect::<Vec<_>>(), [62.0, 66.0, 69.0]);
        assert!(
            right[0].secs < right[1].secs
                && right[1].secs < right[2].secs
                && right[2].secs < right[0].secs + 0.05
        );
        assert!(right[0].note.touch < right[2].note.touch && (right[2].note.touch - 0.4).abs() < 1e-3);
        // The held note goes on over the bar line.
        assert!((right[3].note.secs - 6.0).abs() < 0.01, "{:?}", right[3]);
        // A small note comes just before the next, and three triplets fill two beats.
        let bar = p.bars[2];
        assert!(right[4].note.key == 71.0 && right[4].secs < bar + 1.0 && right[4].secs > bar + 0.85);
        assert!((right[8].secs - bar - 3.0).abs() < 0.01, "{:?}", right[8]);
        // Under a bow a note grows towards the next, and every one but the first is bound.
        let violins = of("violin1");
        assert_eq!(
            violins.iter().map(|e| e.note.bound).collect::<Vec<_>>(),
            [false, true, true, false, true]
        );
        assert_eq!(violins[0].note.swell, [0.4, 0.3]);
        assert_eq!(violins[1].note.swell, [0.4, 0.5]);
        assert!(violins[2].note.swell[1] < 0.5, "it lets go at the end");
        // The pedal goes down with the piano, changes with every bar and with every new harmony.
        assert!(p.pedal.iter().filter(|m| m.1 == 0.0).count() >= 4);
    }

    /// Two lines for one guitar: the first carries the melody and comes a hair early, the other one and the piano are the rest.
    #[test]
    fn only_the_first_line_of_a_part_is_the_melody() {
        let page = "beats 4\npace 1=60\nuneven 0 0\nmelody 1=guitar\nlead 20\nbar 1
right | A4:4@30 |
guitar | E4:4@50 |
guitar | E3:2@30 B3:2 |
";
        let p = Piece::read(page).unwrap();
        let begins = p.bars[0];
        for e in &p.events {
            let tune = e.note.key == 64.0;
            assert_eq!(e.tune, tune, "{e:?}");
            let early = begins + e.beat - e.secs;
            assert!((early - if tune { 0.02 } else { 0.0 }).abs() < 1e-3, "{e:?}");
        }
    }

    #[test]
    fn a_mistake_is_told_with_its_place() {
        for (line, says) in [
            ("right | C4:3 |", "line 2: right, bar 1: 3.00 beats, 1.00 too few"),
            ("right | C4:4 | C4:5 |", "bar 2: 5.00 beats, 1.00 too many"),
            ("right | H4:4 |", "no such note"),
            ("violin1 | C3:4 |", "cannot play C3"),
            ("rigth | C4:4 |", "what is \"rigth\"?"),
            ("right | C4:4 |\nleft | C4:4 | C4:4 |", "right has 1 bars but left has 2"),
            ("right | (C4:4 |", "at the end: above this, right has a ( without a )"),
            ("viola | (D4:4 |\nbar 2\nright | C4:4 |\nbar 3\n", "above this, viola has a ( without a )"),
            ("viola | D4:4 |\nbar 2\nright | C4:4 |\nbar 3\nviola | _:4 |", "nothing before the _"),
            ("right | =3 |", "bar 3 of this line is not there"),
            ("right | _:4 |", "nothing before the _"),
            ("right | C4:4 |\nbar 3", "says bar 3, but the lines before it end with bar 1"),
            ("pace 5=60 1=50", "in order"),
            ("pedal | down:4 |", "the pedal knows new, up and _"),
        ] {
            let e = Piece::read(&format!("beats 4\n{line}\n")).err().unwrap_or_default();
            assert!(e.contains(says), "{line}: {e}");
        }
    }

    fn play(rate: f32) -> Vec<[f32; 2]> {
        let mut band = Band::new(rate, &SEATS);
        band.open(Piece::read(PAGE).unwrap(), 0.0).unwrap();
        let mut out = vec![];
        for _ in 0..(6.0 * rate) as usize / BLOCK {
            let mut block = [[0.0; 2]; BLOCK];
            band.play(&mut block);
            out.extend(block);
        }
        out
    }

    #[test]
    fn the_same_page_always_sounds_the_same() {
        let a = play(48_000.0);
        assert!(a.iter().eq(&play(48_000.0)));
        let most = a.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((0.01..0.5).contains(&most), "{most}");
        let loud =
            |v: &[[f32; 2]]| (v.iter().flatten().map(|v| v * v).sum::<f32>() / v.len() as f32).log10() * 10.0;
        let (at_48, at_44) = (loud(&a), loud(&play(44_100.0)));
        assert!((at_48 - at_44).abs() < 1.0, "{at_48} {at_44}");
    }

    #[test]
    fn a_room_dies_away_evenly_and_is_wide() {
        for (plan, secs) in [(&HALL, 2.2), (&ROOM, 0.4)] {
            let rate = 48_000.0;
            let mut room = Room::new(plan, rate);
            let mut hit: Block = [[0.0; 2]; BLOCK];
            hit[0] = [1.0; 2];
            room.send(&hit, 1.0, 0);
            let (mut power, mut both) = ([0.0f32; 4], [0.0f32; 3]);
            let step = (secs / 4.0 * rate) as usize / BLOCK;
            for i in 0..step * 5 {
                let mut out: Block = [[0.0; 2]; BLOCK];
                room.play(&mut out);
                for [l, r] in out {
                    if i >= step {
                        power[i / step - 1] += l * l + r * r;
                        both = [both[0] + l * l, both[1] + r * r, both[2] + l * r];
                    }
                }
            }
            // Every quarter of its time takes 15 dB away.
            for (a, b) in power.iter().zip(&power[1..]) {
                let fall = 10.0 * (a / b).log10();
                assert!((13.0..23.0).contains(&fall), "{fall} {power:?}");
            }
            assert!((both[2] / (both[0] * both[1]).sqrt()).abs() < 0.2);
        }
    }
}
