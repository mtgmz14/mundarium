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
  veil: vec4<f32>,     // strength of the map laid over the land
  opts: vec4<f32>,     // shadows, texel of the shadow map, detail, trees fade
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
@group(1) @binding(0) var t_shadow: texture_depth_2d;

fn sm(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn unit(v: vec3<f32>) -> vec3<f32> { return v / max(length(v), 1e-4); }
/// Powers of numbers that rounding may push a hair below zero.
fn pw(x: f32, k: f32) -> f32 { return pow(max(x, 0.0), k); }
fn hash(p: vec2<f32>) -> f32 { let q = fract(p * vec2(0.1031, 0.1030) + vec2(p.y, p.x) * 0.0973); let d = dot(q, q.yx + 33.33); return fract((q.x + q.y + d * 2.0) * d); }
fn fine_uv(p: vec2<f32>) -> vec2<f32> { return (p * 2.0 + 0.5) / (g.map.xy * 2.0 + 1.0); }

fn shadow(pos: vec3<f32>, n: vec3<f32>) -> f32 {
  if (g.opts.x < 0.5) { return 1.0; }
  let q = g.lvp * vec4(pos + n * g.opts.y * 1.6, 1.0);
  let uv = q.xy * vec2(0.5, -0.5) + 0.5;
  if (any(uv < vec2(0.005)) || any(uv > vec2(0.995)) || q.z > 1.0) { return 1.0; }
  let dim = 1.0 / vec2<f32>(textureDimensions(t_shadow));
  var s = 0.0;
  for (var j = -1; j <= 1; j++) { for (var i = -1; i <= 1; i++) { s += textureSampleCompareLevel(t_shadow, s_cmp, uv + vec2(f32(i), f32(j)) * dim * 1.1, q.z - 0.0009); } }
  return s / 9.0;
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
