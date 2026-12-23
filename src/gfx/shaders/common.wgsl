struct Globals {
  cam: vec2f,        // world pixel at the top-left of the low-res target (whole pixels)
  res: vec2f,        // low-res target size
  win: vec2f,        // output size
  sub: vec2f,        // sub-pixel camera remainder, in art pixels
  light_at: vec2f,   // tile at the light texture origin
  light_n: vec2f,    // light texture size
  time: f32,
  zoom: f32,
  day: f32,          // 0 night .. 1 noon
  dusk: f32,
  hue: vec4f,        // cave ambience, w = underground amount
  hush: f32,         // colour drained from the world
  hurt: f32,
  fade: f32,
  surface: f32,      // ground level in tiles near the camera
  ring_n: f32,
  flash: f32,
  lamp: vec2f,       // the light of the hour: 0 from the west .. 1 from the east, how hard its shadows are
  cave: vec4f, // old shape, new shape, progress
  weather: vec4f, // rain, wind, fog, storm
  bolt: vec4f,    // lightning: screen x fraction, seed, strength; w = wind drift (integral of wind)
  clim: vec4f,    // climate west, climate east, border world px, blend half-width
  year: array<vec4f, 2>, // what plants wear west and east: young green, turned, withered; w how much snow lies in the open
  fall: vec4f,    // how much of what falls is snow, west and east; how much is in flower, west and east
  moment: vec4f,  // trembling air, how far a blizzard has closed in, lights in the northern sky, brightness under the open sky
  eye: vec4f,     // where the player is in the picture, art pixels
  rings: array<vec4f, 16>,  // x, y, radius (world px), strength
  ring_c: array<vec4f, 16>, // rgb, ping
};
fn hash(p: vec2f) -> f32 {
  // Wrapped, so the grain is as fine a million tiles from home as at the Hearth.
  let w = p - floor(p / 4096.0) * 4096.0;
  var q = fract(w * vec2f(0.1031, 0.1030));
  q += dot(q, q.yx + 33.33);
  return fract((q.x + q.y) * q.x * 1.7 + q.y);
}
fn vnoise(p: vec2f) -> f32 {
  let i = floor(p); let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
             mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}
fn fbm(p: vec2f) -> f32 {
  return vnoise(p) * 0.5 + vnoise(p * 2.03 + 7.1) * 0.27 + vnoise(p * 4.1 + 3.7) * 0.15 + vnoise(p * 8.2) * 0.08;
}
fn lum(c: vec3f) -> f32 { return dot(c, vec3f(0.26, 0.60, 0.14)); }
fn h1(x: f32, s: f32) -> f32 { return hash(vec2f(x, s)); }
const PI: f32 = 3.14159265;
