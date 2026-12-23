@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_n: texture_2d<f32>;

struct Inst {
  @location(0) rect: vec4f,   // centre x, y, width, height
  @location(1) uv: vec4f,     // atlas px: x, y, w, h (negative w flips)
  @location(2) color: vec4f,
  @location(3) misc: vec4f,   // rotation, added glow (of a tree: art pixels around it), additive strength (0: a tree that is cut), whiteness
  @location(4) tree: vec3f,   // how a tree stands in the wind: its lean, its own beat, the row of its foot. 0: no tree, below 0: the top of the ground
};
struct V {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
  @location(1) @interpolate(flat) color: vec4f,
  @location(2) @interpolate(flat) misc: vec4f,
  @location(3) @interpolate(flat) flip: f32,
  @location(4) @interpolate(flat) tree: vec3f,
  @location(5) @interpolate(flat) spr: vec4f,
};
fn corner(i: u32) -> vec2f { return vec2f(f32(i & 1u), f32(i >> 1u)); }
fn lin(c: vec3f) -> vec3f { return pow(c, vec3f(2.2)); }

fn place(i: u32, s: Inst, origin: vec2f, size: vec2f) -> V {
  let c = corner(i);
  let local = (c - 0.5) * s.rect.zw;
  let cs = cos(s.misc.x); let sn = sin(s.misc.x);
  let p = s.rect.xy + vec2f(local.x * cs - local.y * sn, local.x * sn + local.y * cs) - origin;
  var v: V;
  v.pos = vec4f(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
  var u = c;
  if (s.uv.z < 0.0) { u.x = 1.0 - u.x; }
  // Stay inside the sprite's texels.
  v.uv = s.uv.xy + clamp(u * abs(s.uv.zw), vec2f(0.01), abs(s.uv.zw) - 0.01);
  v.color = s.color;
  v.misc = s.misc;
  v.flip = select(1.0, -1.0, s.uv.z < 0.0);
  v.tree = s.tree;
  v.spr = s.uv;
  if (s.tree.z > 0.0) { v.uv = s.uv.xy - s.misc.y + c * s.rect.zw; }
  return v;
}
@vertex fn vs_world(@builtin(vertex_index) i: u32, s: Inst) -> V { return place(i, s, g.cam, g.res); }
@vertex fn vs_ui(@builtin(vertex_index) i: u32, s: Inst) -> V { return place(i, s, vec2f(0.0), g.win); }

struct GBuf { @location(0) albedo: vec4f, @location(1) normal: vec4f };

// A place in the picture of a tree. The alpha of leaves tells the beat they flutter with, that of wood is 1.
fn tree_at(p: vec2f, s: vec4f) -> vec4f {
  if (any(p < s.xy) || any(p >= s.xy + s.zw)) { return vec4f(0.0); }
  return textureLoad(atlas, vec2i(p), 0);
}
// The colour of something that brings its own light from the west and from the east, at this hour. Shade is cool, sun is
// warm, but snow stays white in it.
fn by_hour(own: vec3f, n: vec4f, east: f32) -> vec3f {
  let k = mix(0.52, mix(n.z, n.w, east), 0.35 + 0.65 * g.lamp.y);
  let tint = mix(vec3f(0.86, 0.97, 1.12), vec3f(1.10, 1.03, 0.86), smoothstep(0.15, 0.9, k));
  return own * (0.16 + 1.62 * k) * mix(tint, vec3f(1.0), 0.75 * smoothstep(0.45, 0.70, min(own.r, own.b)));
}
// A tree in the wind: the stem hardly gives way, boughs nod, leaves flutter, all by whole art pixels. Its own light
// comes with the picture, from the west and from the east.
fn tree(v: V) -> GBuf {
  let wind = abs(g.weather.y);
  let up = (v.tree.z - v.uv.y) / v.spr.w;
  let side = (v.uv.x - v.spr.x) / v.spr.z * 2.0 - 1.0;
  let bend = v.tree.x * up * abs(up);
  let nod = sin(g.time * 1.15 + v.tree.y + side * 2.2) * side * side * (0.45 + wind * 1.55);
  var p = floor(v.uv) - round(vec2f(bend, nod)) + 0.5;
  var t = tree_at(p, v.spr);
  if (t.a > 0.45 && t.a < 0.999) {
    let beat = t.a * 255.0;
    // A breath of air goes through the crown. On a calm day it stirs a few leaves here and there, and the others rest.
    let breath = 0.6 * sin(g.time * 0.6 + v.tree.y * 3.0 + p.x * 0.045 + p.y * 0.03) + 0.4 * sin(g.time * 0.23 + v.tree.y - p.x * 0.02);
    let gust = clamp(0.15 + wind * 1.5 + 0.55 * breath, 0.0, 1.6);
    let f = vec2f(sin(g.time * 2.1 + beat * 0.83 + v.tree.y), sin(g.time * 1.7 + beat * 1.31)) * gust;
    let q = p - trunc(clamp(f * 1.9, vec2f(-2.0), vec2f(2.0)));
    let u = tree_at(q, v.spr);
    // Leaves never uncover more than what is behind them.
    if (u.a < 0.999) { t = u; p = q; }
  }
  if (t.a < 0.45) { discard; }
  let n = textureLoad(atlas_n, vec2i(p), 0);
  var d = (n.xy * 255.0 - 128.0) / 127.0;
  let cs = cos(v.misc.x); let sn = sin(v.misc.x);
  d = vec2f(d.x * cs - d.y * sn, d.x * sn + d.y * cs);
  if (v.misc.z < 0.5 && t.a > 0.999 && v.spr.y + v.spr.w - p.y < 2.0) { t = vec4f(0.60, 0.38, 0.17, 1.0); }
  // Turned over, a tree has the light on its other side.
  let own = by_hour(t.rgb * lin(v.color.rgb), n, clamp(g.lamp.x - v.misc.x / 1.6, 0.0, 1.0));
  return GBuf(vec4f(mix(own, vec3f(1.0), v.misc.w), v.color.a), vec4f(d * 0.5 + 0.5, 0.0, 0.0));
}

// The top of the ground and what grows on it (flora/sod.rs). Blades bow to the wind by whole art pixels, the higher up the
// more, and gusts run along the ground. What does not move has an alpha of 1.
const SLOT: f32 = 32.0; // width of one picture on the sheet
const EDGE: f32 = 8.0;  // art pixels in it before the tile begins
fn blade_at(p: vec2f, slot: f32) -> vec4f {
  if (p.x < slot || p.x >= slot + SLOT) { return vec4f(0.0); }
  return textureLoad(atlas, vec2i(p), 0);
}
fn turf(v: V) -> GBuf {
  let slot = floor(v.spr.x / SLOT) * SLOT;
  var p = floor(v.uv) + 0.5;
  var t = blade_at(p, slot);
  let up = max(-v.tree.z - p.y, 0.0) / 16.0;
  if (t.a < 0.999 && up > 0.0) {
    let wind = v.tree.x;
    let run = v.tree.y + (p.x - slot - EDGE) * 0.05;
    let far = up * sqrt(up);
    let bow = wind * (2.2 + 1.5 * sin(g.time * 0.9 - run)) + sin(g.time * 1.6 - run * 1.3) * (0.5 + abs(wind));
    let q = p - vec2f(clamp(round(bow * far), -6.0, 6.0), 0.0);
    var u = blade_at(q, slot);
    var spot = q;
    if (u.a > 0.45 && u.a < 0.999) {
      // Each blade has a beat of its own too.
      let own = sin(g.time * 2.7 + (1.0 - u.a) * 435.0 + run * 3.0) * (0.5 + 0.8 * abs(wind));
      let r = q - vec2f(round(own * far), 0.0);
      let w = blade_at(r, slot);
      if (w.a > 0.45 && w.a < 0.999) { u = w; spot = r; }
    }
    // Behind what stands firm there is nothing to see of it.
    if (u.a < 0.999) { t = u; p = spot; } else { t = vec4f(0.0); }
  }
  if (t.a < 0.45) { discard; }
  let n = textureLoad(atlas_n, vec2i(p), 0);
  let own = by_hour(t.rgb, n, g.lamp.x);
  return GBuf(vec4f(own, v.color.a), vec4f((n.xy * 255.0 - 128.0) / 127.0 * 0.5 + 0.5, 0.0, 0.0));
}
// What the year makes of grass, herbs and bushes, spot by spot, each in its own time. The atlas marks them (atlas.rs):
// what is green has a cover of 0.9, petals have 0.8. `at` is the place in the world, `uv` the one in the picture.
fn grown(own: vec3f, mark: f32, at: vec2f, uv: vec2f) -> vec3f {
  let east = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, at.x);
  let y = mix(g.year[0], g.year[1], east);
  let l = lum(own);
  let spot = vnoise(vec2f(at.x / 29.0, 3.0)) * 0.62 + vnoise(at / 4.0) * 0.38;
  let dry = smoothstep(spot - 0.22, spot + 0.22, y.y * 1.44 - 0.22);
  let dead = smoothstep(spot - 0.22, spot + 0.22, y.z * 1.44 - 0.22);
  if (mark < 0.85) { return mix(own, vec3f(1.30, 0.98, 0.62) * l * 0.55, dead); }
  var c = mix(own, own * vec3f(1.42, 1.26, 0.80), y.x * (0.45 + 0.55 * spot));
  c = mix(c, vec3f(1.46, 0.98, 0.28) * l, dry * 0.88);
  c = mix(c, vec3f(1.25, 0.98, 0.62) * l * 0.86, dead * 0.88);
  let bloom = mix(g.fall.z, g.fall.w, east);
  let seed = hash(floor(uv) + floor(at / 16.0) * 7.0);
  if (seed < bloom * 0.030) { return mix(vec3f(0.80, 0.74, 0.70), vec3f(0.78, 0.42, 0.55), step(0.5, fract(seed * 977.0))); }
  return c;
}
@fragment fn fs_gbuf(v: V) -> GBuf {
  if (v.tree.z > 0.0) { return tree(v); }
  if (v.tree.z < 0.0) { return turf(v); }
  var t = textureLoad(atlas, vec2i(v.uv), 0);
  if (t.a < 0.5) { discard; }
  if (t.a < 0.95) { t = vec4f(grown(t.rgb, t.a, floor(v.pos.xy) + g.cam, v.uv), 1.0); }
  let n = textureLoad(atlas_n, vec2i(v.uv), 0);
  var d = (n.xy * 255.0 - 128.0) / 127.0;
  d.x *= v.flip;
  let cs = cos(v.misc.x); let sn = sin(v.misc.x);
  d = vec2f(d.x * cs - d.y * sn, d.x * sn + d.y * cs);
  var o: GBuf;
  // The dark rim of a tile (terrain.rs) is told on, for the snow that lies over it.
  o.albedo = vec4f(mix(t.rgb * lin(v.color.rgb), vec3f(1.0), v.misc.w), v.color.a - 0.016 * step(t.a, 0.98));
  o.normal = vec4f(d * 0.5 + 0.5, n.z, clamp(n.w + v.misc.y, 0.0, 1.0));
  return o;
}
@fragment fn fs_add(v: V) -> @location(0) vec4f {
  let t = textureLoad(atlas, vec2i(v.uv), 0);
  return vec4f(lin(v.color.rgb) * t.a * v.color.a * v.misc.z, 0.0);
}
@fragment fn fs_ui(v: V) -> @location(0) vec4f {
  let t = textureLoad(atlas, vec2i(v.uv), 0);
  return vec4f(mix(t.rgb, vec3f(1.0), v.misc.w) * lin(v.color.rgb), t.a * v.color.a);
}
