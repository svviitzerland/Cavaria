@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_n: texture_2d<f32>;

struct Inst {
  @location(0) rect: vec4f,   // centre x, y, width, height
  @location(1) uv: vec4f,     // atlas px: x, y, w, h (negative w flips)
  @location(2) color: vec4f,
  @location(3) misc: vec4f,   // rotation, added glow, additive strength, whiteness
};
struct V {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
  @location(1) @interpolate(flat) color: vec4f,
  @location(2) @interpolate(flat) misc: vec4f,
  @location(3) @interpolate(flat) flip: f32,
};
fn corner(i: u32) -> vec2f { return vec2f(f32(i & 1u), f32(i >> 1u)); }
fn lin(c: vec3f) -> vec3f { return pow(c, vec3f(2.2)); }

fn place(i: u32, s: Inst, origin: vec2f, size: vec2f) -> V {
  let c = corner(i);
  let local = (c - 0.5) * s.rect.zw;
  let cs = cos(s.misc.x); let sn = sin(s.misc.x);
  let p = s.rect.xy + vec2f(local.x * cs - local.y * sn, local.x * sn + local.y * cs) - origin;
  var v: V;
  v.pos = vec4f(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
  var u = c;
  if (s.uv.z < 0.0) { u.x = 1.0 - u.x; }
  // Stay inside the sprite's texels.
  v.uv = s.uv.xy + clamp(u * abs(s.uv.zw), vec2f(0.01), abs(s.uv.zw) - 0.01);
  v.color = s.color;
  v.misc = s.misc;
  v.flip = select(1.0, -1.0, s.uv.z < 0.0);
  return v;
}
@vertex fn vs_world(@builtin(vertex_index) i: u32, s: Inst) -> V { return place(i, s, g.cam, g.res); }
@vertex fn vs_ui(@builtin(vertex_index) i: u32, s: Inst) -> V { return place(i, s, vec2f(0.0), g.win); }

struct GBuf { @location(0) albedo: vec4f, @location(1) normal: vec4f };
@fragment fn fs_gbuf(v: V) -> GBuf {
  let t = textureLoad(atlas, vec2i(v.uv), 0);
  if (t.a < 0.5) { discard; }
  let n = textureLoad(atlas_n, vec2i(v.uv), 0);
  var d = (n.xy * 255.0 - 128.0) / 127.0;
  d.x *= v.flip;
  let cs = cos(v.misc.x); let sn = sin(v.misc.x);
  d = vec2f(d.x * cs - d.y * sn, d.x * sn + d.y * cs);
  var o: GBuf;
  o.albedo = vec4f(mix(t.rgb * lin(v.color.rgb), vec3f(1.0), v.misc.w), v.color.a);
  o.normal = vec4f(d * 0.5 + 0.5, n.z, clamp(n.w + v.misc.y, 0.0, 1.0));
  return o;
}
@fragment fn fs_add(v: V) -> @location(0) vec4f {
  let t = textureLoad(atlas, vec2i(v.uv), 0);
  return vec4f(lin(v.color.rgb) * t.a * v.color.a * v.misc.z, 0.0);
}
@fragment fn fs_ui(v: V) -> @location(0) vec4f {
  let t = textureLoad(atlas, vec2i(v.uv), 0);
  return vec4f(mix(t.rgb, vec3f(1.0), v.misc.w) * lin(v.color.rgb), t.a * v.color.a);
}
