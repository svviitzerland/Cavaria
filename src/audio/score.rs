//! The score on its way to the mixer.
//!
//! The band costs too much for the sound thread. So a quiet thread of its own plays it some seconds
//! ahead into a ring, and the sound thread only copies from there, without a lock or an allocation.
//! When the worker is late the piece dies away softly and comes back once enough is ready again, never
//! in bits. The worker sleeps while nothing plays, and it ends with the mixer.
use super::band::{BLOCK, Block};
use super::desk::Band;
use super::page::Piece;
use super::seats::SEATS;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, OnceLock};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

/// Every page in `assets/music`, in the order in which pieces are counted.
pub const PAGES: [(&str, &str); 4] = [
    ("title", include_str!("../../assets/music/title.txt")),
    ("day", include_str!("../../assets/music/day.txt")),
    ("night", include_str!("../../assets/music/night.txt")),
    ("evening", include_str!("../../assets/music/evening.txt")),
];
pub fn pieces() -> &'static [Piece] {
    static P: OnceLock<Vec<Piece>> = OnceLock::new();
    let read = |(name, text): &(&str, &str)| Piece::read(text).unwrap_or_else(|e| panic!("{name}.txt, {e}"));
    P.get_or_init(|| PAGES.iter().map(read).collect())
}

/// Seconds the worker is ahead, and seconds that must be ready before anything is heard.
const AHEAD: f32 = 5.0;
const ENOUGH: f32 = 1.5;
/// With fewer seconds than this left the worker is late: what plays dies away while they last. It takes
/// a second to come back.
const LATE: f32 = 0.6;
/// A piece that was late so often is let go. This machine has better things to do just now.
const PATIENCE: u32 = 3;
/// Blocks after which the worker rests for as long as they took, so it never fills more than half a core.
const SHIFT: u32 = 64;
/// Seconds in which one piece makes way for the next.
const MAKE_WAY: f32 = 2.5;

/// What the worker and the sound thread share.
struct Ring {
    /// One frame each, left and right as the bits of two floats.
    cells: Box<[AtomicU64]>,
    /// Frames written and read since the start. What lies between is ready.
    written: AtomicU64,
    read: AtomicU64,
    /// What the sound thread wants: a running number in the upper half, in the lower the piece
    /// counted from 1, or 0 for silence.
    order: AtomicU64,
    /// The order the worker is at, the first frame of it, and the frame it ends before.
    served: AtomicU64,
    from: AtomicU64,
    end: AtomicU64,
    quit: AtomicBool,
}
impl Ring {
    fn new(secs: f32, rate: f32) -> Arc<Self> {
        let blocks = (secs * rate) as usize / BLOCK + 2;
        Arc::new(Ring {
            cells: (0..blocks * BLOCK).map(|_| AtomicU64::new(0)).collect(),
            written: AtomicU64::new(0),
            read: AtomicU64::new(0),
            order: AtomicU64::new(0),
            served: AtomicU64::new(0),
            from: AtomicU64::new(0),
            end: AtomicU64::new(0),
            quit: AtomicBool::new(false),
        })
    }
    fn cell(&self, frame: u64) -> &AtomicU64 {
        &self.cells[(frame % self.cells.len() as u64) as usize]
    }
}

/// Plays the band into the ring.
struct Worker {
    ring: Arc<Ring>,
    book: &'static [Piece],
    rate: f32,
    order: u64,
    /// The band, made anew for every piece, so nothing of the last one hangs in its hall.
    band: Option<Box<Band>>,
}
impl Worker {
    fn new(ring: &Arc<Ring>, rate: f32) -> Self {
        Worker { ring: ring.clone(), book: pieces(), rate, order: 0, band: None }
    }
    /// Works out one block. False when there is nothing to do or no room for it.
    fn step(&mut self) -> bool {
        let ring = &self.ring;
        let written = ring.written.load(Relaxed);
        let order = ring.order.load(Acquire);
        if order != self.order {
            self.order = order;
            let piece = (order as u32).checked_sub(1).and_then(|p| self.book.get(p as usize));
            self.band = piece.map(|p| {
                let mut b = Box::new(Band::new(self.rate, &SEATS));
                b.open(p.clone(), 0.0).expect("a page the tests have read");
                b
            });
            ring.from.store(written, Relaxed);
            ring.end.store(u64::MAX, Relaxed);
            ring.served.store(order, Release);
        }
        let Some(band) = &mut self.band else { return false };
        if written - ring.read.load(Acquire) + BLOCK as u64 > ring.cells.len() as u64 {
            return false;
        }
        let mut out: Block = [[0.0; 2]; BLOCK];
        band.play(&mut out);
        for (frame, [l, r]) in (written..).zip(&out) {
            ring.cell(frame).store(u64::from(l.to_bits()) << 32 | u64::from(r.to_bits()), Relaxed);
        }
        let written = written + BLOCK as u64;
        ring.written.store(written, Release);
        if band.over() {
            ring.end.store(written, Release);
            self.band = None;
        }
        true
    }
    fn run(mut self) {
        let (mut since, mut blocks) = (Instant::now(), 0);
        while !self.ring.quit.load(Acquire) {
            if self.step() {
                blocks += 1;
                if blocks == SHIFT {
                    thread::sleep(since.elapsed());
                    (since, blocks) = (Instant::now(), 0);
                }
                continue;
            }
            match self.band {
                Some(_) => thread::park_timeout(Duration::from_millis(100)),
                None => thread::park(),
            }
            (since, blocks) = (Instant::now(), 0);
        }
    }
}

/// Who does the work: a thread, or the caller when it does not have to be on time.
enum Hands {
    Thread(Option<Thread>),
    Own(Box<Worker>),
}

/// The end of the ring in the sound thread.
pub struct Score {
    ring: Arc<Ring>,
    hands: Hands,
    /// Seconds in a frame of the device, and frames of the band in it.
    dt: f32,
    speed: f32,
    /// Four frames in a row, and how far past the second of them we are.
    near: [[f32; 2]; 4],
    past: f32,
    order: u64,
    now: Option<usize>,
    next: Option<usize>,
    /// The next frame to read, once the worker is at our order.
    read: Option<u64>,
    /// Frames that must be ready before it is heard, frames below which the worker is late, and frames
    /// that must be ready before it comes back.
    enough: u64,
    late: u64,
    full: u64,
    /// Whether it goes on, its level between 0 and 1 because of that, and how often it had to wait.
    flows: bool,
    flow: f32,
    waits: u32,
    /// Level while a piece dies away, and what it loses in a second.
    level: f32,
    fading: f32,
}

impl Score {
    /// For the device: a thread of its own does the work.
    pub fn live(rate: f32) -> Self {
        let mut s = Self::with(rate, AHEAD, ENOUGH);
        let worker = Worker::new(&s.ring, inner(rate));
        let t = thread::Builder::new().name("score".into()).spawn(move || worker.run());
        // Without a thread there is no music, and the game goes on.
        s.hands = Hands::Thread(t.ok().map(|t| t.thread().clone()));
        s
    }
    /// For tools and tests, which are in no hurry: the work is done in `render`.
    pub fn new(rate: f32) -> Self {
        Self::with(rate, 0.05, 0.0)
    }
    fn with(rate: f32, ahead: f32, enough: f32) -> Self {
        let own = inner(rate);
        let ring = Ring::new(ahead, own);
        Score {
            hands: Hands::Own(Box::new(Worker::new(&ring, own))),
            dt: 1.0 / rate,
            speed: own / rate,
            near: [[0.0; 2]; 4],
            past: 0.0,
            order: 0,
            now: None,
            next: None,
            read: None,
            enough: (enough * own) as u64 + BLOCK as u64,
            late: (enough / ENOUGH * LATE * own) as u64,
            full: ring.cells.len() as u64 - 2 * BLOCK as u64,
            flows: false,
            flow: 0.0,
            waits: 0,
            level: 0.0,
            fading: 0.0,
            ring,
        }
    }
    /// Starts a piece from its beginning. One that still plays fades out first.
    pub fn play(&mut self, piece: usize) {
        if self.now.is_some() {
            self.fade(MAKE_WAY);
            self.next = Some(piece);
        } else {
            self.ask(Some(piece));
        }
    }
    /// Lets the piece end early, over so many seconds.
    pub fn fade(&mut self, secs: f32) {
        self.next = None;
        self.fading = self.fading.max(1.0 / secs.max(0.02));
    }
    pub fn playing(&self) -> Option<usize> {
        self.now
    }
    /// Tells the worker what is wanted now, and forgets what it had ready.
    fn ask(&mut self, piece: Option<usize>) {
        self.order = ((self.order >> 32) + 1) << 32 | piece.map_or(0, |p| p as u64 + 1);
        (self.now, self.read) = (piece, None);
        (self.near, self.past) = ([[0.0; 2]; 4], 0.0);
        (self.flows, self.flow, self.waits) = (false, 0.0, 0);
        (self.level, self.fading) = (1.0, 0.0);
        self.ring.read.store(self.ring.written.load(Acquire), Release);
        self.ring.order.store(self.order, Release);
        if let Hands::Thread(Some(t)) = &self.hands {
            t.unpark();
        }
    }
    /// Adds stereo samples to `out`, already at mixing level.
    pub fn render(&mut self, out: &mut [f32]) {
        for part in out.chunks_mut(BLOCK) {
            if self.now.is_none() {
                return;
            }
            if let Hands::Own(w) = &mut self.hands {
                while w.step() {}
            }
            self.copy(part);
            let gone = self.level == 0.0 || (self.waits == PATIENCE && self.flow == 0.0);
            if gone || self.read.is_some_and(|r| r >= self.ring.end.load(Acquire)) {
                let next = self.next.take();
                self.ask(next);
            }
        }
    }
    fn copy(&mut self, out: &mut [f32]) {
        // Asked first: until the worker is at our order, the end it tells is that of an older one.
        let served = self.ring.served.load(Acquire) == self.order;
        let end = if served { self.ring.end.load(Acquire) } else { u64::MAX };
        let ready = end.min(self.ring.written.load(Acquire));
        let whole = end != u64::MAX;
        if self.read.is_none() && served {
            let from = self.ring.from.load(Relaxed);
            if whole || ready >= from + self.enough {
                (self.read, self.flows, self.flow) = (Some(from), true, 1.0);
            }
        }
        for frame in out.as_chunks_mut::<2>().0 {
            self.level = (self.level - self.fading * self.dt).max(0.0);
            let Some(read) = &mut self.read else { continue };
            let have = ready.saturating_sub(*read);
            let flows = whole || have >= if self.flows { self.late } else { self.full };
            self.waits += u32::from(self.flows && !flows);
            self.flows = flows;
            let step = if self.flows { 1.0 } else { -1.1 / LATE } * self.dt;
            self.flow = (self.flow + step).clamp(0.0, 1.0);
            if self.flow == 0.0 {
                continue;
            }
            self.past += self.speed;
            while self.past >= 1.0 {
                self.past -= 1.0;
                self.near.rotate_left(1);
                self.near[3] = [0.0; 2];
                if *read < ready {
                    let v = self.ring.cell(*read).load(Relaxed);
                    self.near[3] = [f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)];
                    *read += 1;
                }
            }
            let level = self.flow * self.flow * self.level * self.level;
            for (side, v) in frame.iter_mut().enumerate() {
                *v += between(self.near.map(|f| f[side]), self.past) * level;
            }
        }
        if let Some(read) = self.read {
            self.ring.read.store(read, Release);
        }
    }
}
/// A smooth line through four points in a row, `t` of the way from the second to the third.
fn between([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}
/// The rate the band is worked out at: that of the device if it is a usual one.
fn inner(rate: f32) -> f32 {
    if rate == 44_100.0 { rate } else { 48_000.0 }
}
impl Drop for Score {
    fn drop(&mut self) {
        self.ring.quit.store(true, Release);
        if let Hands::Thread(Some(t)) = &self.hands {
            t.unpark();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// Renders seconds in buffers as a device asks for them.
    fn hear(s: &mut Score, secs: f32) -> Vec<f32> {
        let mut out = vec![0.0; (secs / s.dt) as usize * 2];
        out.chunks_mut(441 * 2).for_each(|b| s.render(b));
        out
    }
    /// The largest step from one sample to the next: a click stands out here.
    fn edge(v: &[f32]) -> f32 {
        v.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0, f32::max)
    }
    fn peak(v: &[f32]) -> f32 {
        v.iter().fold(0.0, |m, s| s.abs().max(m))
    }
    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt()
    }
    /// A score whose worker only works when it is told to.
    fn by_hand() -> (Score, Worker) {
        let mut s = Score::with(RATE, AHEAD, ENOUGH);
        let w = Worker::new(&s.ring, RATE);
        s.hands = Hands::Thread(None);
        (s, w)
    }

    #[test]
    fn a_thread_plays_what_the_caller_would() {
        let mut own = Score::new(RATE);
        own.play(0);
        let want = hear(&mut own, 12.0);
        let mut live = Score::live(RATE);
        // It has gone to sleep by now, so it has to be woken.
        thread::sleep(Duration::from_millis(100));
        live.play(0);
        let mut got = vec![];
        let (mut seen, mut idle) = (0, 0);
        while got.len() < want.len() {
            // Only as fast as the worker is, however busy this machine may be. It just has to get on.
            let written = live.ring.written.load(Acquire);
            if written - live.ring.read.load(Acquire) < (ENOUGH * RATE) as u64 + 1000 {
                idle = if written > seen { 0 } else { idle + 1 };
                seen = written;
                assert!(idle < 30_000, "the worker does nothing");
                thread::sleep(Duration::from_millis(1));
                continue;
            }
            let mut b = [0.0; 1024];
            live.render(&mut b);
            got.extend(b);
        }
        let first = |v: &[f32]| v.iter().position(|s| *s != 0.0).expect("sound") / 2 * 2;
        let (a, b) = (first(&want), first(&got));
        let n = want.len().min(got.len()) - a.max(b);
        assert_eq!(want[a..a + n], got[b..b + n], "the same, sample by sample");
        let ring = Arc::downgrade(&live.ring);
        drop(live);
        for _ in 0..30_000 {
            if ring.strong_count() == 0 {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
        panic!("the worker lives on without its mixer");
    }

    #[test]
    fn a_piece_ends_by_itself() {
        let mut short = pieces()[0].clone();
        short.events.truncate(3);
        let mut s = Score::new(RATE);
        let Hands::Own(w) = &mut s.hands else { unreachable!() };
        w.book = Box::leak(Box::new([short]));
        s.play(0);
        let mut all = vec![];
        while s.playing().is_some() {
            all.extend(hear(&mut s, 1.0));
            assert!(all.len() < 60 * 96_000, "it never ends");
        }
        let end = all.iter().rposition(|v| *v != 0.0).expect("sound");
        assert!(end > 96_000 && peak(&all[end - 960..]) < 1e-3, "it has died away by then");
        assert_eq!(s.ring.order.load(Relaxed) as u32, 0, "the worker may sleep");
        assert!(hear(&mut s, 1.0).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn a_late_worker_is_heard_as_a_rest() {
        let (mut s, mut w) = by_hand();
        let mut own = Score::new(RATE);
        own.play(0);
        let want = hear(&mut own, 12.0);
        s.play(0);
        assert!(hear(&mut s, 1.0).iter().all(|v| *v == 0.0), "nothing before enough is ready");
        // Three seconds are ready, then the worker is held up.
        (0..144_000 / BLOCK).for_each(|_| assert!(w.step()));
        let a = hear(&mut s, 5.0);
        let at = |secs: f32| (secs * RATE) as usize * 2;
        assert_eq!(a[..at(2.3)], want[..at(2.3)]);
        let share = |t: f32| rms(&a[at(t)..at(t + 0.1)]) / rms(&want[at(t)..at(t + 0.1)]);
        assert!((0.5..0.98).contains(&share(2.4)) && (0.1..0.5).contains(&share(2.6)), "it dies away");
        assert!(share(2.85) < 0.05 && a[at(3.0)..].iter().all(|v| *v == 0.0), "then silence");
        // A little more is not enough for it to come back, or it would be late again at once.
        (0..96_000 / BLOCK).for_each(|_| assert!(w.step()));
        assert!(hear(&mut s, 1.0).iter().all(|v| *v == 0.0));
        while w.step() {}
        // It goes on where it stopped: nothing is heard twice and nothing is left out.
        let from = s.read.expect("reading") as usize * 2;
        let b = hear(&mut s, 3.0);
        assert!(rms(&b[..at(0.1)]) < rms(&want[from..from + at(0.1)]) * 0.1, "softly");
        assert_eq!(b[at(1.1)..], want[from + at(1.1)..from + at(3.0)]);
        assert!(edge(&a).max(edge(&b)) <= edge(&want), "without a click");
    }

    #[test]
    fn a_machine_that_is_too_slow_lets_a_piece_go() {
        let (mut s, mut w) = by_hand();
        s.play(0);
        let mut heard = vec![false];
        while s.playing().is_some() {
            assert!(heard.len() < 900, "it tries for ever");
            // Half of what a tenth of a second needs.
            (0..4800 / BLOCK / 2).for_each(|_| _ = w.step());
            heard.push(peak(&hear(&mut s, 0.1)) > 0.0);
        }
        let begins = heard.windows(2).filter(|w| w[1] && !w[0]).count();
        assert_eq!(begins, PATIENCE as usize, "a few long parts and not many short ones");
        assert_eq!(s.ring.order.load(Relaxed) as u32, 0, "the worker may sleep");
    }

    #[test]
    fn a_fade_is_soft_and_ends() {
        let mut s = Score::new(RATE);
        s.play(0);
        let before = hear(&mut s, 5.0);
        s.fade(3.0);
        let fade = hear(&mut s, 3.1);
        assert!(edge(&fade) <= edge(&before) * 1.2, "no edge in it");
        assert!(fade[fade.len() - 4800..].iter().all(|v| *v == 0.0) && s.playing().is_none());
        assert_eq!(s.ring.order.load(Relaxed) as u32, 0, "the worker may sleep");
        assert!(hear(&mut s, 1.0).iter().all(|v| *v == 0.0));
        // One piece makes way for the next, which starts from its beginning.
        s.play(0);
        hear(&mut s, 4.0);
        s.play(1);
        let mut next = Score::new(RATE);
        next.play(1);
        let want = hear(&mut next, 6.0);
        hear(&mut s, MAKE_WAY - 0.5);
        assert_eq!(s.playing(), Some(0));
        let got = hear(&mut s, 7.0);
        assert_eq!(s.playing(), Some(1));
        let level = |v: &[f32]| 20.0 * rms(v).log10();
        assert!((level(&got[96_000..]) - level(&want)).abs() < 3.0);
    }

    #[test]
    fn it_sounds_the_same_on_every_device() {
        let hear = |rate: f32| {
            let mut s = Score::new(rate);
            s.play(1);
            let v = hear(&mut s, 10.0);
            // How often the left side crosses zero stands for the pitch.
            let left: Vec<f32> = v.iter().step_by(2).copied().collect();
            let turns = left.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            (20.0 * rms(&v).log10(), turns as f32)
        };
        let (level, turns) = hear(RATE);
        assert!(level > -60.0);
        for rate in [22_050.0, 44_100.0, 96_000.0, 192_000.0] {
            let (l, t) = hear(rate);
            assert!((l - level).abs() < 0.3, "{rate} Hz: {l:.1} dB and not {level:.1}");
            assert!((t / turns - 1.0).abs() < 0.04, "{rate} Hz: {t} turns and not {turns}");
        }
    }
}
