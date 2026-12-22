// Painted backdrops: the sky and its layered country behind the surface, rock behind tunnels,
// and the weather in front of it all. Positions are art pixels on screen unless named world.

const PI: f32 = 3.14159265;

// 4 x 4 ordered dither, for hand-placed looking gradient steps.
fn bayer(p: vec2f) -> f32 {
  var m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
  let i = (u32(p.y) & 3u) * 4u + (u32(p.x) & 3u);
  return (m[i] + 0.5) / 16.0;
}
fn dstep(v: f32, n: f32, p: vec2f) -> f32 { return floor(v * n + bayer(p)) / n; }
fn h1(x: f32, s: f32) -> f32 { return hash(vec2f(x, s)); }

// What a country's land looks like at a distance. Linear albedo.
struct Pal {
  far: vec3f,    // distant ranges
  hill: vec3f,   // rolling ground of the middle distance
  leaf: vec3f,   // main foliage
  leaf2: vec3f,  // second foliage: broadleaf, autumn gold, dune scrub
  snow: f32,     // how low snow reaches on the peaks, 0 none
};
fn pal(c: i32) -> Pal {
  switch c {
    case 1: { return Pal(vec3f(0.30, 0.38, 0.55), vec3f(0.40, 0.48, 0.64), vec3f(0.05, 0.12, 0.12), vec3f(0.08, 0.16, 0.15), 0.72); }
    case 2: { return Pal(vec3f(0.34, 0.27, 0.38), vec3f(0.42, 0.24, 0.08), vec3f(0.62, 0.16, 0.05), vec3f(0.82, 0.46, 0.07), 0.32); }
    case 3: { return Pal(vec3f(0.62, 0.36, 0.24), vec3f(0.80, 0.50, 0.24), vec3f(0.16, 0.24, 0.09), vec3f(0.54, 0.26, 0.13), 0.0); }
    case 4: { return Pal(vec3f(0.36, 0.30, 0.46), vec3f(0.30, 0.17, 0.28), vec3f(0.26, 0.11, 0.24), vec3f(0.44, 0.22, 0.38), 0.12); }
    case 5: { return Pal(vec3f(0.34, 0.40, 0.38), vec3f(0.24, 0.27, 0.13), vec3f(0.09, 0.14, 0.06), vec3f(0.28, 0.29, 0.10), 0.0); }
    case 6: { return Pal(vec3f(0.30, 0.34, 0.44), vec3f(0.22, 0.27, 0.28), vec3f(0.03, 0.10, 0.09), vec3f(0.10, 0.20, 0.15), 0.90); }
    case 7: { return Pal(vec3f(0.20, 0.16, 0.20), vec3f(0.17, 0.13, 0.15), vec3f(0.07, 0.04, 0.05), vec3f(0.32, 0.11, 0.05), 0.0); }
    default: { return Pal(vec3f(0.22, 0.32, 0.44), vec3f(0.12, 0.24, 0.10), vec3f(0.03, 0.12, 0.07), vec3f(0.09, 0.22, 0.07), 0.42); }
  }
}
fn mixpal(a: Pal, b: Pal, t: f32) -> Pal {
  return Pal(mix(a.far, b.far, t), mix(a.hill, b.hill, t), mix(a.leaf, b.leaf, t), mix(a.leaf2, b.leaf2, t), mix(a.snow, b.snow, t));
}

// Everything the sky needs to know about this moment.
struct Air {
  zen: vec3f,      // sky overhead
  hor: vec3f,      // sky at the horizon, also the haze colour
  amb: vec3f,      // light falling on distant land
  sun: vec2f,
  moon: vec2f,
  side: f32,       // -1 lit from the left .. 1 from the right
  horizon: f32,    // screen y of the far horizon
  gy: f32,         // screen y of the ground under the camera
  wet: f32,        // rain amount
};

fn air() -> Air {
  var a: Air;
  a.gy = g.surface * 16.0 - g.cam.y;
  // The horizon is pinned to the screen and only leans a little towards the ground, so climbing,
  // falling and jumping never bob the land behind. Big moves reach it slowly through `surface`.
  a.horizon = g.res.y * 0.50 + clamp((a.gy - g.res.y * 0.62) * 0.05, -10.0, 10.0);
  // From high up all of it sinks away, until only sky is left.
  let up = max(a.gy - g.res.y * 1.6, 0.0);
  a.horizon += min(up * 0.09, g.res.y * 0.75);
  a.gy = g.res.y * 0.74 + clamp((a.gy - g.res.y * 0.62) * 0.10, -18.0, 18.0) + min(up * 0.12, g.res.y);
  let day = g.day; let dusk = g.dusk;
  let night_z = vec3f(0.004, 0.006, 0.020); let night_h = vec3f(0.020, 0.030, 0.068);
  let day_z = vec3f(0.060, 0.180, 0.450);   let day_h = vec3f(0.420, 0.600, 0.720);
  let dusk_z = vec3f(0.080, 0.060, 0.200);  let dusk_h = vec3f(0.980, 0.420, 0.170);
  a.zen = mix(mix(night_z, day_z, day), dusk_z, dusk * 0.85);
  a.hor = mix(mix(night_h, day_h, day), dusk_h, dusk * 0.85);
  a.amb = mix(mix(vec3f(0.10, 0.12, 0.24), vec3f(1.0, 0.97, 0.92), day), vec3f(1.0, 0.60, 0.42), dusk * 0.8);
  // Grey cloud cover drains the colour and the light.
  // Over the dunes the same weather is blowing sand: a warm haze rather than grey cloud.
  let mid_x = g.cam.x + g.res.x * 0.5;
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, mid_x);
  let dune = mix(select(0.0, 1.0, g.clim.x == 3.0), select(0.0, 1.0, g.clim.y == 3.0), ct);
  a.wet = g.weather.x * (1.0 - dune * 0.8);
  let sand = vec3f(0.80, 0.56, 0.34) * (lum(a.hor) + 0.02) * 1.4;
  a.hor = mix(a.hor, sand, g.weather.x * dune * 0.6);
  a.zen = mix(a.zen, sand * 0.8, g.weather.x * dune * 0.3);
  let dim = 1.0 - a.wet * 0.42 - g.weather.w * 0.22;
  a.zen = mix(a.zen, vec3f(lum(a.zen)) * vec3f(0.86, 0.92, 1.0), a.wet * 0.8) * dim;
  a.hor = mix(a.hor, vec3f(lum(a.hor)) * vec3f(0.88, 0.92, 0.98), a.wet * 0.75) * dim;
  a.amb = mix(a.amb, vec3f(lum(a.amb)), a.wet * 0.6) * dim;
  let flash = g.bolt.z * g.bolt.z;
  a.zen += vec3f(0.30, 0.32, 0.42) * flash; a.hor += vec3f(0.34, 0.36, 0.46) * flash; a.amb += vec3f(0.6, 0.62, 0.8) * flash;
  // The sun rises at dawn and sets at dusk; the moon crosses the night.
  let sa = fract(g.clock + 0.045) / 0.73;
  let top = 30.0;
  a.sun = vec2f(g.res.x * (0.08 + 0.84 * sa), a.horizon + 8.0 - sin(clamp(sa, 0.0, 1.0) * PI) * (a.horizon + 8.0 - top));
  let ma = fract(g.clock - 0.64) / 0.36;
  a.moon = vec2f(g.res.x * (0.12 + 0.76 * ma), a.horizon + 6.0 - sin(clamp(ma, 0.0, 1.0) * PI) * (a.horizon + 6.0 - top - 6.0));
  let s_sun = clamp((a.sun.x - g.res.x * 0.5) / (g.res.x * 0.35), -1.0, 1.0);
  let s_moon = clamp((a.moon.x - g.res.x * 0.5) / (g.res.x * 0.35), -1.0, 1.0);
  a.side = mix(s_moon, s_sun, step(0.3, day));
  return a;
}

// ---------------- Shapes ----------------

// Height of a range of peaks at x: straight-sided mountains with a few crags. y = height,
// z = which face (-1 west, 1 east), w = peak height.
fn peaks(x: f32, cell: f32, hmax: f32, seed: f32, mesa: f32) -> vec3f {
  let i = floor(x / cell);
  var best = -1e5; var face = 0.0; var top = 0.0;
  for (var j = -1; j <= 1; j++) {
    let k = i + f32(j);
    let px = (k + 0.2 + 0.6 * h1(k, seed)) * cell;
    let ph = hmax * (0.42 + 0.58 * h1(k + 17.0, seed));
    let run = cell * (0.50 + 0.45 * h1(k + 5.0, seed));
    let d = x - px;
    // Uneven shoulders: each side falls at its own rate.
    let slope = ph / run * select(1.0 + 0.4 * h1(k + 9.0, seed), 1.0 - 0.25 * h1(k + 11.0, seed), d < 0.0);
    var hk = ph - abs(d) * slope;
    // Dune country wears its ranges flat-topped: buttes and mesas.
    hk = mix(hk, min(ph * 0.66, ph - abs(d) * slope * 0.45 - max(abs(d) * slope * 2.2 - ph * 0.9, 0.0)), mesa);
    if (hk > best) { best = hk; face = sign(d); top = ph; }
  }
  // Crags break the straight lines a little.
  best += (vnoise(vec2f(x * 0.11, seed)) - 0.5) * 5.0 + (vnoise(vec2f(x * 0.4, seed + 3.0)) - 0.5) * 1.6;
  return vec3f(best, face, top);
}

// Ground line of a hill layer. Dunes ride in long asymmetric waves.
fn hills(x: f32, hmax: f32, seed: f32, dune: f32) -> f32 {
  let roll = 0.55 + 0.24 * sin(x / 83.0 + seed) + 0.13 * sin(x / 37.0 + seed * 2.3) + 0.06 * sin(x / 17.0 + seed * 4.1);
  let d = fract(x / 120.0 + seed * 0.13);
  let wave = 0.30 + 0.62 * smoothstep(0.0, 0.78, d) * (1.0 - smoothstep(0.78, 1.0, d)) + 0.08 * sin(x / 29.0);
  return hmax * mix(roll, wave, dune);
}

// A tree line standing on a hill: returns kind (0 none, 1 leaf, 2 leaf2, 3 snow, 4 dark trunk)
// and tone (-1 shade .. 1 lit).
fn treeline(x: f32, y: f32, cw: f32, th: f32, c: i32, seed: f32, side: f32, near: f32) -> vec2f {
  let i = floor(x / cw);
  var kind = 0.0; var tone = 0.0;
  for (var j = -1; j <= 1; j++) {
    let k = i + f32(j);
    let r = h1(k, seed);
    let r2 = h1(k + 31.0, seed);
    let tx = (k + 0.5 + (r2 - 0.5) * 0.6) * cw;
    let dx = x - tx;
    let ht = th * (0.6 + 0.5 * h1(k + 3.0, seed));
    let lit = select(-1.0, 1.0, dx * side > 0.0);
    if (c == 3) {
      // Saguaro and scrub, far apart.
      if (r < 0.16 && near > 0.5) {
        let ch = ht * 1.2;
        let a1 = ch * (0.38 + 0.15 * r2); let a2 = ch * (0.52 + 0.1 * r);
        let trunk = abs(dx) < 1.6 && y < ch - abs(dx) * 0.5;
        let arm_l = (abs(dx + 4.0) < 1.2 && y > a1 && y < a1 + ch * 0.28) || (dx > -5.0 && dx < 0.0 && abs(y - a1) < 1.2);
        let arm_r = (abs(dx - 4.0) < 1.2 && y > a2 && y < a2 + ch * 0.22) || (dx < 5.0 && dx > 0.0 && abs(y - a2) < 1.2);
        if (trunk || arm_l || arm_r) { kind = 1.0; tone = lit; }
      } else if (r < 0.5) {
        let s = length(vec2f(dx, (y - 1.5) * 1.6));
        if (s < 3.0 * (0.6 + r2 * 0.6)) { kind = 2.0; tone = select(-1.0, 1.0, y > 2.0 && dx * side > -1.0); }
      }
      continue;
    }
    let conifer = select(r < 0.55, true, c == 1) && !(c == 2 && r > 0.3);
    if (conifer) {
      // Tiered fir: a stack of drooping skirts.
      if (y < ht && y > 0.0 - 1.0) {
        let u = (ht - y) / ht;
        let tiers = 3.0 + floor(r2 * 2.0);
        let f = fract(u * tiers);
        let half = cw * 0.62 * u * (0.55 + 0.45 * f) + 0.6;
        if (abs(dx) < half) {
          kind = 1.0; tone = lit;
          if ((c == 1 || g.weather.x > 2.0) && f < 0.38) { kind = 3.0; }
        }
      }
    } else {
      // Broadleaf: a lumpy round crown on a short trunk.
      let cy = ht * 0.62;
      let rx = cw * (0.46 + 0.2 * r2); let ry = ht * 0.40;
      let q = vec2f(dx / rx, (y - cy) / ry);
      let lump = 0.10 * sin(atan2(q.y, q.x) * 5.0 + k);
      if (length(q) < 1.0 + lump) {
        kind = select(1.0, 2.0, c != 2 || h1(k + 7.0, seed) > 0.62);
        if (c == 2 && h1(k + 13.0, seed) > 0.8) { kind = 4.0; }
        tone = select(-1.0, 1.0, q.x * side - q.y * 0.9 > 0.15);
      } else if (abs(dx) < 0.9 && y < cy && y > -1.0) {
        kind = 4.0; tone = -1.0;
      }
    }
  }
  return vec2f(kind, tone);
}

// ---------------- Sky pieces ----------------

fn stars(p: vec2f, a: Air) -> vec3f {
  let n = (1.0 - g.day) * (1.0 - a.wet) * (1.0 - g.dusk * 0.6);
  if (n < 0.01) { return vec3f(0.0); }
  let q = p + vec2f(g.cam.x * 0.01, 0.0);
  let c = floor(q);
  let r = hash(c);
  let band = exp(-pow((q.y - q.x * 0.35 - 20.0) / 50.0, 2.0)); // a faint river of stars
  let fade = 1.0 - smoothstep(a.horizon * 0.4, a.horizon, p.y);
  var s = step(0.9975 - band * 0.004, r) * (0.35 + 0.65 * fract(r * 913.0));
  s *= 0.6 + 0.4 * sin(g.time * (1.5 + fract(r * 77.0) * 2.0) + r * 500.0);
  // A few large ones with small crosses.
  let big = floor(q / 23.0);
  let br = hash(big + 41.0);
  let bp = (big + vec2f(hash(big + 3.0), hash(big + 9.0))) * 23.0;
  let d = abs(q - floor(bp));
  if (br > 0.93) { s += select(0.0, 1.0, d.x + d.y < 0.5) + select(0.0, 0.45, (d.x < 0.5 && d.y < 1.5) || (d.y < 0.5 && d.x < 1.5)); }
  return vec3f(0.85, 0.88, 1.0) * s * n * fade + vec3f(0.010, 0.012, 0.024) * band * n * fade;
}

fn sun_moon(p: vec2f, a: Air) -> vec3f {
  var c = vec3f(0.0);
  let ds = distance(p, a.sun);
  let up = smoothstep(a.horizon + 12.0, a.horizon - 10.0, a.sun.y);
  let sunc = mix(vec3f(2.2, 1.9, 1.5), vec3f(2.4, 1.1, 0.5), g.dusk);
  let disc = select(0.0, 1.0, ds < 9.5);
  c += sunc * (disc + 0.30 * exp(-ds / 22.0) + 0.08 * exp(-ds / 90.0) * (1.0 + g.dusk * 3.0)) * up * (1.0 - a.wet * 0.85);
  let dm = distance(p, a.moon);
  let mup = smoothstep(a.horizon + 10.0, a.horizon - 10.0, a.moon.y) * (1.0 - g.day);
  if (dm < 8.5) {
    // Lit crescent; the dark side still shows faintly with a few seas.
    let shadow = distance(p, a.moon + vec2f(4.5, -2.0)) < 7.5;
    let sea = vnoise((p - a.moon) * 0.35 + 3.0) > 0.62;
    let lit = select(vec3f(0.95, 0.96, 1.05), vec3f(0.70, 0.74, 0.86), sea);
    c += select(lit, vec3f(0.05, 0.06, 0.10), shadow) * mup * (1.0 - a.wet * 0.9);
  }
  c += vec3f(0.30, 0.36, 0.55) * 0.12 * exp(-dm / 40.0) * mup * (1.0 - a.wet);
  return c;
}

// Flat-bottomed cumulus built from a few round billows, lit from the sun's side. rgb, coverage.
fn cloud(p: vec2f, a: Air, layer: f32) -> vec4f {
  let cell = mix(130.0, 190.0, layer);
  // Clouds drift slowly whatever the weather; wind only nudges them.
  let x = p.x + g.cam.x * mix(0.025, 0.06, layer) + (g.time * 1.5 + g.bolt.w * 3.0) * mix(0.6, 1.0, layer) + layer * 57.0;
  let i = floor(x / cell);
  let cover = 0.42 + 0.5 * a.wet + g.weather.w * 0.2;
  if (h1(i, 7.0 + layer) > cover) { return vec4f(0.0); }
  let r0 = h1(i, 19.0 + layer); let r1 = h1(i, 23.0 + layer);
  let base = a.horizon * mix(mix(0.62, 0.78, r0), mix(0.20, 0.46, r0), layer) - g.cam.y * 0.01;
  let w = cell * (0.40 + 0.38 * r1);
  let cx = (i + 0.5) * cell + (r0 - 0.5) * (cell - w) * 0.8;
  let hgt = w * mix(0.22, 0.28, layer) * (1.0 + a.wet * 0.4);
  if (p.y > base || p.y < base - hgt * 2.2) { return vec4f(0.0); }
  var inside = false; var n = vec2f(0.0); var best = -1e5;
  for (var k = 0; k < 5; k++) {
    let u = f32(k) / 4.0 - 0.5;
    let rr = hgt * (1.0 - abs(u) * 1.1) * (0.75 + 0.5 * h1(i + f32(k) * 13.0, 29.0 + layer));
    let c = vec2f(cx + u * w * 0.82, base - rr * 0.45);
    let q = vec2f(x - c.x, p.y - c.y);
    let d = rr - length(q);
    if (d > best) { best = d; n = q / max(rr, 1.0); }
    if (d > 0.0) { inside = true; }
  }
  if (!inside) { return vec4f(0.0); }
  let to_sun = normalize(vec2f(clamp((a.sun.x - p.x) / 160.0, -1.0, 1.0) * mix(0.3, 0.8, g.day), -0.75));
  let l = dot(n, to_sun);
  let hl = mix(mix(vec3f(0.05, 0.06, 0.11), vec3f(1.0, 0.98, 0.95), g.day), vec3f(1.25, 0.66, 0.44), g.dusk * 0.9);
  let grey = vec3f(lum(hl)) * vec3f(0.42, 0.45, 0.52) * (1.0 - g.weather.w * 0.4);
  let top = mix(hl, grey, a.wet);
  let mid = mix(top * 0.78, a.zen, 0.22);
  let under = mix(top * 0.52, a.hor * 0.7, 0.35) * vec3f(0.92, 0.92, 1.04);
  var col = mid;
  if (n.y < -0.25 && l > 0.15) { col = top; }
  if (p.y > base - 2.5 - hgt * 0.15 * (1.0 - n.y)) { col = under; }
  let haze = mix(0.45, 0.12, layer);
  return vec4f(mix(col, a.hor, haze), 1.0);
}

// A ragged grey ceiling when it rains.
fn overcast(p: vec2f, a: Air) -> vec4f {
  let k = smoothstep(0.25, 0.8, a.wet);
  if (k <= 0.0) { return vec4f(0.0); }
  let x = p.x + g.cam.x * 0.04 + g.bolt.w * 2.5;
  let edge = a.horizon * (0.12 + 0.38 * k) + (vnoise(vec2f(x / 46.0, 1.0)) - 0.5) * 22.0 + (vnoise(vec2f(x / 13.0, 4.0)) - 0.5) * 6.0;
  if (p.y > edge) { return vec4f(0.0); }
  let base = vec3f(lum(a.zen)) * vec3f(0.92, 0.95, 1.05) * (0.9 + 0.2 * (1.0 - g.weather.w));
  let band = dstep(clamp((edge - p.y) / 40.0, 0.0, 1.0), 4.0, p);
  return vec4f(mix(base * 0.82, base * 1.06, band), 1.0);
}

// Lightning: a jagged stroke from the clouds to the land, with one fork.
fn jag(y: f32, seed: f32) -> f32 {
  let a = y / 15.0; let i = floor(a);
  let o1 = mix(h1(i, seed), h1(i + 1.0, seed), a - i) - 0.5;
  let b = y / 4.0; let j = floor(b);
  let o2 = mix(h1(j, seed + 5.0), h1(j + 1.0, seed + 5.0), b - j) - 0.5;
  return o1 * 18.0 + o2 * 4.0 + y * (h1(seed, 2.0) - 0.5) * 0.5;
}
fn bolt(p: vec2f, bottom: f32) -> vec3f {
  let s = g.bolt.z;
  if (s <= 0.01) { return vec3f(0.0); }
  let seed = g.bolt.y;
  let x0 = g.bolt.x * g.res.x;
  let top = 4.0;
  if (p.y < top || p.y > bottom + 2.0) { return vec3f(0.0); }
  let y = p.y - top;
  let d = abs(p.x - x0 - jag(y, seed));
  var v = select(0.0, 1.0, d < 0.8) + 0.35 * exp(-d / 4.0);
  let fy = (bottom - top) * (0.25 + 0.25 * h1(seed, 8.0));
  let dir = select(-1.0, 1.0, h1(seed, 9.0) > 0.5);
  if (y > fy && y < fy + 60.0) {
    let k = (y - fy) / 60.0;
    let fd = abs(p.x - x0 - jag(fy, seed) - (y - fy) * dir * 0.7 - jag(y, seed + 3.0) * 0.4);
    v += (select(0.0, 0.8, fd < 0.6) + 0.2 * exp(-fd / 3.0)) * (1.0 - k);
  }
  let flicker = 0.65 + 0.35 * step(0.5, fract(g.time * 13.0));
  return vec3f(1.6, 1.7, 2.4) * v * s * flicker;
}

// Shades a distant piece of land: albedo under the sky's light, facet tone, then air between.
fn land(albedo: vec3f, tone: f32, a: Air, haze: f32) -> vec3f {
  let contrast = mix(0.10, 0.28, g.day) * (1.0 - a.wet * 0.6);
  let c = albedo * a.amb * (1.0 + tone * contrast);
  return mix(c, a.hor, clamp(haze, 0.0, 1.0));
}

// Fog lying in the valleys at the foot of each layer.
fn valley_fog(c: vec3f, p: vec2f, foot: f32, a: Air, k: f32) -> vec3f {
  let f = clamp(g.weather.z + 0.10, 0.0, 1.0);
  let band = exp(-pow((p.y - foot) / (14.0 + 18.0 * g.weather.z), 2.0));
  let drift = 0.55 + 0.45 * vnoise(vec2f((p.x + g.cam.x * k + g.bolt.w * 4.0) / 70.0, foot * 0.1));
  let fogc = mix(a.hor, vec3f(lum(a.hor)) * 1.1, 0.4);
  return mix(c, fogc, clamp(band * f * drift * 0.9, 0.0, 0.92));
}

fn sky(pin: vec2f) -> vec3f {
  let a = air();
  var p = pin;
  // Which countries lie under this column, and how far between them.
  let wx = p.x + g.cam.x;
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, wx);
  let ca = i32(g.clim.x); let cb = i32(g.clim.y);
  let pl = mixpal(pal(ca), pal(cb), ct);
  let dune = mix(select(0.0, 1.0, ca == 3), select(0.0, 1.0, cb == 3), ct);
  // Heat shimmer low over the dunes in daylight.
  p.x += sin(p.y * 0.8 + g.time * 5.0) * 0.9 * dune * g.day * smoothstep(a.horizon - 50.0, a.horizon + 20.0, p.y);

  // The dome: three colour stops, stepped with a dither like a painted gradient.
  let t = clamp(p.y / max(a.horizon, 30.0), 0.0, 1.0);
  let tq = dstep(t, 18.0, p);
  let midc = mix(mix(a.zen, a.hor, 0.5), vec3f(0.46, 0.17, 0.26) * (1.0 - a.wet), g.dusk * 0.7);
  var c = mix(mix(a.zen, midc, smoothstep(0.0, 0.62, tq)), a.hor, smoothstep(0.55, 1.0, tq));
  c += stars(p, a);
  c += sun_moon(p, a);
  let far = cloud(p, a, 0.0);
  c = mix(c, far.rgb, far.a * 0.85);
  let oc = overcast(p, a);
  c = mix(c, oc.rgb, oc.a);
  let near = cloud(p, a, 1.0);
  c = mix(c, near.rgb, near.a);

  // Far ranges.
  let snowc = vec3f(0.92, 0.95, 1.0);
  for (var k = 0; k < 2; k++) {
    let f = f32(k);
    let par = 0.035 + f * 0.06;
    let x = p.x + g.cam.x * par;
    let base = a.horizon + 4.0 + f * 12.0;
    let hm = mix(96.0, 64.0, f);
    let r = peaks(x, mix(170.0, 115.0, f), hm, 3.0 + f * 11.0, dune);
    let up = base - p.y;
    if (up < r.x) {
      let tone = select(-1.0, 1.0, r.y * a.side > 0.0);
      var alb = pl.far * mix(1.0, 0.85, f);
      // Snow on the high shoulders, its line ragged.
      let line = r.z * (1.0 - pl.snow * 0.55) + (h1(floor(x / 3.0), f) - 0.5) * 6.0 - (r.z - up) * 0.0;
      if (pl.snow > 0.01 && up > line && r.z > hm * 0.55) { alb = snowc * mix(0.85, 1.0, pl.snow); }
      // Dune ranges carry red strata.
      alb *= 1.0 - dune * 0.12 * step(0.5, fract(up / 7.0));
      c = land(alb, tone, a, mix(0.56, 0.38, f) + g.weather.z * 0.25);
      c = valley_fog(c, p, base, a, par);
    }
    if (k == 1) {
      c += bolt(p, mix(a.horizon, a.gy, 0.5) - 10.0);
    }
  }

  // Middle and near hills, each crowned with the country's trees.
  for (var k = 0; k < 2; k++) {
    let f = f32(k);
    let par = 0.16 + f * 0.20;
    let x = p.x + g.cam.x * par;
    let base = mix(mix(a.horizon, a.gy, 0.5) + 6.0, a.gy + 8.0, f);
    let hh = hills(x, mix(40.0, 44.0, f), 5.0 + f * 7.0, dune);
    let up = base - p.y;
    let cw = mix(7.0, 11.0, f);
    let th = mix(13.0, 22.0, f);
    var tl = treeline(x, up - hh, cw, th, ca, 1.0 + f * 5.0, a.side, f);
    if (ct > 0.0 && cb != ca) {
      let tb = treeline(x, up - hh, cw, th, cb, 1.0 + f * 5.0, a.side, f);
      // Countries meet tree by tree rather than in a fade.
      let pick = h1(floor(x / cw), 77.0 + f) < ct;
      tl = select(tl, tb, pick);
    }
    let haze = mix(0.32, 0.14, f) + g.weather.z * mix(0.35, 0.25, f);
    if (up < hh) {
      let slope = hills(x + 2.0, mix(40.0, 44.0, f), 5.0 + f * 7.0, dune) - hh;
      let tone = clamp(-slope * a.side * 0.8, -1.0, 1.0);
      var alb = pl.hill * mix(0.85, 0.7, f);
      // Rows of distant fields and drifts catch the light along the crest.
      c = land(alb, tone, a, haze);
      c = valley_fog(c, p, base, a, par);
    } else if (tl.x > 0.5) {
      var alb = pl.leaf;
      if (tl.x > 1.5) { alb = pl.leaf2; }
      if (tl.x > 2.5) { alb = vec3f(0.90, 0.93, 1.0); }
      if (tl.x > 3.5) { alb = pl.leaf * 0.6 + vec3f(0.03, 0.02, 0.02); }
      c = land(alb * mix(1.0, 0.85, f), tl.y, a, haze);
    }
  }
  return c;
}

// ---------------- Underground ----------------

// Rock behind the tunnels: bedded strata with joints and grit, in the layer's hue, lit by
// whatever light reaches the wall, darker the deeper it lies.
fn rock(p: vec2f, l: vec3f) -> vec3f {
  let kind = mix(g.cave.x, g.cave.y, g.cave.z);
  let q = p + g.cam * 0.82;                     // set back a little behind the tiles
  let world = p + g.cam;
  let depth = clamp((world.y / 16.0 - g.surface) / 260.0, 0.0, 1.0);
  // Strata: beds of uneven thickness that swell, pinch and lean gently.
  let lean = (fract(kind * 0.61) - 0.5) * 0.08;
  let warp = (vnoise(vec2f(q.x / 150.0, 3.0)) - 0.5) * 30.0 + (vnoise(vec2f(q.x / 37.0, q.y / 60.0)) - 0.5) * 7.0;
  let y = (q.y + warp + q.x * lean) / (11.0 + 4.0 * fract(kind * 0.37));
  let yy = y + 0.45 * sin(y * 1.7) ; // beds alternate thick and thin
  let bed = floor(yy);
  let f = fract(yy);
  let rb = hash(vec2f(bed, 11.0));
  var tone = 0.80 + rb * 0.30;
  // Rare slanted joints, each only through its own bed.
  let jw = 60.0 + 90.0 * hash(vec2f(bed, 5.0));
  let ju = q.x + rb * 97.0 + f * 6.0 * (rb - 0.5);
  if (fract(ju / jw) * jw < 0.9 && hash(vec2f(floor(ju / jw), bed)) > 0.6) { tone *= 0.72; }
  if (f < 0.06) { tone *= 0.70; }                         // bedding seam
  // Grit, pebbles and broad stains.
  tone *= 0.92 + 0.16 * hash(floor(q / 2.0));
  tone *= 0.75 + 0.45 * vnoise(q / 80.0 + rb);
  let warmth = mix(vec3f(1.04, 0.98, 0.94), vec3f(0.94, 0.98, 1.06), hash(vec2f(bed, 2.0)));
  let base_c = mix(vec3f(0.50, 0.46, 0.43), g.hue.rgb * 1.4, 0.5) * warmth;
  let amb = mix(0.034, 0.014, depth);
  var c = base_c * tone * (amb + l * 0.30);
  let mote = step(0.9986, hash(floor(p + g.cam * 0.3 + vec2f(0.0, -g.time * 3.0)))) * 0.35;
  return c + g.hue.rgb * mote * 0.5;
}

// ---------------- Weather in front ----------------

fn precip_rain(w: vec2f, k: f32, amt: f32) -> f32 {
  let slant = g.weather.y * 0.55;
  let speed = mix(210.0, 320.0, k);
  let u = w.x - w.y * slant;
  let v = w.y - g.time * speed;
  let sp = mix(3.0, 5.0, k);
  let col = floor(u / sp);
  if (fract(u / sp) * sp >= 1.0) { return 0.0; }
  let len = mix(34.0, 60.0, k);
  let o = hash(vec2f(col, 3.0 + k)) * len;
  let seg = floor((v + o) / len);
  let along = fract((v + o) / len) * len;
  let on = step(hash(vec2f(col, seg + k * 50.0)), amt * mix(0.35, 0.5, k));
  return on * step(along, mix(5.0, 9.0, k));
}
fn precip_snow(w: vec2f, k: f32, amt: f32) -> f32 {
  let cs = mix(9.0, 14.0, k);
  let q = w + vec2f(-g.bolt.w * mix(25.0, 45.0, k), -g.time * mix(14.0, 24.0, k));
  let cell = floor(q / cs);
  let r = hash(cell + k * 31.0);
  if (r > amt * 0.55) { return 0.0; }
  let sway = sin(g.time * (0.8 + r * 1.2) + r * 40.0) * 2.2;
  let c = cell * cs + vec2f(2.0 + hash(cell + 5.0) * (cs - 4.0) + sway, 2.0 + hash(cell + 9.0) * (cs - 4.0));
  let d = abs(q - c);
  let size = mix(0.6, 1.1, k);
  return select(0.0, 1.0, max(d.x, d.y) < size);
}
fn precip_sand(w: vec2f, k: f32, amt: f32) -> f32 {
  let row = floor(w.y / 3.0);
  if (fract(w.y / 3.0) * 3.0 >= 1.0) { return 0.0; }
  let speed = mix(120.0, 260.0, k);
  let v = w.x - (g.time * 0.4 + g.bolt.w) * speed + hash(vec2f(row, 2.0)) * 300.0;
  let len = 70.0;
  let seg = floor(v / len);
  let on = step(hash(vec2f(row, seg + k * 9.0)), amt * 0.4);
  return on * step(fract(v / len) * len, mix(4.0, 12.0, k));
}

// Rain, snow or blowing sand by the country of each column, fog banks and lightning glare,
// over everything under the open sky.
fn weather_over(c0: vec3f, p: vec2f, world: vec2f, open: f32, l: vec3f, cover: f32) -> vec3f {
  var c = c0;
  let rain = g.weather.x;
  let fog = g.weather.z;
  if (open < 0.5 || (rain < 0.01 && fog < 0.01 && g.bolt.z < 0.01)) { return c; }
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, world.x);
  let lit = lum(l) * 0.9 + 0.03;
  for (var s = 0; s < 2; s++) {
    let cl = i32(select(g.clim.x, g.clim.y, s == 1));
    let wgt = select(1.0 - ct, ct, s == 1);
    if (wgt <= 0.001 || rain < 0.01) { continue; }
    if (cl == 1) {
      let fl = max(precip_snow(world, 1.0, rain), precip_snow(p + g.cam * 0.6, 0.0, rain) * 0.6);
      c = mix(c, vec3f(0.92, 0.95, 1.0) * (lit * 1.3 + 0.04), fl * wgt * 0.9);
    } else if (cl == 3) {
      let sd = max(precip_sand(world, 1.0, rain), precip_sand(p + g.cam * 0.6, 0.0, rain) * 0.6);
      let sandc = vec3f(0.78, 0.56, 0.32);
      c = mix(c, sandc * (lit + 0.03), clamp(rain * 0.14 * wgt, 0.0, 1.0));
      c = mix(c, sandc * (lit * 1.4 + 0.05), sd * wgt * 0.8);
    } else {
      let st = max(precip_rain(world, 1.0, rain), precip_rain(p + g.cam * 0.6, 0.0, rain) * 0.55);
      c = mix(c, vec3f(0.62, 0.72, 0.86) * (lit * 1.5 + 0.04), st * wgt * 0.75);
    }
  }
  // Fog banks drift with the wind.
  if (fog > 0.01) {
    let fx = world.x / 160.0 + g.bolt.w * 0.03;
    let bank = smoothstep(0.35, 0.75, fbm(vec2f(fx, world.y / 90.0)));
    let fogc = vec3f(0.62, 0.66, 0.72) * (lit * 1.1 + 0.02);
    // Fog lies in the air: over the ground and anything solid it is only a faint veil, never a band.
    let air = select(0.12, 1.0, cover < 0.25);
    c = mix(c, fogc, clamp(fog * (0.18 + 0.32 * bank) * air, 0.0, 0.5));
  }
  c += vec3f(0.6, 0.65, 0.9) * g.bolt.z * g.bolt.z * 0.06;
  return c;
}
