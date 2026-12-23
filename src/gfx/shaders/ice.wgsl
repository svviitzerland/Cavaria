// Ice on open water. `ice.rs` works out for every column of pixels where the sheet begins and ends and what it has been
// through. Here it gets its looks: clear and dark while it is young, so one sees what is under it, later white on top,
// with veins and rows of bubbles in the green ice below, and grey when it rots.
@group(0) @binding(6) var sheet: texture_2d<f32>;

struct Ice {
  on: bool,
  d: f32,       // rows of pixels under the line the water and the ice begin at, negative above it
  rows: u32,    // which of the tiles from that line down are ice, a bit for each
  top: f32,     // first row of ice, and the first under it, both from the line
  low: f32,
  old: f32,
  rot: f32,
  crack: f32,
  snow: f32,    // rows of snow and of broken pieces on top
  heap: f32,
  dip: f32,     // rows open water stands under the line
  slush: f32,   // how much floats on it, 0 to 1
  bore: f32,    // how far through an auger is that is turned right here
};
fn ice_in(x: f32, y: f32) -> Ice {
  var s: Ice;
  s.on = false;
  let at = i32(floor(x - g.light_at.x * 16.0));
  if (at < 0 || at >= i32(textureDimensions(sheet).x)) { return s; }
  let a = textureLoad(sheet, vec2i(at, 0), 0) * 255.0;
  if (a.r < 0.5) { return s; }
  let b = textureLoad(sheet, vec2i(at, 1), 0);
  let c = textureLoad(sheet, vec2i(at, 2), 0);
  s.on = true;
  s.d = y - (g.light_at.y + round(a.r) - 1.0) * 16.0;
  s.rows = u32(round(a.g));
  s.top = a.b / 4.0 - 8.0; s.low = a.a / 4.0;
  s.old = b.r; s.crack = b.g; s.snow = b.b * 255.0 / 32.0; s.heap = b.a * 255.0 / 32.0;
  s.dip = c.r * 255.0 / 32.0; s.rot = c.g; s.slush = c.b; s.bore = c.a;
  return s;
}
// The edges of a hole are rough, so a row looks a pixel or two to one side for its shape.
fn ice_at(own: Ice, world: vec2f) -> Ice {
  if (!own.on) { return own; }
  let rough = ice_in(world.x + round((vnoise(vec2f(world.y * 0.37, 3.0)) - 0.5) * 4.0), world.y);
  if (rough.on && rough.d == own.d) { return rough; }
  return own;
}
fn icy(s: Ice, d: f32) -> bool {
  return s.on && d >= 0.0 && d < 64.0 && ((s.rows >> u32(d / 16.0)) & 1u) == 1u;
}

// A crack from the top down, with a branch. `every` is how far apart they stand, `much` how many there are of them.
fn crack_in(x: f32, d: f32, thick: f32, every: f32, much: f32, salt: f32) -> f32 {
  var v = 0.0;
  let cell = floor(x / every);
  for (var k = -1; k <= 1; k++) {
    let c = cell + f32(k);
    if (h1(c, salt) > much) { continue; }
    let lean = (h1(c, salt + 2.0) - 0.5) * 1.5;
    let deep = thick * (0.45 + 0.75 * h1(c, salt + 4.0));
    let root = (c + 0.15 + 0.7 * h1(c, salt + 6.0)) * every;
    let at = root + lean * d + (vnoise(vec2f(d * 0.31, c * 7.3)) - 0.5) * 6.0;
    if (d < deep && abs(x - at) < 0.62) { v = max(v, 1.0 - 0.55 * d / deep); }
    let fork = deep * (0.2 + 0.35 * h1(c, salt + 8.0));
    let side = sign(h1(c, salt + 10.0) - 0.5);
    let start = root + lean * fork + (vnoise(vec2f(fork * 0.31, c * 7.3)) - 0.5) * 6.0;
    let along = d - fork;
    if (along > 0.0 && along < deep * 0.45 && abs(x - start - side * along * (0.7 + h1(c, salt + 12.0))) < 0.7) {
      v = max(v, 0.62 - 0.4 * along / deep);
    }
  }
  return v;
}
// Gas caught as the ice grew down past it: flat bubbles, one under the other.
fn bubbles(x: f32, d: f32, much: f32) -> f32 {
  let c = floor(x / 9.0);
  if (h1(c, 21.0) > much) { return 0.0; }
  let gap = 3.0 + floor(h1(c, 23.0) * 3.0);
  let i = floor(d / gap);
  if (d < 0.0 || i > 1.0 + floor(h1(c, 24.0) * 5.0) || d - i * gap >= 1.0) { return 0.0; }
  let wide = 0.6 + h1(c + i * 17.0, 25.0) * 2.0;
  let off = abs(x - (c + 0.5) * 9.0 - (h1(c + i * 5.0, 26.0) - 0.5) * 2.0);
  return select(0.0, 1.0 - 0.45 * off / wide, off <= wide);
}

// What is seen in the sheet itself. `raw` is what lies behind it and the water, `l` the light.
fn in_ice(raw: Near, s: Ice, world: vec2f, l: vec3f) -> Near {
  let o = watery(raw, l, 0.9);
  let x = world.x + 0.5;
  let d = floor(s.d - s.top);
  let thick = max(s.low - s.top, 1.0);
  let t = clamp(d / thick, 0.0, 1.0);
  // Snow that froze to the top makes old ice white there. Below it is clear and green.
  let rough = vnoise(vec2f(x / 23.0, 4.0)) * 0.6 + vnoise(vec2f(x / 5.0, 9.0)) * 0.4;
  let crust = s.old * (1.0 + min(thick, 30.0) * 0.30) * (0.45 + 1.0 * rough);
  let white = s.old * (1.0 - smoothstep(-1.5, 2.0, d - crust));
  // Plates that froze together, each a little clearer or duller than the next.
  let plate = floor(vnoise(vec2f((x + d * 0.8) / 19.0, 12.0)) * 4.0) / 3.0 - 0.5;
  var thru = mix(vec3f(0.84, 0.88, 0.90), vec3f(0.52, 0.66, 0.66), s.old) * (1.0 - 0.10 * plate);
  var glow = mix(vec3f(0.010, 0.030, 0.038), mix(vec3f(0.070, 0.235, 0.255), vec3f(0.012, 0.095, 0.115), t), s.old);
  glow *= 1.0 + 0.34 * plate;
  // Clear ice mirrors a little of the sky, in slanting streaks.
  let streak = step(0.86, vnoise(vec2f((x - d * 1.3) / 7.0, 33.0))) * (1.0 - s.old) * (1.0 - t);
  glow += vec3f(0.035, 0.060, 0.070) * streak;
  let grain = hash(vec2f(floor(x / 2.0), floor(world.y)));
  if (s.bore > 0.0 && d < 1.0 + thick * s.bore) {
    // Where the auger has been: wet shavings, and the screw in them.
    return Near(raw.c * 0.85 + l * vec3f(0.17, 0.27, 0.31) * (0.55 + 0.6 * grain), raw.thru * 0.4);
  }
  let scratch = step(0.80, h1(floor((x + d * 1.6) / 4.0), floor(d / 3.0) + 40.0)) * 0.16;
  thru = mix(thru, vec3f(0.10, 0.14, 0.16), white);
  glow = mix(glow, vec3f(0.46, 0.59, 0.66) * (0.86 + 0.16 * grain + scratch) * (1.0 - 0.22 * t), white);
  // Veins and bubbles come with the years it has seen, one after the other.
  let vein = crack_in(x, d, thick, 31.0, s.old * 0.85, 3.0) * (0.35 + 0.65 * s.old);
  let gas = bubbles(x, d - crust - 2.0, s.old * 0.5) * step(d, thick - 3.0) * 0.8;
  let mark = max(vein, gas) * (1.0 - 0.7 * white);
  thru *= 1.0 - 0.75 * mark;
  glow += vec3f(0.40, 0.55, 0.59) * mark;
  // Rotten ice is grey, wet and full of holes that stand upright.
  let candle = h1(floor(x / 2.0), 31.0);
  glow = mix(glow, vec3f(0.80, 0.95, 1.0) * lum(glow) * (0.62 + 0.5 * candle), s.rot * 0.75);
  // What gives way under somebody: one long crack that runs, and short ones across it.
  if (s.crack > 0.04) {
    // Straight from one corner to the next, no two of them alike.
    let leg = floor(x / 6.0);
    let run = mix(h1(leg, 51.0), h1(leg + 1.0, 51.0), fract(x / 6.0));
    let way = 1.0 + (thick - 2.0) * (0.10 + 0.80 * run);
    let front = 1.0 + 0.8 * (1.0 - smoothstep(0.04, 0.16, s.crack));
    let across = crack_in(x, d, thick * 1.6, 7.0, s.crack * 1.25 - 0.10, 57.0);
    let torn = max(select(0.0, front, abs(d - floor(way)) < 0.6), across);
    thru *= 1.0 - 0.8 * min(torn, 1.0);
    glow += vec3f(0.62, 0.74, 0.78) * torn;
  }
  // A fine bright edge on top, and a little light along the underside.
  if (d < 1.0) {
    let edge = 0.62 + 0.30 * s.old - 0.25 * s.rot + 0.12 * grain;
    thru *= 0.25;
    glow = mix(glow, vec3f(0.62, 0.80, 0.88), edge);
  } else if (d < 2.0) {
    glow += vec3f(0.06, 0.11, 0.13) * (0.4 + 0.6 * s.old);
  }
  if (s.low - s.d < 1.6) { glow += vec3f(0.012, 0.060, 0.066) * (0.6 + 0.6 * s.old); }
  return Near(o.c * thru + l * glow, o.thru * thru);
}
// Over the water in an opening one sees the ice on its far side.
fn far_rim(s: Ice, world: vec2f, l: vec3f) -> Near {
  let n = 0.85 + 0.3 * hash(vec2f(floor(world.x / 2.0), floor(s.d) + 5.0));
  let k = clamp(s.d / 2.4, 0.0, 1.0);
  return Near(l * mix(vec3f(0.40, 0.58, 0.65), vec3f(0.055, 0.150, 0.185), k) * n, vec3f(0.0));
}
// What lies on it: broken pieces around a hole and along the banks, and snow.
fn on_ice(o: Near, s: Ice, world: vec2f, l: vec3f) -> Near {
  let up = s.top - s.d;
  if (up <= s.heap) {
    let piece = vec2f(floor((world.x + floor(up) * 0.7) / 3.0), floor(up / 2.0));
    let lit = 0.55 + 0.45 * hash(piece + 11.0);
    let rim = select(0.0, 0.18, up > s.heap - 1.0);
    return Near(l * mix(vec3f(0.24, 0.40, 0.48), vec3f(0.70, 0.84, 0.90), clamp(lit + rim, 0.0, 1.0)), vec3f(0.0));
  }
  if (up <= s.heap + s.snow) {
    let deep = s.heap + s.snow - up;
    return Near(l * mix(vec3f(0.84, 0.89, 0.96), vec3f(0.52, 0.62, 0.80), clamp(deep * 0.30, 0.0, 1.0)), vec3f(0.0));
  }
  return o;
}
// What floats on open water: needles of new ice, or slush in a hole.
fn slush(o: Near, s: Ice, world: vec2f, l: vec3f) -> Near {
  let row = s.d - s.dip + 1.0;
  if (s.slush < 0.02 || row < 0.0 || row >= 2.0 + s.old) { return o; }
  let bit = hash(vec2f(floor((world.x + sin(g.time * 0.7 + world.x * 0.05)) / 2.0), 71.0 + floor(row / 2.0)));
  if (bit > s.slush * (1.05 - 0.25 * row / (1.0 + s.old))) { return o; }
  let c = mix(vec3f(0.22, 0.42, 0.48), vec3f(0.58, 0.72, 0.78), s.old * (0.7 + 0.3 * bit)) * select(0.72, 1.0, row < 1.0);
  return Near(mix(o.c, l * c, 0.55 + 0.4 * s.old), o.thru * 0.2);
}

// How much daylight the ice over a spot keeps back, softer the deeper one looks. Under a hole there is a shaft of light.
fn lid(x: f32, y: f32) -> f32 {
  let s = ice_in(x, y);
  if (!s.on) { return 0.6; }
  if (s.rows == 0u) { return 0.25 * s.slush; }
  return 0.12 + 0.44 * s.old + 0.22 * clamp(s.snow / 3.0, 0.0, 1.0) + 0.004 * s.low;
}
fn lids(world: vec2f, d: f32) -> f32 {
  let w = 3.0 + d * 0.28;
  let k = (lid(world.x - w, world.y) + 1.6 * lid(world.x, world.y) + lid(world.x + w, world.y)) / 3.6;
  return k * exp(-max(d, 0.0) / 110.0);
}
