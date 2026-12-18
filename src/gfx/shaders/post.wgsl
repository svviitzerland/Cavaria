@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var b0: texture_2d<f32>;
@group(0) @binding(4) var b1: texture_2d<f32>;
@group(0) @binding(5) var b2: texture_2d<f32>;
@group(0) @binding(6) var b3: texture_2d<f32>;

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
@fragment fn fs_bright(f: F) -> @location(0) vec4f {
  let c = min(tent(src, f.uv), vec3f(6.0));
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
  var c = textureLoad(src, clamp(vec2i(floor(art)), vec2i(0), vec2i(g.res) - 1), 0).rgb;
  c += tent(b0, uv) * 0.20 + tent(b1, uv) * 0.24 + tent(b2, uv) * 0.26 + tent(b3, uv) * 0.26;
  let mid = f.uv - 0.5;
  let vig = 1.0 - dot(mid, mid) * 0.85;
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
