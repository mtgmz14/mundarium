@group(0) @binding(0) var t_src: texture_2d<f32>;
@group(0) @binding(1) var s_src: sampler;
@group(0) @binding(2) var t_add: texture_2d<f32>;
struct Look { texel: vec4<f32>, grade: vec4<f32> };  // 1/size, bloom, vignette | exposure, saturation, contrast, time
@group(0) @binding(3) var<uniform> k: Look;
struct ScreenV { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn screen_vs(@builtin(vertex_index) vi: u32) -> ScreenV { let p = vec2(f32((vi << 1u) & 2u), f32(vi & 2u)); return ScreenV(vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p); }
fn px(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(t_src, s_src, uv, 0.0).rgb; }
@fragment fn bright_fs(in: ScreenV) -> @location(0) vec4<f32> {
  let t = k.texel.xy;
  var c = (px(in.uv + t * vec2(-0.5, -0.5)) + px(in.uv + t * vec2(0.5, -0.5)) + px(in.uv + t * vec2(-0.5, 0.5)) + px(in.uv + t * vec2(0.5, 0.5))) * 0.25;
  c = min(c, vec3(24.0));
  let l = max(c.r, max(c.g, c.b));
  return vec4(c * smoothstep(3.2, 6.5, l), 1.0);
}
@fragment fn down_fs(in: ScreenV) -> @location(0) vec4<f32> {
  let t = k.texel.xy;
  let c = px(in.uv) * 4.0 + px(in.uv - t) + px(in.uv + t) + px(in.uv + vec2(t.x, -t.y)) + px(in.uv + vec2(-t.x, t.y));
  return vec4(c / 8.0, 1.0);
}
@fragment fn up_fs(in: ScreenV) -> @location(0) vec4<f32> {
  let t = k.texel.xy;
  var c = px(in.uv + vec2(-t.x * 2.0, 0.0)) + px(in.uv + vec2(t.x * 2.0, 0.0)) + px(in.uv + vec2(0.0, t.y * 2.0)) + px(in.uv + vec2(0.0, -t.y * 2.0));
  c += (px(in.uv + t) + px(in.uv - t) + px(in.uv + vec2(t.x, -t.y)) + px(in.uv + vec2(-t.x, t.y))) * 2.0;
  return vec4(c / 12.0, 1.0);
}
fn film(x: vec3<f32>) -> vec3<f32> { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3(0.0), vec3(1.0)); }
@fragment fn grade_fs(in: ScreenV) -> @location(0) vec4<f32> {
  var c = px(in.uv) + textureSampleLevel(t_add, s_src, in.uv, 0.0).rgb * k.texel.z;
  let q = (in.uv - 0.5) * vec2(1.0, 0.85);
  c *= 1.0 - k.texel.w * smoothstep(0.18, 0.62, dot(q, q) * 1.6);
  c = film(c * k.grade.x);
  c = pow(c, vec3(1.0 / 2.2));
  let l = dot(c, vec3(0.30, 0.59, 0.11));
  c = mix(vec3(l), c, k.grade.y);
  c = mix(c, c * c * (3.0 - 2.0 * c), k.grade.z);
  // One bit of noise hides banding in dark skies.
  let n = fract(sin(dot(in.clip.xy, vec2(12.9898, 78.233)) + k.grade.w) * 43758.547) - 0.5;
  return vec4(c + n / 255.0, 1.0);
}
