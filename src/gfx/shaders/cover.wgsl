// Snow that lies on the ground, on roofs and on what stands in the open. `cover.rs` writes into the second lane of the
// tile map where it lies: 1 a cell it falls through, from 2 on a cell with a floor, 120 the most.

const DEPTH: f32 = 6.5; // art pixels of the deepest snow
const WORN: f32 = 7.5;  // how round the corners of the ground are, as in sprite.wgsl

struct Bed { floor: bool, snow: f32, firm: bool };
fn bed(t: vec2i) -> Bed {
  let v = tile_at(t).g * 255.0;
  let has = v > 1.5 && v < 128.0;
  let q = clamp(t - vec2i(g.light_at), vec2i(0), vec2i(g.light_n) - 1);
  return Bed(has, select(0.0, clamp((v - 2.0) / 118.0, 0.0, 1.0), has), textureLoad(light, q, 0).a > 0.5);
}
// Falling snow reaches a cell.
fn exposed(t: vec2i) -> bool {
  let v = tile_at(t).g * 255.0;
  return v > 0.5 && v < 128.0 && abs(v - 2.0) > 0.4;
}

// The snow over the floor of a cell at a column of art pixels: x how high it reaches, y how far the edge of the floor is
// worn away there. It comes and goes patch by patch, leans against a step, and thins out at an edge.
fn crest(t: vec2i, x: f32) -> vec2f {
  let own = bed(t);
  let fx = x + 0.5 - f32(t.x) * 16.0;
  let left = fx < 8.0;
  let d = select(16.0 - fx, fx, left);
  let next = bed(t + vec2i(select(1, -1, left), 0));
  var much = own.snow; var thin = 1.0; var worn = 0.0;
  if (next.firm) { much *= 1.0 + 0.35 * exp(-d / 4.0); }
  else if (next.floor) { much = mix((own.snow + next.snow) * 0.5, own.snow, d / 8.0); }
  else {
    thin = smoothstep(-1.0, 5.0, d);
    worn = select(0.0, WORN - sqrt(max(WORN * WORN - (WORN - d) * (WORN - d), 0.0)), d < WORN);
  }
  if (much < 0.01) { return vec2f(-99.0, worn); }
  let n = vnoise(vec2f(x / 37.0, f32(t.y) * 0.37)) * 0.60 + vnoise(vec2f(x / 9.0, 5.0)) * 0.28 + h1(x, 9.0) * 0.12;
  let k = smoothstep(0.0, 0.45, much * 1.45 - n);
  let h = DEPTH * k * min(much, 1.2) * (0.74 + 0.26 * vnoise(vec2f(x / 13.0, 8.0)));
  return vec2f(h * thin - worn, worn);
}
fn flaky(lit: vec3f, tone: f32, world: vec2f) -> vec3f {
  let grain = 0.95 + 0.07 * hash(floor(world / vec2f(2.0, 1.0)));
  return mix(vec3f(0.50, 0.60, 0.80), vec3f(0.86, 0.90, 0.97), tone) * grain * lit;
}

// Lays the snow over the near picture. `a` is what is drawn at the pixel `q` (cover.rs and scene.rs say what its cover
// means), `lit` the light that falls on it.
fn snowed(o: Near, a: vec4f, q: vec2f, world: vec2f, ti: vec2i, lit: vec3f) -> Near {
  let here = bed(ti);
  let tile = a.a > 0.94 && a.a < 0.99; // ground, roofs, furniture, plants: all that takes snow
  var t = ti;
  if (here.firm || !here.floor) { t.y -= 1; }
  let over = bed(t);
  if (over.floor) {
    let c = crest(t, world.x);
    // Rows over the floor, below 0 inside of it.
    let up = f32(t.y + 1) * 16.0 - world.y - 0.5;
    let solid = a.a > 0.75;
    if (c.x + c.y > 0.45) {
      let trodden = a.a > 0.05 && a.a < 0.20;
      // A little into the ground, over the dark rim of the tile, and over all of somebody who sits or lies in it.
      let skin = select(1.4 + 1.6 * vnoise(vec2f(world.x / 5.0, 2.0)), select(4.2, 11.0, !tile), a.a < 0.972 || !tile);
      let above = up < c.x && !trodden && up > select(-WORN, -c.y - skin, solid);
      // People and creatures sink into it halfway.
      if (above && (!solid || tile || up < c.x * 0.5)) {
        let deep = c.x - up;
        // In snow country it lies on snow, and there is no shade between the two.
        let under = textureLoad(albedo, vec2i(q) + vec2i(0, i32(up) + 9), 0);
        let white = smoothstep(0.40, 0.60, under.b) * step(0.75, under.a);
        let tone = max(clamp(1.10 - deep * 0.13, 0.35, 1.0), white * (1.0 - 0.025 * deep));
        return Near(flaky(lit * (1.0 + 0.16 * step(deep, 1.0)), tone, world), vec3f(0.0));
      }
    }
  }
  // A cap on whatever stands in the open: bushes, stumps, benches, lamps.
  if (tile && !here.firm && exposed(ti)) {
    let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, world.x);
    let much = mix(g.year[0].w, g.year[1].w, ct);
    let cap = i32(floor(much * (1.2 + 2.6 * vnoise(world / 4.0))));
    for (var k = 1; k <= cap; k++) {
      if (textureLoad(albedo, vec2i(q) - vec2i(0, k), 0).a < 0.75) {
        return Near(flaky(lit * 1.1, 1.0 - f32(k - 1) * 0.22, world), vec3f(0.0));
      }
    }
  }
  return o;
}
