// Behind the tiles underground. Narrow ways have rock close behind them. Where it is roomy the
// rock gives way to a far view, one for each biome: a haze with two layers of its own shapes in
// front, each sliding at its own pace. All of it is darker than what moves in front of it.
// Positions are art pixels.

// What a biome looks like from afar. `air` is the haze, `body` its shapes, `glow` its lights.
struct View { air: vec3f, body: vec3f, glow: vec3f };
fn view_of(k: i32) -> View {
  switch k {
    case 1: { return View(vec3f(0.24, 0.34, 0.82), vec3f(0.30, 0.34, 0.80), vec3f(0.50, 0.80, 1.40)); }
    case 2: { return View(vec3f(0.10, 0.50, 0.36), vec3f(0.10, 0.34, 0.26), vec3f(0.40, 1.50, 0.80)); }
    case 3: { return View(vec3f(0.08, 0.40, 0.52), vec3f(0.10, 0.26, 0.34), vec3f(0.45, 0.95, 1.10)); }
    case 4: { return View(vec3f(0.78, 0.20, 0.07), vec3f(0.26, 0.10, 0.09), vec3f(2.60, 0.80, 0.14)); }
    case 5: { return View(vec3f(0.60, 0.38, 0.13), vec3f(0.74, 0.60, 0.40), vec3f(1.80, 1.00, 0.26)); }
    case 6: { return View(vec3f(0.30, 0.30, 0.40), vec3f(0.10, 0.10, 0.15), vec3f(0.80, 0.82, 1.00)); }
    case 7: { return View(vec3f(0.50, 0.28, 0.60), vec3f(0.50, 0.38, 0.58), vec3f(1.20, 0.70, 1.30)); }
    case 8: { return View(vec3f(0.76, 0.48, 0.52), vec3f(0.86, 0.66, 0.68), vec3f(1.50, 1.20, 1.20)); }
    case 9: { return View(vec3f(0.42, 0.40, 0.18), vec3f(0.30, 0.25, 0.16), vec3f(1.30, 0.95, 0.30)); }
    case 10: { return View(vec3f(0.64, 0.32, 0.12), vec3f(0.40, 0.22, 0.12), vec3f(1.80, 0.90, 0.30)); }
    case 11: { return View(vec3f(0.36, 0.56, 0.84), vec3f(0.54, 0.72, 0.94), vec3f(0.80, 1.10, 1.50)); }
    default: { return View(vec3f(0.40, 0.29, 0.18), vec3f(0.30, 0.20, 0.13), vec3f(0.80, 1.00, 0.40)); }
  }
}

// Every shape gives: x covered, y its shade -1..1, z light of its own.

// How a drawn edge wanders along `y`.
fn wander(y: f32, s: f32) -> f32 {
  return (vnoise(vec2f(y * 0.021, s)) - 0.5) * 22.0 + (vnoise(vec2f(y * 0.11, s + 5.0)) - 0.5) * 5.0;
}
// Rock shelves, one to a storey. `t` is how far below the top of the storey a spot lies.
fn shelf(x: f32, up: f32, seed: f32, thick: f32) -> vec3f {
  let lift = (vnoise(vec2f(x * 0.013, seed)) - 0.5) * 34.0 + (vnoise(vec2f(x * 0.09, seed + 2.0)) - 0.5) * 6.0;
  let under = thick * (0.35 + vnoise(vec2f(x * 0.03, seed + 7.0))) + (vnoise(vec2f(x * 0.2, seed)) - 0.5) * 7.0;
  if (up < lift && up > lift - under) { return vec3f(1.0, select(-0.35, 0.8, up > lift - 1.5), 0.0); }
  return vec3f(0.0);
}

// The Rootways: roots from above as thick as trees, with rootlets that reach out.
fn v_roots(q: vec2f, n: f32) -> vec3f {
  let cw = mix(52.0, 118.0, n);
  let i0 = floor(q.x / cw);
  var r = vec3f(0.0);
  for (var j = -1; j <= 1; j++) {
    let i = i0 + f32(j);
    let a = h1(i, 21.0 + n);
    let d = q.x - (i + 0.25 + 0.5 * a) * cw - wander(q.y, i + n * 40.0) * mix(0.8, 1.5, n);
    let half = mix(2.6, 8.0, n) * (0.55 + 1.1 * vnoise(vec2f(q.y / 80.0, i * 3.1 + n)));
    if (abs(d) < half) { return vec3f(1.0, select(-0.5, 0.7, d < -half * 0.35), 0.0); }
    let rh = mix(44.0, 78.0, n);
    let m0 = floor(q.y / rh + a);
    for (var k = 0; k < 2; k++) {
      let m = m0 - f32(k);
      let b = h1(m, i + 4.0);
      let t = q.y - (m - a) * rh;
      let u = t / (rh * 2.0);
      let ex = select(-1.0, 1.0, b > 0.5) * (t * (0.30 + 0.55 * b) + sin(t * 0.13 + b * 9.0) * 2.5);
      if (abs(d - ex) < mix(1.5, 3.2, n) * (1.0 - u)) { r = vec3f(1.0, 0.0, 0.0); }
    }
  }
  return r;
}

// The Chime Caves: crystals as tall as towers, out of the floor and out of the roof.
fn prism(d: vec2f, lean: f32, half: f32, len: f32, beat: f32) -> vec3f {
  let along = d.y + d.x * lean; let across = d.x - d.y * lean;
  let w = min(half, (len - along) * 0.55);
  if (along < -30.0 || abs(across) > w) { return vec3f(0.0); }
  let u = across / half;
  let tone = select(select(-0.7, 0.1, u < 0.42), 0.9, u < -0.30);
  let inner = exp(-u * u * 5.0) * clamp(along / len, 0.0, 1.0);
  return vec3f(1.0, tone, inner * (0.10 + 0.07 * sin(g.time * 0.7 + beat)));
}
fn v_crystals(q: vec2f, n: f32) -> vec3f {
  let rh = mix(170.0, 250.0, n); let cw = mix(34.0, 66.0, n);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  let i0 = floor(q.x / cw);
  var r = shelf(q.x, rh - f - 22.0, row + n * 9.0, 40.0);
  for (var j = -1; j <= 1; j++) {
    let i = i0 + f32(j);
    for (var k = 0; k < 2; k++) {
      let s = f32(k) * 13.0 + row * 7.0 + n * 3.0;
      let a = h1(i, s + 1.0); let b = h1(i, s + 2.0);
      if (b < 0.25) { continue; }
      let up = select(f + 6.0, rh - f - 16.0, k == 0);
      let len = rh * (0.20 + 0.55 * a * b);
      let hit = prism(vec2f(q.x - (i + 0.5) * cw, up), (h1(i, s + 3.0) - 0.5) * 0.7, cw * (0.12 + 0.22 * b), len, i);
      if (hit.x > 0.0) { r = hit; }
    }
  }
  return r;
}

// The Glowmoss Gardens: toadstools the size of houses, lit from under their caps.
fn v_caps(q: vec2f, n: f32) -> vec3f {
  let rh = mix(150.0, 230.0, n); let cw = mix(56.0, 110.0, n);
  let row = floor(q.y / rh); let f = rh - (q.y - row * rh) - 20.0;
  let i0 = floor(q.x / cw);
  var r = shelf(q.x, f, row + 3.0 + n * 9.0, 34.0);
  for (var j = -1; j <= 1; j++) {
    let i = i0 + f32(j);
    let a = h1(i, row * 5.0 + n); let b = h1(i, row * 5.0 + 1.0 + n);
    let tall = rh * (0.28 + 0.44 * a);
    let d = q.x - (i + 0.3 + 0.4 * b) * cw - sin(f / tall * 2.0 + b * 6.0) * 5.0;
    let wide = cw * (0.24 + 0.26 * b); let high = wide * 0.62;
    let up = f - tall;
    if (up > 0.0) {
      let u = vec2f(d / wide, up / high);
      if (dot(u, u) < 1.0) { r = vec3f(1.0, select(-0.1, 0.9, u.y - u.x * 0.5 > 0.62), 0.0); }
    } else {
      // Light falls from the gills onto stem and air.
      let lit = max(1.0 - abs(d) / wide, 0.0) * exp(up / 13.0) * (0.42 + 0.10 * sin(g.time * 0.5 + i * 2.0));
      let stem = abs(d) < mix(2.4, 5.0, n) * (1.0 + 0.8 * exp(-max(f, 0.0) / 12.0)) && f > -6.0;
      if (stem) { r = vec3f(1.0, 0.3, 0.0); }
      r.z = max(r.z, lit);
    }
  }
  return r;
}

// Water that falls a long way: x how bright. `d` is the distance from its middle.
fn fall_of(d: f32, y: f32, half: f32, seed: f32) -> f32 {
  if (abs(d) > half) { return 0.0; }
  let s = vnoise(vec2f(d * 0.9 + seed * 7.0, y / 26.0 - g.time * 3.4));
  return (0.35 + 0.65 * step(0.48, s)) * (1.0 - 0.5 * abs(d) / half);
}
// The Drowned Halls: arcades over arcades, some fallen in, with water running down through them.
fn v_arches(q: vec2f, n: f32) -> vec3f {
  let rh = mix(104.0, 168.0, n); let bw = mix(54.0, 92.0, n);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  let x = q.x + row * 31.0;
  let i = floor(x / bw); let d = x - (i + 0.5) * bw;
  let pier = mix(5.0, 9.0, n) * select(1.0, 1.5, f > rh - 20.0);
  let gone = h1(i, row + 60.0 + n) < 0.28;
  let spring = rh * 0.42; let rad = bw * 0.5 - mix(5.0, 9.0, n);
  let bite = (vnoise(vec2f(q.x * 0.10, q.y * 0.10 + n)) - 0.5) * 16.0;
  let beam = mix(8.0, 12.0, n);
  var open = f > spring && abs(d) < bw * 0.5 - pier;
  if (f <= spring) { open = length(vec2f(d, f - spring)) < rad; }
  if (gone) { open = f > beam + 5.0 + bite && f < rh - 9.0 - bite * 0.4; }
  let wx = floor(q.x / 170.0);
  let wd = q.x - (wx + 0.2 + 0.6 * h1(wx, 3.0 + n)) * 170.0;
  let w = fall_of(wd, q.y, mix(3.0, 6.0, n) * h1(wx, 8.0), wx) * 0.13;
  if (open && f < rh - 8.0) { return vec3f(0.0, 0.0, w); }
  // Mouldings: a lit lip over each arch, courses of stone in the wall.
  let lip = !gone && f <= spring && length(vec2f(d, f - spring)) < rad + 2.5;
  let tone = select(select(-0.25, 0.1, fract(f / 9.0) > 0.14), 0.8, lip || f < 2.0);
  return vec3f(1.0, tone, w * 0.6);
}

// The Emberdeep: columns of black basalt, with fire running down between them.
fn v_basalt(q: vec2f, n: f32) -> vec3f {
  let rh = mix(170.0, 250.0, n); let cw = mix(9.0, 17.0, n);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  let x = q.x + row * 57.0;
  let i = floor(x / cw);
  let a = h1(i, row + n * 5.0);
  let top = rh * (0.62 - 0.52 * vnoise(vec2f(i * mix(0.13, 0.17, n), row * 3.0 + n))) - a * 12.0;
  let foot = rh * (0.74 + 0.20 * vnoise(vec2f(i * 0.21, row * 3.0 + 9.0))) + a * 14.0;
  // Streams of fire, from under one block down behind the next.
  let sx = floor(q.x / 210.0);
  let sd = abs(q.x - (sx + 0.2 + 0.6 * h1(sx, row + 14.0 + n)) * 210.0 - wander(q.y, sx) * 0.15);
  let run = select(0.0, 1.0, sd < mix(1.2, 2.4, n)) * (0.55 + 0.45 * step(0.4, vnoise(vec2f(sx, q.y / 12.0 - g.time * 1.6))));
  let hot = run * 0.42 + exp(-sd / 13.0) * 0.05;
  if (f > top && f < foot) {
    let e = fract(x / cw);
    let tone = select(select(a * 0.5 - 0.35, -0.9, e > 0.86), 0.9, f < top + 1.6);
    // Their undersides catch the glow from below.
    return vec3f(1.0, tone, exp((f - foot) / 9.0) * 0.05);
  }
  return vec3f(0.0, 0.0, hot);
}

// The Amber Ossuary: a spine along the roof of each storey, and ribs that hang from it.
fn v_ribs(q: vec2f, n: f32) -> vec3f {
  let rh = mix(180.0, 290.0, n); let cw = mix(25.0, 46.0, n);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  let x = q.x + row * 140.0;
  let line = 24.0 + sin(x / 130.0 + row * 2.0) * 11.0;
  let vw = cw * 0.5;
  let v = vec2f((fract(x / vw) - 0.5) * vw, f - line);
  let big = mix(5.0, 9.5, n);
  if (length(v * vec2f(1.0, 0.85)) < big) { return vec3f(1.0, select(-0.4, 0.8, v.y < -big * 0.3), 0.0); }
  if (v.y < 0.0 && v.y > -big * 2.1 && abs(v.x + v.y * 0.25) < 1.6 + 0.08 * v.y) { return vec3f(1.0, 0.2, 0.0); }
  let len = rh * 0.70;
  let i0 = floor(x / cw);
  for (var j = -1; j <= 2; j++) {
    let i = i0 + f32(j);
    let block = floor(i / 9.0);
    // Gaps between one beast and the next, and the odd broken rib.
    if (i - block * 9.0 > 6.5) { continue; }
    let whole = select(1.0, 0.42, h1(i, row + 31.0) < 0.16);
    let t = (f - line) / (len * (0.80 + 0.20 * h1(i, row)));
    if (t < 0.0 || t > whole) { continue; }
    let bow = sin(t * 2.7) * cw * 1.05 - t * t * cw * 0.7;
    let d = x - (i + 0.5) * cw + bow;
    let half = mix(2.6, 5.2, n) * (1.0 - t * 0.72);
    if (abs(d) < half) { return vec3f(1.0, select(-0.55, 0.75, d < -half * 0.1), 0.0); }
  }
  return vec3f(0.0);
}

// The Hush: standing stones in a pale mist. Nothing moves there.
fn v_stones(q: vec2f, n: f32) -> vec3f {
  let rh = mix(210.0, 320.0, n); let cw = mix(58.0, 124.0, n);
  let row = floor(q.y / rh); let f = rh - (q.y - row * rh);
  let i0 = floor(q.x / cw);
  for (var j = -1; j <= 1; j++) {
    let i = i0 + f32(j);
    let a = h1(i, row + n * 7.0); let b = h1(i, row + 40.0 + n);
    if (b < 0.2) { continue; }
    let tall = rh * (0.45 + 0.48 * a);
    let half = cw * (0.10 + 0.13 * b) * (1.0 - 0.25 * f / tall);
    let d = q.x - (i + 0.5) * cw - (b - 0.5) * 0.20 * f + (vnoise(vec2f(f * 0.05, i)) - 0.5) * 5.0;
    let head = tall - d * d / half * 0.35 - max(d, 0.0) * 0.5;
    // The feet are lost in the mist.
    let seen = smoothstep(0.0, rh * 0.42, f);
    if (abs(d) < half && f < head) { return vec3f(seen, select(-0.2, 0.9, d < -half + 1.6), 0.0); }
  }
  return vec3f(0.0);
}

// The Weft: ropes of thread slung from side to side, and what hangs in them.
fn v_threads(q: vec2f, n: f32) -> vec3f {
  let cw = mix(120.0, 210.0, n); let rh = mix(38.0, 72.0, n);
  let i = floor(q.x / cw); let u = fract(q.x / cw);
  var r = vec3f(0.0);
  // Bundles as thick as pillars where the ropes are tied.
  let side = select(0.0, 1.0, u > 0.5);
  let post = (abs(u - side)) * cw + wander(q.y, i + side) * 0.35 * select(1.0, -1.0, side > 0.5);
  let half = mix(4.0, 9.0, n) * (0.75 + 0.5 * vnoise(vec2f(q.y / 40.0, i + side)));
  if (post < half) {
    let turn = fract((q.y + q.x * 0.6) / mix(6.0, 9.0, n));
    return vec3f(1.0, select(-0.5, 0.6, turn > 0.45), 0.0);
  }
  let m0 = floor(q.y / rh);
  for (var k = 0; k < 3; k++) {
    let m = m0 - f32(k);
    let a = h1(i, m + n * 50.0); let b = h1(i + 1.0, m + n * 50.0); let c = h1(i, m + 90.0);
    let sag = rh * (0.5 + 1.3 * c);
    let sway = sin(g.time * 0.5 + m + i) * 1.5;
    let y = (m + mix(a, b, u)) * rh + (sag + sway) * 4.0 * u * (1.0 - u);
    if (abs(q.y - y) < mix(0.8, 1.6, n)) { r = vec3f(1.0, 0.7, 0.0); }
    // A pod on a string.
    let pu = 0.2 + 0.6 * h1(m, i + 11.0);
    let dx = q.x - (i + pu) * cw - sway;
    if (c > 0.45 && abs(dx) < 16.0) {
      let py = (m + mix(a, b, pu)) * rh + (sag + sway) * 4.0 * pu * (1.0 - pu);
      let long = rh * (0.3 + 0.7 * a);
      let e = vec2f(dx / mix(4.0, 7.5, n), (q.y - py - long) / mix(8.0, 15.0, n));
      if (abs(dx) < 0.7 && q.y > py && q.y < py + long) { r = vec3f(1.0, 0.2, 0.0); }
      if (dot(e, e) < 1.0) {
        r = vec3f(1.0, select(-0.5, 0.5, e.x < 0.1), 0.05 * (1.0 - dot(e, e)) * (1.0 + sin(g.time * 0.8 + c * 9.0)));
      }
    }
  }
  return r;
}

// The Salt Halls: white cubes grown over each other into steps and towers.
fn v_salt(q: vec2f, n: f32) -> vec3f {
  let rh = mix(150.0, 230.0, n); let s = mix(11.0, 20.0, n);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  var r = vec3f(0.0);
  // Two ranks of blocks, the smaller ones in front.
  for (var k = 0; k < 2; k++) {
    let e = s * select(1.9, 1.0, k == 1);
    let i = floor(q.x / e);
    let v = vnoise(vec2f(i * 0.19 * select(1.6, 1.0, k == 1), row * 4.0 + n + f32(k) * 6.0));
    let w = vnoise(vec2f(i * 0.23, row * 4.0 + 20.0 + n + f32(k) * 6.0));
    let up = floor(rh * (0.10 + select(0.50, 0.26, k == 1) * v * v * 1.7) / e) * e;
    let down = floor(rh * select(0.34, 0.12, k == 1) * w * w / e) * e;
    let below = rh - f;
    if (below < up || f < down) {
      let c = vec2f(fract(q.x / e), fract(select(f, below, below < up) / e));
      // Each block has a lit top and one lit side.
      let edge = select(below > up - 2.0, false, f < down);
      var tone = select(-0.45, 0.25, c.x < 0.52);
      if (c.x < 0.06 || c.y < 0.06) { tone = -0.8; }
      if (edge) { tone = 1.0; }
      r = vec3f(1.0, tone, 0.0);
    }
  }
  return r;
}

// The Stonewood: a forest turned to stone, trunk behind trunk, its boughs meeting overhead.
fn v_trunks(q: vec2f, n: f32) -> vec3f {
  let cw = mix(48.0, 108.0, n); let rh = mix(210.0, 330.0, n);
  let i0 = floor(q.x / cw);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  // Leaves of stone, in heavy shelves.
  let crown = vnoise(vec2f(q.x / mix(24.0, 40.0, n), q.y / mix(11.0, 17.0, n))) + 0.30 * vnoise(q / 6.0);
  let deep = 1.0 - f / (rh * 0.42);
  if (crown * 0.75 + deep * 0.50 > 0.80) { return vec3f(1.0, select(-0.5, 0.2, crown > 0.95), 0.0); }
  for (var j = -1; j <= 1; j++) {
    let i = i0 + f32(j);
    let a = h1(i, 51.0 + n);
    let d = q.x - (i + 0.25 + 0.5 * a) * cw - wander(q.y * 0.5, i + n * 9.0) * 0.5;
    let foot = exp((f - rh) / 20.0);
    let half = mix(4.0, 10.0, n) * (0.75 + 0.6 * a) * (1.0 + foot * 0.9);
    if (abs(d) < half) {
      let bark = vnoise(vec2f(d * 0.55, q.y / 34.0 + i * 5.0));
      return vec3f(1.0, select(-0.45, 0.35, bark > 0.5) + select(0.0, 0.4, d < -half * 0.5), 0.0);
    }
    // Boughs climb away from it.
    for (var k = 0; k < 2; k++) {
      let b = h1(i + f32(k) * 9.0, row + 12.0 + n);
      let from_y = rh * (0.46 + 0.22 * f32(k) + 0.12 * b);
      let t = from_y - f;
      let long = rh * 0.34;
      if (t < 0.0 || t > long) { continue; }
      let ex = select(-1.0, 1.0, (k == 0) == (b > 0.5)) * (half * 0.6 + t * (0.55 + 0.4 * b) + sin(t * 0.10) * 3.0);
      if (abs(d - ex) < mix(2.0, 4.4, n) * (1.15 - t / long)) { return vec3f(1.0, 0.0, 0.0); }
    }
  }
  return vec3f(0.0);
}

// The Rust Fens: the frame of some old engine, its wheels still turning a little.
fn v_engine(q: vec2f, n: f32) -> vec3f {
  let rh = mix(132.0, 216.0, n); let cw = mix(150.0, 250.0, n);
  let row = floor(q.y / rh); let f = q.y - row * rh;
  let x = q.x + row * 83.0;
  let i = floor(x / cw); let d = x - (i + 0.5) * cw;
  let a = h1(i, row + 70.0 + n);
  // A wheel in every other bay.
  let wide = rh * (0.20 + 0.15 * a);
  let c = vec2f(d - (a - 0.5) * cw * 0.35, f - rh * 0.54);
  let far = length(c);
  if (h1(i, row + 71.0) > 0.35 && far < wide + 5.0) {
    let spin = g.time * 0.10 * select(-1.0, 1.0, a > 0.5) + a * 6.0;
    let ang = atan2(c.y, c.x) + spin;
    let teeth = floor(wide * 0.42);
    let rim = wide + select(0.0, mix(3.0, 5.0, n), cos(ang * teeth) > 0.0);
    let spoke = abs(sin(ang * 2.5)) * far < mix(2.4, 4.2, n);
    if (far < rim && (far > wide * 0.76 || far < wide * 0.24 || spoke) && far > 2.5) {
      return vec3f(1.0, select(-0.3, 0.7, far > rim - 1.8 || (far > wide * 0.2 && far < wide * 0.24)), 0.0);
    }
  }
  // Girders: a beam to each storey, posts between, and a lattice where it carries the most.
  let beam = mix(6.0, 10.0, n);
  let post = abs(d) > cw * 0.5 - mix(3.5, 6.0, n);
  if (f < beam) { return vec3f(1.0, select(select(-0.2, -0.8, fract(x / 14.0) < 0.12), 0.8, f < 1.6), 0.0); }
  if (post) { return vec3f(1.0, select(-0.4, 0.5, d < 0.0), 0.0); }
  let drop = mix(20.0, 34.0, n);
  if (f < beam + drop) {
    let u = abs(fract(x / (drop * 2.0)) - 0.5) * drop * 2.0;
    if (abs(u - (f - beam)) < mix(1.0, 1.9, n) || f > beam + drop - mix(2.0, 3.6, n)) { return vec3f(1.0, 0.1, 0.0); }
  }
  // Chains, with a hook at the end.
  let hx = floor(x / 61.0);
  let hd = x - (hx + 0.5) * 61.0; let long = rh * 0.85 * h1(hx, row + 5.0);
  if (abs(hd) < 1.7 && f < long && fract(f / 5.0) > 0.25) { return vec3f(1.0, 0.1, 0.0); }
  return vec3f(0.0);
}

// The Frost Hollows: columns of ice, narrow in the waist, and icicles in rows.
fn v_ice(q: vec2f, n: f32) -> vec3f {
  let rh = mix(150.0, 236.0, n); let cw = mix(46.0, 94.0, n);
  let row = floor(q.y / rh); let v = fract(q.y / rh);
  let i0 = floor(q.x / cw);
  var r = vec3f(0.0);
  for (var j = -1; j <= 1; j++) {
    let i = i0 + f32(j);
    let a = h1(i, row + n * 5.0);
    if (a < 0.22) { continue; }
    let u = abs(v * 2.0 - 1.0);
    let half = cw * (0.07 + 0.09 * a + 0.34 * pow(u, 3.4)) + (vnoise(vec2f(q.y * 0.09, i)) - 0.5) * 4.0;
    let d = q.x - (i + 0.35 + 0.3 * a) * cw;
    if (abs(d) < half) {
      // Clear in the middle, bright along the rims.
      let e = abs(d) / half;
      let vein = step(0.62, vnoise(vec2f(d * 0.35, q.y / 46.0 + i)));
      return vec3f(1.0, select(-0.45 + vein * 0.5, 0.9, e > 1.0 - 1.8 / half), (1.0 - e) * 0.02);
    }
  }
  let s = mix(7.0, 12.0, n); let k = floor(q.x / s);
  let long = rh * 0.34 * pow(h1(k, row + 80.0 + n), 2.0) + 7.0;
  let f = v * rh;
  if (f < long && abs(fract(q.x / s) - 0.5) < 0.5 * (1.0 - f / long)) { r = vec3f(1.0, 0.5, 0.0); }
  return r;
}

fn shapes(k: i32, q: vec2f, n: f32) -> vec3f {
  switch k {
    case 1: { return v_crystals(q, n); }
    case 2: { return v_caps(q, n); }
    case 3: { return v_arches(q, n); }
    case 4: { return v_basalt(q, n); }
    case 5: { return v_ribs(q, n); }
    case 6: { return v_stones(q, n); }
    case 7: { return v_threads(q, n); }
    case 8: { return v_salt(q, n); }
    case 9: { return v_trunks(q, n); }
    case 10: { return v_engine(q, n); }
    case 11: { return v_ice(q, n); }
    default: { return v_roots(q, n); }
  }
}

// Specks in the air between: sparks rise, spores float, dust and snow come down.
fn specks(k: i32, p: vec2f) -> f32 {
  var v = vec2f(3.0, 5.0); var many = 0.10;
  switch k {
    case 2: { v = vec2f(4.0, -6.0); many = 0.30; }
    case 3: { v = vec2f(0.0, 24.0); many = 0.12; }
    case 4: { v = vec2f(5.0, -30.0); many = 0.34; }
    case 6: { v = vec2f(0.0); many = 0.05; }
    case 8: { v = vec2f(0.0); many = 0.24; }
    case 9: { v = vec2f(5.0, 9.0); many = 0.16; }
    case 11: { v = vec2f(-7.0, 13.0); many = 0.42; }
    default: {}
  }
  let q = p + g.cam * 0.6 - v * g.time;
  let cs = 26.0;
  let c = floor(q / cs);
  let r = hash(c + 3.0);
  if (r > many) { return 0.0; }
  let at = (c + 0.2 + 0.6 * vec2f(hash(c + 5.0), hash(c + 9.0))) * cs + vec2f(sin(g.time * 0.9 + r * 300.0) * 3.0, 0.0);
  let d = abs(q - at);
  let twinkle = 0.5 + 0.5 * sin(g.time * (0.6 + r * 9.0) + r * 500.0);
  return select(0.0, twinkle, max(d.x, d.y) < 0.8);
}

fn far_view(k: i32, p: vec2f, l: vec3f) -> vec3f {
  let v = view_of(k);
  // The stratum's own hue tints what the biome brings.
  let air = mix(v.air, g.hue.rgb * 1.3, 0.25);
  let body = mix(v.body, g.hue.rgb, 0.20);
  // Mist drifts through it in slow banks.
  let h = p + g.cam * 0.08;
  let bank = vnoise(vec2f(h.x / 190.0 + g.time * 0.012, h.y / 74.0)) * 0.65
           + vnoise(vec2f(h.x / 61.0 - g.time * 0.018, h.y / 27.0 + 9.0)) * 0.35;
  let haze = air * dstep(0.35 + 1.0 * bank, 9.0, p);
  var c = haze * 0.070;
  for (var i = 0; i < 2; i++) {
    let n = f32(i);
    let s = shapes(k, p + g.cam * mix(0.20, 0.42, n), n);
    // Far shapes are half lost in the haze. Near ones are plain and dark.
    let own = body * mix(0.040, 0.020, n) * (1.0 + s.y * mix(0.35, 0.60, n));
    c = mix(c, mix(own, haze * 0.046, mix(0.45, 0.10, n)), s.x);
    c += v.glow * s.z * mix(0.45, 0.80, n);
  }
  c += v.glow * specks(k, p) * 0.10;
  // Lamps light the air in front of it a little.
  return c * (1.0 + 1.1 * l) + air * l * 0.018;
}

// Rock close behind a tunnel: bedded strata with joints and grit, lit by whatever light reaches
// it, darker the deeper it lies.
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
  let base_c = mix(vec3f(0.50, 0.46, 0.43), g.hue.rgb * 1.5, 0.72) * warmth;
  let amb = mix(0.034, 0.014, depth);
  return base_c * tone * (amb + l * 0.26);
}

// What lies behind a spot without tile or wall. `room` is how much of the ground around it is
// open, 0..1.
fn abyss(p: vec2f, l: vec3f, room: f32) -> vec3f {
  let w = p + g.cam;
  let e = room + (vnoise(w / 31.0) - 0.5) * 0.20 + (vnoise(w / 9.0 + 4.0) - 0.5) * 0.07 - 0.66;
  if (e < 0.0) {
    // The lip of the opening catches the light behind it.
    let lip = select(1.0, 1.7, e > -0.012);
    return rock(p, l) * lip * mix(1.0, 0.72, smoothstep(-0.12, 0.0, e));
  }
  let new_k = i32(g.cave.y);
  var c = far_view(new_k, p, l);
  if (g.cave.z < 1.0) { c = mix(far_view(i32(g.cave.x), p, l), c, g.cave.z); }
  return c * mix(0.55, 1.0, smoothstep(0.0, 0.07, e));
}

// ---------------- Fens ----------------

// Mist that lies on the fens, thickest in the morning and at dusk, low over the ground.
fn fen_mist(c: vec3f, world: vec2f, l: vec3f, cover: f32) -> vec3f {
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, world.x);
  let fen = mix(select(0.0, 1.0, g.clim.x == 5.0), select(0.0, 1.0, g.clim.y == 5.0), ct);
  if (fen < 0.01) { return c; }
  let up = g.surface - world.y / 16.0;
  let low = smoothstep(-5.0, -1.0, up) * (1.0 - smoothstep(0.0, 9.0, up));
  let x = world.x / 120.0 + g.bolt.w * 0.02 + g.time * 0.006;
  let bank = smoothstep(0.30, 0.72, vnoise(vec2f(x, world.y / 40.0)) * 0.65 + vnoise(vec2f(x * 2.7 + 5.0, world.y / 15.0)) * 0.35);
  let air = select(0.45, 1.0, cover < 0.25);
  let hour = 0.55 + 0.45 * clamp(1.0 - g.day + g.dusk, 0.0, 1.0);
  let grey = vec3f(0.56, 0.66, 0.62) * (lum(l) * 0.9 + 0.03);
  return mix(c, grey, fen * low * air * hour * (0.10 + 0.42 * bank));
}
