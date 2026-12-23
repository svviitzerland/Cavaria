// Weather in front of the near picture: rain, snow, blowing sand, fog.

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

// Rain, snow or blowing sand by the country of each column, fog banks and the glare of lightning, over
// everything under the open sky.
fn weather_over(n0: Near, p: vec2f, world: vec2f, l: vec3f) -> Near {
  var n = n0;
  let rain = g.weather.x;
  let fog = g.weather.z;
  if (rain < 0.01 && fog < 0.01 && g.bolt.z < 0.01) { return n; }
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, world.x);
  let lit = lum(l) * 0.9 + 0.03;
  for (var s = 0; s < 2; s++) {
    let cl = i32(select(g.clim.x, g.clim.y, s == 1));
    let wgt = select(1.0 - ct, ct, s == 1);
    if (wgt <= 0.001 || rain < 0.01) { continue; }
    if (cl == 3) {
      let sd = max(precip_sand(world, 1.0, rain), precip_sand(p + g.cam * 0.6, 0.0, rain) * 0.6);
      let sandc = vec3f(0.78, 0.56, 0.32);
      n = veil(n, sandc * (lit + 0.03), clamp(rain * 0.14 * wgt, 0.0, 1.0));
      n = veil(n, sandc * (lit * 1.4 + 0.05), sd * wgt * 0.8);
    } else {
      // Around freezing both come down together.
      let white = select(g.fall.x, g.fall.y, s == 1);
      if (white > 0.01) {
        let fl = max(precip_snow(world, 1.0, rain * white), precip_snow(p + g.cam * 0.6, 0.0, rain * white) * 0.6);
        n = veil(n, vec3f(0.92, 0.95, 1.0) * (lit * 1.3 + 0.04), fl * wgt * 0.9);
      }
      if (white < 0.99) {
        let wet = rain * (1.0 - white);
        let st = max(precip_rain(world, 1.0, wet), precip_rain(p + g.cam * 0.6, 0.0, wet) * 0.55);
        n = veil(n, vec3f(0.62, 0.72, 0.86) * (lit * 1.5 + 0.04), st * wgt * 0.75);
      }
    }
  }
  // Fog banks drift with the wind.
  if (fog > 0.01) {
    let fx = world.x / 160.0 + g.bolt.w * 0.03;
    let bank = smoothstep(0.35, 0.75, fbm(vec2f(fx, world.y / 90.0)));
    let fogc = vec3f(0.62, 0.66, 0.72) * (lit * 1.1 + 0.02);
    // Fog lies in the air: over the ground and anything solid it is only a faint veil, never a band.
    let air = mix(0.12, 1.0, n.thru.g);
    n = veil(n, fogc, clamp(fog * (0.18 + 0.32 * bank) * air, 0.0, 0.5));
  }
  n.c += vec3f(0.6, 0.65, 0.9) * g.bolt.z * g.bolt.z * 0.06;
  return n;
}

// Mist that lies on the fens, thickest in the morning and at dusk, low over the ground.
fn fen_mist(n: Near, world: vec2f, l: vec3f) -> Near {
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, world.x);
  let fen = mix(select(0.0, 1.0, g.clim.x == 5.0), select(0.0, 1.0, g.clim.y == 5.0), ct);
  if (fen < 0.01) { return n; }
  let up = g.surface - world.y / 16.0;
  let low = smoothstep(-5.0, -1.0, up) * (1.0 - smoothstep(0.0, 9.0, up));
  let x = world.x / 120.0 + g.bolt.w * 0.02 + g.time * 0.006;
  let bank = smoothstep(0.30, 0.72, vnoise(vec2f(x, world.y / 40.0)) * 0.65 + vnoise(vec2f(x * 2.7 + 5.0, world.y / 15.0)) * 0.35);
  let air = mix(0.45, 1.0, n.thru.g);
  let hour = 0.55 + 0.45 * clamp(1.0 - g.day + g.dusk, 0.0, 1.0);
  let grey = vec3f(0.56, 0.66, 0.62) * (lum(l) * 0.9 + 0.03);
  return veil(n, grey, fen * low * air * hour * (0.10 + 0.42 * bank));
}
