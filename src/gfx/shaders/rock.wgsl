// What is close behind the tiles underground where no wall was left: rock. It is part of the world and moves exactly
// with the tiles.

// The uneven stone a spot belongs to: xy the way from its middle, z how far the joint to the next one is, w its number.
fn stone_at(p: vec2f) -> vec4f {
  let i = floor(p);
  var near = 9.0; var next = 9.0;
  var way = vec2f(0.0); var id = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let c = i + vec2f(f32(x), f32(y));
      let r = hash(c + 3.0);
      let d = p - c - 0.15 - 0.7 * vec2f(r, hash(c + 17.0));
      let l = dot(d, d);
      if (l < near) { next = near; near = l; way = d; id = r; } else if (l < next) { next = l; }
    }
  }
  return vec4f(way, sqrt(next) - sqrt(near), id);
}
// The great blocks it is broken into. Their joints are rough.
fn block_at(q: vec2f) -> vec4f {
  let rough = vec2f(vnoise(q / 13.0 + 3.0), vnoise(q / 13.0 + 40.0)) * 11.0;
  return stone_at((q + rough) / vec2f(52.0, 33.0));
}

// A face of rock with the light from `dir`. Every block leans another way and is chipped into smaller faces. The deeper
// it lies the darker it is.
fn rock(q: vec2f, l: vec3f, dir: vec2f, big: vec4f) -> vec3f {
  let chip = stone_at((q + 5.0 * vnoise(q / 5.0)) / vec2f(19.0, 12.0) + big.w * 37.0);
  let lean = vec2f(fract(big.w * 7.3), fract(big.w * 13.7)) + 0.7 * vec2f(fract(chip.w * 5.3), fract(chip.w * 11.9)) - 0.85;
  // What looks at the light is bright. Without any, one still sees which way is up.
  var tone = 0.94 + 0.56 * dot(lean, dir) - 0.38 * lean.y - 0.14 * (big.x + big.y);
  if (chip.z < 0.07 && big.w > 0.3) { tone *= 0.84; }
  if (big.z < 0.06) { tone *= 0.66; } else if (big.z < 0.12 && big.x + big.y < 0.0) { tone += 0.12; }
  tone *= 0.74 + 0.52 * vnoise(q / 74.0 + 9.0);
  tone = max(floor(tone * 9.0 + 0.5) / 9.0, 0.2);
  // Close under the ground it has the colour of soil, or of sand under the dunes. Deeper down that of its stratum.
  let depth = q.y / 16.0 - g.surface;
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, q.x);
  let dune = mix(select(0.0, 1.0, g.clim.x == 3.0), select(0.0, 1.0, g.clim.y == 3.0), ct);
  let soil = mix(vec3f(0.150, 0.075, 0.040), vec3f(0.46, 0.30, 0.12), dune);
  let stone = mix(vec3f(0.50, 0.46, 0.43), g.hue.rgb * 1.5, 0.72);
  let own = mix(soil, stone, smoothstep(5.0, 18.0, depth)) * mix(vec3f(1.05, 0.98, 0.93), vec3f(0.93, 0.98, 1.07), big.w);
  return own * tone * (mix(0.034, 0.014, clamp(depth / 260.0, 0.0, 1.0)) + l * 0.26);
}

// What lies behind a spot without tile or wall. `room` is how much of the ground around it is open, 0 to 1: where it is
// roomy the rock gives way to a far view. It breaks off along the joints of its blocks.
fn behind(w: vec2f, l: vec3f, dir: vec2f, room: f32) -> Near {
  let big = block_at(w);
  let e = room + (vnoise(w / 31.0) - 0.5) * 0.16 + (big.w - 0.5) * 0.13 + (vnoise(w / 6.0 + 4.0) - 0.5) * 0.03 - 0.66;
  if (e < 0.0) {
    // It falls back into the dark before it ends.
    return Near(rock(w, l, dir, big) * mix(1.0, 0.45, smoothstep(-0.14, 0.0, e)), vec3f(0.0));
  }
  // Lamps light the air in front of the far view a little. Right behind the edge lies its shadow.
  return Near(vec3f(0.0), (1.0 + 1.4 * l) * mix(0.35, 1.0, smoothstep(0.0, 0.09, e)));
}
