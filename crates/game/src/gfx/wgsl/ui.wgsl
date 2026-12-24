struct Screen { size: vec4<f32> };
@group(0) @binding(0) var<uniform> k: Screen;
@group(0) @binding(1) var t_mask: texture_2d<f32>;
@group(0) @binding(2) var t_image: texture_2d<f32>;
@group(0) @binding(3) var s_lin: sampler;
struct In { @location(0) rect: vec4<f32>, @location(1) uv: vec4<f32>, @location(2) col: vec4<f32>, @location(3) col2: vec4<f32>, @location(4) par: vec4<f32>, @location(5) clip: vec4<f32> };
struct Out { @builtin(position) pos: vec4<f32>, @location(0) p: vec2<f32>, @location(1) @interpolate(flat) rect: vec4<f32>, @location(2) @interpolate(flat) uv: vec4<f32>, @location(3) @interpolate(flat) col: vec4<f32>, @location(4) @interpolate(flat) col2: vec4<f32>, @location(5) @interpolate(flat) par: vec4<f32>, @location(6) @interpolate(flat) clip: vec4<f32> };
@vertex fn ui_vs(@builtin(vertex_index) i: u32, q: In) -> Out {
  let c = array<vec2<f32>, 6>(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0))[i];
  let lo = max(q.rect.xy - 1.0, q.clip.xy);
  let hi = max(min(q.rect.zw + 1.0, q.clip.zw), lo);
  let p = mix(lo, hi, c);
  var o: Out;
  o.pos = vec4(p.x / k.size.x * 2.0 - 1.0, 1.0 - p.y / k.size.y * 2.0, 0.0, 1.0);
  o.p = p; o.rect = q.rect; o.uv = q.uv; o.col = q.col; o.col2 = q.col2; o.par = q.par; o.clip = q.clip;
  return o;
}
fn boxed(p: vec2<f32>, r: vec4<f32>, rad: f32) -> f32 {
  let h = (r.zw - r.xy) * 0.5;
  let a = min(rad, min(h.x, h.y));
  let q = abs(p - (r.xy + r.zw) * 0.5) - h + a;
  return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - a;
}
@fragment fn ui_fs(o: Out) -> @location(0) vec4<f32> {
  let p = o.p;
  let kind = i32(o.par.z + 0.5);
  var c = mix(o.col, o.col2, clamp((p.y - o.rect.y) / max(o.rect.w - o.rect.y, 1.0), 0.0, 1.0));
  var cover = 0.0;
  if (kind == 0) { cover = clamp(0.5 - boxed(p, o.rect, o.par.x), 0.0, 1.0); }
  else if (kind == 1) { let d = boxed(p, o.rect, o.par.x); cover = clamp(0.5 - (abs(d + o.par.y * 0.5) - o.par.y * 0.5), 0.0, 1.0); }
  else if (kind == 2) {
    let q = floor(p - o.rect.xy);
    if (all(q >= vec2(0.0)) && all(q < o.uv.zw - o.uv.xy)) { cover = textureLoad(t_mask, vec2<i32>(o.uv.xy + q), 0).r; }
  }
  else if (kind == 3) {
    let n = o.uv.zw - o.uv.xy;
    let q = clamp((p - o.rect.xy) / (o.rect.zw - o.rect.xy) * n, vec2(0.5), n - 0.5);
    let t = textureSampleLevel(t_image, s_lin, (o.uv.xy + q) / vec2<f32>(textureDimensions(t_image)), 0.0);
    c = vec4(t.rgb * o.col.rgb, t.a * o.col.a);
    cover = clamp(0.5 - boxed(p, o.rect, o.par.x), 0.0, 1.0);
  }
  else if (kind == 4) {
    let d = o.uv.zw - o.uv.xy;
    let t = clamp(dot(p - o.uv.xy, d) / max(dot(d, d), 1e-6), 0.0, 1.0);
    c = mix(o.col, o.col2, t);
    cover = min(clamp(o.par.x - distance(p, o.uv.xy + d * t) + 0.5, 0.0, 1.0), o.par.x * 2.0);
  }
  else if (kind == 5) {
    let q = p - o.uv.xy;
    cover = clamp(0.5 - (abs(length(q) - o.par.x) - o.par.y), 0.0, 1.0);
    if (o.uv.w < 1.0) {
      let turn = fract(atan2(q.x, -q.y) / 6.2831853 - o.uv.z + 2.0);
      let per = o.par.x * 6.2831853;
      let e = select(-min(turn - o.uv.w, 1.0 - turn), min(turn, o.uv.w - turn), turn <= o.uv.w) * per;
      cover *= clamp(e + 0.5, 0.0, 1.0);
    }
  }
  else {
    let s = o.par.y;
    let d = boxed(p, vec4(o.rect.xy + s, o.rect.zw - s), o.par.x);
    let t = clamp(0.5 - d / (2.0 * s), 0.0, 1.0);
    cover = t * t * (3.0 - 2.0 * t);
    // Hidden by the box that casts it.
    if (all(p > o.uv.xy) && all(p < o.uv.zw)) { cover = 0.0; }
  }
  return vec4(c.rgb, c.a * cover);
}
