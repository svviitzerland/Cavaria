@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var albedo: texture_2d<f32>;
@group(0) @binding(2) var normal: texture_2d<f32>;
@group(0) @binding(3) var light: texture_2d<f32>;   // rgb light, a solidity, one texel per tile
@group(0) @binding(4) var tiles: texture_2d<f32>;   // r liquid level, g lava, b open sky
@group(0) @binding(5) var samp: sampler;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
// Smooth cubic B-spline lookup, so tile-sized light cells never show.
fn light_at(tile: vec2f) -> vec4f {
  let p = tile - g.light_at - 0.5;
  let i = floor(p); let f = p - i;
  let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
  let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
  let w3 = f * f * f / 6.0;
  let w2 = 1.0 - w0 - w1 - w3;
  let a = w0 + w1; let b = w2 + w3;
  let ua = (i - 0.5 + w1 / a + 0.0) ; let ub = (i + 1.5 + w3 / b);
  let s = 1.0 / g.light_n;
  let x0 = ua.x + 0.0; let x1 = ub.x; let y0 = ua.y; let y1 = ub.y;
  return (textureSampleLevel(light, samp, (vec2f(x0, y0)) * s, 0.0) * a.x
        + textureSampleLevel(light, samp, (vec2f(x1, y0)) * s, 0.0) * b.x) * a.y
       + (textureSampleLevel(light, samp, (vec2f(x0, y1)) * s, 0.0) * a.x
        + textureSampleLevel(light, samp, (vec2f(x1, y1)) * s, 0.0) * b.x) * b.y;
}
fn tile_at(t: vec2i) -> vec4f {
  let q = t - vec2i(g.light_at);
  if (q.x < 0 || q.y < 0 || q.x >= i32(g.light_n.x) || q.y >= i32(g.light_n.y)) { return vec4f(0.0); }
  return textureLoad(tiles, q, 0);
}
fn steps(v: f32, n: f32) -> f32 { return floor(v * n) / n; }

fn ridge(x: f32, seed: f32) -> f32 {
  return fbm(vec2f(x, seed)) + 0.35 * abs(fract(x * 0.7 + vnoise(vec2f(x * 1.3, seed + 9.0))) - 0.5);
}
fn sky(p: vec2f) -> vec3f {
  let h = clamp(p.y / g.res.y, 0.0, 1.0);
  let night = mix(vec3f(0.006, 0.008, 0.030), vec3f(0.030, 0.034, 0.090), h);
  let noon = mix(vec3f(0.06, 0.20, 0.46), vec3f(0.36, 0.56, 0.66), steps(h, 24.0));
  let dusk = mix(vec3f(0.14, 0.09, 0.30), vec3f(0.98, 0.42, 0.22), steps(pow(h, 1.4), 24.0));
  var c = mix(night, mix(noon, dusk, g.dusk), g.day);
  // Stars, moon and sun.
  let st = hash(floor(p + vec2f(g.time * 0.15, 0.0)));
  c += vec3f(0.9, 0.9, 1.0) * step(0.9975, st) * (1.0 - g.day) * (0.5 + 0.5 * sin(g.time * 2.0 + st * 4000.0)) * (1.0 - h);
  let arc = g.clock / 0.7;
  let sun = vec2f(g.res.x * (arc * 1.1 - 0.05), g.res.y * (0.62 - 0.5 * sin(clamp(arc, 0.0, 1.0) * 3.1416)));
  let ds = distance(p, sun);
  c += vec3f(1.0, 0.78, 0.45) * (step(ds, 11.0) * 1.6 + 0.35 * exp(-ds / 46.0)) * g.day;
  let m_arc = (g.clock - 0.68) / 0.32;
  let moon = vec2f(g.res.x * (m_arc * 0.9 + 0.05), g.res.y * (0.5 - 0.38 * sin(clamp(m_arc, 0.0, 1.0) * 3.1416)));
  let dm = distance(p, moon);
  c += vec3f(0.70, 0.78, 1.0) * ((step(dm, 9.0) - step(distance(p, moon + vec2f(4.0, -2.0)), 8.0) * step(dm, 9.0)) * 0.9 + 0.10 * exp(-dm / 40.0)) * (1.0 - g.day);
  // Clouds in flat bands.
  let cl = fbm(vec2f((p.x + g.cam.x * 0.08 + g.time * 2.0) / 90.0, p.y / 26.0));
  let cloud = steps(smoothstep(0.50, 0.72, cl), 4.0) * smoothstep(0.75, 0.3, h);
  c = mix(c, mix(vec3f(0.05, 0.06, 0.12), mix(vec3f(0.62, 0.70, 0.76), vec3f(0.80, 0.46, 0.50), g.dusk), g.day), cloud * 0.55);
  // Three mountain ranges fading into the air.
  let horizon = mix(vec3f(0.035, 0.040, 0.10), mix(vec3f(0.30, 0.47, 0.58), vec3f(0.66, 0.44, 0.34), g.dusk), g.day);
  var near = vec3f(0.07, 0.16, 0.15);
  if (g.climate > 0.5 && g.climate < 1.5) { near = vec3f(0.30, 0.40, 0.56); }
  if (g.climate > 1.5) { near = vec3f(0.26, 0.13, 0.10); }
  near *= mix(0.16, 1.0, g.day);
  let rise = (g.surface * 16.0 - g.cam.y) / g.res.y;
  for (var k = 0; k < 3; k++) {
    let f = f32(k);
    let par = 0.06 + f * 0.09;
    let x = (p.x + g.cam.x * par) / (150.0 - f * 34.0);
    let top = g.res.y * (0.40 + f * 0.12 + (rise - 0.62) * (0.10 + f * 0.16)) - (ridge(x, 3.0 + f * 11.0) - 0.4) * (120.0 - f * 26.0);
    if (p.y > top) {
      c = mix(horizon, near, 0.28 + f * 0.30);
      if (p.y < top + 2.0) { c *= 1.18; }
      c = mix(c, horizon, clamp((p.y - top) / 260.0, 0.0, 0.5));
    }
  }
  return c;
}
// The far dark behind great caverns: layered pillars in the layer's hue.
// Cavern silhouettes. Each returns how deep a point lies inside distant rock.
fn cave_shape(kind: i32, q: vec2f, f: f32) -> f32 {
  let o = vec2f(f * 13.0, f * 5.0);
  switch kind {
    case 1: { // Leaning crystal shards
      let s = q.x * 1.5 + q.y * 0.55 * select(-1.0, 1.0, hash(vec2f(floor(q.x * 0.6 + f), f)) > 0.5) + f * 4.3;
      let h = hash(vec2f(floor(s), f + 2.0));
      let tip = abs(fract(s) - 0.5) * 2.0;
      return 0.52 + (h - 0.45) * 0.5 - tip * 0.16 + (vnoise(q * 0.5 + o) - 0.5) * 0.6;
    }
    case 2: { // Great mushroom caps on thin stems
      let cell = vec2f(floor(q.x * 0.8 + f * 0.37), floor(q.y * 0.5 + f * 0.6));
      let l = vec2f(fract(q.x * 0.8 + f * 0.37) - 0.5, fract(q.y * 0.5 + f * 0.6) - 0.35 - hash(cell) * 0.2);
      let r = 0.26 + hash(cell + 4.0) * 0.18;
      let cap = select(0.0, 1.0 - length(l * vec2f(1.0, 1.9)) / r, l.y < 0.03);
      let stem = select(0.0, 1.0 - abs(l.x + sin(l.y * 9.0) * 0.02) / 0.05, l.y >= 0.0);
      return 0.54 + max(cap, stem) * 0.3 - select(0.2, 0.0, max(cap, stem) > 0.0);
    }
    case 3: { // Organ pipes
      let s = q.x * 3.2 + f * 0.7; let i = floor(s);
      let len = vnoise(vec2f(i * 0.31, f * 9.0 + floor(q.y * 0.25) * 3.0)) * 1.1;
      let y = fract(q.y * 0.25);
      let round = 0.10 - abs(fract(s) - 0.5) * 0.24;
      return 0.56 + min(len - y, 0.25) * 0.5 + min(round, 0.0);
    }
    case 4: { // Broken basalt columns
      let i = floor(q.x * 2.2 + f * 0.5);
      let step = floor(hash(vec2f(i, f)) * 5.0) * 0.06;
      return 0.36 + step + (vnoise(vec2f(i * 0.35, q.y * 0.9) + o) - 0.3) * 0.5;
    }
    case 5: { // Ribs
      let s = q.x * 0.9 + f * 0.4; let y = fract(q.y * 0.36 + f * 0.3) * 2.0 - 1.0;
      let bow = abs(fract(s + y * y * 0.35) - 0.5);
      let spine = 0.10 - abs(y + 0.92) * 0.8;
      return 0.54 + max(0.10 - bow * (0.9 + y * 0.35), spine);
    }
    case 6: { // Long still strata
      return fbm(vec2f(q.x * 0.35, q.y * 2.4) + o);
    }
    default: { return fbm(vec2f(q.x * 1.6, q.y * 0.45) + o); } // Hanging roots
  }
}
fn cave_layers(kind: i32, p: vec2f) -> vec3f {
  var c = g.hue.rgb * 0.040;
  for (var k = 0; k < 3; k++) {
    let f = f32(k);
    let par = 0.12 + f * 0.14;
    let q = (p + g.cam * par) / (70.0 - f * 12.0);
    let rock = cave_shape(kind, q, f);
    let edge = 0.54 + f * 0.035;
    if (rock > edge) {
      c = g.hue.rgb * (0.026 - f * 0.009);
      if (rock < edge + 0.014) { c = g.hue.rgb * 0.075; }
    }
  }
  return c;
}
fn abyss(p: vec2f, l: vec3f) -> vec3f {
  var c = cave_layers(i32(g.cave.y), p);
  if (g.cave.z < 1.0) { c = mix(cave_layers(i32(g.cave.x), p), c, g.cave.z); }
  let mote = step(0.9985, hash(floor(p + g.cam * 0.3 + vec2f(0.0, -g.time * 3.0)))) * 0.35;
  return c + g.hue.rgb * mote * 0.5 + l * g.hue.rgb * 0.10;
}

@fragment fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
  var p = floor(frag.xy);
  var world = p + g.cam;

  // Echo rings bend, light up and make ore sing.
  var ring_light = vec3f(0.0);
  var ring_glow = vec3f(0.0);
  var sing = 0.0;
  var bend = vec2f(0.0);
  for (var k = 0; k < i32(g.ring_n); k++) {
    let r = g.rings[k]; let col = g.ring_c[k];
    let d = world - r.xy; let dist = length(d);
    let off = dist - r.z;
    let band = (exp(-off * off / 3.0) + 0.40 * exp(-(off + 9.0) * (off + 9.0) / 5.0) + 0.16 * exp(-off * off / 60.0)) * r.w;
    let trail = select(0.0, exp(off / 42.0), off < 0.0) * r.w;
    ring_glow += col.rgb * band * mix(0.35, 0.60, col.w);
    ring_light += col.rgb * trail * col.w * 0.16;
    sing = max(sing, trail * col.w);
    bend += d / max(dist, 1.0) * band * 2.0;
  }
  // Liquids.
  let tile = world / 16.0;
  let ti = vec2i(floor(tile));
  let cell = tile_at(ti);
  let above = tile_at(ti - vec2i(0, 1));
  let fy = fract(tile.y) * 16.0;
  var level = cell.r;
  var wave = 0.0;
  if (above.r <= 0.02) { wave = sin(world.x * 0.22 + g.time * 2.4) * 0.7 + sin(world.x * 0.09 - g.time * 1.3) * 0.7; }
  else { level = 1.0; }
  let top = 16.0 * (1.0 - level) + wave;
  let wet = cell.r > 0.02 && fy >= top && level > 0.0;
  let lava = cell.g > 0.5;
  if (wet && !lava) { bend += vec2f(sin(world.y * 0.35 + g.time * 2.6) * 1.1, 0.0); }

  let q = clamp(p + round(bend), vec2f(0.0), g.res - 1.0);
  let a = textureLoad(albedo, vec2i(q), 0);
  let n = textureLoad(normal, vec2i(q), 0);

  let l4 = light_at(tile);
  var l = max(l4.rgb, vec3f(0.0)) + vec3f(0.0035, 0.0035, 0.0085);
  let lv = lum(l);
  // Light direction from how brightness changes nearby.
  let gx = lum(light_at(tile + vec2f(0.6, 0.0)).rgb) - lum(light_at(tile - vec2f(0.6, 0.0)).rgb);
  let gy = lum(light_at(tile + vec2f(0.0, 0.6)).rgb) - lum(light_at(tile - vec2f(0.0, 0.6)).rgb);
  let gr = vec2f(gx, gy) / (lv + 0.04);
  let dir = gr / max(length(gr), 1.0);
  let nn = (n.xy * 2.0 - 1.0) * step(0.004, n.x + n.y);
  let shade = clamp(1.0 + dot(nn, dir) * 1.15 - nn.y * 0.16, 0.25, 2.2);

  var c: vec3f;
  if (a.a < 0.25) {
    if (cell.b > 0.5) { c = sky(p); }
    else { c = abyss(p, l); }
  } else {
    var lit = l + ring_light;
    if (a.a < 0.75) {
      // Background walls sit in the shadow of the rock around them.
      let s = light_at(tile - vec2f(0.22, 0.34)).a;
      lit *= mix(1.0, 0.52, smoothstep(0.02, 0.75, s));
    }
    // Glowing veins inside unlit rock stay hidden until light reaches them.
    let shown = mix(1.0, clamp(lv * 10.0, 0.0, 1.0), smoothstep(0.7, 0.98, l4.a));
    c = a.rgb * lit * shade + a.rgb * n.w * 1.5 * shown;
    c += a.rgb * n.z * sing * 2.6 + vec3f(n.z * sing * 0.10);
  }
  if (wet) {
    if (lava) {
      let f = fbm(vec2f(world.x * 0.05 + g.time * 0.12, world.y * 0.07 - g.time * 0.05));
      let k = steps(f + 0.10 * sin(g.time + world.x * 0.04), 7.0);
      c = mix(vec3f(0.55, 0.05, 0.01), vec3f(2.2, 0.95, 0.20), smoothstep(0.35, 0.68, k));
      if (fy < top + 1.2 && above.r <= 0.02) { c = vec3f(2.8, 1.7, 0.6); }
    } else {
      let caustic = steps(vnoise(vec2f(world.x * 0.10 + g.time * 0.5, world.y * 0.16 - g.time * 0.3)), 5.0);
      c = c * vec3f(0.42, 0.74, 0.86) + (l + ring_light) * vec3f(0.018, 0.085, 0.115) * (0.8 + caustic * 0.7);
      if (fy < top + 1.0 && above.r <= 0.02) { c += l * vec3f(0.30, 0.46, 0.50) + vec3f(0.004, 0.010, 0.014); }
    }
  }
  return vec4f(c + ring_glow, 1.0);
}
