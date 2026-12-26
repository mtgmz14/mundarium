struct Globals {
  vp: mat4x4<f32>, inv: mat4x4<f32>, lvp: mat4x4<f32>,
  eye: vec4<f32>,      // position, time
  right: vec4<f32>,    // night
  up: vec4<f32>,       // season heat in degrees
  fwd: vec4<f32>,      // zoom 0..1
  sun: vec4<f32>,      // autumn
  sun_col: vec4<f32>,  // bare branches
  sky: vec4<f32>,      // ground mist
  low: vec4<f32>,      // units per pixel at the focus
  fog: vec4<f32>,      // density
  map: vec4<f32>,      // size, 1 / size
  wind: vec4<f32>,     // wind, drift of the sky
  veil: vec4<f32>,     // strength of the map laid over the land; for shadows of hills: width of the edge, lean of the ground, depth that counts as far
  opts: vec4<f32>,     // shadows, texel of the shadow map, detail, trees fade
  over: vec4<f32>,     // the map laid over the land shows countries
  pal: array<vec4<f32>, 20>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var s_lin: sampler;
@group(0) @binding(2) var s_rep: sampler;
@group(0) @binding(3) var s_cmp: sampler_comparison;
@group(0) @binding(4) var t_height: texture_2d<f32>;
@group(0) @binding(5) var t_wet: texture_2d<f32>;
@group(0) @binding(6) var t_norm: texture_2d<f32>;
@group(0) @binding(7) var t_m0: texture_2d<f32>;
@group(0) @binding(8) var t_m1: texture_2d<f32>;
@group(0) @binding(9) var t_m2: texture_2d<f32>;
@group(0) @binding(10) var t_cell: texture_2d<f32>;
@group(0) @binding(11) var t_road: texture_2d<f32>;
@group(0) @binding(12) var t_light: texture_2d<f32>;
@group(0) @binding(13) var t_noise: texture_2d<f32>;
@group(0) @binding(14) var t_wave: texture_2d<f32>;
@group(0) @binding(15) var t_sheet: texture_2d<f32>;
@group(0) @binding(16) var t_over: texture_2d<f32>;
@group(0) @binding(17) var t_cloud: texture_2d<f32>;
@group(1) @binding(0) var t_shadow: texture_depth_2d; // houses, trees, people
@group(1) @binding(1) var t_hills: texture_depth_2d;  // the land

fn sm(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn unit(v: vec3<f32>) -> vec3<f32> { return v / max(length(v), 1e-4); }
/// Powers of numbers that rounding may push a hair below zero.
fn pw(x: f32, k: f32) -> f32 { return pow(max(x, 0.0), k); }
fn hash(p: vec2<f32>) -> f32 { let q = fract(p * vec2(0.1031, 0.1030) + vec2(p.y, p.x) * 0.0973); let d = dot(q, q.yx + 33.33); return fract((q.x + q.y + d * 2.0) * d); }
fn fine_uv(p: vec2<f32>) -> vec2<f32> { return (p * 2.0 + 0.5) / (g.map.xy * 2.0 + 1.0); }

/// How much of a small square of the map of the hills lies in the light.
fn past(uv: vec2<f32>, z: f32) -> f32 {
  let d = 0.5 / vec2<f32>(textureDimensions(t_hills));
  return 0.25 * (textureSampleCompareLevel(t_hills, s_cmp, uv + d, z) + textureSampleCompareLevel(t_hills, s_cmp, uv - d, z)
    + textureSampleCompareLevel(t_hills, s_cmp, uv + vec2(d.x, -d.y), z) + textureSampleCompareLevel(t_hills, s_cmp, uv + vec2(-d.x, d.y), z));
}
/// Light that gets past the hills. The sun is no point: the farther away a ridge stands, the softer is the edge of its shadow.
fn hills(uv: vec2<f32>, z: f32) -> f32 {
  let all = past(uv, z);
  if (g.opts.z < 0.8) { return all; }
  // Is there anything far away between here and the sun, or right beside that line? The ground itself leans in the picture the
  // sun sees, so what is compared follows it.
  let side = vec2<f32>(textureDimensions(t_hills));
  let turn = mat2x2<f32>(-0.7374, 0.6755, -0.6755, -0.7374);
  let reach = g.veil.y * z;
  var way = vec2(1.0, 0.0);
  var found = 0.0;
  var away = 0.0;
  for (var i = 0; i < 12; i++) {
    let o = way * (sqrt((f32(i) + 0.5) / 12.0) * reach);
    way = turn * way;
    let gap = z + g.veil.z * o.y - textureLoad(t_hills, clamp(vec2<i32>((uv + o) * side), vec2(0), vec2<i32>(side) - 1), 0);
    if (gap > g.veil.w) { found += 1.0; away += gap; }
  }
  if (found < 0.5) { return all; }
  away /= found;
  let wide = away * g.veil.y;
  let z0 = z - clamp(away * 0.056, g.veil.w * 0.375, g.veil.w * 0.875);
  var light = 0.0;
  for (var i = 0; i < 24; i++) {
    let o = way * (sqrt((f32(i) + 0.5) / 24.0) * wide);
    way = turn * way;
    light += textureSampleCompareLevel(t_hills, s_cmp, uv + o, z0 + g.veil.z * o.y);
  }
  // What stands nearby keeps its sharp shadow.
  return light / 24.0 * (1.0 - max(past(uv, z - g.veil.w) - all, 0.0));
}
/// How much light gets past houses, trees and people that are nearer to the sun than `z`.
fn things(uv: vec2<f32>, z: f32) -> f32 {
  let dim = 1.1 / vec2<f32>(textureDimensions(t_shadow));
  var s = 0.0;
  for (var j = -1; j <= 1; j++) { for (var i = -1; i <= 1; i++) { s += textureSampleCompareLevel(t_shadow, s_cmp, uv + vec2(f32(i), f32(j)) * dim, z); } }
  return s / 9.0;
}
fn shadow(pos: vec3<f32>, n: vec3<f32>) -> f32 {
  if (g.opts.x < 0.5) { return 1.0; }
  let q = g.lvp * vec4(pos + n * g.opts.y * 1.6, 1.0);
  let uv = q.xy * vec2(0.5, -0.5) + 0.5;
  if (any(uv < vec2(0.005)) || any(uv > vec2(0.995)) || q.z > 1.0) { return 1.0; }
  var s = things(uv, q.z - 0.0009);
  // What stands far away, like a tree on a ridge, is too narrow for the breadth of the sun: its shadow fades out.
  if (s < 0.99) {
    let near = things(uv, q.z - g.veil.w * 1.8); let far = things(uv, q.z - g.veil.w * 4.0);
    s = 1.0 - max(near - s, 0.0) - 0.5 * max(far - near, 0.0);
  }
  if (s < 0.01) { return 0.0; }
  let h = g.lvp * vec4(pos + n * g.opts.y * 3.0, 1.0);
  return s * hills(h.xy * vec2(0.5, -0.5) + 0.5, h.z - 0.0009);
}
/// Shade of the clouds that drift between the sun and this place.
fn overcast(p: vec3<f32>) -> f32 {
  let q = p.xz + g.sun.xz / max(g.sun.y, 0.25) * 16.0;
  return 1.0 - 0.62 * textureSampleLevel(t_cloud, s_lin, q * g.map.zw, 0.0).r;
}
fn lamps(p: vec2<f32>) -> vec3<f32> { return textureSampleLevel(t_light, s_lin, p * g.map.zw, 0.0).rgb; }
// `lamp` is the share of the lamps' light that gets here: they hang low, so little of it reaches a roof. `white` tells how
// much snow lies around.
fn lit(albedo: vec3<f32>, n: vec3<f32>, pos: vec3<f32>, ao: f32, lamp: f32, white: f32) -> vec3<f32> {
  let sun = max(dot(n, g.sun.xyz), 0.0) * shadow(pos, n) * overcast(pos);
  let sky = mix(g.low.rgb, g.sky.rgb, n.y * 0.5 + 0.5) * ao;
  // Light bounced from sunlit ground fills the shaded sides, much more of it from snow.
  let bounce = g.sun_col.rgb * max(g.sun.y, 0.0) * 0.055 * (1.0 + 3.0 * white) * (1.0 - n.y * 0.6) * ao;
  return albedo * (g.sun_col.rgb * sun + sky + bounce + lamps(pos.xz) * ((0.55 + 0.45 * ao) * lamp));
}
fn haze(c: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
  let d = distance(pos, g.eye.xyz);
  let far = 1.0 - exp(-d * g.fog.w * 0.0011);
  // Morning mist gathers in the lowlands.
  let m = g.sky.w * exp(-max(pos.y, 0.0) * 0.55) * (0.35 + 0.65 * textureSampleLevel(t_noise, s_rep, pos.xz / 61.0 + g.wind.zw * 0.004, 2.0).g);
  return mix(c, g.fog.rgb, clamp(far + m, 0.0, 0.85));
}
