@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var b0: texture_2d<f32>;
@group(0) @binding(4) var b1: texture_2d<f32>;
@group(0) @binding(5) var b2: texture_2d<f32>;
@group(0) @binding(6) var b3: texture_2d<f32>;
@group(0) @binding(7) var thru: texture_2d<f32>;
@group(0) @binding(8) var<uniform> far: Far;
@group(0) @binding(9) var layers: texture_2d_array<f32>;

struct F { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> F {
  let c = vec2f(f32(i & 1u) * 2.0, f32(i >> 1u) * 2.0);
  return F(vec4f(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0), c);
}
fn tent(t: texture_2d<f32>, uv: vec2f) -> vec3f {
  let s = 1.0 / vec2f(textureDimensions(t));
  return (textureSampleLevel(t, samp, uv + s * vec2f(-1.0, -1.0), 0.0).rgb
        + textureSampleLevel(t, samp, uv + s * vec2f(1.0, -1.0), 0.0).rgb
        + textureSampleLevel(t, samp, uv + s * vec2f(-1.0, 1.0), 0.0).rgb
        + textureSampleLevel(t, samp, uv + s * vec2f(1.0, 1.0), 0.0).rgb) * 0.25;
}

// ---------------- The layers put together ----------------

// Where to look into a picture of art pixels so that they stay sharp and only their edges, one window pixel
// wide, are blended. `t` is a place in art pixels.
fn crisp(t: vec2f) -> vec2f {
  let c = floor(t - 0.5) + 0.5;
  return c + clamp((t - c - 0.5) * g.zoom + 0.5, vec2f(0.0), vec2f(1.0));
}
fn layer_at(i: i32, art: vec2f) -> vec4f {
  let t = art + far.lays[i].frac;
  let rows = far.lays[i].rows;
  if (t.y < rows.x - 0.5 || t.y > rows.y + 0.5) { return vec4f(0.0); }
  return textureSampleLevel(layers, samp, crisp(t) / g.res, i, 0.0);
}
// Sun and moon are made of art pixels too, and glide like a layer. `q` is the middle of a pixel, seen from
// the middle of the disc.
fn sun(q: vec2f) -> vec4f {
  return vec4f(far.air.beam.rgb * 1.3 + 0.10, 1.0) * step(length(q), 8.5) * far.air.sun.z;
}
fn moon(q: vec2f) -> vec4f {
  let dark = length(q - vec2f(6.5, -3.0)) < 7.6;
  let sea = vnoise(q * 0.35 + 3.0) > 0.62;
  let lit = select(vec3f(0.86, 0.89, 0.97), vec3f(0.66, 0.70, 0.82), sea);
  return vec4f(select(lit, vec3f(0.050, 0.062, 0.095), dark), 1.0) * step(length(q), 9.0) * far.air.moon.z;
}
fn disc(t: vec2f, of_sun: bool) -> vec4f {
  if (max(abs(t.x), abs(t.y)) > 12.0) { return vec4f(0.0); }
  let c = floor(t - 0.5) + 0.5;
  let e = crisp(t) - c;
  var s: array<vec4f, 4>;
  for (var k = 0; k < 4; k++) {
    let q = c + vec2f(f32(k & 1), f32(k >> 1));
    if (of_sun) { s[k] = sun(q); } else { s[k] = moon(q); }
  }
  return mix(mix(s[0], s[1], e.x), mix(s[2], s[3], e.x), e.y);
}
// Over hot ground the air trembles: what lies near the horizon wavers by about an art pixel.
fn hot(art: vec2f) -> vec2f {
  let k = g.moment.x * exp(-abs(far.air.beam.w - 2.0 - art.y) / 20.0);
  if (k < 0.02) { return art; }
  let wave = 0.9 * sin(art.y * 0.9 + g.time * 3.1 + 2.5 * sin(art.x * 0.045 + g.time * 0.7))
           + 0.6 * sin(art.y * 0.37 - g.time * 1.9 + art.x * 0.02);
  return art + vec2f(wave, 0.45 * sin(art.x * 0.11 + g.time * 2.3)) * k;
}
// What lies far behind a place of the picture: from the nearest layer to the farthest, until nothing more
// comes through.
fn far_at(art: vec2f, deep: bool) -> vec3f {
  var c = vec3f(0.0); var open = 1.0;
  let open_n = i32(far.open_n);
  var i = select(0, open_n, deep);
  let end = select(open_n, i32(far.all_n), deep);
  while (i < end && open > 0.004) {
    if (far.lays[i].kind == f32(DOME)) {
      let s = disc(art - far.air.sun.xy, true) + disc(art - far.air.moon.xy, false);
      c += open * s.rgb; open *= 1.0 - s.a;
    }
    var s = layer_at(i, art);
    if (far.lays[i].pair > 0.5) { i++; s += layer_at(i, art); }
    c += open * s.rgb; open *= 1.0 - min(s.a, 1.0);
    i++;
  }
  return c;
}

@fragment fn fs_bright(f: F) -> @location(0) vec4f {
  let t = textureSampleLevel(thru, samp, f.uv, 0.0);
  let c = min(tent(src, f.uv) + t.rgb * far_at(f.uv * g.res - g.sub, t.a > 0.5), vec3f(6.0));
  let b = max(c.r, max(c.g, c.b));
  return vec4f(c * smoothstep(0.55, 1.6, b), 1.0);
}
@fragment fn fs_down(f: F) -> @location(0) vec4f { return vec4f(tent(src, f.uv), 1.0); }

fn tone(x: vec3f) -> vec3f {
  // Keep mid-tones and saturation; roll off only the brightest light.
  let c = x * 1.05;
  let k = vec3f(0.55);
  return select(k + (1.0 - k) * (1.0 - exp(-(c - k) / (1.0 - k))), c, c <= k);
}
@fragment fn fs_final(f: F) -> @location(0) vec4f {
  let art = f.pos.xy / g.zoom + g.sub;
  let uv = art / g.res;
  let at = clamp(vec2i(floor(art)), vec2i(0), vec2i(g.res) - 1);
  var c = textureLoad(src, at, 0).rgb;
  let t = textureLoad(thru, at, 0);
  if (max(t.r, max(t.g, t.b)) > 0.004) {
    let deep = t.a > 0.5;
    c += t.rgb * far_at(select(hot(f.pos.xy / g.zoom), f.pos.xy / g.zoom, deep), deep);
  }
  c += tent(b0, uv) * 0.20 + tent(b1, uv) * 0.24 + tent(b2, uv) * 0.26 + tent(b3, uv) * 0.26;
  let mid = f.uv - 0.5;
  // Darker towards the corners, most of all below the ground.
  let vig = 1.0 - dot(mid, mid) * mix(0.45, 0.85, g.hue.w);
  c *= vig;
  c = tone(c);
  // The Hush drains colour from the edges inwards.
  let grey = vec3f(lum(c)) * vec3f(0.92, 0.93, 1.06);
  c = mix(c, grey, clamp(g.hush * (0.75 + dot(mid, mid) * 1.6), 0.0, 1.0));
  c = mix(c, vec3f(0.55, 0.02, 0.04), clamp(g.hurt * smoothstep(0.10, 0.55, dot(mid, mid)) * 0.75, 0.0, 0.6));
  c = mix(c, vec3f(1.0, 0.95, 0.82), clamp(g.flash, 0.0, 1.0));
  c = mix(c, vec3f(0.0), g.fade);
  c += (hash(f.pos.xy + g.time) - 0.5) * 0.006;
  return vec4f(c, 1.0);
}
