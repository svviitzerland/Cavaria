// What is close behind the tiles underground: rock. It is part of the world and moves exactly with the tiles.

// Bedded rock with joints and grit, lit by whatever light reaches it, darker the deeper it lies.
fn rock(q: vec2f, l: vec3f) -> vec3f {
  let depth = clamp((q.y / 16.0 - g.surface) / 260.0, 0.0, 1.0);
  // Beds of uneven thickness that swell, pinch and lean gently.
  let warp = (vnoise(vec2f(q.x / 150.0, 3.0)) - 0.5) * 34.0 + (vnoise(vec2f(q.x / 37.0, q.y / 60.0)) - 0.5) * 9.0;
  let y = (q.y + warp + q.x * 0.03) / 14.0;
  let yy = y + 0.45 * sin(y * 1.7); // thick and thin ones by turns
  let bed = floor(yy);
  let f = fract(yy);
  let rb = hash(vec2f(bed, 11.0));
  var tone = 0.88 + rb * 0.20;
  // Rare slanted joints, each only through its own bed.
  let jw = 60.0 + 90.0 * hash(vec2f(bed, 5.0));
  let ju = q.x + rb * 97.0 + f * 6.0 * (rb - 0.5);
  if (fract(ju / jw) * jw < 0.9 && hash(vec2f(floor(ju / jw), bed)) > 0.6) { tone *= 0.80; }
  if (f < 0.06) { tone *= 0.82; } // the seam between two beds
  // Grit, pebbles and broad stains.
  tone *= 0.94 + 0.12 * hash(floor(q / 2.0));
  tone *= 0.72 + 0.50 * vnoise(q / 80.0 + rb);
  let warmth = mix(vec3f(1.04, 0.98, 0.94), vec3f(0.94, 0.98, 1.06), hash(vec2f(bed, 2.0)));
  // Close under the ground it is soil, or sand under the dunes. Deeper down it has the hue of its stratum.
  let ct = smoothstep(g.clim.z - g.clim.w, g.clim.z + g.clim.w, q.x);
  let dune = mix(select(0.0, 1.0, g.clim.x == 3.0), select(0.0, 1.0, g.clim.y == 3.0), ct);
  let soil = mix(vec3f(0.150, 0.075, 0.040), vec3f(0.46, 0.30, 0.12), dune);
  let stone = mix(vec3f(0.50, 0.46, 0.43), g.hue.rgb * 1.5, 0.72);
  let own = mix(soil, stone, smoothstep(5.0, 18.0, q.y / 16.0 - g.surface + warp * 0.06)) * warmth;
  return own * tone * (mix(0.034, 0.014, depth) + l * 0.26);
}

// What lies behind a spot without tile or wall. `room` is how much of the ground around it is open, 0 to 1:
// where it is roomy the rock gives way to a far view.
fn behind(w: vec2f, l: vec3f, room: f32) -> Near {
  let e = room + (vnoise(w / 31.0) - 0.5) * 0.20 + (vnoise(w / 9.0 + 4.0) - 0.5) * 0.07 - 0.66;
  if (e < 0.0) {
    // The lip of the opening catches the light behind it.
    let lip = select(1.0, 1.7, e > -0.012);
    return Near(rock(w, l) * lip * mix(1.0, 0.72, smoothstep(-0.12, 0.0, e)), vec3f(0.0));
  }
  // Lamps light the air in front of the far view a little.
  return Near(vec3f(0.0), (1.0 + 1.4 * l) * mix(0.55, 1.0, smoothstep(0.0, 0.07, e)));
}
