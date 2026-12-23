// The far country, one layer at a time. Each layer has a space of its own and stands in it by whole art
// pixels, so its shapes are the same in every frame. The last pass moves it by what is left over.
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<uniform> far: Far;
@group(0) @binding(2) var ink: texture_2d_array<f32>;  // own colour and cover of each strip
@group(0) @binding(3) var form: texture_2d_array<f32>; // light from the west and the east, snow, leaves

struct V { @builtin(position) pos: vec4f, @location(0) @interpolate(flat) i: u32 };
@vertex fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
  return V(vec4f(f32(v & 1u) * 4.0 - 1.0, f32(v >> 1u) * 4.0 - 1.0, 0.0, 1.0), i);
}

// ---------------- Light ----------------

// Light on a spot whose share of it is `f`: 0 deep shade, 0.5 even, 1 full.
fn shine(f: f32) -> vec3f {
  let open = 0.55 + 0.45 * min(f * 2.0, 1.0);
  return far.air.even.rgb * open + far.air.beam.rgb * pow(f * 1.12, 1.35);
}
fn lamp() -> vec2f { return select(far.air.moon.xy, far.air.sun.xy, far.air.bolt.w > 0.5); }
// What sun or moon do to the air at a place of the picture.
fn glow_at(p: vec2f) -> vec3f {
  return far.air.glow.rgb * exp(-length((p - lamp()) * vec2f(1.0, 1.35)) / 150.0);
}

// ---------------- Sky ----------------

fn stars(q: vec2f, p: vec2f) -> vec3f {
  let n = far.air.mist.w * (1.0 - smoothstep(0.45, 0.95, p.y / far.air.beam.w));
  if (n < 0.01) { return vec3f(0.0); }
  let band = exp(-pow((q.y - 215.0 - q.x * 0.30) / 46.0, 2.0)); // a faint river of them
  let r = hash(q);
  var s = 0.0;
  if (r > 0.9978 - band * 0.0035) { s = 0.25 + 0.75 * pow(hash(q + 17.0), 3.0); }
  // A few large ones, soft at the rim.
  let cell = floor(q / 41.0);
  let at = floor((cell + 0.1 + 0.8 * vec2f(hash(cell + 3.0), hash(cell + 9.0))) * 41.0);
  let d = abs(q - 0.5 - at);
  if (hash(cell + 41.0) > 0.80 && d.x + d.y < 1.5) { s = max(s, select(0.40, 1.0, d.x + d.y < 0.5)); }
  s *= 0.86 + 0.14 * sin(g.time * (0.4 + r * 0.9) + q.x);
  return vec3f(0.80, 0.86, 1.0) * s * n + vec3f(0.010, 0.013, 0.026) * band * n;
}
// Lights in the northern sky: curtains that hang in folds, green at the hem and violet above, as slow as smoke.
fn northern(q: vec2f, p: vec2f) -> vec3f {
  let k = g.moment.z;
  if (k < 0.01) { return vec3f(0.0); }
  var sum = vec3f(0.0);
  for (var i = 0.0; i < 3.0; i += 1.0) {
    // The hem winds over the sky, and each curtain hangs in some places only.
    let x = q.x + i * 911.0;
    let fold = vnoise(vec2f(x / 150.0 + g.time * 0.013, i * 5.0 + g.time * 0.008)) - 0.5;
    let fine = vnoise(vec2f(x / 38.0 - g.time * 0.021, i * 5.0 + 50.0)) - 0.5;
    let up = far.air.beam.w * (0.66 - 0.17 * i) + fold * 52.0 + fine * 20.0 - p.y;
    if (up < -26.0) { continue; }
    let there = smoothstep(0.34, 0.66, vnoise(vec2f(x / 240.0 - g.time * 0.010, i * 9.0 + 20.0 + g.time * 0.01)));
    // Rays stand upright in it and wander along it.
    let way = x + fold * 60.0;
    let fan = vnoise(vec2f(way / 5.5 + g.time * 0.22, i * 3.0)) * (0.6 + 0.8 * vnoise(vec2f(way / 19.0 - g.time * 0.10, i + 40.0)));
    let tall = 26.0 + 64.0 * vnoise(vec2f(x / 70.0 + g.time * 0.03, i * 2.0 + 70.0));
    let body = smoothstep(-26.0, 9.0, up) * smoothstep(-26.0, 9.0, up) * exp(-max(up, 0.0) / tall);
    let c = mix(vec3f(0.055, 0.34, 0.16), vec3f(0.16, 0.06, 0.26), smoothstep(0.25, 1.5, up / tall));
    sum += c * body * (0.45 + 0.55 * fan) * there * (1.0 - 0.22 * i);
  }
  return sum * k;
}
// Light around sun and moon.
fn halo(p: vec2f) -> vec3f {
  let a = far.air;
  let s = max(distance(p, a.sun.xy) - 8.5, 0.0);
  let m = max(distance(p, a.moon.xy) - 9.0, 0.0);
  return a.beam.rgb * (0.30 * exp(-s / 12.0) + 0.16 * exp(-s / 70.0)) * a.sun.z
       + vec3f(0.10, 0.12, 0.17) * (exp(-m / 10.0) + 0.4 * exp(-m / 50.0)) * a.moon.z;
}

// Lightning: a jagged stroke from the clouds to the land, with one fork.
fn jag(y: f32, seed: f32) -> f32 {
  let a = y / 15.0; let i = floor(a);
  let o1 = mix(h1(i, seed), h1(i + 1.0, seed), a - i) - 0.5;
  let b = y / 4.0; let j = floor(b);
  let o2 = mix(h1(j, seed + 5.0), h1(j + 1.0, seed + 5.0), b - j) - 0.5;
  return o1 * 18.0 + o2 * 4.0 + y * (h1(seed, 2.0) - 0.5) * 0.5;
}
fn stroke(p: vec2f) -> vec3f {
  let s = far.air.bolt.z;
  if (s <= 0.01) { return vec3f(0.0); }
  let seed = far.air.bolt.y; let long = far.air.beam.w + 10.0;
  let x = p.x - far.air.bolt.x * g.res.x;
  let d = abs(x - jag(p.y, seed));
  var v = select(0.0, 1.0, d < 0.8) + 0.35 * exp(-d / 4.0);
  let from_y = long * (0.25 + 0.25 * h1(seed, 8.0));
  let k = (p.y - from_y) / 60.0;
  if (k > 0.0 && k < 1.0) {
    let dir = select(-1.0, 1.0, h1(seed, 9.0) > 0.5);
    let e = abs(x - jag(from_y, seed) - k * 60.0 * dir * 0.7 - jag(p.y, seed + 3.0) * 0.4);
    v += (select(0.0, 0.8, e < 0.6) + 0.2 * exp(-e / 3.0)) * (1.0 - k);
  }
  return vec3f(1.6, 1.7, 2.4) * v * s;
}

// The sky without any light in it.
fn sky(p: vec2f) -> vec3f {
  let s = far.air.sky;
  let t = clamp(p.y / far.air.beam.w, 0.0, 1.0);
  var c = mix(s[0].rgb, s[1].rgb, smoothstep(-0.15, 0.42, t));
  c = mix(c, s[2].rgb, clamp((t - 0.42) / 0.34, 0.0, 1.0));
  c = mix(c, s[3].rgb, smoothstep(0.76, 1.02, t));
  return c + glow_at(p);
}
fn dome(q: vec2f, p: vec2f) -> vec3f {
  return sky(p) + stars(q, p) + northern(q, p) + halo(p) + stroke(p);
}

// A strip of clouds. Its last row lies on the horizon. The lower they are the more they sink into the sky behind
// them. `form` holds the deck of a rain front besides: its cover and its light. It closes as far as it rains.
fn cloud(l: Lay, q: vec2f, p: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(ink));
  let at = vec2i(i32(q.x) % size.x, max(i32(q.y), 0));
  if (at.y >= size.y) { return vec4f(0.0); }
  let c = textureLoad(ink, at, i32(l.slot), 0);
  let f = textureLoad(form, at, i32(l.slot), 0);
  let wet = far.air.glow.w;
  let low = 1.0 - smoothstep(0.0, 60.0, f32(size.y - 1 - at.y));
  let v = mix(c.rgb * shine(mix(f.r, f.g, far.air.even.w)), sky(p), min(l.haze + 0.5 * low, 1.0));
  let heap = c.a * (1.0 - 0.85 * wet);
  let grey = mix(far.air.sky[0].rgb, far.air.sky[3].rgb, f.a * 1.25) * (0.55 + 0.75 * f.a);
  let deck = f.b * wet;
  return vec4f(mix(v * heap, grey, deck), 1.0 - (1.0 - heap) * (1.0 - deck)) * l.shown;
}

// A flock of birds far off, `q` seen from the one that leads. The others hang behind it to both sides, none quite in
// its place. They beat their wings a few times and glide a while.
fn birds(l: Lay, q: vec2f) -> vec4f {
  if (abs(q.x) > 70.0 || abs(q.y) > 40.0) { return vec4f(0.0); }
  var hit = false;
  for (var i = 0.0; i < l.a; i += 1.0) {
    let rank = ceil(i * 0.5);
    let side = select(-1.0, 1.0, fract(i * 0.5) > 0.25);
    let place = vec2f(-l.c * (rank * 9.0 + 5.0 * h1(i, l.b)), side * (rank * 3.2 + 2.5 * h1(i, l.b + 4.0)));
    let d = q - round(place);
    let beat = g.time * (1.9 + 0.5 * h1(i, l.b + 2.0)) + h1(i, l.b + 6.0) * 9.0;
    let glides = fract(beat / 9.0) > 0.45;
    let up = select(round(sin(beat * 2.0 * PI) * 1.4), 0.0, glides);
    // The wings by their distance from the body: raised, spread or down.
    var wing = array<f32, 3>(0.0, select(0.0, -1.0, up > -0.5), select(select(1.0, -1.0, up > -0.5), -2.0, up > 0.5));
    let a = i32(abs(d.x));
    if (a < 3 && abs(d.y - wing[min(a, 2)]) < 0.5) { hit = true; }
  }
  if (!hit) { return vec4f(0.0); }
  return vec4f(mix(vec3f(0.05, 0.055, 0.07) * lum(far.air.even.rgb) * 2.0, far.air.haze.rgb, 0.35), 1.0) * l.shown;
}

// ---------------- Land ----------------

// What the year does to leaf and grass (`leaf` how much of it there is) and to ground where snow lies (`lie`
// how readily, 0 never).
fn year(own: vec3f, y: vec4f, leaf: f32, lie: f32) -> vec3f {
  let l = lum(own);
  var c = mix(own, own * vec3f(1.15, 1.25, 0.75), y.x * leaf);
  c = mix(c, vec3f(2.60, 1.15, 0.30) * l, y.y * leaf);
  c = mix(c, WITHERED * l, y.z * leaf);
  // Even in the depth of winter the undersides of boughs and steep rock stay dark, or there would be no shapes left.
  let snow = smoothstep(0.0, 0.20, lie + y.w * 0.66 - 1.0);
  return mix(c, vec3f(0.56, 0.64, 0.78), snow);
}
const WITHERED = vec3f(1.25, 1.02, 0.86);

// One dot of the land as the year has left it: its colour, how much there is of it, and its light.
struct Dot { own: vec3f, there: f32, light: f32 };
// Leaves that fall have marks of their own in the last lane, eight from here on (`Falls` in vista/brush.rs): what stands
// behind them (0 air, 1 ground, 2 wood, 3 twigs), and 4 more where they are red all year and do not turn.
const FALLS = 248;
fn dot_at(at: vec2i, slot: i32, y: vec4f) -> Dot {
  let c = textureLoad(ink, at, slot, 0);
  let f = textureLoad(form, at, slot, 0);
  let light = mix(f.r, f.g, far.air.even.w);
  let mark = i32(f.a * 255.0 + 0.5) - FALLS;
  if (mark < 0) { return Dot(year(c.rgb, y, f.a, f.b), c.a, light); }
  // They fall clump by clump, and the last ones are gone in the depth of winter.
  let gone = vnoise(vec2f(at) / 3.0) < y.z * 0.84 + 0.16 * smoothstep(0.80, 0.97, y.z);
  let cover = i32(c.a * 255.0 + 0.5);
  let leafed = cover > 127;
  if (!gone) { return Dot(year(c.rgb, y, select(1.0, 0.0, mark > 3), 0.45), select(0.0, 1.0, leafed), light); }
  let what = mark & 3;
  // The light behind it lies in the cover: from half on where there was a leaf, below where there never was one.
  let lit = f32(cover & 127) / 127.0;
  let held = i32(f.b * 255.0 + 0.5);
  let own = pow(f32(held >> 4u) / 15.0, 2.2);
  let lie = f32(held & 15) / 15.0;
  switch what {
    case 0: { return Dot(vec3f(0.0), 0.0, 0.0); }
    case 1: { return Dot(year(WITHERED * own, y, 0.0, lie), 1.0, lit); }
    // Twigs are finer than a dot, so one sees through them.
    default: { return Dot(year(vec3f(1.08, 1.0, 0.90) * own, y, 0.0, lie), select(1.0, 0.7, what == 3), lit); }
  }
}
// How much of this country there is at a place, near the border to the next one.
fn share(l: Lay, x: f32) -> f32 {
  let m = smoothstep(-l.soft, l.soft, (x - l.edge) * l.side);
  return select(m, 1.0, l.side == 0.0);
}
// How much of a layer the air takes, `over` rows over the horizon. The way through the air counts: rain takes the
// ridges and hardly touches the trees next to us. Under the horizon the land is the nearer the lower it lies.
fn veil(l: Lay, over: f32) -> f32 {
  let near = 1.0 / (1.0 + max(-over, 0.0) / (l.foot * 1.2 + 20.0));
  return 1.0 - pow(1.0 - l.haze, far.air.sky[0].w * near);
}
// Mist in the low country, thickest at the horizon, thinner with the height and with the nearness.
fn mist(l: Lay, over: f32) -> f32 {
  let most = 1.0 - pow(1.0 - l.haze, 2.6 * far.air.haze.w);
  let above = exp(-pow(max(over, 0.0) / (20.0 + l.foot * 0.08), 1.4));
  return most * above / (1.0 + max(-over, 0.0) / (12.0 + l.foot * 0.14));
}
fn land(l: Lay, q: vec2f, p: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(ink));
  let row = i32(q.y);
  if (row < 0) { return vec4f(0.0); }
  let at = vec2i(i32(q.x) % size.x, min(row, size.y - 1));
  let d = dot_at(at, i32(l.slot), l.year);
  let k = d.there * share(l, p.x) * l.shown;
  if (k <= 0.0) { return vec4f(0.0); }
  let glow = glow_at(p) * 0.8;
  var v = d.own * shine(d.light);
  // Lava and embers have a cover one step below full: they glow by themselves, and the darker it is the more one sees.
  if (d.there > 0.994 && d.there < 0.998) { v += d.own * (0.10 + 1.3 * far.air.mist.w); }
  // Air between, then mist. Under the last row there is nothing else.
  let up = f32(size.y - 1 - row);
  // Rain clouds hang low, and what reaches up to them takes their colour.
  let dark = 1.0 - 0.45 * far.air.glow.w * smoothstep(5.0, 120.0, up - l.foot);
  v = mix(v, far.air.haze.rgb * dark + glow, veil(l, up - l.foot));
  v = mix(v, far.air.mist.rgb + glow, max(mist(l, up - l.foot), smoothstep(0.0, 36.0, -up)));
  return vec4f(v, 1.0) * k;
}

@fragment fn fs_open(v: V) -> @location(0) vec4f {
  let l = far.lays[v.i];
  let q = floor(v.pos.xy) + l.whole;
  let p = v.pos.xy - l.frac;
  switch i32(l.kind) {
    case CLOUD: { return cloud(l, q, p); }
    case LAND: { return land(l, q, p); }
    case BIRDS: { return birds(l, q); }
    default: { return vec4f(dome(q, p), 1.0); }
  }
}

// ---------------- Below ----------------

// Mist that drifts through a far view in slow banks.
fn banks(h: vec2f) -> f32 {
  return 0.35 + vnoise(vec2f(h.x / 190.0 + g.time * 0.012, h.y / 74.0)) * 0.65
              + vnoise(vec2f(h.x / 61.0 - g.time * 0.018, h.y / 27.0 + 9.0)) * 0.35;
}
fn below(l: Lay, k: i32, q: vec2f) -> vec4f {
  let v = view_of(k);
  // The stratum's own hue tints what the biome brings.
  let air = mix(v.air, g.hue.rgb * 1.3, 0.25);
  let kind = i32(l.kind);
  if (kind == DEEP_AIR) { return vec4f(air * banks(q) * 0.070, 1.0); }
  if (kind == SPECKS) { return vec4f(v.glow * specks(k, q) * 0.10, 0.0); }
  let n = l.kind - f32(DEEP_SHAPES);
  let s = shapes(k, q, n);
  // Far shapes are half lost in the haze. Near ones are plain and dark.
  let own = mix(v.body, g.hue.rgb, 0.20) * mix(0.040, 0.020, n) * (1.0 + s.y * mix(0.35, 0.60, n));
  let haze = air * banks(q + vec2f(l.a, l.b)) * 0.046;
  return vec4f(mix(own, haze, mix(0.45, 0.10, n)) * s.x + v.glow * s.z * mix(0.45, 0.80, n), s.x);
}
@fragment fn fs_deep(v: V) -> @location(0) vec4f {
  let l = far.lays[v.i];
  let q = floor(v.pos.xy) + l.whole;
  let c = below(l, i32(g.cave.y), q);
  if (g.cave.z >= 1.0) { return c; }
  return mix(below(l, i32(g.cave.x), q), c, g.cave.z);
}
