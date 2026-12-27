//! Life on screen: every pose of the scenes the simulation plays (sim/stage.rs), the signs of
//! illness and tiredness, and the small differences in how each person stands and walks.
//!
//! One scene is one `Fx::Scene`, and everything here is worked out from it and the clock, so
//! every screen shows the same moment. Each pose is keyed: a wind-up, the thing itself and a
//! follow-through. Everyone keeps their own pace, so a crowd never moves in step. None of it
//! writes to the game.
use super::ailing::{self, Fold};
use super::angling::{Rod, stance};
use super::anim::{Act, Ctx, Face, Fidget};
use super::arrive::{Pose, STAND, arc, smooth};
use super::atlas::Atlas;
use super::camera::PX;
use super::fx::{Effects, Part};
use super::props::{Spot, Toy, play};
use super::renderer::Look;
use super::scene::Rig;
use super::signs::Hooked;
use crate::sim::ails::{Cause, SHOWS, ails};
use crate::sim::body::DT;
use crate::sim::db::ItemId;
use crate::sim::db::item::PICK_FLINT;
use crate::sim::feel::{BITES, Felt};
use crate::sim::game::{Fx, Game};
use crate::sim::kin::{Kin, Task};
use crate::sim::life::Tired;
use crate::sim::nature::Line;
use crate::sim::rng::hash2;
use crate::sim::stage::{Beat, Do, prop_item, scenes, words};
use glam::{Vec2, vec2};
use std::cell::Cell;
use std::f32::consts::TAU;

/// Something held or handled that is not the tool at hand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Prop {
    #[default]
    None,
    /// In the front hand, this many pixels across.
    Hand(ItemId, f32),
    /// Held in both hands before the chest.
    Both(ItemId, f32),
    Head(ItemId),
    Flower,
    /// The hat, off the head: how far ahead and how high.
    Hat(f32, f32),
    /// Stones on top of each other, and how far the tower leans.
    Stack(u8, f32),
    /// The same, coming down, seconds in.
    Tumble(f32),
    /// Three of them in the air, by the clock.
    Juggle(ItemId, f32),
    /// Thrown: how far along, 0..1, to someone this many pixels ahead. Snow without an item.
    Fly(Option<ItemId>, f32, f32),
    /// A fishing rod, and how far it bends.
    Rod(f32),
    /// The same with its float somewhere else, seen from the feet. For a film.
    Line(f32, f32, f32),
    /// What they have just caught, on its way or in their arms.
    Catch(super::landing::Held),
    /// A match, and how high it burns: 0 is out.
    Match(f32),
    /// A lantern on its ring, swinging with the steps.
    Lantern,
    /// A walking stick: how far ahead its foot is, and how high over the ground.
    Stick(f32, f32),
    /// Slung over their own back.
    Back(ItemId),
    /// Something to play with (props.rs).
    Toy(Toy),
}

/// What life adds to a figure beside `Act`.
#[derive(Clone, Copy, Debug)]
pub struct More {
    pub prop: Prop,
    /// Hands are taken: no tool in them.
    pub busy: bool,
    /// Arms held against the body.
    pub fold: Option<Fold>,
    /// Mouth open over whatever the face does.
    pub talk: bool,
    /// Tears, by the clock.
    pub tears: Option<f32>,
    /// Asleep where they stand or sit.
    pub dozing: bool,
    pub no_hat: bool,
    /// Colour in the cheeks and how strong.
    pub tint: ([u8; 3], f32),
    /// Broader than most (above 0) or slighter, taller or shorter.
    pub girth: f32,
    pub tall: f32,
    /// How widely they step.
    pub gait: f32,
    /// Pixels towards whoever they are with.
    pub slide: f32,
    /// The hat lamp is out.
    pub dark: bool,
    /// Looks out of the picture, at us.
    pub us: bool,
    /// Looks back over the shoulder: the head alone.
    pub over: bool,
    /// Something worn over the clothes, drawn last by `wear`.
    pub wear: Option<Wear>,
    /// Clothes for the weather, as bits of `sim::feel::CLOTHES` (gfx/clothes.rs).
    pub worn: u8,
    /// How far through a breath, and how well it shows in the air.
    pub breath: (f32, f32),
    /// What makes them ill, and how bad it is: worn on the body, so it shows before any word.
    pub ail: Option<(Cause, f32)>,
    /// Ill, and somebody has seen to them.
    pub tended: bool,
    /// How the rod in their hands is bent and where its line goes.
    pub rod: Rod,
    /// The long bright sword of the film instead of the blade they hold.
    pub sword: bool,
}
impl Default for More {
    fn default() -> Self {
        More {
            prop: Prop::None,
            busy: false,
            fold: None,
            talk: false,
            tears: None,
            dozing: false,
            no_hat: false,
            tint: ([0; 3], 0.0),
            girth: 0.0,
            tall: 1.0,
            gait: 1.0,
            slide: 0.0,
            dark: false,
            us: false,
            over: false,
            wear: None,
            worn: 0,
            breath: (0.0, 0.0),
            ail: None,
            tended: false,
            rod: Rod::default(),
            sword: false,
        }
    }
}

/// Layers over the clothes. Coats and hats are parts of the figure and not here, for they go
/// under the arms and in place of the usual hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    Scarf,
}

/// Sounds that go with a pose, for whoever plays them (audio/life.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Laugh,
    Cough,
    Sneeze,
    Yawn,
    Gasp,
    Clap,
    Sob,
    Grumble,
    Call,
    Hum,
    Thud,
    Brush,
    Whistle,
    Munch,
    Sip,
    Splash,
    /// A passing: the last breath, the soul rising, and the motes coming down.
    Breath,
    Rise,
    Motes,
    /// A big fish on the line (signs.rs).
    Reel,
    Drag,
    Creak,
    Plunge,
    Settle,
    Blub,
    Rush,
    Slap,
    Slack,
    Flutter,
    Lap,
    Leap,
    Mutter,
    Loom,
}

/// A scene being shown.
struct Show {
    n: u32,
    scene: usize,
    cast: Vec<u32>,
    seed: u32,
    why: u8,
    it: ItemId,
    text: String,
    t: f32,
    /// Broken off at.
    cut: Option<f32>,
}
/// One person doing one thing.
struct One {
    id: u32,
    act: Do,
    secs: f32,
    t: f32,
}
/// What the screen knows about someone's body, refreshed twice a second.
struct Body {
    id: u32,
    seen: bool,
    more: More,
    /// How they carry themselves when they are not well, and how plainly: 0 to 1.
    bears: Option<(Cause, f32)>,
    /// What their state makes them do now and then, and seconds between.
    signs: &'static [Do],
    every: f32,
    wait: f32,
    count: u32,
    awake: bool,
    /// The one steered here: their hands are their own.
    you: bool,
    /// How far the cold and the heat have got to them, 0..1 (sim/feel.rs).
    cold: f32,
    hot: f32,
    /// What they are changing into, and seconds until it is on.
    into: (u8, f32),
}
/// Seconds into `Do::Dress` at which a coat is on.
const DRESSED: f32 = 0.55;

/// Something somebody says: one line each, on a plate that goes where they go (ui/say.rs).
pub struct Said {
    pub who: u32,
    pub text: String,
    /// A player typed it, so it stays in their own words. See `ui::lang`.
    pub typed: bool,
    /// Where they stand, and how high above that their head ends.
    pub at: Vec2,
    pub up: f32,
    pub t: f32,
    pub life: f32,
    /// How far others have pushed the plate aside, and when that was: eased as it is drawn.
    pub off: Cell<(Vec2, f32)>,
}
/// Cold or heat from which people carry themselves differently, of 1.
const STRONG: f32 = BITES as f32 / 100.0;
/// What a film has somebody do, in place of whatever they would do by themselves (shot/film.rs).
#[derive(Clone, Copy, Debug)]
pub struct Staged {
    pub id: u32,
    pub act: Act,
    /// The light they carry instead of the lamp on the hat.
    pub light: Option<[f32; 3]>,
    /// Looks after a soul that goes.
    pub follow: bool,
    /// Red cheeks, 0 to 1.
    pub blush: f32,
}
/// How high a head is over the feet, standing and sitting, in tiles.
const TALL: f32 = 1.95;
const SITS: f32 = 1.4;

/// Everything of life the screen is showing.
#[derive(Default)]
pub struct Life {
    pub said: Vec<Said>,
    shows: Vec<Show>,
    ones: Vec<One>,
    bodies: Vec<Body>,
    pub rites: Vec<super::passing::Rite>,
    pub cues: Vec<(Cue, Vec2, u32)>,
    pub staged: Vec<Staged>,
    /// A film is made: lights of its own, and the frame remembers where everybody has their head and hands.
    pub filmed: bool,
    pub lamps: Vec<super::light::Lamp>,
    /// The pose of whoever holds the rod on this screen.
    pub anglers: Vec<(u32, Act)>,
    /// Seconds since their line went out, and what the big fish on it shows.
    cast: f32,
    pub hooked: Hooked,
    /// The same for the lines of the other players.
    pub lines: Vec<(u32, f32, Hooked)>,
    /// Say in words what to do about a fish.
    pub tips: bool,
    /// What has just come out of the water, for everybody near.
    pub catches: Vec<super::landing::Catch>,
    /// Ropes with somebody on them.
    pub ropes: Vec<super::rope::Rope>,
    /// What is remembered of each creature in sight (beasts.rs).
    pub beasts: Vec<super::beasts::Beast>,
    beat: u32,
}

/// Seconds a pose takes to ease in from the last one.
fn ease_in(d: Do) -> f32 {
    match d {
        Do::Startle | Do::Hop | Do::Fall | Do::Stumble | Do::Duck | Do::Shove | Do::HighFive | Do::Throw => {
            0.06
        }
        Do::Behold | Do::Mourn | Do::Slump | Do::Doze | Do::Nap | Do::Sit | Do::Hug => 0.32,
        _ => 0.17,
    }
}

/// How close two people stand for this, in tiles, if it brings them together.
fn closeness(d: Do) -> Option<f32> {
    Some(match d {
        Do::Hug => 0.66,
        Do::HighFive | Do::Wager => 0.95,
        Do::Wrestle => 1.4,
        Do::Shove | Do::Offer | Do::Take | Do::Whisper | Do::Bandage => 0.8,
        _ => return None,
    })
}

/// A little number of someone's own, 0..1.
pub(super) fn own(id: u32, salt: i32) -> f32 {
    (hash2(id as i32, salt) % 1000) as f32 / 1000.0
}

/// A bump that rises and falls once around `at`.
fn bump(t: f32, at: f32, wide: f32) -> f32 {
    arc(t - at + wide * 0.5, wide)
}

const SITTING: Pose = Pose { sink: 5.0, lean: -0.6, legs: [-1.25, -1.5], limbs: 1.0, ..STAND };
const KNEEL: Pose =
    Pose { sink: 3.2, lean: 1.0, legs: [1.3, -1.1], arms: [0.2, -0.6], nod: 0.35, limbs: 1.0, ..STAND };

/// One person doing `d`, `t` seconds in, of `s`.
#[allow(clippy::too_many_lines)]
pub fn pose(d: Do, t: f32, s: f32, id: u32, seed: u32) -> Act {
    let mine = 0.88 + own(id, 21) * 0.26;
    let off = own(id, 22) * TAU;
    let c = t * mine;
    let wave = |rate: f32| (c * rate + off).sin();
    let stand = Pose { limbs: 1.0, ..STAND };
    let mut a = Act::default();
    let mut m = More { busy: true, ..More::default() };
    let (p, face) = match d {
        Do::Argue => {
            let jab = wave(11.0).max(0.0);
            let p = Pose {
                arms: [0.55, -1.25 - jab * 0.5],
                lean: 1.0,
                tilt: 0.07 + jab * 0.06,
                nod: jab * 0.12,
                ..stand
            };
            (p, Face::Cross)
        }
        Do::Balance => {
            let w = wave(4.2) * 0.3 + wave(9.1) * 0.12;
            (Pose { arms: [1.45 + w, -1.45 + w], tilt: w * 0.18, nod: -0.05, ..stand }, Face::Open)
        }
        Do::Bandage => {
            let w = wave(8.0) * 0.35;
            (Pose { arms: [-1.1 + w, -1.2 - w], nod: 0.3, ..KNEEL }, Face::Open)
        }
        Do::Behold => {
            // Nobody knows what to do with their hands: at the mouth, on the heart, or nothing.
            let ease = wave(1.3);
            let arms = [[0.06, -2.15], [0.05, -1.3], [0.04, -0.05]][(own(id ^ seed, 7) * 3.0) as usize % 3];
            (Pose { arms, squash: 1.0 + ease * 0.012, sink: 0.4, ..stand }, Face::Sad)
        }
        Do::Bow => {
            let k = smooth(t / 0.3) * (1.0 - smooth((t - s + 0.35) / 0.35));
            (
                Pose { arms: [0.7 * k, -k], tilt: 0.5 * k, nod: 0.35 * k, legs: [0.25 * k, -0.1], ..stand },
                Face::Shut,
            )
        }
        Do::Cheer => {
            let beat = c % 0.46;
            let hop = arc(beat - 0.08, 0.3);
            let w = wave(17.0) * 0.2;
            let p = Pose {
                lift: hop * 3.6,
                squash: 1.0 - arc(beat, 0.1) * 0.12 - arc(beat - 0.36, 0.1) * 0.08,
                arms: [-2.75 + w, -3.7 - w],
                legs: [0.3 * hop, -0.3 * hop],
                nod: -0.15,
                ..stand
            };
            (p, Face::Grin)
        }
        Do::Clap => {
            let w = wave(19.0) * 0.3;
            (Pose { arms: [-1.35 + w, -1.45 - w], lift: wave(9.5).abs() * 0.7, ..stand }, Face::Grin)
        }
        Do::Cough => {
            // Two or three coughs, each folding them a bit further.
            let beat = c % 0.52;
            let k = arc(beat, 0.24);
            m.talk = k > 0.4;
            a.jitter = if k > 0.5 { 0.6 } else { 0.0 };
            (
                Pose {
                    arms: [0.15 + 0.5 * k, -2.2],
                    bend: 0.2 + 0.45 * k,
                    sink: k,
                    nod: 0.08 + 0.14 * k,
                    squash: 1.0 - 0.05 * k,
                    ..stand
                },
                Face::Shut,
            )
        }
        Do::Cower => {
            a.jitter = shake(c, 0.5);
            (
                Pose { sink: 3.6, arms: [-2.75, -2.95], legs: [0.7, -0.9], nod: 0.4, tilt: 0.1, ..stand },
                Face::Big,
            )
        }
        Do::Cry => {
            let sob = wave(8.0).max(0.0);
            m.tears = Some(c);
            (
                Pose {
                    arms: [-0.2, -2.3 + sob * 0.12],
                    nod: 0.38 + sob * 0.08,
                    tilt: 0.08,
                    squash: 1.0 - sob * 0.04,
                    ..stand
                },
                Face::Sad,
            )
        }
        Do::Dance => {
            // Step, step, kick and turn round now and then.
            let beat = (c * 2.4).fract();
            let n = (c * 2.4) as i32;
            let k = arc(beat, 1.0);
            a.turn = n % 4 >= 2;
            let side = if n % 2 == 0 { 1.0 } else { -1.0 };
            let p = Pose {
                lift: k * 2.2,
                arms: [-1.5 - side * 1.1 * k, -1.5 + side * 1.1 * k],
                legs: [0.55 * k * side, -0.55 * k * side],
                tilt: 0.09 * side * k,
                squash: 1.0 - (1.0 - k) * 0.06,
                ..stand
            };
            (p, Face::Grin)
        }
        Do::Doze => {
            let n = droop_and_catch(c, 3.1);
            m.dozing = true;
            (Pose { arms: [-0.4, -0.6], nod: n * 0.6, tilt: n * 0.12, ..SITTING }, Face::Shut)
        }
        Do::Nap => {
            let n = droop_and_catch(c, 2.6);
            m.dozing = true;
            (
                Pose { arms: [0.05, -0.1], nod: n * 0.6, tilt: n * 0.2 - 0.03, sink: n * 0.8, ..stand },
                Face::Shut,
            )
        }
        Do::Drink => {
            let k = smooth((wave(2.2) + 0.1) * 1.8);
            (
                Pose { arms: [-0.5, -1.1 - k * 1.15], nod: 0.1 - k * 0.35, ..stand },
                if k > 0.6 { Face::Shut } else { Face::Open },
            )
        }
        Do::Duck => {
            let k = 1.0 - smooth((t - s + 0.25) / 0.25);
            (
                Pose { sink: 4.6 * k, arms: [-2.7, -2.9], legs: [0.9 * k, -k], nod: 0.4 * k, ..stand },
                Face::Shut,
            )
        }
        Do::Eat => {
            let k = smooth((wave(3.0) + 0.2) * 1.5);
            (
                Pose { arms: [0.1, -0.7 - k * 1.7], nod: wave(15.0) * 0.06 * k, ..stand },
                if k > 0.7 { Face::Shut } else { Face::Open },
            )
        }
        Do::Fall => {
            // Arms out, down on the seat, a dizzy moment, a rub of the head.
            let down = smooth(t / 0.16);
            let fly = Pose { arms: [2.0, -2.6], tilt: -0.3, legs: [-0.3, -0.8], ..stand };
            let sat = Pose {
                arms: [0.9, if t > 0.55 { -2.65 + (t * 26.0).sin() * 0.13 } else { 0.4 }],
                tilt: -0.1,
                squash: 1.0 - arc(t - 0.13, 0.14) * 0.2,
                ..SITTING
            };
            a.stars = smooth((t - 0.15) / 0.1) * (1.0 - smooth((t - 0.75) / 0.2));
            (fly.to(sat, down), if t < 0.5 { Face::Shut } else { Face::Open })
        }
        Do::Fish => {
            m.prop = Prop::Rod(0.04 + wave(1.3).max(0.0) * 0.06);
            (
                Pose {
                    arms: [-0.75, -1.0 + wave(1.3) * 0.06],
                    legs: [0.22, -0.2],
                    nod: 0.06 + wave(0.7) * 0.05,
                    ..stand
                },
                Face::Open,
            )
        }
        Do::Reel => {
            let pull = smooth((wave(3.3) + 0.2) * 1.4);
            m.prop = Prop::Rod(0.5 + 0.4 * pull);
            a.sweat = Some((c * 0.9).fract());
            let p = Pose {
                arms: [-1.25 + (c * 16.0).sin() * 0.3, -1.3 - pull * 0.4],
                tilt: -0.1 - pull * 0.2,
                legs: [0.35, -0.5],
                sink: 1.0,
                ..stand
            };
            (p, if pull > 0.7 { Face::Shut } else { Face::Big })
        }
        Do::Fists => {
            let b = wave(10.0);
            let jab = arc((c * 1.3).fract() - 0.2, 0.3);
            (
                Pose {
                    arms: [-1.7 + b * 0.1, -1.9 + jab * 0.6],
                    lean: 0.6 + jab * 1.6,
                    lift: b.abs() * 0.9,
                    legs: [0.35, -0.35],
                    ..stand
                },
                Face::Cross,
            )
        }
        Do::Flex => {
            let k = smooth(t / 0.35);
            let hold = wave(14.0) * 0.04 * k;
            (
                Pose {
                    arms: [2.5 * k + hold, -2.5 * k - hold],
                    squash: 1.0 + 0.05 * k,
                    legs: [0.3 * k, -0.3 * k],
                    nod: -0.15 * k,
                    ..stand
                },
                Face::Grin,
            )
        }
        Do::HighFive => {
            // Back, up, slap, and the sting of it.
            let up = smooth((t - 0.22) / 0.13);
            let ring = (1.0 - smooth((t - 0.38) / 0.35)) * f32::from(u8::from(t > 0.36));
            let p = Pose {
                arms: [0.4, 0.9 - up * 3.35 + (t * 50.0).sin() * 0.12 * ring],
                lift: arc(t - 0.16, 0.34) * 2.4,
                lean: -0.8 + up * 1.8,
                squash: 1.0 - arc(t, 0.2) * 0.1,
                nod: -0.12,
                ..stand
            };
            (p, Face::Grin)
        }
        Do::HoldArm => {
            let w = wave(5.0) * 0.06;
            (Pose { arms: [-1.0, -0.45 + w], tilt: 0.08, nod: 0.22, ..stand }, Face::Pain)
        }
        Do::HoldBelly => {
            let w = wave(2.6);
            a.sweat = (t > 0.5).then(|| (t * 0.8).fract());
            m.fold = Some(Fold::Belly);
            (
                Pose { bend: 0.8 + w * 0.08, legs: [0.22, -0.3], nod: -0.1, sink: 2.0 + w * 0.4, ..stand },
                Face::Pain,
            )
        }
        Do::HoldChest => {
            let b = wave(4.2);
            m.fold = Some(Fold::Heart);
            (Pose { bend: 0.3, sink: 0.6, nod: 0.15, squash: 1.0 + b * 0.03, ..stand }, Face::Pain)
        }
        Do::Hop => {
            let beat = t % 0.62;
            let hop = arc(beat - 0.12, 0.34);
            let p = Pose {
                lift: hop * 6.0,
                squash: 1.0 - arc(beat, 0.15) * 0.18 + hop * 0.05 - arc(beat - 0.45, 0.13) * 0.16,
                arms: [0.8 - hop * 1.6, -0.6 - hop * 2.0],
                legs: [0.5 * hop, -0.6 * hop],
                ..stand
            };
            (p, Face::Grin)
        }
        Do::Hug => {
            let sway = wave(3.0) * 0.04;
            let k = smooth(t / 0.35);
            (
                Pose { arms: [-1.45 * k, -1.7 * k], lean: 1.4 * k, tilt: 0.05 + sway, nod: 0.18, ..stand },
                Face::Shut,
            )
        }
        Do::Juggle => {
            let w = wave(9.0);
            (
                Pose {
                    arms: [-1.15 + w * 0.3, -1.15 - w * 0.3],
                    nod: -0.28 + w * 0.05,
                    lean: w * 0.7,
                    ..stand
                },
                Face::Open,
            )
        }
        Do::Kneel => (
            Pose { nod: 0.35 + wave(1.4) * 0.05, arms: [0.2, -0.65 + wave(4.0) * 0.12], ..KNEEL },
            Face::Open,
        ),
        Do::Laugh => {
            let ha = wave(17.0).abs();
            m.talk = ha > 0.45;
            // Every laugh doubles them up once.
            let fold = bump(t % 1.7, 0.95, 0.7);
            let p = Pose {
                arms: [-0.75, -0.95],
                lift: ha * 0.9,
                tilt: -0.13 + fold * 0.36,
                nod: -0.22 + fold * 0.45,
                squash: 1.0 - ha * 0.04,
                ..stand
            };
            (p, Face::Grin)
        }
        Do::Limp => {
            let k = wave(6.5).max(0.0);
            (
                Pose { arms: [0.3, -0.35], tilt: 0.05 + 0.13 * k, sink: 1.4 * k, nod: 0.15, ..stand },
                Face::Pain,
            )
        }
        Do::Listen => (
            Pose {
                arms: [0.1, -2.55],
                tilt: 0.12,
                lean: 1.0,
                nod: 0.1 + bump(t, s * 0.6, 0.3) * 0.15,
                ..stand
            },
            Face::Open,
        ),
        Do::Look => {
            // One way, the other way, and back, never in the same rhythm.
            let a1 = 0.3 + own(id ^ seed, 5) * 0.3;
            let a2 = a1 + 0.55 + own(id ^ seed, 6) * 0.35;
            a.turn = t > a1 && t < a2;
            (Pose { arms: [0.1, -2.45], nod: -0.05, lean: 0.8, ..stand }, Face::Open)
        }
        Do::March => (
            Pose {
                arms: [wave(8.0) * 1.3, -wave(8.0) * 1.3],
                nod: -0.2,
                squash: 1.03,
                lift: wave(8.0).abs() * 1.4,
                ..stand
            },
            Face::Open,
        ),
        Do::Mourn => {
            // Hat in both hands, head bowed, breathing slowly.
            m.no_hat = true;
            m.prop = Prop::Hat(4.6, -6.4);
            (
                Pose {
                    arms: [-0.75, -0.85],
                    nod: 0.5 + wave(1.5) * 0.03,
                    squash: 1.0 + wave(1.5) * 0.012,
                    ..stand
                },
                Face::Shut,
            )
        }
        Do::Nod => {
            let k = arc(t - 0.12, 0.26) + arc(t - 0.48, 0.26) * 0.7;
            (Pose { nod: 0.38 * k, limbs: 0.4, ..stand }, Face::Open)
        }
        Do::Offer => {
            let k = smooth(t / 0.3);
            (Pose { arms: [-0.2, -1.5 * k], lean: 1.2 * k, nod: 0.05 - 0.1 * k, ..stand }, Face::Open)
        }
        Do::Panic => {
            let w = wave(15.0) * 0.45;
            m.talk = wave(7.0) > -0.3;
            (Pose { arms: [-2.6 + w, -3.7 - w], tilt: 0.12, nod: -0.1, ..stand }, Face::Big)
        }
        Do::Peek => {
            let k = smooth((wave(2.4) + 0.3) * 2.0);
            a.jitter = shake(c, 0.35);
            (
                Pose {
                    sink: 3.0 - k * 1.6,
                    lean: k * 3.2,
                    arms: [-1.4, -1.7],
                    legs: [0.5, -0.6],
                    nod: -0.05,
                    ..stand
                },
                Face::Big,
            )
        }
        Do::Pet => (
            Pose {
                arms: [0.2, -0.95 + wave(6.0) * 0.22],
                sink: 2.6,
                lean: 2.0,
                nod: 0.2,
                legs: [1.0, -0.9],
                ..stand
            },
            Face::Grin,
        ),
        Do::Point => {
            let k = smooth(t / 0.16) + arc(t - 0.12, 0.16) * 0.12;
            (Pose { arms: [0.45, -1.75 * k], lean: 0.8 * k, nod: -0.05, ..stand }, Face::Open)
        }
        Do::Reach => {
            let w = wave(9.0) * 0.12;
            (
                Pose { arms: [-1.45 + w, -1.8 - w], tilt: 0.17, lean: 1.4, legs: [0.4, -0.3], ..stand },
                Face::Big,
            )
        }
        Do::Read => (
            Pose {
                arms: [-0.95, -1.1 + bump(c % 2.3, 1.9, 0.4) * 0.3],
                nod: 0.28 + wave(0.9) * 0.04,
                ..stand
            },
            Face::Open,
        ),
        Do::RubArms => {
            a.jitter = shake(c, 0.3);
            m.fold = Some(Fold::Chest(wave(18.0)));
            (Pose { bend: 0.16, nod: 0.12, sink: 0.6, ..stand }, Face::Shut)
        }
        Do::RubEyes => {
            (Pose { arms: [0.1, -2.25 + wave(13.0) * 0.1], nod: 0.22, sink: 0.5, ..stand }, Face::Shut)
        }
        Do::Salute => {
            let k = smooth(t / 0.14) + arc(t - 0.12, 0.14) * 0.08;
            (Pose { arms: [0.05, -2.5 * k], squash: 1.0 + 0.045 * k, nod: -0.12, ..stand }, Face::Open)
        }
        Do::Shake => {
            let k = (t * 15.0).sin() * (1.0 - smooth((t - 0.6) / 0.25));
            a.jitter = k * 0.8;
            (Pose { nod: 0.08, tilt: k * 0.03, arms: [0.1, -0.7], limbs: 0.6, ..stand }, Face::Shut)
        }
        Do::Shiver => {
            a.jitter = shake(c, 0.55);
            m.fold = Some(Fold::Chest(0.0));
            (Pose { bend: 0.3, sink: 1.2, squash: 0.97, nod: 0.12, ..stand }, Face::Pain)
        }
        Do::Shout => {
            let back = arc(t, 0.3);
            let out = smooth((t - 0.2) / 0.12);
            m.talk = t > 0.2;
            if t > 0.2 {
                m.prop = Prop::Toy(Toy::Waves(t - 0.2, false));
            }
            (
                Pose {
                    arms: [-2.05, -2.2],
                    tilt: -0.12 * back + 0.1 * out,
                    lean: 1.4 * out,
                    nod: -0.12,
                    squash: 1.0 + 0.04 * out,
                    ..stand
                },
                Face::Cross,
            )
        }
        Do::Shove => {
            let k = smooth((t - 0.16) / 0.08) * (1.0 - smooth((t - 0.42) / 0.3));
            let wind = arc(t, 0.2);
            (
                Pose {
                    arms: [-1.5 * k + 0.5 * wind, -1.6 * k + 0.4 * wind],
                    lean: 3.0 * k - 1.2 * wind,
                    tilt: 0.18 * k - 0.08 * wind,
                    legs: [0.5 * k, -0.3],
                    ..stand
                },
                Face::Cross,
            )
        }
        Do::Shrug => {
            let k = arc(t, (s * 0.8).clamp(0.5, 1.1)).powf(0.6);
            (
                Pose {
                    arms: [1.05 * k, -1.05 * k],
                    squash: 1.0 + 0.05 * k,
                    nod: 0.12 * k,
                    tilt: -0.05 * k,
                    ..stand
                },
                Face::Open,
            )
        }
        Do::Sit => (
            Pose {
                arms: [0.55, -0.55 + wave(0.8) * 0.08],
                nod: wave(0.7) * 0.06 - 0.05,
                tilt: wave(0.5) * 0.03,
                ..SITTING
            },
            Face::Open,
        ),
        Do::Slump => {
            let sigh = bump(t, 0.7, 1.0);
            (
                Pose {
                    arms: [-0.36 + sigh * 0.2, -0.46 + sigh * 0.2],
                    nod: 0.3 - sigh * 0.16,
                    bend: 0.4 - sigh * 0.2,
                    sink: 1.0 - sigh * 0.7,
                    squash: 0.97 + sigh * 0.03,
                    ..stand
                },
                Face::Sad,
            )
        }
        Do::Sneeze => {
            // Aah... aah... tchoo.
            let go = (s * 0.55).clamp(0.4, 0.7);
            let wind = smooth(t / go) + (t * 20.0).sin() * 0.06;
            let snap = arc(t - go, 0.36);
            m.talk = t < go;
            a.jitter = if (go..go + 0.12).contains(&t) { 1.0 } else { 0.0 };
            let p = if t < go {
                Pose {
                    arms: [0.2, -1.9],
                    nod: -0.42 * wind,
                    tilt: -0.13 * wind,
                    squash: 1.0 + 0.04 * wind,
                    ..stand
                }
            } else {
                Pose {
                    arms: [0.7 * snap, -1.9],
                    nod: 0.6 * snap,
                    tilt: 0.34 * snap,
                    squash: 1.0 - 0.13 * snap,
                    ..stand
                }
            };
            (p, Face::Shut)
        }
        Do::Sniff => {
            let k = wave(9.0).max(0.0);
            (Pose { arms: [0.1, -1.95], nod: 0.1 + k * 0.1, lean: 1.0 + k * 0.6, ..stand }, Face::Shut)
        }
        Do::Spin => {
            let turn = (t * 7.0).fract();
            a.turn = turn > 0.5;
            let k = 1.0 - smooth((t - s + 0.2) / 0.2);
            (
                Pose {
                    arms: [1.4 * k, -1.4 * k],
                    lift: arc(t, s) * 3.0,
                    squash: 1.0 + 0.03 * k,
                    legs: [0.25 * k, -0.5 * k],
                    ..stand
                },
                Face::Grin,
            )
        }
        Do::Stack => {
            let n = ((t / s.max(0.1) * 5.0) as u8).min(5) + 1;
            let put = arc((t / s.max(0.1) * 5.0).fract(), 0.6);
            m.prop = Prop::Stack(n, wave(3.0) * f32::from(n) * 0.12);
            (Pose { arms: [-0.4, -0.7 - put * (0.4 + f32::from(n) * 0.15)], ..KNEEL }, Face::Open)
        }
        Do::Stare => {
            (Pose { arms: [0.15, -0.2], lean: 1.6 * smooth(t / 0.4), nod: 0.06, ..stand }, Face::Big)
        }
        Do::Startle => {
            // A blink of nothing, then it lands: up in the air, eyes wide.
            let hop = arc(t - 0.05, 0.26);
            let k = smooth(t / 0.08) * (1.0 - smooth((t - s + 0.2) / 0.2));
            m.talk = t < 0.6;
            (
                Pose {
                    lift: hop * 4.0,
                    arms: [-2.3 * k + 0.4, -2.5 * k],
                    legs: [0.45 * hop, -0.45 * hop],
                    tilt: -0.14 * k,
                    squash: 1.0 + hop * 0.07 - arc(t - 0.3, 0.12) * 0.12,
                    nod: -0.1 * k,
                    ..stand
                },
                Face::Big,
            )
        }
        Do::Stretch => {
            let k = smooth(t / 0.4) * (1.0 - smooth((t - s + 0.3) / 0.3));
            (
                Pose {
                    arms: [-2.85, -3.6],
                    legs: [0.15, -0.15],
                    squash: 1.0 + 0.08 * k,
                    nod: -0.25 * k,
                    tilt: -0.05 * k + wave(2.0) * 0.03 * k,
                    limbs: k,
                    ..stand
                },
                Face::Shut,
            )
        }
        Do::Stumble => {
            let k = arc(t, (s * 0.9).clamp(0.45, 0.8));
            let w = (t * 26.0).sin() * 0.5 * k;
            (
                Pose {
                    tilt: 0.46 * k,
                    arms: [-1.8 * k + w, -2.2 * k - w],
                    legs: [0.8 * k, -0.6 * k],
                    lean: k,
                    ..stand
                },
                Face::Big,
            )
        }
        Do::Sulk => {
            let kick = bump(t % 2.1, 1.3, 0.35);
            (
                Pose {
                    arms: [-0.95, -1.15],
                    nod: 0.24,
                    tilt: 0.03,
                    legs: [0.0, -0.55 * kick],
                    squash: 0.985,
                    ..stand
                },
                Face::Cross,
            )
        }
        Do::Sweep => {
            let w = wave(5.2);
            m.prop = Prop::Toy(Toy::Broom);
            (
                Pose {
                    arms: [-1.15 + w * 0.3, -1.25 + w * 0.34],
                    lean: 0.8 + w * 0.8,
                    tilt: 0.06 + w * 0.04,
                    nod: 0.2,
                    ..stand
                },
                Face::Open,
            )
        }
        Do::Take => {
            let k = smooth(t / 0.25);
            let home = smooth((t - 0.4) / 0.3);
            (
                Pose { arms: [-0.3, -1.45 * k + 0.55 * home], lean: 1.0 * k * (1.0 - home), ..stand },
                Face::Open,
            )
        }
        Do::Throw => {
            let wind = smooth(t / 0.24);
            let go = smooth((t - 0.26) / 0.09);
            (
                Pose {
                    arms: [-0.9 * wind + 1.3 * go, -3.7 * wind + 2.9 * go],
                    tilt: -0.16 * wind + 0.32 * go,
                    lean: 2.6 * go - wind,
                    legs: [0.35, -0.4],
                    ..stand
                },
                Face::Open,
            )
        }
        Do::Tiptoe => {
            let w = wave(6.0);
            (
                Pose {
                    arms: [-1.55, -1.8],
                    lift: w.abs() * 1.6,
                    nod: 0.1,
                    lean: 1.2,
                    squash: 1.03,
                    legs: [w * 0.5, -w * 0.5],
                    ..stand
                },
                Face::Open,
            )
        }
        Do::Tug => {
            let k = smooth((wave(5.0) + 0.3) * 1.4);
            a.sweat = Some((c * 1.1).fract());
            (
                Pose {
                    arms: [-1.35, -1.5],
                    tilt: -0.12 - 0.2 * k,
                    legs: [0.4, -0.65],
                    sink: 1.2,
                    lean: -0.6,
                    ..stand
                },
                Face::Pain,
            )
        }
        Do::Wager => {
            (Pose { arms: [0.1, -1.45 + wave(13.0) * 0.16], lean: 1.0, nod: 0.05, ..stand }, Face::Grin)
        }
        Do::WarmHands => {
            let w = wave(3.4) * 0.1;
            (
                Pose { arms: [-1.25 + w, -1.4 - w], lean: 1.0, nod: 0.08, legs: [0.1, -0.12], ..stand },
                if wave(0.9) > 0.3 { Face::Shut } else { Face::Open },
            )
        }
        Do::Stamp => {
            // One foot after the other, hands under the arms.
            let beat = c * 2.6;
            let up = (beat.fract() * std::f32::consts::PI).sin();
            let legs = if beat as i32 % 2 == 0 { [up, -0.05] } else { [0.05, up * 0.9] };
            (Pose { arms: [-0.9, -1.15], legs, lift: up * 0.7, sink: 0.4, nod: 0.12, ..stand }, Face::Open)
        }
        Do::BlowHands => {
            // Both hands before the mouth, a breath into them and a rub.
            let blow = (c * 0.7).fract() < 0.55;
            let w = if blow { 0.0 } else { wave(20.0) * 0.16 };
            m.talk = blow;
            (Pose { arms: [-2.1 + w, -2.28 - w], nod: 0.2, tilt: 0.05, sink: 0.5, ..stand }, Face::Shut)
        }
        Do::Fan => {
            a.sweat = Some((c * 0.8).fract());
            (Pose { arms: [0.15, -2.2 + wave(15.0) * 0.34], nod: -0.16, tilt: -0.04, ..stand }, Face::Shut)
        }
        Do::Pant => {
            // Hands on the knees, breathing hard.
            let h = wave(6.5);
            a.sweat = Some((c * 1.1).fract());
            m.talk = h > 0.0;
            let p = Pose {
                arms: [-0.45, -0.6],
                legs: [0.28, -0.3],
                sink: 1.5,
                tilt: 0.3 + 0.03 * h,
                nod: 0.08 + 0.07 * h,
                ..stand
            };
            (p, Face::Shut)
        }
        Do::Dress => {
            // Arms up and into it, a shake of the shoulders, and down.
            let k = 1.0 - smooth((t - DRESSED) / 0.3);
            let p = Pose {
                arms: [0.1 - 2.8 * k, -0.15 - 2.9 * k],
                sink: 0.7 * k,
                nod: 0.18 * k,
                squash: 1.0 - 0.06 * arc(t - DRESSED, 0.3),
                tilt: if t > DRESSED { wave(24.0) * 0.03 * (1.0 - (t - DRESSED)).max(0.0) } else { 0.0 },
                ..stand
            };
            (p, if k > 0.4 { Face::Shut } else { Face::Open })
        }
        Do::Scratch => {
            let w = wave(15.0);
            let turn = wave(2.6);
            (
                Pose {
                    arms: [0.9 + 0.12 * w, 2.5 + 0.22 * w],
                    bend: -0.12 + 0.2 * turn,
                    nod: -0.2,
                    sink: 0.8 + 0.5 * turn,
                    legs: [0.3, -0.25],
                    ..stand
                },
                if turn > 0.0 { Face::Shut } else { Face::Pain },
            )
        }
        Do::Wrestle => {
            // Down on one knee, an elbow on whatever stands between them, and nobody gives way.
            let push = wave(2.3) * 0.12 + shake(c, 0.03);
            a.sweat = Some((c * 1.1).fract());
            (
                Pose { arms: [0.55, -1.86 + push], lean: 4.4 + push * 4.0, nod: 0.05 + push, ..KNEEL },
                if wave(1.7) > 0.4 { Face::Shut } else { Face::Pain },
            )
        }
        Do::Wave => {
            (Pose { arms: [0.1, -2.9 + wave(13.0) * 0.42], squash: 1.02, nod: -0.08, ..stand }, Face::Grin)
        }
        Do::Whisper => (
            Pose { arms: [0.1, -2.15], lean: 2.4, tilt: 0.1, nod: 0.08 + wave(6.0) * 0.03, ..stand },
            Face::Open,
        ),
        Do::Whistle => (
            Pose { arms: [0.65, 0.5], nod: -0.18 + wave(3.0) * 0.05, tilt: wave(1.5) * 0.05, ..stand },
            Face::Shut,
        ),
        Do::WipeBrow => {
            a.sweat = (t > 0.5).then(|| ((t - 0.5) / 0.6).min(1.0));
            (Pose { arms: [0.1, -2.9 + 0.55 * smooth((t - 0.35) / 0.4)], nod: -0.1, ..stand }, Face::Shut)
        }
        Do::Wobble => {
            let w = wave(8.5);
            m.talk = w > 0.2;
            (
                Pose {
                    arms: [1.3 + w * 0.6, -1.5 + w * 0.6],
                    tilt: w * 0.16,
                    legs: [0.4 * w, -0.4 * w],
                    nod: -w * 0.12,
                    ..stand
                },
                Face::Big,
            )
        }
        Do::Yawn => {
            let k = smooth(t / 0.45) * (1.0 - smooth((t - s + 0.3) / 0.3));
            m.talk = k > 0.5;
            (
                Pose {
                    arms: [0.1 - 2.8 * k, -0.15 - 2.05 * k],
                    squash: 1.0 + 0.05 * k,
                    nod: -0.32 * k,
                    tilt: -0.05 * k,
                    ..stand
                },
                Face::Shut,
            )
        }
    };
    a.pose = Some(p);
    a.face = face;
    a.more = m;
    a
}

/// One act by the script of a film, `t` seconds in, of `s`: eased in from standing, and out again.
pub fn played(d: Do, t: f32, s: f32, id: u32) -> Act {
    let mut a = pose(d, t, s, id, 0);
    a.pose = a.pose.map(|p| held(p, t, s, ease_in(d)));
    a
}
/// A pose held for `s` seconds, `t` in, that takes `ease` seconds to get into.
pub fn held(p: Pose, t: f32, s: f32, ease: f32) -> Pose {
    STAND.to(p, smooth(t / ease) * (1.0 - smooth((t - s + 0.14) / 0.14)))
}

/// Head going down slowly and coming up with a jerk, once every `every` seconds. 0..1.
pub(super) fn droop_and_catch(t: f32, every: f32) -> f32 {
    let k = (t / every).fract();
    if k < 0.82 { smooth(k / 0.82) } else { 1.0 - smooth((k - 0.82) / 0.05) }
}
/// Side to side by a part of a pixel, thirty times a second.
pub(super) fn shake(t: f32, by: f32) -> f32 {
    if (t * 30.0) as i32 % 2 == 0 { by } else { -by }
}

/// The thing of a beat, as it is held in that pose.
fn prop(b: &Beat, t: f32, it: ItemId, gap: f32) -> Prop {
    if b.prop.is_empty() {
        return if b.d == Do::Throw { Prop::Fly(None, fly(t), gap) } else { Prop::None };
    }
    let thing = match b.prop.as_str() {
        "hat" => {
            // Always just out of reach, tumbling along.
            let run = if b.run { 17.0 + (t * 5.0).sin() * 4.0 } else { 7.0 };
            return Prop::Hat(run, -5.0 - (t * 7.0).sin().abs() * 5.0);
        }
        "broom" => return Prop::Toy(Toy::Broom),
        "stick" => return Prop::Toy(Toy::Twig),
        "blanket" => return Prop::Toy(Toy::Wrap),
        "echo" => return Prop::Toy(Toy::Waves(t, true)),
        "friend" => {
            return Prop::Toy(Toy::Friend(match b.d {
                Do::Kneel if t < 0.7 => Spot::Ground,
                Do::Wave => Spot::Ground,
                Do::Listen => Spot::Ear,
                _ => Spot::Hands,
            }));
        }
        "boulder" => {
            let out = match b.d {
                Do::Tug => 0.0,
                Do::Fall => t + 0.01,
                _ => 1.0,
            };
            return Prop::Toy(Toy::Stone(gap * 0.5, out));
        }
        "boot" => return Prop::Toy(Toy::Boot(t)),
        "own_pick" => return Prop::Back(PICK_FLINT),
        "flower" if b.d == Do::Read => return Prop::Toy(Toy::Petals(1.0 - t / b.s)),
        "book" => return Prop::Toy(Toy::Book),
        "flower" => return Prop::Flower,
        "snow" => return Prop::Fly(None, fly(t), gap),
        "@fish" => it,
        name => prop_item(name, it).unwrap_or(it),
    };
    match b.d {
        Do::Balance | Do::Wobble if b.prop == "mushroom" => Prop::Head(thing),
        Do::Juggle => Prop::Juggle(thing, t),
        Do::Throw => Prop::Fly(Some(thing), fly(t), gap),
        Do::Stack => Prop::None,
        Do::Stare if b.prop == "stone" => Prop::Stack(6, (t * 6.0).sin() * (1.0 + t * 2.5)),
        Do::Startle if b.prop == "stone" => Prop::Tumble(t),
        Do::Cheer if b.prop == "@fish" => Prop::Both(thing, 12.0),
        Do::Eat | Do::Drink => Prop::Hand(thing, 7.0),
        _ => Prop::Hand(thing, 9.0),
    }
}
/// Along the way of a throw: in the hand at 0, there at 1.
fn fly(t: f32) -> f32 {
    ((t - 0.3) / 0.28).clamp(0.0, 1.0)
}

impl Life {
    /// The pose of person `w` in a scene now, blended from whatever they did before and into
    /// `rest`, how they stand anyway.
    fn part(s: &Show, w: usize, gap: f32, rest: Pose) -> Option<Act> {
        let sc = &scenes()[s.scene];
        // Nobody reacts at exactly the same instant as somebody else.
        let id = s.cast[w];
        let t = s.t.min(s.cut.unwrap_or(f32::MAX)) - own(id ^ s.seed, 31) * 0.09;
        let of = |b: &Beat, at: f32| {
            let mut a = pose(b.d, at, b.s, id, s.seed);
            if let Some(near) = closeness(b.d)
                && sc.cast > 1
            {
                let to = ((gap / 16.0 - near) * 0.5).clamp(0.0, 0.55) * 16.0;
                a.more.slide = to * smooth(at / 0.25) * (1.0 - smooth((at - b.s + 0.2) / 0.2));
            }
            if a.more.prop == Prop::None {
                a.more.prop = prop(b, at, s.it, gap);
            }
            a.more.no_hat |= matches!(a.more.prop, Prop::Hat(..));
            if !b.say.is_empty() && at < 1.3 {
                a.more.talk |= (at * 9.0).sin() > 0.1;
            }
            a
        };
        let now = sc.beat(w, t);
        let last = sc
            .beats
            .iter()
            .filter(|b| {
                b.w == w
                    && b.t + b.s <= now.map_or(t, |n| n.t + 0.05)
                    && now.is_none_or(|n| !std::ptr::eq(*b, n))
            })
            .max_by(|a, b| (a.t + a.s).total_cmp(&(b.t + b.s)));
        let mut a = match (now, last) {
            (Some(b), last) => {
                let at = t - b.t;
                let mut a = of(b, at);
                let k = smooth(at / ease_in(b.d));
                if k < 1.0 {
                    let from = last
                        .filter(|l| b.t - (l.t + l.s) < 0.25)
                        .and_then(|l| of(l, l.s - 0.01).pose)
                        .unwrap_or(rest);
                    a.pose = a.pose.map(|p| from.to(p, k));
                }
                a
            }
            (None, Some(l)) => {
                let k = smooth((t - l.t - l.s) / 0.28);
                if k >= 1.0 {
                    return None;
                }
                let mut a = of(l, l.s - 0.01);
                a.pose = a.pose.map(|p| p.to(rest, k));
                a.more = More::default();
                a.face = Face::Open;
                a
            }
            _ => return None,
        };
        if let Some(c) = s.cut {
            let k = smooth((s.t - c) / 0.2);
            if k >= 1.0 {
                return None;
            }
            a.pose = a.pose.map(|p| p.to(rest, k));
        }
        Some(a)
    }

    /// What someone is in the middle of showing.
    fn doing(&self, id: u32) -> Option<Do> {
        let part = |s: &Show| {
            let w = s.cast.iter().position(|c| *c == id)?;
            let now = |b: &&Beat| b.w == w && s.t >= b.t && s.t < b.t + b.s;
            scenes()[s.scene].beats.iter().rfind(now).map(|b| b.d)
        };
        let one = || self.ones.iter().find(|o| o.id == id).map(|o| o.act);
        self.shows.iter().find_map(part).or_else(one)
    }
    pub fn speaks(&self, id: u32) -> bool {
        self.said.iter().any(|l| l.who == id)
    }

    pub fn busy(&self, id: u32) -> bool {
        self.shows.iter().any(|s| s.cut.is_none() && s.cast.contains(&id))
            || self.ones.iter().any(|o| o.id == id)
    }
    pub fn staged(&self, id: u32) -> Option<&Staged> {
        self.staged.iter().find(|s| s.id == id)
    }
    /// How somebody is built, and nothing of how they are today.
    pub(super) fn build(&self, id: u32) -> Option<More> {
        let m = self.bodies.iter().find(|b| b.id == id)?.more;
        Some(More { girth: m.girth, tall: m.tall, gait: m.gait, ..More::default() })
    }
}

impl Effects {
    /// Hands life its events.
    pub(super) fn life_fx(&mut self, f: &Fx) {
        match f {
            // What a player types stands over their head too, for whoever can see them.
            Fx::Said { by, text, .. } => {
                if let Some(at) = self.fig(*by).map(|f| f.pos) {
                    self.speak(*by, at, text.clone(), crate::sim::talk::reading(text));
                    self.life.said.last_mut().expect("just said").typed = true;
                }
            }
            Fx::Scene { n, scene, cast, seed, why, it, text, .. } => {
                if (*scene as usize) < scenes().len() {
                    self.life.ones.retain(|o| !cast.contains(&o.id));
                    self.life.shows.retain(|s| s.n != *n && !s.cast.iter().any(|c| cast.contains(c)));
                    self.life.shows.push(Show {
                        n: *n,
                        scene: *scene as usize,
                        cast: cast.clone(),
                        seed: *seed,
                        why: *why,
                        it: *it,
                        text: text.clone(),
                        t: -DT,
                        cut: None,
                    });
                }
            }
            Fx::Cut(n) => {
                for s in self.life.shows.iter_mut().filter(|s| s.n == *n) {
                    s.cut = s.cut.or(Some(s.t));
                    for l in self.life.said.iter_mut().filter(|l| s.cast.contains(&l.who)) {
                        l.life = l.life.min(l.t + 0.3);
                    }
                }
            }
            Fx::Act { id, act, secs, at } => {
                self.life.ones.retain(|o| o.id != *id);
                self.life.ones.push(One { id: *id, act: *act, secs: *secs, t: 0.0 });
                self.begins(*act, *id, *at);
            }
            Fx::Passing { who, garb, seed, quiet, visit, grow } => {
                self.passing(super::passing::Rite::new(who, *garb, *seed, *quiet, *visit, grow));
            }
            Fx::Caught { who, at, it, kg, size, best, how, seed } => {
                let (who, it, how, seed) = (*who, *it, *how, *seed);
                let n = super::landing::Tale { who, it, kg: *kg, size: *size, best: *best, how, seed };
                self.life.catches.retain(|c| c.who != who);
                self.life.catches.push(super::landing::Catch::new(*at, &n));
            }
            Fx::Haul { by, who, way, secs, .. } => {
                self.life.ropes.retain(|r| r.who != *who);
                let (by, who, way, secs) = (*by, *who, way.clone(), *secs);
                self.life.ropes.push(super::rope::Rope { by, who, way, t: 0.0, secs });
            }
            _ => {}
        }
    }

    /// What starts with a pose: its sound and what flies about.
    fn begins(&mut self, d: Do, id: u32, at: Vec2) {
        let cue = match d {
            Do::Laugh => Cue::Laugh,
            Do::Cough => Cue::Cough,
            Do::Sneeze => Cue::Sneeze,
            Do::Yawn => Cue::Yawn,
            Do::Startle | Do::Panic => Cue::Gasp,
            Do::Clap | Do::HighFive => Cue::Clap,
            Do::Cry => Cue::Sob,
            Do::Argue | Do::Sulk | Do::HoldBelly | Do::Slump => Cue::Grumble,
            Do::Shout | Do::Cheer | Do::Wave => Cue::Call,
            Do::Mourn | Do::Hug => Cue::Hum,
            Do::Fall | Do::Stumble | Do::Shove => Cue::Thud,
            Do::Sweep | Do::Stamp | Do::Dress => Cue::Brush,
            Do::Whistle => Cue::Whistle,
            Do::Eat => Cue::Munch,
            Do::Drink => Cue::Sip,
            _ => return,
        };
        self.life.cues.push((cue, at, id));
    }

    /// Small things in the air that go with a pose, on their moment.
    fn flourish(
        &mut self,
        (d, t, s): (Do, f32, f32),
        id: u32,
        at: Vec2,
        face: f32,
        w: &crate::sim::world::World,
    ) {
        let when = |x: f32| t >= x && t < x + DT;
        let head = at + vec2(face * 0.4, -1.0);
        match d {
            Do::Sneeze if when((s * 0.55).clamp(0.4, 0.7)) => {
                for _ in 0..7 {
                    let v = vec2(face * self.rng.range(2.0, 5.0), self.rng.range(-1.2, 0.8));
                    self.mote(head, v, 0.4, [206, 230, 246], 0.0, 8.0);
                }
            }
            Do::Cough if when(0.12) || when(0.66) => {
                for _ in 0..3 {
                    let v = vec2(face * self.rng.range(0.8, 2.0), self.rng.range(-0.9, 0.1));
                    self.mote(head, v, 0.6, [196, 214, 200], 0.0, 0.0);
                }
            }
            Do::Fall if when(0.15) => self.dust(w, at, 7, 2.6),
            Do::Hop if t > 0.2 && t % 0.62 < DT && self.in_puddle(w, at) => {
                for i in 0..14 {
                    let v = vec2(self.rng.range(-3.6, 3.6), self.rng.range(-7.5, -3.0));
                    let c = [[176, 208, 230], [230, 242, 250], [120, 156, 196]][i % 3];
                    self.mote(at - vec2(0.0, 0.1), v, 0.55, c, 0.0, 22.0);
                }
                self.life.cues.push((Cue::Splash, at, id));
            }
            Do::Sweep if (t * 1.7 + own(id, 3)).fract() < DT * 1.7 => {
                self.dust(w, at + vec2(face * 0.9, 0.0), 3, 1.4);
            }
            Do::Stamp if (t * 2.6).fract() < DT * 2.6 && t > 0.2 => self.dust(w, at, 2, 0.9),
            Do::HighFive if when(0.36) => {
                self.burst(at + vec2(face * 0.5, -1.35), [255, 236, 160], 5, 1.0, 0.6, 2.6);
            }
            Do::Hug if when(0.6) => {
                for _ in 0..3 {
                    let v = vec2(self.rng.range(-0.4, 0.4), self.rng.range(-0.9, -0.5));
                    self.mote(at - vec2(0.0, 1.5), v, 1.3, [255, 150, 150], 0.4, 0.0);
                }
            }
            Do::Whistle if (t * 1.6).fract() < DT * 1.6 => {
                self.mote(head - vec2(0.0, 0.2), vec2(face * 0.5, -0.7), 1.2, [200, 226, 255], 0.3, 0.0);
            }
            Do::Panic if (t * 5.0).fract() < DT * 5.0 => {
                let v = vec2(-face * self.rng.range(0.6, 1.8), self.rng.range(-2.4, -1.0));
                self.mote(head - vec2(face * 0.4, 0.2), v, 0.5, [170, 214, 255], 0.1, 12.0);
            }
            _ => {}
        }
    }
    /// Whether somebody whose feet are at `at` stands in rain that has gathered.
    fn in_puddle(&self, w: &crate::sim::world::World, at: Vec2) -> bool {
        let p = w.puddle(at.x.floor() as i32);
        self.wet > 0.3 && p.is_some_and(|p| (at.x - p.x).abs() < p.half && (at.y - p.y as f32).abs() < 0.6)
    }
    /// `who` says this, in place of whatever they were saying.
    pub fn speak(&mut self, who: u32, at: Vec2, text: String, life: f32) {
        let old = self.life.said.iter().find(|l| l.who == who).map(|l| (l.up, l.off.get().0));
        let (up, off) = old.unwrap_or((TALL, Vec2::ZERO));
        self.life.said.retain(|l| l.who != who);
        self.life.said.push(Said {
            who,
            text,
            typed: false,
            at,
            up,
            t: 0.0,
            life,
            off: Cell::new((off, 0.0)),
        });
    }
    /// Everybody's words go along with them.
    fn said_tick(&mut self) {
        let mut said = std::mem::take(&mut self.life.said);
        for l in &mut said {
            l.t += DT;
            let low =
                matches!(self.life.doing(l.who), Some(Do::Sit | Do::Doze | Do::Nap | Do::Slump | Do::Fall));
            l.up += (if low { SITS } else { TALL } - l.up) * 0.12;
            match self.fig(l.who) {
                Some(f) => l.at = f.pos,
                None => l.life = l.life.min(l.t + 0.25),
            }
        }
        said.retain(|l| l.t < l.life);
        self.life.said = said;
    }
    pub(super) fn mote(&mut self, pos: Vec2, vel: Vec2, life: f32, color: [u8; 3], glow: f32, grav: f32) {
        self.parts.push(Part { pos, vel, life, max: life, size: 1.0, color, glow, grav, collide: false });
    }

    /// The clock of life: scenes speak and make noise as their beats come round.
    pub(super) fn life_tick(&mut self, w: &crate::sim::world::World) {
        if self.life.cues.len() > 40 {
            self.life.cues.clear();
        }
        let mut shows = std::mem::take(&mut self.life.shows);
        for s in &mut shows {
            let was = s.t;
            s.t += DT;
            if s.cut.is_some() {
                continue;
            }
            let sc = &scenes()[s.scene];
            for (n, b) in sc.beats.iter().enumerate() {
                let Some(&id) = s.cast.get(b.w) else { continue };
                let Some((pos, face)) = self.fig(id).map(|f| (f.pos, f.facing)) else { continue };
                if was < b.t && s.t >= b.t {
                    if let Some(t) = words(b, n, s.seed, s.why, s.it, &s.text) {
                        // Long enough to read, or to the end of what goes with it.
                        let read = (1.0 + t.chars().count() as f32 * 0.055).clamp(1.9, 4.0);
                        self.speak(id, pos, t, read.max(b.s.min(3.0) + 0.6));
                    }
                    self.begins(b.d, id, pos);
                }
                if (b.t..b.t + b.s).contains(&s.t) {
                    self.flourish((b.d, s.t - b.t, b.s), id, pos, face, w);
                }
            }
        }
        shows.retain(|s| s.t < scenes()[s.scene].len + 0.5 && s.cut.is_none_or(|c| s.t < c + 0.3));
        self.life.shows = shows;
        let mut ones = std::mem::take(&mut self.life.ones);
        for o in &mut ones {
            o.t += DT;
            if let Some((pos, face)) = self.fig(o.id).map(|f| (f.pos, f.facing)) {
                self.flourish((o.act, o.t, o.secs), o.id, pos, face, w);
            }
        }
        ones.retain(|o| o.t < o.secs + 0.25);
        self.life.ones = ones;
        self.catches_tick(w);
        self.life.ropes.iter_mut().for_each(|r| r.t += DT);
        self.life.ropes.retain(|r| r.t < r.secs);
        self.said_tick();
        self.rites_tick();
    }

    /// Everybody with a line out: how they stand, and what a big fish on it shows.
    fn watch_lines(&mut self, g: &Game) {
        let clock = g.tick as f32 / 60.0;
        let at = |l: Option<Line>| l.map_or(Vec2::ZERO, |l| l.bobber);
        self.life.anglers.clear();
        let own = g.own_cast();
        let line = own.as_ref().and_then(|c| c.line);
        self.life.cast = if line.is_some() { self.life.cast + DT } else { 0.0 };
        self.life.hooked.tick(
            line.and_then(|l| l.fight),
            at(line),
            g.player.body.center(),
            &mut self.life.cues,
        );
        if let Some(c) = &own {
            let act = stance(c, g.player.facing, clock, self.life.cast, &self.life.hooked.sign);
            self.life.anglers.extend(act.map(|a| (c.who, a)));
        }
        self.life.lines.retain(|l| g.ext.casts.iter().any(|c| c.who == l.0 && c.line.is_some()));
        for c in g.ext.casts.iter().filter(|c| c.line.is_some()) {
            let Some(k) = g.kin.iter().find(|k| k.id == c.who) else { continue };
            let i = self.life.lines.iter().position(|l| l.0 == c.who).unwrap_or_else(|| {
                self.life.lines.push((c.who, 0.0, Hooked::default()));
                self.life.lines.len() - 1
            });
            let (_, since, hooked) = &mut self.life.lines[i];
            *since += DT;
            hooked.tick(c.line.and_then(|l| l.fight), at(c.line), k.body.center(), &mut self.life.cues);
            let act = stance(c, k.facing, clock, *since, &hooked.sign);
            self.life.anglers.extend(act.map(|a| (c.who, a)));
        }
        // Hands full of what has just come ashore, until they cast again.
        for c in own.iter().chain(&g.ext.casts).filter(|c| c.line.is_some()) {
            self.drop_catch(c.who);
        }
        let theirs = |c: &super::landing::Catch| {
            let staged = c.little() && self.life.busy(c.who);
            let feet = self.fig(c.who).filter(|_| !staged)?.pos * PX;
            Some((c.who, c.act(feet, clock)?))
        };
        for (who, act) in self.life.catches.iter().filter_map(theirs).collect::<Vec<_>>() {
            self.life.anglers.retain(|a| a.0 != who);
            self.life.anglers.push((who, act));
        }
    }

    /// Reads how everyone is from the world, after `watch`.
    pub(super) fn watch_life(&mut self, g: &Game) {
        self.life.beat = self.life.beat.wrapping_add(1);
        self.wet = super::props::wetter(self.wet, g.ext.nature.weather.rain, DT);
        self.watch_beasts(g);
        self.watch_lines(g);
        if self.life.beat.is_multiple_of(30) || self.life.bodies.is_empty() {
            for b in &mut self.life.bodies {
                b.seen = false;
            }
            for k in g.kin.iter().chain(&g.ext.me) {
                let i = self.life.bodies.iter().position(|b| b.id == k.id).unwrap_or_else(|| {
                    self.life.bodies.push(Body {
                        id: k.id,
                        seen: true,
                        more: More { breath: (own(k.id, 46), 0.0), ..More::default() },
                        bears: None,
                        signs: &[],
                        every: 0.0,
                        wait: 3.0 + own(k.id, 41) * 6.0,
                        count: 0,
                        awake: true,
                        you: false,
                        cold: 0.0,
                        hot: 0.0,
                        into: (u8::MAX, 0.0),
                    });
                    self.life.bodies.len() - 1
                });
                self.life.bodies[i].read(g, k);
            }
            self.life.bodies.retain(|b| b.seen);
        }
        // A sign now and then, in anyone who has the time to show it.
        let mut bodies = std::mem::take(&mut self.life.bodies);
        for b in &mut bodies {
            let pace = if self.fig(b.id).is_some_and(|f| f.busy > 2.0) { 0.75 } else { 0.42 };
            b.more.breath.0 = (b.more.breath.0 + DT * pace * (0.85 + own(b.id, 45) * 0.3)).fract();
            if b.into.0 != b.more.worn {
                if b.into.1 >= DRESSED && b.awake {
                    self.life.ones.retain(|o| o.id != b.id);
                    self.life.ones.push(One { id: b.id, act: Do::Dress, secs: 1.1, t: 0.0 });
                    if let Some(at) = self.fig(b.id).map(|f| f.pos) {
                        self.begins(Do::Dress, b.id, at);
                    }
                }
                b.into.1 -= DT;
                if b.into.1 <= 0.0 {
                    b.more.worn = b.into.0;
                }
            }
            if b.signs.is_empty() || !b.awake || self.life.busy(b.id) {
                continue;
            }
            b.wait -= DT;
            if b.wait > 0.0 {
                continue;
            }
            b.count = b.count.wrapping_add(1);
            let d = b.signs[hash2(b.id as i32, b.count as i32) as usize % b.signs.len()];
            b.wait = b.every * (0.6 + own(b.id ^ b.count, 42) * 0.9);
            let Some(f) = self.fig(b.id) else { continue };
            if f.blow < 0.8 {
                b.wait = 1.0;
                continue;
            }
            let at = f.pos;
            self.life.ones.push(One { id: b.id, act: d, secs: 1.3 + own(b.id ^ b.count, 43) * 0.7, t: 0.0 });
            self.begins(d, b.id, at);
        }
        self.life.bodies = bodies;
    }

    /// `a` with whatever life has to add for this person: a scene first, then a single act, then
    /// the way their state makes them stand.
    pub fn live(&self, mut a: Act, c: &Ctx) -> Act {
        let body = self.life.bodies.iter().find(|b| b.id == c.id);
        let base = body.map_or_else(More::default, |b| b.more);
        let keep = |mut m: More| {
            (m.tint, m.girth, m.tall, m.gait) = (base.tint, base.girth, base.tall, base.gait);
            (m.wear, m.ail, m.tended) = (base.wear, base.ail, base.tended);
            (m.worn, m.breath) = (base.worn, base.breath);
            m
        };
        a.more = keep(a.more);
        if let Some(s) = self.life.staged(c.id) {
            let mut act = s.act;
            act.more = keep(act.more);
            if s.blush > 0.0 {
                act.more.tint = ([236, 96, 84], s.blush);
            }
            if s.follow {
                act.pose = act.pose.or(Some(STAND));
                self.follow(&mut act, c.id);
            }
            // They still blink on their own.
            if act.face == Face::Open {
                act.face = a.face;
            }
            return if c.moving { upper(act) } else { act };
        }
        let angler = self.life.anglers.iter().find(|a| a.0 == c.id);
        if let Some((_, act)) = angler.filter(|_| !c.asleep && !c.downed) {
            let mut act = *act;
            act.more = keep(act.more);
            return if c.moving { upper(act) } else { act };
        }
        if c.asleep {
            // Ill in bed: a shiver under the blanket.
            if base.tint.1 > 0.45 && (c.time * 0.31 + own(c.id, 9)).fract() < 0.3 {
                a.jitter = shake(c.time, 0.4);
            }
            return a;
        }
        if c.downed || c.striking || c.climbing || c.wet || !c.ground {
            return a;
        }
        // What they come from and go back to, whatever else they do.
        if let Some(bears) = body.and_then(|b| b.bears) {
            let idle = a.pose.is_none() || self.fig(c.id).is_some_and(|f| f.fidget != Fidget::None);
            ailing::bear(&mut a, bears, c, idle);
        }
        let rest = a.pose.unwrap_or(STAND);
        let show = self.life.shows.iter().find_map(|s| {
            let w = s.cast.iter().position(|i| *i == c.id)?;
            let me = self.fig(c.id)?.pos;
            let other = s.cast.get(usize::from(w == 0)).and_then(|o| self.fig(*o)).map(|f| f.pos);
            let gap = other.map_or(24.0, |o| (o.x - me.x).abs() * 16.0);
            Life::part(s, w, gap, rest)
        });
        let one = || {
            let o = self.life.ones.iter().find(|o| o.id == c.id)?;
            let mut p = pose(o.act, o.t.min(o.secs), o.secs, c.id, 0);
            let k = smooth(o.t / ease_in(o.act)) * (1.0 - smooth((o.t - o.secs) / 0.22));
            p.pose = p.pose.map(|x| rest.to(x, k));
            Some(p)
        };
        if let Some(mut n) = show.or_else(one) {
            // Sitting already: stay sitting, and do it from there.
            if let (Some(b), Some(p)) = (a.pose, &mut n.pose)
                && b.sink > 4.0
                && b.limbs > 0.5
                && p.sink < 4.0
            {
                (p.sink, p.legs, p.lift) = (b.sink, b.legs, 0.0);
            }
            n.more = keep(n.more);
            n.load = a.load;
            if self.life.doing(c.id) == Some(Do::Behold) {
                self.follow(&mut n, c.id);
            }
            return if c.moving { upper(n) } else { n };
        }
        if let Some(b) = body
            && b.cold.max(b.hot) >= STRONG
        {
            let now = |rate: f32| (c.time * rate + own(c.id, 44)).fract();
            if b.hot > b.cold && now(0.5) < 0.6 {
                a.sweat = a.sweat.or(Some(now(0.5) / 0.6));
            } else if b.cold > b.hot && !c.moving {
                if now(0.4) < 0.4 {
                    a.jitter = shake(c.time, 0.35 + b.cold * 0.2);
                }
                // Arms round themselves, unless their hands are needed.
                let free = a.load.is_none() && !a.more.busy;
                if !b.you && free && matches!(c.task, Task::Idle | Task::Walk) {
                    let p = a.pose.unwrap_or(STAND);
                    a.pose = Some(Pose { limbs: 1.0, squash: 0.98, ..p });
                    a.more.fold = Some(Fold::Chest(0.0));
                    a.more.busy = true;
                }
            }
        }
        a
    }
}

impl Effects {
    /// Whoever beholds somebody leaving follows them with the eyes, wherever they go.
    fn follow(&self, a: &mut Act, id: u32) {
        let Some(me) = self.fig(id).map(|f| f.pos * PX - vec2(0.0, 15.0)) else { return };
        let far = |r: &super::passing::Rite| r.gaze().distance_squared(me);
        let Some(r) = self.life.rites.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { return };
        let d = r.gaze() - me;
        if d.x.abs() > 4.0 {
            a.face_to = Some(if d.x > 0.0 { 1 } else { -1 });
        }
        if let Some(p) = &mut a.pose {
            p.nod += (d.y / d.x.abs().max(14.0)).atan().clamp(-0.6, 0.55) * 0.8;
        }
    }
}

/// The same, with the legs left to their walking.
fn upper(mut a: Act) -> Act {
    if let Some(p) = &mut a.pose {
        a.arms = Some((p.arms, p.limbs));
        p.limbs = 0.0;
        p.lift = 0.0;
    }
    a
}

impl Body {
    fn read(&mut self, g: &Game, k: &Kin) {
        self.seen = true;
        self.awake = !k.asleep && k.downed <= 0.0;
        let b = g.build_of(k);
        let ill = g.ill(k.id).filter(|q| q.sev >= SHOWS);
        let sev = ill.map_or(0.0, |q| f32::from(q.sev) / 100.0);
        let tired = g.tired(k);
        self.more.girth = ((b.strength - 1.0) * 0.6).clamp(-0.11, 0.17);
        self.more.tall = 0.93 + own(k.id, 51) * 0.11;
        self.more.gait = 0.82 + own(k.id, 52) * 0.36 + (b.stamina - 1.0) * 0.4;
        self.more.tint = ill.map_or(([0; 3], 0.0), |q| {
            let t = q.def().tint;
            (t, (0.25 + sev * 0.6).min(0.7))
        });
        self.more.ail = ill.map(|q| (q.def().cause, sev));
        self.more.tended = ill.is_some_and(|q| q.cared);
        self.more.wear = ill.filter(|q| q.def().cause == Cause::Cold).map(|_| Wear::Scarf);
        let low = if k.spirits < 20.0 { 0.45 } else { 0.0 };
        let worn = f32::max(low, [0.0, 0.0, 0.3, 0.6, 0.85][tired as usize]);
        let own = g.ext.life.own(k.id);
        let (felt, hot) = own.map_or((Felt::Fine, false), crate::sim::life::Own::felt);
        self.you = g.ext.me.as_ref().is_some_and(|m| m.id == k.id);
        (self.cold, self.hot) =
            own.map_or((0.0, 0.0), |o| (f32::from(o.chill) / 100.0, f32::from(o.heat) / 100.0));
        self.more.breath.1 = g.frosty(k);
        self.changes(own.map_or(0, |o| o.worn));
        if ill.is_none() && felt > Felt::Fine {
            // Red cheeks first. Bitter cold takes the colour out of them, heat puts more in.
            self.more.tint = match (felt, hot) {
                (Felt::Severe, false) => ([164, 188, 232], 0.42),
                (_, false) => ([244, 142, 146], 0.10 + self.cold * 0.35),
                (_, true) => ([238, 104, 84], 0.08 + self.hot * 0.5),
            };
        }
        let bowed = [0.0, 0.0, 0.25, 0.5][felt as usize];
        let hangs = worn.max(bowed);
        self.bears = match ill {
            // Whoever is steered here keeps their hands and their stride.
            _ if self.you => None,
            Some(q) => Some((q.def().cause, ailing::strength(q))),
            None => (hangs > 0.0).then_some((Cause::Worn, hangs)),
        };
        (self.signs, self.every) = if let Some(q) = ill {
            (&ails()[(q.ail as usize).min(ails().len() - 1)].signs[..], 8.0 - sev * 5.0)
        } else if felt > Felt::Fine && felt as usize >= tired as usize {
            // Seeing to it, by a fire or in the shade, or feeling it at their work.
            let (v, every): (&'static [Do], f32) = match (k.task == Task::Rest && k.arrived(), hot) {
                (true, false) => (&[Do::WarmHands, Do::WarmHands, Do::RubArms], 2.2),
                (true, true) => (&[Do::Fan, Do::WipeBrow, Do::Fan], 2.6),
                (_, false) if felt == Felt::Mild => (&[Do::BlowHands, Do::RubArms, Do::Stamp], 20.0),
                (_, false) => (&[Do::Shiver, Do::Stamp, Do::RubArms, Do::BlowHands], 9.0 - self.cold * 5.0),
                (_, true) if felt == Felt::Mild => (&[Do::WipeBrow, Do::Fan], 20.0),
                (_, true) => (&[Do::Fan, Do::WipeBrow, Do::Pant, Do::WipeBrow], 10.0 - self.hot * 5.0),
            };
            (v, every)
        } else {
            let (v, every): (&'static [Do], f32) = match tired {
                Tired::Fresh | Tired::Steady => (&[], 0.0),
                Tired::Weary => (&[Do::Yawn, Do::Stretch], 26.0),
                Tired::Drowsy => (&[Do::Yawn, Do::RubEyes, Do::Yawn, Do::Stumble], 13.0),
                Tired::WornOut => (&[Do::RubEyes, Do::Yawn, Do::Stumble, Do::Nap], 8.0),
            };
            (v, every)
        };
        if k.task == Task::Sleep && k.asleep {
            self.wait = self.wait.max(2.0);
        }
    }

    /// Notices other clothes than before. The first look at someone takes them as they are.
    fn changes(&mut self, worn: u8) {
        if self.into.0 == u8::MAX {
            (self.into, self.more.worn) = ((worn, 0.0), worn);
        } else if self.into.0 != worn {
            self.into = (worn, DRESSED);
        }
    }
}

/// Where the hands and the head of the figure being drawn are, in its own mirrored space.
pub(super) struct Hands {
    pub hand: Vec2,
    pub back: Vec2,
    pub head: Vec2,
    pub arm: f32,
    pub time: f32,
    pub hat: (&'static str, [u8; 3]),
    /// Where a line cast ahead of them lies on the water, in world pixels.
    pub float: Option<Vec2>,
    /// The tip of the rod in their hands, in world pixels.
    pub tip: Option<Vec2>,
}

/// Tears running down, one after the other.
pub(super) fn tears(r: &mut Rig, at: &Atlas, head: Vec2, t: f32) {
    for i in 0..2 {
        let u = (t * 1.1 + i as f32 * 0.5).fract();
        r.dot(at.white, head + vec2(2.0 + u * 0.8, 1.5 + u * u * 9.0), [170, 214, 255]);
    }
}

/// Draws a layer over the clothes, after the arms.
pub(super) fn wear(r: &mut Rig, at: &Atlas, w: Wear, h: &Hands) {
    let (t, head) = (h.time, h.head);
    match w {
        Wear::Scarf => {
            // Wrapped to the chin, the loose end swinging.
            for x in -4i32..=4 {
                for y in -1..2 {
                    let c = if (x + y).rem_euclid(3) == 0 { [240, 214, 176] } else { [196, 74, 66] };
                    r.dot(at.white, head + vec2(x as f32, 4.0 + y as f32), c);
                }
            }
            let sway = (t * 5.0).sin() * 0.7;
            for y in 0..4 {
                let c = if y == 3 { [240, 214, 176] } else { [170, 58, 56] };
                r.dot(at.white, head + vec2(-2.0 + sway * y as f32 / 3.0, 6.0 + y as f32), c);
                r.dot(at.white, head + vec2(-1.0 + sway * y as f32 / 3.0, 6.0 + y as f32), c);
            }
        }
    }
}

/// One flat stone of a tower, the higher the smaller.
fn stone(r: &mut Rig, at: &Atlas, p: Vec2, i: u8) {
    let w = 4 - i32::from(i) / 2;
    let c = [[128, 124, 138], [150, 142, 148], [112, 112, 130]][usize::from(i % 3)];
    for x in -w..=w {
        let edge = x.abs() == w;
        r.dot(at.white, p + vec2(x as f32, 0.0), if edge { [58, 52, 70] } else { c });
        r.dot(at.white, p + vec2(x as f32, 1.0), [58, 52, 70]);
        if !edge {
            r.dot(at.white, p + vec2(x as f32, -1.0), c.map(|v: u8| v.saturating_add(40)));
        }
    }
}

/// Draws the thing someone is busy with.
pub(super) fn hold(r: &mut Rig, at: &Atlas, p: Prop, h: &Hands) {
    match p {
        Prop::None => {}
        Prop::Catch(c) => super::landing::held(r, at, &c, h),
        Prop::Hand(it, size) => r.icon(at.items[it as usize], h.hand + vec2(0.8, 0.4), size),
        Prop::Both(it, size) => r.icon(at.items[it as usize], h.head + vec2(0.0, -11.0), size),
        Prop::Head(it) => r.icon(at.items[it as usize], h.head + vec2(-0.6, -8.6), 9.0),
        Prop::Back(it) => {
            if let Some(s) = at.held[it as usize] {
                r.part(s, vec2(-5.4, -10.0), -0.62, [255; 3]);
            }
        }
        Prop::Toy(t) => play(r, at, t, h),
        Prop::Flower => {
            for y in 0..5 {
                r.dot(at.white, h.hand + vec2(0.5, -(y as f32)), [96, 168, 84]);
            }
            for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                r.dot(at.white, h.hand + vec2(0.5 + x, -5.5 + y), [240, 128, 150]);
            }
            r.dot(at.white, h.hand + vec2(0.5, -5.5), [255, 226, 120]);
        }
        Prop::Hat(x, y) => {
            // The part is drawn round a head: put its brim where asked.
            let spin = if x > 5.0 { (h.time * 8.0).sin() * 0.45 } else { 0.0 };
            r.part(at.parts[h.hat.0], vec2(x, y + 4.0), spin, h.hat.1);
        }
        Prop::Stack(n, lean) => {
            for i in 0..n {
                let k = f32::from(i);
                stone(r, at, vec2(12.5 + lean * k * 0.25, -1.0 - k * 3.0), i);
            }
        }
        Prop::Tumble(t) => {
            for i in 0..6u8 {
                let k = f32::from(i);
                let y = (-1.0 - k * 3.0 + 90.0 * t * t).min(-1.0);
                let out = if i % 2 == 0 { 1.0 } else { -0.6 };
                stone(r, at, vec2(12.5 + out * k * (t * 9.0).min(2.6), y), i);
            }
        }
        Prop::Juggle(it, t) => {
            for i in 0..3 {
                let u = (t * 1.15 + i as f32 / 3.0).fract();
                let x = 6.5 - 5.5 * u;
                let y = -12.0 - (u * std::f32::consts::PI).sin() * 15.0;
                r.icon(at.items[it as usize], vec2(x, y), 6.0);
            }
        }
        Prop::Fly(it, u, gap) => {
            if u >= 1.0 {
                return;
            }
            let p = h.hand.lerp(vec2(gap.max(12.0), -13.0), u)
                - vec2(0.0, (u * std::f32::consts::PI).sin() * 7.0);
            if let Some(it) = it {
                r.icon(at.items[it as usize], p, 7.0);
            } else {
                for x in -1..=1 {
                    for y in -1..=1 {
                        let c = if x + y > 0 { [206, 222, 240] } else { [246, 250, 255] };
                        r.dot(at.white, p + vec2(x as f32, y as f32), c);
                    }
                }
            }
        }
        Prop::Rod(bend) => super::angling::cast(r, at, h, bend),
        Prop::Line(bend, x, y) => super::angling::laid(r, at, h, bend, vec2(x, y)),
        Prop::Match(k) => {
            for i in 0..3 {
                r.dot(at.white, h.hand + vec2(0.6, -(i as f32)), [206, 166, 108]);
            }
            // The flame leans about and is taller in the middle.
            let sway = (h.time * 9.0).sin() * 0.7 + (h.time * 23.0).sin() * 0.4;
            for (x, y, c) in [
                (0.0, -3.0, [255, 246, 210]),
                (0.0, -4.0, [255, 232, 150]),
                (-1.0, -4.0, [255, 170, 70]),
                (1.0, -4.0, [255, 170, 70]),
                (sway, -5.0, [255, 206, 100]),
                (sway * 1.4, -6.0, [255, 150, 60]),
            ] {
                if -y - 3.0 < k * 4.0 {
                    let p = r.world(h.hand + vec2(0.6 + x, y)).floor();
                    let look = Look { glow: 1.0, ..Look::tint(c) };
                    r.out.rect(at.white, p.x, p.y, 1.0, 1.0, look);
                }
            }
        }
        Prop::Lantern => {
            let swing = (h.time * 7.4).sin() * 0.8;
            let top = h.hand + vec2(0.4, 1.0);
            r.dot(at.white, top, [74, 62, 70]);
            for (x, y, w, c, glow) in [
                (-1.0, 1.0, 3, [92, 78, 84], 0.0),
                (-1.0, 2.0, 3, [255, 226, 140], 1.0),
                (-1.0, 3.0, 3, [255, 244, 200], 1.0),
                (-1.0, 4.0, 3, [255, 206, 110], 1.0),
                (-1.0, 5.0, 3, [92, 78, 84], 0.0),
            ] {
                for i in 0..w {
                    let p = r.world(top + vec2(x + i as f32 + swing * y * 0.3, y)).floor();
                    r.out.rect(at.white, p.x, p.y, 1.0, 1.0, Look { glow, ..Look::tint(c) });
                }
            }
        }
        Prop::Stick(ahead, up) => {
            // The front hand is wanted for something else: the other one has it.
            let hand = if h.arm < -1.4 { h.back } else { h.hand };
            let (hand, foot) = (r.world(hand), r.feet + vec2(ahead * r.dir, -up));
            ailing::stick(r.out, at, hand, foot);
        }
    }
}
