//! The notation: a piece is a page of text that a person can read and change (see `HOWTO.md`).
//!
//! What is written is read first, in bars and beats (`Reader`). Then it is played, in seconds (`Reader::play`): the
//! tempo breathes, chords are rolled from below, the melody comes a hair before the rest, and no two notes are quite
//! alike. Nothing of that is left to chance: the same page always sounds the same.

use super::band::{Noise, Note};

/// Who can play, and what is usual for them.
pub struct Part {
    pub name: &'static str,
    /// The instrument, as the desk calls it.
    pub seat: &'static str,
    /// Lowest and highest note.
    range: [i32; 2],
    /// Ms from one note of a chord to the next.
    roll: f32,
    /// How strong the notes of a chord are beside the one that carries it: the highest, or the lowest (then below 0).
    under: f32,
    way: Way,
}
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// A key is held for its length. The pedal does the rest.
    Keys,
    /// Every note rings to the end of its bar.
    Rings,
    /// Every note can swell and go over into the next. A bow takes a moment to speak, so it begins so many ms early.
    Bows(f32),
}
const fn part(
    name: &'static str,
    seat: &'static str,
    range: [i32; 2],
    roll: f32,
    under: f32,
    way: Way,
) -> Part {
    Part { name, seat, range, roll, under, way }
}
pub const PARTS: [Part; 13] = [
    part("right", "piano", [21, 108], 11.0, 0.74, Way::Keys),
    part("inner", "piano", [21, 108], 12.0, 0.84, Way::Keys),
    part("left", "piano", [21, 108], 15.0, -0.84, Way::Keys),
    part("violin1", "violin1", [55, 100], 0.0, 1.0, Way::Bows(130.0)),
    part("violin2", "violin2", [55, 100], 0.0, 1.0, Way::Bows(130.0)),
    part("viola", "viola", [48, 91], 0.0, 1.0, Way::Bows(130.0)),
    part("cello", "cello", [36, 81], 0.0, 1.0, Way::Bows(170.0)),
    part("bass", "bass", [28, 67], 0.0, 1.0, Way::Bows(170.0)),
    part("solocello", "solocello", [36, 81], 0.0, 1.0, Way::Bows(70.0)),
    part("soloviola", "soloviola", [48, 91], 0.0, 1.0, Way::Bows(70.0)),
    part("guitar", "guitar", [38, 86], 24.0, 0.84, Way::Rings),
    part("harp", "harp", [24, 103], 42.0, 0.84, Way::Rings),
    part("celesta", "celesta", [60, 108], 14.0, 0.8, Way::Rings),
];
/// Who takes the notes of a chord on the line `strings`, the highest first.
const DEAL: [&[&str]; 5] = [
    &["violin1"],
    &["violin1", "cello"],
    &["violin1", "viola", "cello"],
    &["violin1", "violin2", "viola", "cello"],
    &["violin1", "violin2", "viola", "cello", "bass"],
];

/// The place of a part in `PARTS`.
fn part_of(name: &str) -> Option<usize> {
    PARTS.iter().position(|p| p.name == name)
}

/// A part begins a note.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub secs: f32,
    pub part: usize,
    pub note: Note,
    /// The beat it stands on, and for how many it is held, as written.
    pub beat: f32,
    pub beats: f32,
    /// It belongs to the melody.
    pub tune: bool,
}

/// A piece, ready to be played.
#[derive(Clone, Default)]
pub struct Piece {
    pub name: String,
    pub events: Vec<Event>,
    /// How far down the pedal of the piano is, at seconds.
    pub pedal: Marks,
    /// Who carries the melody, from which beat on.
    pub melody: Vec<(f32, usize)>,
    /// The second in which each bar begins, and in which the last one ends.
    pub bars: Vec<f32>,
    /// Beats in a bar.
    pub beats: f32,
    /// What this piece wants different at the desk: instrument, what, how much.
    pub mix: Vec<(String, String, f32)>,
}

// ---------------------------------------------------------------------------------------------
// Time
// ---------------------------------------------------------------------------------------------

/// Values at beats, with even glides between them. Two on the same beat are a jump.
pub type Marks = Vec<(f32, f32)>;

pub fn glide(marks: &[(f32, f32)], beat: f32) -> Option<f32> {
    let next = marks.partition_point(|m| m.0 <= beat);
    let (last, next) = (marks[..next].last(), marks.get(next));
    match (last, next) {
        (Some(a), Some(b)) => Some(a.1 + (b.1 - a.1) * (beat - a.0) / (b.0 - a.0)),
        (Some(a), None) | (None, Some(a)) => Some(a.1),
        (None, None) => None,
    }
}

/// Every phrase leans into its middle: -2/3 at both ends, 1/3 there, 0 on average.
fn arch(x: f32) -> f32 {
    1.0 / 3.0 - (2.0 * x - 1.0).powi(2)
}

/// Steps in a beat with an even tempo.
const FINE: f32 = 24.0;
/// Seconds before the first beat, for the foot and for a melody that comes early.
const BREATH: f32 = 0.25;

struct Clock {
    /// Seconds after every step.
    secs: Vec<f32>,
    waits: Marks,
}
impl Clock {
    fn new(page: &Reader, beats: f32) -> Self {
        let mut now = f64::from(BREATH);
        let mut secs = vec![BREATH];
        for i in 0..((beats + 64.0) * FINE) as usize {
            let beat = (i as f32 + 0.5) / FINE;
            // Every bar leans a little too, in the same way as the phrase it belongs to.
            let bar = arch((beat / page.beats).fract());
            let bpm = glide(&page.pace, beat).unwrap_or(60.0)
                * (1.0 + page.bow(beat) + page.share(beat) * 0.3 * bar);
            let bpm = bpm * (1.0 + 0.35 * page.uneven[1] * drift(beat));
            now += f64::from(60.0 / (bpm * FINE));
            secs.push(now as f32);
        }
        Clock { secs, waits: page.waits.clone() }
    }
    fn at(&self, beat: f32) -> f32 {
        let step = (beat * FINE).clamp(0.0, self.secs.len() as f32 - 1.01);
        let (a, b) = (self.secs[step as usize], self.secs[step as usize + 1]);
        a + (b - a) * step.fract()
            + self.waits.iter().filter(|w| w.0 <= beat + 0.01).map(|w| w.1).sum::<f32>()
    }
}

// ---------------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------------

/// A note as it stands on the page. Beats count from the beginning, touch is told from 0 to 1.
struct Written {
    part: usize,
    /// It stands in the first line of its part. Only that one can carry the melody.
    first: bool,
    at: f32,
    held: f32,
    key: i32,
    /// At its start, middle and end, and whether only the start was written.
    touch: [f32; 3],
    plain: bool,
    bound: bool,
    /// The next note is bound to this one.
    goes_on: bool,
    /// Seconds after its beat.
    late: f32,
}

/// One word of a line: `(D4@30+A4:1.5/2@40-50-30%20<15`.
#[derive(Default)]
struct Word {
    /// Keys with a touch of their own.
    keys: Vec<(i32, Option<f32>)>,
    tie: bool,
    /// A bow (slur) begins or ends here.
    opens: bool,
    closes: bool,
    step: Option<f32>,
    held: Option<f32>,
    touch: Option<Vec<f32>>,
    roll: Option<f32>,
    late: f32,
}

/// A bar as it was written, to be played again: text, step and touch before it, and its strength.
#[derive(Clone)]
struct Bar {
    number: usize,
    text: String,
    step: f32,
    touch: f32,
    share: f32,
}

/// A line of notes. What is not written stays as it was in the note before.
struct Line {
    name: String,
    /// The first, second .. line of this name in a system.
    voice: usize,
    at: f32,
    step: f32,
    touch: f32,
    /// Inside a bow.
    bowed: bool,
    /// Its last notes, as places in the list of all.
    last: Vec<usize>,
    bars: Vec<Bar>,
}

impl Line {
    fn unclosed(&self) -> String {
        format!("above this, {} has a ( without a )", self.name)
    }
}

struct Reader {
    piece: Piece,
    beats: f32,
    shift: i32,
    cents: f32,
    pace: Marks,
    phrases: Marks,
    waits: Marks,
    /// For one part, or for all.
    loud: Vec<(Option<usize>, Marks)>,
    /// Seconds by which the melody comes before the rest.
    lead: f32,
    uneven: [f32; 2],
    /// The first beat of the lines being read, and the lines so far.
    system: f32,
    seen: Vec<usize>,
    lines: Vec<Line>,
    notes: Vec<Written>,
    /// Beats at which the foot moves, and how far down the pedal is after that. The same depth again is a new start.
    foot: Marks,
}

fn number(text: &str, what: &str) -> Result<f32, String> {
    text.trim().parse().map_err(|_| format!("{what} needs a number, not \"{text}\""))
}

/// "C#4" to a key number, middle C being 60.
fn key(name: &str) -> Result<i32, String> {
    let bad = || format!("no such note: \"{name}\" (write it like F#4 or Bb3)");
    let mut c = name.chars();
    let step = c.next().filter(|l| *l != ' ').and_then(|l| "C D EF G A B".find(l)).ok_or_else(bad)? as i32;
    let rest = c.as_str();
    let (up, octave) = match rest.as_bytes().first() {
        Some(b'#') => (1, &rest[1..]),
        Some(b'b') => (-1, &rest[1..]),
        _ => (0, rest),
    };
    Ok(step + up + 12 * (octave.parse::<i32>().map_err(|_| bad())? + 1))
}
pub fn key_name(key: i32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[key.rem_euclid(12) as usize], key.div_euclid(12) - 1)
}

impl Word {
    fn read(whole: &str) -> Result<Self, String> {
        let mut w = Word { opens: whole.starts_with('('), closes: whole.ends_with(')'), ..Word::default() };
        let text = whole.trim_start_matches('(').trim_end_matches(')');
        let rest = text.strip_prefix('-');
        let mut mark = if rest.is_some() { None } else { Some('+') };
        let mut from = rest.unwrap_or(text);
        while !from.is_empty() || mark.is_some() {
            let end = from.find([':', '/', '@', '+', '%', '<', '>']).unwrap_or(from.len());
            let v = &from[..end];
            let value = || number(v, &format!("\"{}\" in \"{whole}\"", mark.unwrap_or(' ')));
            match mark {
                Some('+') if v == "_" => w.tie = true,
                Some('+') => {
                    // A touch before the next key belongs to the key before it alone.
                    if let (Some(last), Some(t)) = (w.keys.last_mut(), w.touch.take()) {
                        last.1 = Some(t[0]);
                    }
                    w.keys.push((key(v)?, None));
                }
                Some(':') => w.step = Some(beats(v).ok_or_else(|| format!("how long is \"{whole}\"?"))?),
                Some('/') => w.held = Some(beats(v).ok_or_else(|| format!("how long is \"{whole}\" held?"))?),
                Some('@') => {
                    let t: Result<Vec<f32>, _> =
                        v.split('-').map(|n| Ok(number(n, whole)? / 100.0)).collect();
                    w.touch = Some(t.map_err(|e: String| format!("touch: {e}"))?);
                }
                Some('%') => w.roll = Some(value()? / 1000.0),
                Some('<') => w.late = -value()? / 1000.0,
                Some('>') => w.late = value()? / 1000.0,
                _ if v.is_empty() => {}
                _ => return Err(format!("cannot read \"{whole}\"")),
            }
            mark = from[end..].chars().next();
            from = from.get(end + 1..).unwrap_or("");
        }
        if w.touch.as_ref().is_some_and(|t| t.len() > 3 || t.iter().any(|t| *t > 1.0)) {
            return Err(format!("a touch is one to three numbers up to 100: \"{whole}\""));
        }
        Ok(w)
    }
}
/// A length in beats. A `t` after it makes it one of three in the time of two.
fn beats(text: &str) -> Option<f32> {
    let (n, share) = text.strip_suffix('t').map_or((text, 1.0), |n| (n, 2.0 / 3.0));
    n.parse::<f32>().ok().filter(|n| *n > 0.0).map(|n| n * share)
}

impl Reader {
    /// "5.3" is the third beat of the fifth bar, "5.35" half a beat later.
    fn beat(&self, text: &str) -> Result<f32, String> {
        let bad = || format!("not a bar or bar.beat: \"{text}\"");
        let (bar, beat) = text.split_once('.').unwrap_or((text, "1"));
        let bar: f32 = bar.parse().map_err(|_| bad())?;
        let (whole, part) = (beat.get(..1).ok_or_else(bad)?, &beat[1..]);
        let beat: f32 = format!("{whole}.{part}0").parse().map_err(|_| bad())?;
        if bar < 1.0 || beat < 1.0 || beat >= self.beats + 1.0 {
            return Err(bad());
        }
        Ok((bar - 1.0) * self.beats + beat - 1.0)
    }
    fn marks(&self, text: &str) -> Result<Marks, String> {
        let mut out: Marks = vec![];
        for word in text.split_whitespace() {
            let (at, v) = word.split_once('=').ok_or_else(|| format!("needs bar=value, not \"{word}\""))?;
            out.push((self.beat(at)?, number(v, word)?));
        }
        if out.is_empty() || !out.is_sorted_by_key(|m| m.0) {
            return Err("needs one or more bar=value, in order".into());
        }
        Ok(out)
    }
    /// How much the phrase at this beat breathes, as a share.
    fn share(&self, beat: f32) -> f32 {
        self.phrases.iter().rev().find(|m| m.0 <= beat).map_or(0.0, |m| m.1 / 100.0)
    }
    /// How much quicker and stronger it goes here than on average, as a share.
    fn bow(&self, beat: f32) -> f32 {
        let next = self.phrases.partition_point(|m| m.0 <= beat);
        let from = next.checked_sub(1).map_or(0.0, |i| self.phrases[i].0);
        let to = self.phrases.get(next).map_or(self.system, |m| m.0);
        self.share(beat) * arch(((beat - from) / (to - from).max(1.0)).min(1.0))
    }

    fn line(&mut self, text: &str) -> Result<(), String> {
        let (word, rest) = text.split_once([' ', '\t', '|']).unwrap_or((text, ""));
        let rest = rest.trim();
        match word {
            "name" => self.piece.name = rest.into(),
            "beats" => self.beats = number(rest, word)?,
            "shift" => self.shift = number(rest, word)? as i32,
            "cents" => self.cents = number(rest, word)?,
            "pace" => self.pace = self.marks(rest)?,
            "phrase" => self.phrases = self.marks(rest)?,
            "wait" => self.waits = self.marks(rest)?,
            "loud" => {
                let (first, others) = rest.split_once(' ').unwrap_or((rest, ""));
                let of = part_of(first);
                let marks = self.marks(if of.is_some() { others } else { rest })?;
                self.loud.push((of, marks));
            }
            "lead" => self.lead = number(rest, word)? / 1000.0,
            "melody" => {
                for w in rest.split_whitespace() {
                    let (at, who) = w.split_once('=').ok_or("write it like: melody 1=right 9=solo")?;
                    let who = part_of(who).ok_or_else(|| format!("who is {who}?"))?;
                    self.piece.melody.push((self.beat(at)?, who));
                }
            }
            "uneven" => {
                let (ms, share) =
                    rest.split_once(' ').ok_or("write it like: uneven 4 3 (ms and per cent)")?;
                self.uneven = [number(ms, word)? / 1000.0, number(share, word)? / 100.0];
            }
            "mix" => {
                let mut words = rest.split_whitespace();
                let who = words.next().ok_or("write it like: mix harp level=-2 hall=3")?;
                for w in words {
                    let (what, v) =
                        w.split_once('=').ok_or_else(|| format!("needs what=number, not \"{w}\""))?;
                    self.piece.mix.push((who.into(), what.into(), number(v, w)?));
                }
            }
            "bar" => {
                let bar = number(rest, word)?;
                self.end_system()?;
                if (self.system / self.beats + 1.0 - bar).abs() > 0.01 {
                    let ends = self.system / self.beats;
                    return Err(format!("this says bar {bar}, but the lines before it end with bar {ends}"));
                }
            }
            _ if part_of(word).is_some() || word == "strings" || word == "pedal" => {
                let voice = self.seen.iter().filter(|l| self.lines[**l].name == word).count();
                let old = self.lines.iter().position(|l| l.name == word && l.voice == voice);
                let l = old.unwrap_or(self.lines.len());
                if old.is_none() {
                    let (name, last, bars) = (word.into(), vec![], vec![]);
                    self.lines.push(Line {
                        name,
                        voice,
                        at: 0.0,
                        step: 1.0,
                        touch: 0.4,
                        bowed: false,
                        last,
                        bars,
                    });
                }
                self.seen.push(l);
                if (self.lines[l].at - self.system).abs() > 0.01 {
                    // It paused in between: there is nothing to hold on to.
                    self.lines[l].last.clear();
                    self.lines[l].at = self.system;
                }
                for bar in rest.trim_matches('|').split('|') {
                    let number = self.number(l);
                    self.bar(l, bar.trim()).map_err(|e| format!("{word}, bar {number}: {e}"))?;
                }
            }
            _ => {
                let names: Vec<_> = PARTS.iter().map(|p| p.name).collect();
                return Err(format!("what is \"{word}\"? The parts are pedal strings {}", names.join(" ")));
            }
        }
        Ok(())
    }
    /// The bar a line has reached.
    fn number(&self, l: usize) -> usize {
        (self.lines[l].at / self.beats + 0.01) as usize + 1
    }
    /// Ends the lines read so far. They must all be equally long.
    fn end_system(&mut self) -> Result<(), String> {
        let end = |l: usize| self.lines[l].at;
        if let Some(first) = self.seen.first().copied() {
            if let Some(odd) = self.seen.iter().find(|l| (end(**l) - end(first)).abs() > 0.01) {
                let bars = |l: usize| ((end(l) - self.system) / self.beats).round();
                let (a, b) = (&self.lines[first].name, &self.lines[*odd].name);
                return Err(format!("above this, {a} has {} bars but {b} has {}", bars(first), bars(*odd)));
            }
            // Who does not write the pedal changes it with every bar.
            if !self.seen.iter().any(|l| self.lines[*l].name == "pedal") {
                let keys = self
                    .seen
                    .iter()
                    .any(|l| ["right", "inner", "left"].contains(&self.lines[*l].name.as_str()));
                let bars = ((end(first) - self.system) / self.beats).round() as usize;
                for bar in 0..if keys { bars } else { 1 } {
                    self.foot.push((self.system + bar as f32 * self.beats, if keys { 1.0 } else { 0.0 }));
                }
            }
            self.system = end(first);
        }
        self.seen.clear();
        // A bow may go on in the next block, but only if the line is there too.
        self.lines.iter().find(|l| l.bowed && l.at < self.system - 0.01).map_or(Ok(()), |l| Err(l.unclosed()))
    }

    fn bar(&mut self, l: usize, text: &str) -> Result<(), String> {
        let (from, number) = (self.lines[l].at, self.number(l));
        let line = &mut self.lines[l];
        let mut bar = Bar { number, text: text.into(), step: line.step, touch: line.touch, share: 1.0 };
        if let Some(again) = text.strip_prefix('=') {
            let (which, share) = again.split_once('@').unwrap_or((again, "100"));
            let which =
                if which.is_empty() { number - 1 } else { which.parse().map_err(|_| "which bar again?")? };
            let old = line.bars.iter().rev().find(|b| b.number == which);
            let old = old
                .ok_or_else(|| format!("bar {which} of this line is not there to be played again"))?
                .clone();
            (line.step, line.touch) = (old.step, old.touch);
            bar = Bar { number, share: old.share * self::number(share, text)? / 100.0, ..old };
        }
        line.bars.push(bar.clone());
        let whole = bar.text.is_empty() || bar.text == "-";
        if !whole {
            for word in bar.text.split_whitespace() {
                self.word(l, word, bar.share, from + self.beats)?;
            }
            let has = self.lines[l].at - from;
            if (has - self.beats).abs() > 0.03 {
                let (more, less) = (self.beats - has, has - self.beats);
                let fix =
                    if more > 0.0 { format!("{more:.2} too few") } else { format!("{less:.2} too many") };
                return Err(format!("{has:.2} beats, {fix}"));
            }
        }
        self.lines[l].at = from + self.beats;
        Ok(())
    }
    /// One word of a bar that ends at beat `bar`.
    fn word(&mut self, l: usize, text: &str, share: f32, bar: f32) -> Result<(), String> {
        if self.lines[l].name == "pedal" {
            return self.pedal(l, text);
        }
        if let Some(text) = text.strip_prefix('\'') {
            return self.grace(l, text, share);
        }
        let w = Word::read(text)?;
        let line = &mut self.lines[l];
        let (at, step) = (line.at, w.step.unwrap_or(line.step));
        (line.at, line.step) = (at + step, step);
        let bound = line.bowed && !w.tie;
        line.bowed = (line.bowed || w.opens) && !w.closes;
        let touch: Vec<f32> = w.touch.clone().unwrap_or_else(|| vec![line.touch]);
        line.touch = touch[0];
        let plain = touch.len() == 1;
        let [a, b] = [touch[0], *touch.last().unwrap_or(&0.4)];
        let touch = [a, if touch.len() == 3 { touch[1] } else { f32::midpoint(a, b) }, b].map(|t| t * share);
        let last = std::mem::take(&mut line.last);
        let way = |notes: &[Written], n: usize| PARTS[notes[n].part].way;
        if w.tie {
            if last.is_empty() {
                return Err("nothing before the _ to hold on to".into());
            }
            for n in last {
                let on = w.touch.is_some() && matches!(way(&self.notes, n), Way::Bows(_));
                let note = &mut self.notes[n];
                if on {
                    // The same note goes on with a swell of its own.
                    let next = Written {
                        at,
                        held: w.held.unwrap_or(step),
                        touch,
                        plain,
                        bound: true,
                        goes_on: false,
                        ..*note
                    };
                    if note.plain {
                        note.touch = [note.touch[0], f32::midpoint(note.touch[0], touch[0]), touch[0]];
                    }
                    self.notes.push(next);
                    self.lines[l].last.push(self.notes.len() - 1);
                } else {
                    let end = if PARTS[note.part].way == Way::Rings { bar } else { at + step };
                    note.held = w.held.map_or(end, |h| at + h) - note.at;
                    self.lines[l].last.push(n);
                }
            }
            return Ok(());
        }
        let mut keys = w.keys.clone();
        keys.sort_by_key(|k| k.0);
        let deal = (self.lines[l].name == "strings").then(|| DEAL.get(keys.len().max(1) - 1));
        let own = part_of(&self.lines[l].name);
        for (i, (k, alone)) in keys.iter().enumerate() {
            let above = keys.len() - 1 - i;
            let who = match deal {
                Some(who) => part_of(who.ok_or("strings can play five notes at most")?[above]),
                None => own,
            };
            let who = who.unwrap_or(0);
            let (p, key) = (&PARTS[who], k + self.shift);
            if key < p.range[0] || key > p.range[1] {
                let [low, high] = p.range.map(key_name);
                return Err(format!("{} cannot play {} (it has {low} to {high})", p.name, key_name(key)));
            }
            let under =
                if (p.under > 0.0 && above > 0) || (p.under < 0.0 && i > 0) { p.under.abs() } else { 1.0 };
            let touch = alone.map_or(touch.map(|t| t * under), |t| [t * share; 3]);
            let held = w.held.unwrap_or(match p.way {
                Way::Rings => step.max(bar - at),
                // A finger under a bow stays down until the next has come.
                Way::Keys if w.opens || (bound && !w.closes) => step + 0.08,
                _ => step,
            });
            let late = w.late + w.roll.unwrap_or(p.roll / 1000.0) * i as f32;
            let bows = matches!(p.way, Way::Bows(_));
            self.notes.push(Written {
                first: self.lines[l].voice == 0,
                part: who,
                at,
                held,
                key,
                touch,
                plain,
                bound: bound && bows,
                goes_on: false,
                late,
            });
            self.lines[l].last.push(self.notes.len() - 1);
        }
        if bound {
            // Under a bow one note grows or falls towards the next.
            for n in last {
                let note = &mut self.notes[n];
                if note.plain {
                    note.touch = [note.touch[0], f32::midpoint(note.touch[0], touch[0]), touch[0]];
                }
            }
        }
        Ok(())
    }
    /// A small note just before the next one: `'A4`. It takes no time of its own.
    fn grace(&mut self, l: usize, text: &str, share: f32) -> Result<(), String> {
        let (w, line) = (Word::read(text)?, &self.lines[l]);
        let part = part_of(&line.name).ok_or("a small note needs one part")?;
        let touch = w.touch.map_or(line.touch * 0.7, |t| t[0]) * share;
        for (key, _) in w.keys {
            let (key, late, held) = (key + self.shift, w.late - 0.085, w.held.unwrap_or(0.12));
            let touch = [touch; 3];
            self.notes.push(Written {
                first: false,
                part,
                at: line.at,
                held,
                key,
                touch,
                plain: false,
                bound: false,
                goes_on: false,
                late,
            });
        }
        Ok(())
    }
    /// The foot: `new:4` lets the old sound go and catches the new one, `_:4` stays, `up:2` lifts it. `@60` is not quite down.
    fn pedal(&mut self, l: usize, text: &str) -> Result<(), String> {
        let (word, depth) = text.split_once('@').unwrap_or((text, "100"));
        let (word, step) = word.split_once(':').unwrap_or((word, ""));
        let line = &mut self.lines[l];
        let at = line.at;
        if !step.is_empty() {
            line.step = beats(step).ok_or_else(|| format!("how long is \"{text}\"?"))?;
        }
        line.at += line.step;
        match word {
            "new" => self.foot.push((at, number(depth, text)? / 100.0)),
            "up" => self.foot.push((at, 0.0)),
            "_" => {}
            _ => return Err(format!("the pedal knows new, up and _, not \"{text}\"")),
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Playing
// ---------------------------------------------------------------------------------------------

/// Seconds after a beat at which the foot has let go and is down again.
const LET_GO: [f32; 2] = [0.02, 0.07];
const CATCH: [f32; 2] = [0.17, 0.25];

/// A steady value around 0, rarely near -1 or 1.
fn chance(n: u32) -> f32 {
    Noise::fixed(n) + Noise::fixed(n ^ 0x55aa_1234) - 1.0
}

/// A slow, steady wandering between -1 and 1, as hands and mood wander within a few beats.
fn drift(beat: f32) -> f32 {
    let (from, t) = ((beat / 2.7) as u32, (beat / 2.7).fract());
    let at = |n: u32| Noise::fixed(n ^ 0x3c6e_f372) * 2.0 - 1.0;
    at(from) + (at(from + 1) - at(from)) * t * t * (3.0 - 2.0 * t)
}

impl Reader {
    /// Turns what is written into what is played.
    fn play(mut self) -> Piece {
        let clock = Clock::new(&self, self.system);
        let mut events = vec![];
        self.foot.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut down = 0.0;
        let mut caught = vec![];
        for &(beat, to) in &self.foot {
            let secs = clock.at(beat);
            let mut push = |at: f32, down: f32| self.piece.pedal.push(((secs + at).max(0.0), down));
            if down > 0.0 {
                push(LET_GO[0], down);
                push(LET_GO[1], 0.0);
                if to > 0.0 {
                    push(CATCH[0], 0.0);
                    push(CATCH[1], to);
                    caught.push(secs);
                }
            } else if to > 0.0 {
                push(-0.12, 0.0);
                push(-0.04, to);
            }
            down = to;
        }
        if down > 0.0 {
            // The last chord rings on for a while, then the foot lets go of it slowly.
            let end = clock.at(self.system);
            self.piece.pedal.extend([(end + 3.0, down), (end + 4.5, 0.0)]);
        }
        let keys = |n: &Written| PARTS[n.part].seat == "piano";
        for n in &self.notes {
            let hand = n.part as u32 * 7919 + (n.at * 48.0) as u32 * 31;
            let one = hand ^ (n.key as u32) << 20;
            let (wide, early) = match PARTS[n.part].way {
                Way::Bows(_) if n.bound => (2.0, 0.02),
                Way::Bows(ms) => (2.0, ms / 1000.0),
                _ => (1.0, 0.0),
            };
            let off = (chance(hand) * 0.8 + chance(one) * 0.5) * wide * self.uneven[0];
            let tune = n.first && self.piece.leads(n.at) == n.part;
            let lead = if tune { self.lead } else { 0.0 };
            let secs = (clock.at(n.at) + n.late - lead - early + off).max(0.0);
            // A bow leaves the string a little before the next one begins, unless it goes on.
            let mut end = clock.at(n.at + n.held) - if early > 0.0 && !n.goes_on { 0.06 } else { 0.0 };
            if keys(n) {
                // A finger stays down until the foot has caught its note.
                let c = caught.partition_point(|c| *c + CATCH[1] < secs);
                end =
                    end.max(caught.get(c).filter(|c| **c < secs + 0.1).map_or(0.0, |c| c + CATCH[1] + 0.03));
            }
            let loud = |beat: f32| -> f32 {
                let of = self.loud.iter().filter(|l| l.0.is_none_or(|p| p == n.part));
                of.filter_map(|l| glide(&l.1, beat)).map(|v| v / 100.0).product::<f32>()
                    * (1.0 + self.bow(beat))
            };
            let uneven = 1.0 + (chance(one ^ 0x7777) + 0.5 * drift(n.at + 100.0)) * self.uneven[1];
            let touch = std::array::from_fn(|i| n.touch[i] * loud(n.at + n.held * i as f32 / 2.0) * uneven);
            let [start, middle, last] = touch.map(|t: f32| t.clamp(0.0, 1.0));
            let note = Note {
                key: n.key as f32 + self.cents / 100.0,
                touch: start,
                secs: (end - secs).max(0.03),
                swell: [middle, last],
                bound: n.bound,
            };
            events.push(Event { secs, part: n.part, note, beat: n.at, beats: n.held, tune });
        }
        events.sort_by(|a, b| a.secs.total_cmp(&b.secs));
        let bars = (self.system / self.beats).round() as usize;
        self.piece.bars = (0..=bars).map(|b| clock.at(b as f32 * self.beats)).collect();
        (self.piece.events, self.piece.beats) = (events, self.beats);
        self.piece
    }
}

impl Piece {
    /// The part that carries the melody at a beat. If the page does not say, it is the right hand.
    pub fn leads(&self, beat: f32) -> usize {
        self.melody.iter().rev().find(|m| m.0 <= beat + 0.01).map_or(0, |m| m.1)
    }
    pub fn read(text: &str) -> Result<Piece, String> {
        let mut page = Reader {
            piece: Piece::default(),
            beats: 4.0,
            shift: 0,
            cents: 0.0,
            pace: vec![],
            phrases: vec![],
            waits: vec![],
            loud: vec![],
            lead: 0.014,
            uneven: [0.004, 0.04],
            system: 0.0,
            seen: vec![],
            lines: vec![],
            notes: vec![],
            foot: vec![],
        };
        for (i, line) in text.lines().enumerate() {
            let line = line.split(';').next().unwrap_or("").trim();
            if !line.is_empty() {
                page.line(line).map_err(|e| format!("line {}: {e}", i + 1))?;
            }
        }
        let whole = page
            .end_system()
            .and_then(|()| page.lines.iter().find(|l| l.bowed).map_or(Ok(()), |l| Err(l.unclosed())));
        whole.map_err(|e| format!("at the end: {e}"))?;
        page.finish_bows();
        Ok(page.play())
    }
}
impl Reader {
    /// Shapes the bowed notes that have only one touch: a bow begins a little under it and lets go at the end.
    fn finish_bows(&mut self) {
        let follows: Vec<bool> = self
            .notes
            .iter()
            .map(|n| {
                self.notes.iter().any(|m| m.bound && m.part == n.part && (m.at - n.at - n.held).abs() < 0.02)
            })
            .collect();
        for (n, follows) in self.notes.iter_mut().zip(follows) {
            n.goes_on = follows;
            if n.plain && matches!(PARTS[n.part].way, Way::Bows(_)) {
                if !n.bound {
                    n.touch[0] *= 0.88;
                }
                if !follows {
                    n.touch[2] *= 0.84;
                }
            }
        }
    }
}
