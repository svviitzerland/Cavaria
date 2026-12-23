@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var albedo: texture_2d<f32>;
@group(0) @binding(2) var normal: texture_2d<f32>;
@group(0) @binding(3) var light: texture_2d<f32>;   // rgb light, a solidity, one texel per tile
@group(0) @binding(4) var tiles: texture_2d<f32>;   // r liquid level, g lava or snow (cover.rs), b open sky, a room around
@group(0) @binding(5) var samp: sampler;
// 6: the ice (ice.wgsl)

// The near picture: its own light, and how much of what lies far behind comes through, colour by colour.
struct Near { c: vec3f, thru: vec3f };
struct Out {
  @location(0) c: vec4f,
  @location(1) thru: vec4f, // a 0 the open country behind, 1 a far view below
};
// Lays a veil of a colour over the near picture and what is behind it.
fn veil(n: Near, c: vec3f, k: f32) -> Near { return Near(mix(n.c, c, k), n.thru * (1.0 - k)); }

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
// Where to look for water and ice. The ground is worn away from the edges of its tiles, and beside a lake whatever fills
// the next tile goes on in that gap. Else one saw a dark line along every bank.
fn shore(p: vec2f, world: vec2f) -> vec2f {
  let ti = floor(world / 16.0);
  let firm = textureLoad(light, vec2i(ti - g.light_at), 0).a > 0.5;
  if (!firm || textureLoad(albedo, vec2i(p), 0).a > 0.75) { return world; }
  let i = floor(world - ti * 16.0);
  let aside = min(i.x, 15.0 - i.x);
  if (min(aside, i.y) > 5.0) { return world; }
  if (i.y < aside) { return vec2f(world.x, world.y - i.y - 1.0); }
  return vec2f(world.x + select(16.0 - i.x, -1.0 - i.x, i.x < 8.0), world.y);
}

// What lies behind water, seen through it.
fn watery(o: Near, l: vec3f, k: f32) -> Near {
  let tint = vec3f(0.42, 0.74, 0.86);
  return Near(o.c * tint + l * vec3f(0.018, 0.085, 0.115) * k, o.thru * tint);
}
// How much of the ground around a spot is open, smoothed over the tiles.
fn room_at(tile: vec2f) -> f32 {
  return textureSampleLevel(tiles, samp, (tile - g.light_at) / g.light_n, 0.0).a;
}

@fragment fn fs(@builtin(position) frag: vec4f) -> Out {
  let p = floor(frag.xy);
  let world = p + g.cam;

  // Echo rings bend, light up and make ore glint.
  var ring_light = vec3f(0.0);
  var ring_glow = vec3f(0.0);
  var glint = 0.0;
  var bend = vec2f(0.0);
  for (var k = 0; k < i32(g.ring_n); k++) {
    let r = g.rings[k]; let col = g.ring_c[k];
    let d = world - r.xy; let dist = length(d);
    let off = dist - r.z;
    let band = (exp(-off * off / 3.0) + 0.40 * exp(-(off + 9.0) * (off + 9.0) / 5.0) + 0.16 * exp(-off * off / 60.0)) * r.w;
    let trail = select(0.0, exp(off / 42.0), off < 0.0) * r.w;
    ring_glow += col.rgb * band * mix(0.35, 0.60, col.w);
    ring_light += col.rgb * trail * col.w * 0.16;
    glint = max(glint, trail * col.w);
    bend += d / max(dist, 1.0) * band * 2.0;
  }
  // Liquids.
  let tile = world / 16.0;
  let lake = shore(p, world);
  let ti = vec2i(floor(lake / 16.0));
  let cell = tile_at(ti);
  let above = tile_at(ti - vec2i(0, 1));
  let fy = fract(lake.y / 16.0) * 16.0;
  let own = ice_in(lake.x, lake.y);
  let ice = ice_at(own, lake);
  let frozen = icy(own, ice.d);
  let lidded = icy(own, ice.d - 16.0);
  var level = cell.r;
  var wave = 0.0;
  var free = above.r <= 0.02;
  if (cell.r > 0.8 && lidded) { free = false; } // it touches the ice over it
  if (free) {
    wave = sin(world.x * 0.22 + g.time * 2.4) * 0.7 + sin(world.x * 0.09 - g.time * 1.3) * 0.7;
    if (ice.on && ice.d < 16.0) { wave = wave * (1.0 - 0.27 * ice.dip) + ice.dip; }
  } else { level = 1.0; }
  var top = 16.0 * (1.0 - level) + wave;
  var wet = cell.r > 0.02 && fy >= top && level > 0.0;
  let lava = cell.g > 0.5;
  // The part of a tile under the smooth underside of the ice is water, and so is what melted on top of it.
  var solid = ice.on && ice.d >= ice.top && ice.d < ice.low && (frozen || wet && (lidded || icy(ice, ice.d)));
  if (frozen && !solid) {
    let below = tile_at(ti + vec2i(0, 1)).r > 0.02 || icy(own, ice.d + 16.0);
    if (ice.d >= ice.low && ice.rows != 0u) { wet = below; solid = !below; top = -99.0; }
    else { wet = ice.d >= ice.dip; top = ice.dip; }
  }
  if (solid) { wet = false; bend += vec2f(floor((vnoise(vec2f(world.x / 9.0, world.y / 5.0)) - 0.5) * 4.0), 0.0); }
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

  var sky = cell.b > 0.5;
  var o = Near(vec3f(0.0), vec3f(1.0));
  // Between the waves, and over the water in a hole, one looks out over the lake and not at the earth behind it.
  let over = !wet && !solid && a.a < 0.75 && above.b > 0.5 && (cell.r > 0.02 || frozen);
  sky = sky || over;
  if (over) {
    if (frozen || ice.on && ice.rows == 0u && ice.old > 0.5) { o = far_rim(ice, world, l + ring_light); }
  } else if (a.a < 0.25) {
    if (!sky) {
      // It lies in the shadow of the tiles around it, as the walls do.
      let s = light_at(tile - vec2f(0.22, 0.34)).a;
      o = behind(world, l * mix(1.0, 0.45, smoothstep(0.02, 0.75, s)), dir, room_at(tile));
    }
  } else {
    var lit = l + ring_light;
    if (a.a < 0.75) {
      // Background walls sit in the shadow of the rock around them.
      let s = light_at(tile - vec2f(0.22, 0.34)).a;
      lit *= mix(1.0, 0.52, smoothstep(0.02, 0.75, s));
    }
    // Glowing veins inside unlit rock stay hidden until light reaches them.
    let shown = mix(1.0, clamp(lv * 10.0, 0.0, 1.0), smoothstep(0.7, 0.98, l4.a));
    let c = a.rgb * lit * shade + a.rgb * n.w * 1.5 * shown;
    o = Near(c + a.rgb * n.z * glint * 2.6 + vec3f(n.z * glint * 0.10), vec3f(0.0));
  }
  if (max(g.year[0].w, g.year[1].w) > 0.01 && !wet && !solid && !over) { o = snowed(o, a, q, world, vec2i(floor(tile)), l + ring_light); }
  if (wet) {
    if (lava) {
      let f = fbm(vec2f(world.x * 0.05 + g.time * 0.12, world.y * 0.07 - g.time * 0.05));
      let k = steps(f + 0.10 * sin(g.time + world.x * 0.04), 7.0);
      o = Near(mix(vec3f(0.55, 0.05, 0.01), vec3f(2.2, 0.95, 0.20), smoothstep(0.35, 0.68, k)), vec3f(0.0));
      if (fy < top + 1.2 && above.r <= 0.02) { o.c = vec3f(2.8, 1.7, 0.6); }
    } else {
      let caustic = steps(vnoise(vec2f(world.x * 0.10 + g.time * 0.5, world.y * 0.16 - g.time * 0.3)), 5.0);
      var day = l;
      if (ice.on) {
        let k = lids(world, ice.d - ice.low);
        day *= mix(vec3f(1.0), vec3f(0.30, 0.47, 0.46), k);
        o.c *= mix(vec3f(1.0), vec3f(0.44, 0.60, 0.58), k);
      }
      o = watery(o, day + ring_light, 0.8 + caustic * 0.7);
      if (fy < top + 1.0 && (free || frozen)) { o.c += l * vec3f(0.30, 0.46, 0.50) + vec3f(0.004, 0.010, 0.014); }
    }
  }
  if (solid) { o = in_ice(o, ice, world, l + ring_light); }
  else if (ice.on && ice.rows == 0u && own.rows == 0u) { o = slush(o, ice, world, l + ring_light); }
  if (ice.on && ice.d < ice.top && ice.top < 6.0) { o = on_ice(o, ice, world, l + ring_light); }
  if (sky) {
    // Weather is in the air. Over the ground it thins out within a tile, or one would see where it stops.
    let n = weather_over(fen_mist(o, world, l), p, world, l);
    let air = 1.0 - smoothstep(0.45, 0.95, l4.a);
    o = Near(mix(o.c, n.c, air), mix(o.thru, n.thru, air));
    if (g.moment.y > 0.01) { o = blizzard(o, p, world, air); }
  }
  return Out(vec4f(o.c + ring_glow, 1.0), vec4f(o.thru, select(1.0, 0.0, sky)));
}
