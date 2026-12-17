//! Deeds, the songs woven from them, and the powers songs give.
use super::rng::Rng;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Theme {
    Delving,
    Valor,
    Sorrow,
    Hearth,
    Wonder,
    Mischief,
}
impl Theme {
    pub const ALL: [Theme; 6] =
        [Theme::Delving, Theme::Valor, Theme::Sorrow, Theme::Hearth, Theme::Wonder, Theme::Mischief];
    pub fn label(self) -> &'static str {
        ["Delving", "Valor", "Sorrow", "Hearth", "Wonder", "Mischief"][self as usize]
    }
    pub fn power_text(self) -> &'static str {
        [
            "You and the Kin dig faster.",
            "Blows land harder, yours and theirs.",
            "More health, and the Hush bites less.",
            "Wounds close faster and spirits stay high.",
            "Brighter light, and your Call reaches further.",
            "Lighter feet, higher jumps, better luck.",
        ][self as usize]
    }
    pub fn color(self) -> [u8; 3] {
        [[226, 158, 92], [232, 92, 84], [112, 138, 226], [255, 192, 88], [104, 222, 204], [202, 124, 232]]
            [self as usize]
    }
    /// Scale (semitones) that gives each theme its mood.
    pub fn scale(self) -> [i32; 7] {
        match self {
            Theme::Delving => [0, 2, 3, 5, 7, 9, 10],
            Theme::Valor => [0, 2, 4, 5, 7, 9, 10],
            Theme::Sorrow => [0, 2, 3, 5, 7, 8, 10],
            Theme::Hearth => [0, 2, 4, 5, 7, 9, 11],
            Theme::Wonder => [0, 2, 4, 6, 7, 9, 11],
            Theme::Mischief => [0, 2, 3, 5, 7, 9, 11],
        }
    }
}

/// What happened. Each kind has a theme, a weight and its own verses.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum DeedKind {
    Depth,
    Riches,
    GreatDig,
    Place,
    Rescue,
    Slain,
    Warden,
    Tide,
    Downed,
    Death,
    CantorFell,
    Feast,
    Friends,
    Home,
    Newcomer,
    Tumble,
    Swim,
    CaveIn,
    Bomb,
    BadMushroom,
    Listener,
    Bell,
    Quarrel,
    Memory,
    Quake,
    Craft,
    Raid,
}
impl DeedKind {
    pub fn theme(self) -> Theme {
        use DeedKind::{
            BadMushroom, Bell, Bomb, CantorFell, CaveIn, Craft, Death, Depth, Downed, Feast, Friends,
            GreatDig, Home, Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Slain,
            Swim, Tide, Tumble, Warden,
        };
        match self {
            Depth | Riches | GreatDig | Craft => Theme::Delving,
            Slain | Warden | Tide | Rescue | Raid => Theme::Valor,
            Downed | Death | CantorFell | Quake => Theme::Sorrow,
            Feast | Friends | Home | Newcomer => Theme::Hearth,
            Place | Listener | Bell | Memory => Theme::Wonder,
            Tumble | Swim | CaveIn | Bomb | BadMushroom | Quarrel => Theme::Mischief,
        }
    }
    pub fn weight(self) -> u32 {
        use DeedKind::{
            BadMushroom, Bell, Bomb, CantorFell, CaveIn, Craft, Death, Depth, Downed, Feast, Friends,
            GreatDig, Home, Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Slain,
            Swim, Tide, Tumble, Warden,
        };
        match self {
            Tumble | Swim | BadMushroom | Quarrel | Friends | Craft => 1,
            Depth | Riches | GreatDig | Place | Slain | Home | CaveIn | Bomb | Downed | Newcomer | Quake => 2,
            Rescue | Tide | Feast | CantorFell | Memory | Listener | Raid => 3,
            Death | Warden | Bell => 5,
        }
    }
    pub fn title(self) -> &'static str {
        use DeedKind::{
            BadMushroom, Bell, Bomb, CantorFell, CaveIn, Craft, Death, Depth, Downed, Feast, Friends,
            GreatDig, Home, Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Slain,
            Swim, Tide, Tumble, Warden,
        };
        match self {
            Depth => "Deeper Than Before",
            Riches => "A Rich Vein",
            GreatDig => "The Great Dig",
            Place => "A Place Found",
            Rescue => "Pulled From the Dark",
            Slain => "The Beast Brought Down",
            Warden => "A Warden Falls",
            Tide => "We Held the Tide",
            Downed => "A Near Thing",
            Death => "One of Us Is Gone",
            CantorFell => "The Night the Cantor Fell",
            Feast => "The Feast",
            Friends => "Two at One Fire",
            Home => "A Roof and a Bed",
            Newcomer => "A Stranger at the Fire",
            Tumble => "A Considerable Fall",
            Swim => "An Unplanned Swim",
            CaveIn => "The Ceiling Came Down",
            Bomb => "A Loud Idea",
            BadMushroom => "Not That Mushroom",
            Listener => "It Passed Us By",
            Bell => "The Bell Rang",
            Quarrel => "The Quarrel",
            Memory => "An Old Memory",
            Quake => "The Mountain Shrugged",
            Craft => "Made by Hand",
            Raid => "The Dimmers Turned Back",
        }
    }
    /// Couplets with {who}, {what}, {where}, {n}.
    fn verses(self) -> &'static [&'static str] {
        use DeedKind::{
            BadMushroom, Bell, Bomb, CantorFell, CaveIn, Craft, Death, Depth, Downed, Feast, Friends,
            GreatDig, Home, Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Slain,
            Swim, Tide, Tumble, Warden,
        };
        match self {
            Depth => &[
                "{who} went down past {n} fathoms, further than the lanterns go,|and the dark leaned in to listen to the hammer down below.",
                "Down and down to {n} fathoms, where the stone forgets the sun,|{who} struck a note and waited, and the mountain answered one.",
                "Tell the ones who stayed at fireside: {who} touched the {n} line,|and came home with ears still ringing and a hush along the spine.",
            ],
            Riches => &[
                "There was {what} in the darkness, bright as morning in a well,|and {who} heard it singing like a half-remembered bell.",
                "{who} struck, and struck, and stopped there, with a hand against the seam:|it was {what}, all in ribbons, like the tail end of a dream.",
            ],
            GreatDig => &[
                "Stone by stone and never stopping, {n} broken in a row,|{who} played the mountain's ribcage till the whole hill hummed below.",
                "Keep the time and keep it steady, {n} strikes and not one wrong:|{who} dug without a rest until the digging was a song.",
            ],
            Place => &[
                "There's a place they call {where}, that no living map had known,|till {who} raised up a candle and found it all alone.",
                "Oh, {where} lay a-sleeping, for a hundred years or more.|{who} said a quiet pardon, and came walking through the door.",
                "If you go to {where}, go softly, for it isn't yours or mine:|{who} only found the doorway, and left a light to shine.",
            ],
            Rescue => &[
                "In the cold and in the cobweb, someone hummed to stay awake,|and {who} heard, and went there, and cut loose for pity's sake.",
                "{who} would not leave them lying, though the dark was at the door:|put a shoulder underneath them, and went back for nothing more.",
            ],
            Slain => &[
                "Came the {what} out of nowhere, all its teeth and all its claws:|it met {who} in the passage, and it did not like the cause.",
                "{who} stood, though knees were knocking, when the {what} came around,|and it's there yet, if you want it, lying quiet on the ground.",
            ],
            Warden => &[
                "Who will stand before {what}, when the old bell starts to sway?|{who} stood, and stood, and stood there, till the great thing turned away.",
                "Oh, {what} was the mountain's own, as old as stone and spite,|and it took the whole of {who} to lay it down that night.",
            ],
            Tide => &[
                "When the Hush came up like water and the colours drained away,|we sang, and we sang louder, and we sang until the day.",
                "Every torch went out but our torch, every voice but ours was still.|Ask the Hush who held the Hearth then. Ask the marks upon the hill.",
            ],
            Downed => &[
                "{who} lay so still a moment that the kettle held its breath,|then said something rude and living, which is how you answer death.",
                "It was closer than a whisper, it was nearer than a wall,|but {who} came back grinning, with a story for us all.",
            ],
            Death => &[
                "Leave a cup out for {who}, leave a lantern burning low:|there's a hole in every chorus where the low part used to go.",
                "{who} is in the stone now, and the stone is in the song,|and we'll sing it twice at midwinter so the dark won't feel so long.",
                "We dug deep, and we dug gently, and we laid {who} to rest.|Put your ear against the hillside. That's the one who sang it best.",
            ],
            CantorFell => &[
                "When the Cantor fell in darkness, there was no one kept the time;|but a heart's a kind of drumming, and it brought them up the climb.",
                "Down went {who}, down went music, down went lantern, pick and all.|Up came {who}, short one supper, rather quiet, rather small.",
            ],
            Feast => &[
                "There was bread enough for sinning, there was pie enough to weep,|and {who} danced on the table till the table fell asleep.",
                "Pass the plate along to {who}, pass the cup the other way,|for we've eaten up tomorrow, and it tasted like today.",
            ],
            Friends => &[
                "There were two beside the fire, there was one and there was one:|now it's {who} and it's {what}, and you'd best invite them both or none.",
                "{who} laughed at something stupid that {what} had gone and said,|and they're at it still, the pair of them, when sensible folk are in bed.",
            ],
            Home => &[
                "Four square walls and one good blanket, and a door that mostly shuts:|{who} said it was a palace. It's the finest of our huts.",
                "Nail it straight or nail it crooked, hang a lantern on the beam;|{who} slept a whole night through there, with the roof inside the dream.",
            ],
            Newcomer => &[
                "Came a knock when none was looked for, and a face we didn't know.|{who} said they'd heard us singing, from the valley, through the snow.",
                "Make a space there, shift your elbows, there's a stranger at the fire:|{who} can't tell a pick from porridge, but it's one more for the choir.",
            ],
            Tumble => &[
                "{who} went to look much closer at a hole of unknown size,|and reported, at the bottom, it was deeper than it lies.",
                "Some go down the mountain slowly, with a rope, and some with grace.|{who} went down all at once, and stopped it with their face.",
            ],
            Swim => &[
                "{who} said the pool was shallow, {who} said it looked just fine.|There's a hat upon the water. It's a hat of good design.",
                "Was it knee-deep? Was it ankle? There was one way to find out.|{who} answered it in bubbles, then in quite a lengthy shout.",
            ],
            CaveIn => &[
                "{who} sneezed, and then the ceiling had a thought about the floor:|there was once a way through there. There is not one any more.",
                "Hush, they said, the roof is listening; hush, it's resting on a word.|{who} hummed a little something, and the mountain overheard.",
            ],
            Bomb => &[
                "There's a quiet way to do it, with a chisel and some care.|{who} lit the other method. There's a window now, down there.",
                "{who} had a small clay kettle and a very simple plan.|Half the hill is in the valley. It was quicker than by hand.",
            ],
            BadMushroom => &[
                "It was round and it was spotted and it whispered as it fried:|{who} talked all night to grandmother, who was very much surprised.",
                "{who} said that one's for eating, and the rest of us said no.|They have seen the stars' own kitchen, and they say the service is slow.",
            ],
            Listener => &[
                "Not a foot and not a finger, not a button, not a breath:|{who} stood, and it went by them, in the shape of something's death.",
                "It has ears where eyes should be, and it knew that we were near.|{who} held a whole song in, and it never came to hear.",
            ],
            Bell => &[
                "Then the bell that would not answer opened up its mouth and rang,|and the stone remembered being what it was before we sang.",
                "Seven strokes across the darkness, and the last one broke the floor.|{who} sang it, we all sang it, and there's mountain there for more.",
            ],
            Quarrel => &[
                "It began about a ladle and it ended with a shoe:|{who} won't sit down by {what}, so we've made the benches two.",
                "{who} said it. {what} heard it. Not a word since then was said.|It was over who was snoring. It was both of them in bed.",
            ],
            Memory => &[
                "There were singers here before us, and they left the last note hung|like a coat upon a doorway, for whoever comes along.",
                "{who} put a hand on cold stone, and the cold stone told it plain:|all the songs that ever ended are just waiting to be sung again.",
            ],
            Quake => &[
                "And the mountain turned in sleeping, as a sleeper sometimes will,|and the crockery went dancing, and the birds went from the hill.",
                "When the ground forgot its manners and the lamps swung to and fro,|{who} held on to what was nearest, and they've not let go.",
            ],
            Raid => &[
                "Up the hill they came in hoods, with snuffers on their heads,|and we met them at the doorway, and we sent them home to bed.",
                "Every candle they put out, we lit two more behind,|till the Dimmers ran for darkness and the dark was not so kind.",
            ],
            Craft => &[
                "Take the fire and take the hammer, take a stubborn piece of ore:|{who} made a {what} out of it that was not there before.",
                "It's a little bit uneven, and it's singed along the side,|but {who} made the {what}, and you can't hammer in that pride.",
            ],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deed {
    pub id: u32,
    pub kind: DeedKind,
    pub who: String,
    pub what: String,
    pub place: String,
    pub n: i32,
    pub day: u32,
    pub weight: u32,
}
impl Deed {
    pub fn theme(&self) -> Theme {
        self.kind.theme()
    }
    /// One-line account for the chronicle and the deed cards.
    pub fn summary(&self) -> String {
        use DeedKind::{
            BadMushroom, Bell, Bomb, CantorFell, CaveIn, Craft, Death, Depth, Downed, Feast, Friends,
            GreatDig, Home, Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Slain,
            Swim, Tide, Tumble, Warden,
        };
        let (w, t, p, n) = (&self.who, &self.what, &self.place, self.n);
        match self.kind {
            Depth => format!("{w} reached {n} fathoms."),
            Riches => format!("{w} struck {t}."),
            GreatDig => format!("{w} broke {n} stones without a pause."),
            Place => format!("{w} discovered {p}."),
            Rescue => format!("{w} saved {t}."),
            Slain => format!("{w} brought down a {t}."),
            Warden => format!("{w} defeated {t}."),
            Tide => format!("The Kin held the Hearth against the Hush, night {n}."),
            Downed => format!("{w} nearly died. Nearly."),
            Death => format!("{w} died. {t}"),
            CantorFell => format!("The Cantor fell. {t}"),
            Feast => format!("The Kin feasted. {w} danced."),
            Friends => format!("{w} and {t} {p}."),
            Home => format!("{w} has a bed of their own."),
            Newcomer => format!("{w} joined the Kin."),
            Tumble => format!("{w} fell a very long way."),
            Swim => format!("{w} went swimming, not on purpose."),
            CaveIn => format!("{w} made a noise and the ceiling came down."),
            Bomb => format!("{w} solved a problem with explosives."),
            BadMushroom => format!("{w} ate the wrong mushroom."),
            Listener => format!("{w} stood still while the Listener passed."),
            Bell => format!("{p} rang again."),
            Quarrel => format!("{w} and {t} fell out {p}."),
            Memory => format!("{w} heard an old song in {p}."),
            Quake => format!("The mountain shook, day {n}."),
            Craft => format!("{w} made the first {t}."),
            Raid => format!("The Kin drove off the Dimmers, raid {n}."),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub theme: Theme,
    pub power: u32,
    pub verses: Vec<[String; 2]>,
    pub chorus: [String; 2],
    pub seed: u64,
    pub singer: String,
    pub bonus: String,
    pub day: u32,
    /// Brought from an earlier world.
    pub carried: bool,
}

/// Title, power and bonus of a weave, for previews.
pub struct Weave {
    pub theme: Theme,
    pub power: u32,
    pub bonus: Vec<&'static str>,
}

pub fn preview(deeds: &[&Deed]) -> Option<Weave> {
    let first = deeds.first()?;
    let mut score = [0u32; 6];
    for d in deeds {
        score[d.theme() as usize] += d.weight;
    }
    let best = *score.iter().max()?;
    // Ties go to the deed told first, so order matters.
    let theme = deeds.iter().map(|d| d.theme()).find(|t| score[*t as usize] == best).unwrap_or(first.theme());
    let mut power: u32 = deeds.iter().map(|d| d.weight).sum();
    let mut bonus = vec![];
    if deeds.len() == 3 {
        if deeds.iter().all(|d| d.theme() == theme) {
            bonus.push("Kindred: one theme throughout, +3");
            power += 3;
        }
        if first.theme() == Theme::Sorrow && deeds[2].theme() != Theme::Sorrow {
            bonus.push("Arc: sorrow, answered, +3");
            power += 3;
        }
        if !first.who.is_empty() && deeds.iter().all(|d| d.who == first.who) {
            bonus.push("Hero: one name in every verse, +2");
            power += 2;
        }
        let t: std::collections::HashSet<_> = deeds.iter().map(|d| d.theme()).collect();
        if t.len() == 3 && bonus.is_empty() {
            bonus.push("Tapestry: three themes, +1");
            power += 1;
        }
    }
    Some(Weave { theme, power, bonus })
}

pub fn weave(deeds: &[&Deed], singer: &str, skill: u32, day: u32, rng: &mut Rng) -> Option<Song> {
    let p = preview(deeds)?;
    let verses = deeds
        .iter()
        .map(|d| {
            let t = *rng.pick(d.kind.verses());
            let t = t
                .replace("{who}", short(&d.who))
                .replace("{what}", &d.what)
                .replace("{where}", &d.place)
                .replace("{n}", &d.n.to_string());
            let (a, b) = t.split_once('|').unwrap_or((&t, ""));
            [capital(a), capital(b)]
        })
        .collect();
    let chorus = *rng.pick(match p.theme {
        Theme::Delving => &[
            (
                "Ring it down, ring it down, let the old stone know,",
                "there is somebody singing in the dark below.",
            ),
            (
                "Strike and strike again, my dear, and never mind the weight,",
                "for the hill has kept it long enough and morning's at the gate.",
            ),
        ],
        Theme::Valor => &[
            (
                "So stand by me, stand by me, with your back against my own,",
                "we are louder than the dark is, we are harder than the stone.",
            ),
            (
                "Beat the drum and bar the door and hold the line until,",
                "there is nothing on the mountain but the morning on the hill.",
            ),
        ],
        Theme::Sorrow => &[
            (
                "Low, low, the lanterns go, and low the evening bell,",
                "and what we couldn't carry home we'll carry in the tell.",
            ),
            (
                "And it's slow, love, slow, as the water wears the stone,",
                "there is no one in the dark so deep that they are there alone.",
            ),
        ],
        Theme::Hearth => &[
            (
                "Put another log on, put another song on,",
                "there is room along the bench yet, and the night is hardly long on.",
            ),
            (
                "Oh, come in, come in, and leave your boots beside the door,",
                "what was mine is in the middle, and tomorrow there'll be more.",
            ),
        ],
        Theme::Wonder => &[
            (
                "And oh, the things that shine below where no one thought to see,",
                "they were waiting all this while for us, for you, for you and me.",
            ),
            (
                "Hold the light up, hold it higher, there is further still to go,",
                "there are stars, I swear, there are stars down there, in the deep beneath the snow.",
            ),
        ],
        Theme::Mischief => &[
            (
                "With a hey and a ho and a don't-you-try-it-so,",
                "we will laugh about it one day, when we've nowhere else to go!",
            ),
            (
                "Oh, who was it? Not I was it! Nobody saw a thing,",
                "but there's soot on someone's eyebrows and the rafters learned to sing.",
            ),
        ],
    });
    let hero = deeds.iter().find(|d| !d.who.is_empty()).map_or("the Kin", |d| short(&d.who));
    let t: &[&str] = match p.theme {
        Theme::Delving => &["{}'s Hammer", "The Long Way Down", "{} and the Stone", "Down Below"],
        Theme::Valor => &["{} Stood", "The Ballad of {}", "Back to Back", "Hold the Door"],
        Theme::Sorrow => &["Lament for {}", "Low Goes the Lantern", "What {} Carried", "The Empty Cup"],
        Theme::Hearth => &["{} by the Fire", "Come In, Come In", "One More for the Choir", "{}'s Supper"],
        Theme::Wonder => &["What {} Saw", "Stars Down There", "{} Held the Light", "The Door in the Dark"],
        Theme::Mischief => {
            &["{}'s Excellent Plan", "Not I, Said {}", "The Foolishness of {}", "Soot on the Rafters"]
        }
    };
    let mut bonus = p.bonus.join("; ");
    let extra = skill / 3;
    if extra > 0 {
        if !bonus.is_empty() {
            bonus += "; ";
        }
        let _ = write!(bonus, "{} sings it well, +{extra}", short(singer));
    }
    Some(Song {
        title: rng.pick(t).replace("{}", hero),
        theme: p.theme,
        power: p.power + extra,
        verses,
        chorus: [chorus.0.into(), chorus.1.into()],
        seed: (u64::from(rng.u32()) << 32) | u64::from(rng.u32()),
        singer: singer.into(),
        bonus,
        day,
        carried: false,
    })
}

/// "Bram Ashfoot" -> "Bram".
pub fn short(name: &str) -> &str {
    // Titles such as "The Cantor" only make sense whole.
    if name.starts_with("The ") { name } else { name.split(' ').next().unwrap_or(name) }
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Passive strength per theme from the active songs, with diminishing returns: 0..~1.
#[derive(Clone, Copy, Default, Debug)]
pub struct Powers(pub [f32; 6]);
impl Powers {
    pub fn of(&self, t: Theme) -> f32 {
        self.0[t as usize]
    }
    pub fn from_songs<'a>(songs: impl Iterator<Item = &'a Song>, scale: f32) -> Self {
        let mut p = [0.0f32; 6];
        for s in songs {
            p[s.theme as usize] += s.power as f32 * scale;
        }
        Powers(p.map(|v| v / (v + 14.0)))
    }
}

/// One sung note: start beat, length in beats, scale degree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at: f32,
    pub len: f32,
    pub deg: i32,
}

/// A four-bar phrase per line. Couplets share a contour and end on home, so it sounds like a tune.
pub fn melody(seed: u64, line: usize, chorus: bool) -> Vec<Note> {
    let mut r = Rng::new(seed ^ if chorus { 0xC0 } else { (line as u64 % 2) << 8 });
    let mut out = vec![];
    let rhythms: &[&[f32]] = &[
        &[1.0, 1.0, 1.0, 1.0],
        &[1.5, 0.5, 1.0, 1.0],
        &[1.0, 0.5, 0.5, 1.0, 1.0],
        &[0.5, 0.5, 1.0, 0.5, 0.5, 1.0],
        &[2.0, 1.0, 1.0],
    ];
    let mut deg: i32 = if chorus { 4 } else { *r.pick(&[0, 2, 4]) };
    let motif = *r.pick(rhythms);
    let mut t = 0.0;
    for bar in 0..4 {
        let rh = if bar % 2 == 0 { motif } else { *r.pick(rhythms) };
        for (i, len) in rh.iter().enumerate() {
            let last = bar == 3 && i == rh.len() - 1;
            if last {
                deg = i32::from(line % 2 != 1);
            } else {
                let step = *r.pick(&[-2, -1, -1, 0, 1, 1, 2, 3]);
                deg = (deg + step).clamp(-2, 9);
                // Strong beats prefer chord tones.
                if t % 2.0 == 0.0 && deg.rem_euclid(2) == 1 {
                    deg -= 1;
                }
            }
            out.push(Note { at: t, len: *len, deg });
            t += len;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn deed(kind: DeedKind, who: &str) -> Deed {
        Deed {
            id: 0,
            kind,
            who: who.into(),
            what: "thing".into(),
            place: "The Hall".into(),
            n: 9,
            day: 1,
            weight: kind.weight(),
        }
    }
    #[test]
    fn weaving_rewards_structure() {
        let (a, b, c) =
            (deed(DeedKind::Death, "Bo X"), deed(DeedKind::Rescue, "Al Y"), deed(DeedKind::Tide, ""));
        let p = preview(&[&a, &b, &c]).unwrap();
        assert_eq!(p.theme, Theme::Valor);
        assert_eq!(p.power, 5 + 3 + 3 + 3);
        assert!(p.bonus[0].starts_with("Arc"));
        let hero = preview(&[&b, &b, &b]).unwrap();
        assert_eq!(hero.bonus.len(), 2);
    }
    #[test]
    fn every_deed_can_be_sung_with_no_holes() {
        use DeedKind::*;
        let mut rng = Rng::new(1);
        for k in [
            Depth,
            Riches,
            GreatDig,
            Place,
            Rescue,
            Slain,
            Warden,
            Tide,
            Downed,
            Death,
            CantorFell,
            Feast,
            Friends,
            Home,
            Newcomer,
            Tumble,
            Swim,
            CaveIn,
            Bomb,
            BadMushroom,
            Listener,
            Bell,
            Quarrel,
            Memory,
            Quake,
            Craft,
        ] {
            for v in k.verses() {
                assert_eq!(v.matches('|').count(), 1, "{k:?}");
            }
            let d = deed(k, "Wren Puddle");
            for _ in 0..6 {
                let s = weave(&[&d], "Wren Puddle", 3, 1, &mut rng).unwrap();
                let all = s.verses.concat().join(" ") + &s.title;
                assert!(!all.contains('{'), "{all}");
            }
            assert!(!d.summary().is_empty());
        }
    }
    #[test]
    fn melodies_are_stable_and_fill_four_bars() {
        for seed in 0..40 {
            let m = melody(seed, 1, false);
            assert_eq!(m, melody(seed, 1, false));
            assert_eq!(m.iter().map(|n| n.len).sum::<f32>(), 16.0);
            assert_eq!(m.last().unwrap().deg, 0);
        }
    }
}
