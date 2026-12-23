// The air of this moment and the list of far layers (air.rs, backdrop.rs).
struct Air {
  sky: array<vec4f, 4>, // from overhead down to the horizon, w how much air there is on the way to the far country
  haze: vec4f, // the air between here and there, w how much mist there is
  mist: vec4f, // what lies low, w how many stars show
  even: vec4f, // light from the whole sky, w 0 when the beam comes from the west .. 1 from the east
  beam: vec4f, // light from sun or moon, w the row of the horizon
  glow: vec4f, // what they do to the air around them, w how wet it is
  sun: vec4f,  // place in the picture, how much of it comes through
  moon: vec4f,
  bolt: vec4f, // lightning: x as a share of the picture, seed, strength, w 1 while the sun lights the land
};
struct Lay {
  whole: vec2f, // where the layer stands in its own space, in whole art pixels
  frac: vec2f,  // what is left over, for the last pass
  kind: f32, slot: f32, haze: f32, foot: f32,
  edge: f32, soft: f32, side: f32, shown: f32, // a border between two countries in the picture
  pair: f32, a: f32, b: f32, c: f32, // pair: it lies beside the next one, not before it
  rows: vec2f, pad: vec2f, // between which rows of the picture there is anything of it
  year: vec4f, // fresh green, turned leaves, bare boughs, snow
  tone: vec4f, // a tone over its colours, w how much of it
};
struct Far {
  air: Air,
  lays: array<Lay, 19>, // nearest first, the open country before what lies below
  open_n: f32, all_n: f32, x: f32, y: f32,
};
const DOME = 0;
const CLOUD = 1;
const LAND = 2;
const DEEP_AIR = 3;
const DEEP_SHAPES = 4; // and 5, the nearer ones
const SPECKS = 6;
const BIRDS = 7;
