struct Thing {
  @location(0) pos: vec3<f32>, @location(1) normal: vec4<f32>, @location(2) color: vec4<f32>, @location(3) joint: vec4<f32>,
  @location(4) at: vec4<f32>, @location(5) rot: vec4<f32>, @location(6) tint: vec4<f32>, @location(7) anim: vec4<u32>, @location(8) extra: vec4<f32>,
};
struct ThingV {
  @builtin(position) clip: vec4<f32>, @location(0) @interpolate(perspective, centroid) pos: vec3<f32>, @location(1) @interpolate(perspective, centroid) n: vec3<f32>, @location(2) @interpolate(perspective, centroid) color: vec3<f32>, @location(3) @interpolate(perspective, centroid) local: vec3<f32>,
  @location(4) tint: vec4<f32>, @location(5) @interpolate(flat) kind: vec4<u32>, @location(6) extra: vec4<f32>,
};
const STAND = 0u; const WALK = 1u; const RUN = 2u; const CARRY = 3u; const CHOP = 4u; const DIG = 5u; const HAMMER = 6u; const HOE = 7u; const FISH = 8u;
const TALK = 9u; const PRAY = 10u; const FIGHT = 11u; const SHOOT = 12u; const SAIL = 13u; const FALL = 14u; const GRAZE = 15u; const LIE = 16u; const SWIM = 17u;

/// Angle of an arm; `side` is 1 for the left one.
fn arm(act: u32, ph: f32, side: f32) -> f32 {
  let s = sin(ph);
  switch act {
    case 1u: { return -0.50 * s * side; }
    case 2u: { return 0.35 - 0.95 * s * side; }
    case 3u: { return select(2.15, 0.2 - 0.3 * s, side > 0.0); }
    case 4u: { return 1.55 + 0.95 * s; }
    case 5u: { return 0.95 + 0.40 * s; }
    case 6u: { return select(1.35 + 0.80 * s, 0.75, side > 0.0); }
    case 7u: { return 1.05 + 0.50 * s; }
    case 8u: { return 0.55 + 0.05 * s; }
    case 9u: { return select(0.75 + 0.45 * s, 0.15 + 0.2 * cos(ph * 0.7), side > 0.0); }
    case 10u: { return 2.35 + 0.12 * s; }
    case 11u: { return select(1.45 + 1.05 * s, 1.15, side > 0.0); }
    case 12u: { return 1.50; }
    case 13u: { return 0.85 + 0.45 * s; }
    case 17u: { return -ph + select(3.14159, 0.0, side > 0.0); }
    default: { return 0.05 * s * side; }
  }
}
/// Angle of what the right hand holds.
fn tool(act: u32, ph: f32, bone: u32) -> f32 {
  let s = sin(ph);
  if (bone == 11u) { return select(0.95, -0.12, act == SHOOT || act == FIGHT); }
  if (bone == 10u || bone == 14u) { return -0.05; }
  if (bone == 12u) { return 0.0; }
  switch act {
    case 4u: { return -0.75 + 1.05 * s; }
    case 5u: { return -2.55 + 0.30 * s; }
    case 6u: { return -0.70 + 0.90 * s; }
    case 7u: { return -1.75 + 0.55 * s; }
    case 11u: { return -0.70 + 0.95 * s; }
    default: { return -0.22; }
  }
}
fn turn(v: vec3<f32>, a: f32) -> vec3<f32> { let c = cos(a); let s = sin(a); return vec3(v.x * c - v.y * s, v.x * s + v.y * c, v.z); }

struct Posed { p: vec3<f32>, n: vec3<f32>, seen: bool };
fn pose(v: Thing) -> Posed {
  let bone = u32(round(v.normal.w * 127.0));
  let act = v.anim.x; let ph = v.rot.w;
  let j = v.joint.xyz * (127.0 / 60.0);
  var o = Posed(v.pos, v.normal.xyz, true);
  let s = sin(ph);
  if (bone == 0u) { if (act == WALK || act == RUN || act == CARRY) { o.p.y += abs(cos(ph)) * 0.012; } }
  else if (bone == 1u) { o.p = j + turn(v.pos - j, -0.06 + 0.05 * sin(ph * 0.5)); }
  else if (bone <= 3u) { let a = arm(act, ph, select(-1.0, 1.0, bone == 2u)); o.p = j + turn(v.pos - j, a); o.n = turn(o.n, a); }
  else if (bone <= 5u) { let side = select(-1.0, 1.0, bone == 4u); var a = 0.0; if (act == WALK || act == CARRY) { a = 0.52 * s * side; } else if (act == RUN) { a = 0.92 * s * side; } else if (act == FIGHT || act == CHOP || act == HOE || act == DIG) { a = 0.28 * side; } else if (act == SAIL) { a = 1.2; } else if (act == SWIM) { a = 0.24 * sin(ph * 2.0) * side; } o.p = j + turn(v.pos - j, a); o.n = turn(o.n, a); }
  else if (bone <= 14u) {
    o.seen = bone == v.anim.y;
    if (bone != 13u) {
      let shoulder = vec3(j.x - 0.02, j.y * 1.88, j.z);
      let a = arm(act, ph, -1.0); let b = tool(act, ph, bone);
      o.p = shoulder + turn(j - shoulder, a) + turn(v.pos - j, b); o.n = turn(o.n, b);
    }
  }
  else if (bone == 16u) { let d = v.pos - j; let c = cos(ph); let q = sin(ph); o.p = j + vec3(d.x, d.y * c - d.z * q, d.y * q + d.z * c); o.n = vec3(o.n.x, o.n.y * c - o.n.z * q, o.n.y * q + o.n.z * c); }
  else if (bone <= 20u) { let side = select(-1.0, 1.0, bone == 17u || bone == 20u); var a = 0.0; if (act == WALK) { a = 0.45 * s * side; } else if (act == RUN) { a = 0.85 * s * side; } o.p = j + turn(v.pos - j, a); }
  else if (bone == 22u) { let a = -f32(v.anim.y) / 256.0 * 6.2831853; o.p = j + turn(v.pos - j, a); o.n = turn(o.n, a); }
  else if (bone == 23u) { let a = -f32(v.anim.y) / 256.0 * 6.2831853; o.p += vec3(cos(a), sin(a), 0.0) * 0.055; }
  else if (bone == 21u) { var a = 0.06 * sin(ph * 0.6); if (act == GRAZE) { a = -1.15 + 0.07 * s; } else if (act == RUN) { a = -0.18 + 0.08 * s; } o.p = j + turn(v.pos - j, a); o.n = turn(o.n, a); }
  // The dead and the sleeping lie on their backs.
  if (act == FALL || act == LIE) { o.p = vec3(-o.p.y + 0.2, o.p.x + 0.07, o.p.z); o.n = vec3(-o.n.y, o.n.x, o.n.z); }
  // A swimmer lies on the chest, with the head out of the water and the legs a little lower.
  if (act == SWIM) { let s = sin(1.22); let c = cos(1.22); o.p = vec3(o.p.x * c + o.p.y * s - 0.20, o.p.y * c - o.p.x * s - 0.07, o.p.z); o.n = vec3(o.n.x * c + o.n.y * s, o.n.y * c - o.n.x * s, o.n.z); }
  return o;
}
fn thing(v: Thing) -> ThingV {
  var q = pose(v);
  let mat = u32(round(v.color.a * 255.0));
  if (mat == 3u || mat == 8u || mat == 15u) {
    // Wind bends the crowns.
    let w = length(g.wind.xy); let ph = g.eye.w * (1.1 + w * 3.0) + v.at.x * 0.55 + v.at.z * 0.35;
    let k = (0.012 + w * 0.22) * v.pos.y * v.pos.y;
    q.p += vec3(sin(ph), 0.0, cos(ph * 0.83)) * k + vec3(sin(ph * 3.1 + v.pos.x * 9.0), 0.0, cos(ph * 2.7 + v.pos.z * 9.0)) * k * 0.25;
  }
  // What is being built ends at a line, and a part that is above it has not been begun.
  let line = v.rot.z / v.at.w;
  let begun = v.joint.w * (127.0 / 16.0) < line;
  q.p.y = min(q.p.y, line);
  // A piece of a wall is stretched along its heading and leans with the ground: its phase says how steeply.
  var long = 1.0;
  if ((v.anim.w & 64u) != 0u) { long = max(length(v.rot.xy), 0.001); q.p.y += q.p.x * v.rot.w; q.p.x *= long; }
  let c = v.rot.x / long; let s = v.rot.y / long;
  let l = q.p * v.at.w;
  var o: ThingV;
  o.pos = v.at.xyz + vec3(l.x * c - l.z * s, l.y, l.x * s + l.z * c);
  if (!q.seen || !begun) { o.pos = v.at.xyz; }
  o.n = vec3(q.n.x * c - q.n.z * s, q.n.y, q.n.x * s + q.n.z * c);
  o.color = v.color.rgb; o.local = v.pos; o.tint = v.tint; o.extra = v.extra;
  o.kind = vec4(mat, v.anim.w, v.anim.z, v.anim.x);
  return o;
}
@vertex fn thing_vs(v: Thing) -> ThingV { var o = thing(v); o.clip = g.vp * vec4(o.pos, 1.0); return o; }
@vertex fn thing_shadow(v: Thing) -> @builtin(position) vec4<f32> {
  let t = thing(v);
  // Leaves that have fallen throw no shadow. The crown shrinks to nothing, and that of the branches is left; from afar there
  // are none, and a smaller crown stands for them.
  let bare = select(0.0, g.sun_col.w * mix(1.0, 0.45, v.extra.w), t.kind.x == 3u);
  return g.lvp * vec4(mix(t.pos, v.at.xyz + vec3(0.0, 0.9 * v.at.w, 0.0), bare), 1.0);
}

/// Courses of tiles, thatch, masonry and boards, or grass, drawn over the plain colour when they are large enough to see.
fn weave(mat: u32, l: vec3<f32>, seed: f32) -> f32 {
  let ln = abs(unit(cross(dpdx(l), dpdy(l))));
  let u = select(l.x, l.z, ln.x > ln.z);
  // Length along a slope, so that courses keep their width on steep roofs and on shallow ones. A flat one has no height to count.
  let v = select(l.y / max(sqrt(max(1.0 - ln.y * ln.y, 0.0)), 0.25), l.z, ln.y > 0.97);
  let px = max(length(vec2(dpdx(v), dpdy(v))), length(vec2(dpdx(u), dpdy(u))));
  if (mat == 10u) {
    let a = textureSample(t_noise, s_rep, vec2(u * 1.7 + seed, v * 0.16)).r; let b = fract(v * 3.2 + textureSample(t_noise, s_rep, vec2(u * 0.35, seed)).g * 0.7);
    return mix(1.0, (0.62 + 0.76 * a) * (0.80 + 0.20 * sm(0.0, 0.35, b)), sm(0.09, 0.02, px));
  }
  if (mat == 14u) {
    let a = textureSample(t_noise, s_rep, vec2(u, v) * 0.9 + seed).r; let b = textureSample(t_noise, s_rep, vec2(u * 2.7, v * 1.8) + seed * 3.0).r;
    return mix(1.0, 0.50 + 0.55 * a + 0.50 * b, sm(0.10, 0.02, px));
  }
  var size = vec2(8.5, 6.5); var gap = 0.80; var joint = 0.55; var spread = 0.30;
  if (mat == 12u) { size = vec2(3.6, 6.2); gap = 0.88; joint = 0.70; spread = 0.26; }
  if (mat == 13u) { size = vec2(7.0, 0.0); gap = 0.86; joint = 0.60; spread = 0.24; }
  let row = floor(v * size.y);
  let q = vec2(u * size.x + select(0.0, 0.5, (i32(row) & 1) == 1) + seed * 3.0, v * size.y);
  let h = hash(vec2(floor(q.x), row) + seed * 17.0);
  let side = sm(gap, 1.0, abs(fract(q.x) - 0.5) * 2.0);
  let under = select(sm(0.30, 0.0, fract(q.y)), sm(gap, 1.0, abs(fract(q.y) - 0.5) * 2.0), mat == 12u) * select(1.0, 0.0, mat == 13u);
  return mix(1.0, (1.0 - spread * 0.5 + spread * h) * (1.0 - (1.0 - joint) * max(side * select(0.45, 1.0, mat != 11u), under)), sm(0.075, 0.018, px));
}
fn srgb(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3(0.0)), vec3(2.2)); }

// Colour of somebody's clothes relative to the common cloth of their people: linen, madder, woad, moss, plain.
fn dye(seed: f32) -> vec3<f32> {
  let all = array<vec3<f32>, 7>(vec3(1.45, 1.75, 2.30), vec3(1.05, 0.46, 0.55), vec3(1.0, 1.0, 1.0), vec3(0.42, 0.78, 1.90), vec3(1.30, 1.45, 1.60), vec3(0.60, 0.98, 0.80), vec3(0.62, 0.60, 0.66));
  return all[((u32(seed * 255.0 + 0.5) * 7u) >> 4u) % 7u];
}
@fragment fn thing_fs(in: ThingV) -> @location(0) vec4<f32> {
  let mat = in.kind.x; let flags = in.kind.y;
  let seed = f32(in.kind.z) / 255.0; let two = in.extra.y;
  var n = unit(in.n);
  var col = srgb(in.color);
  var glow = vec3(0.0);
  var ao = 0.62 + 0.38 * sm(0.0, 0.5, in.local.y);
  let grain = textureSample(t_noise, s_rep, (in.local.xz + in.local.yy * vec2(0.7, 0.4)) / 2.1 + seed);
  let snow = in.tint.a;
  // The pattern of leaves lies on the side of the crown that faces it most: seen edge-on it would be drawn out into streaks.
  let lx = dpdx(in.local); let ly = dpdy(in.local);
  let side = abs(cross(lx, ly));
  let flat_y = side.y >= side.x && side.y >= side.z; let flat_x = side.x > side.z;
  let laid = select(select(in.local.xy, in.local.zy, flat_x), in.local.xz, flat_y);
  let laid_x = select(select(lx.xy, lx.zy, flat_x), lx.xz, flat_y);
  let laid_y = select(select(ly.xy, ly.zy, flat_x), ly.xz, flat_y);
  switch mat {
    case 1u: { col = srgb(in.tint.rgb) * (0.9 + grain.r * 0.2); }
    case 2u: {
      let on = f32(flags & 1u) * sm(two * 0.5, two * 0.5 + 0.12, g.right.w);
      let h = hash(floor(in.local.zy * 3.0) + seed * 91.0);
      glow = vec3(2.6, 1.35, 0.48) * on * select(0.25, 1.0, h > 0.28) * (0.75 + h * 0.5);
      col = mix(col, vec3(0.20, 0.27, 0.34), 0.35);
    }
    case 3u, 8u, 15u: {
      // Light falls through leaves: more of the sky gets to them than to a wall.
      ao = 0.80 + 0.54 * sm(0.15, 1.35, in.local.y);
      let leafy = select(0.0, 1.0, mat == 3u); let broad = mat != 8u;
      let fall = in.extra.z * leafy;
      var warm = mix(vec3(0.62, 0.36, 0.05), vec3(0.50, 0.13, 0.03), sm(0.35, 0.8, seed));
      warm = mix(warm, vec3(0.60, 0.48, 0.09), sm(0.75, 0.9, two));
      col *= (0.80 + 0.38 * two) * mix(vec3(1.0), vec3(1.12, 1.0, 0.72), seed * 0.6);
      col = mix(col, warm * (0.30 + dot(in.color, vec3(0.42))), sm(seed * 0.55, seed * 0.55 + 0.45, fall));
      // Bare branches in winter: leaves fall in clusters with ragged edges until only branches are left.
      let gaps = textureSampleGrad(t_noise, s_rep, laid / 0.9 + seed * vec2(3.7, 5.3), laid_x / 0.9, laid_y / 0.9);
      if (g.sun_col.w * leafy * mix(1.04, 0.62, in.extra.w) > sm(0.18, 0.82, gaps.a * 0.62 + gaps.r * 0.38)) { discard; }
      col = mix(col, vec3(0.16, 0.12, 0.085), g.sun_col.w * leafy * 0.8);
      let hang = vec2(in.local.x + in.local.y * 0.8, in.local.z + in.local.y * 0.6);
      let hang_x = vec2(lx.x + lx.y * 0.8, lx.z + lx.y * 0.6); let hang_y = vec2(ly.x + ly.y * 0.8, ly.z + ly.y * 0.6);
      let leafs = textureSampleGrad(t_noise, s_rep, select(hang, laid, broad) / 1.35 + seed, select(hang_x, laid_x, broad) / 1.35, select(hang_y, laid_y, broad) / 1.35);
      col *= 0.58 + 0.80 * leafs.r;
      col = mix(vec3(dot(col, vec3(0.30, 0.59, 0.11))), col, 0.86);
      // Ragged outline instead of a smooth ball.
      if (broad && dot(n, unit(g.eye.xyz - in.pos)) < 0.42 * leafs.a) { discard; }
      n = unit(n + (vec3(leafs.r, leafs.a, leafs.g) - 0.5) * 0.9);
    }
    case 4u: { glow = col * (1.1 + 2.4 * g.right.w) * (0.86 + 0.14 * sin(g.eye.w * 7.0 + in.pos.x * 3.0 + seed * 40.0)); }
    case 6u: { col *= dye(seed) * (0.78 + two * 0.44); }
    case 7u: { col *= mix(vec3(0.46, 0.40, 0.36), vec3(1.06, 1.02, 1.0), sm(0.0, 0.75, two)); if ((flags & 4u) != 0u) { col = mix(col, vec3(0.28, 0.36, 0.16), 0.55); } }
    case 9u: { col *= 0.45 + seed * 1.1; if ((flags & 32u) != 0u) { col = vec3(0.52, 0.51, 0.49); } }
    case 10u, 11u, 12u, 13u, 14u: { col *= weave(mat, in.local, seed) * (0.90 + 0.20 * grain.r); }
    default: { col *= 0.88 + 0.24 * grain.r; }
  }
  // Soot, and moss on what has been left to itself.
  col = mix(col, vec3(0.022, 0.019, 0.017), in.extra.x * (0.55 + 0.45 * grain.g));
  if ((flags & 2u) != 0u) { col = mix(col, vec3(0.085, 0.115, 0.035), sm(0.25, 0.8, n.y + grain.a * 0.7 - 0.25) * 0.75); }
  // A spruce holds as much snow near as far away, where fewer and steeper cones stand for its branches, and stays green
  // between it. Twigs without leaves hold little.
  let hold = select(0.0, mix(-0.15, -0.05, in.extra.w), mat == 8u);
  let bare = select(select(1.0, 0.62, mat == 15u), 1.0 - 0.7 * g.sun_col.w, mat == 3u);
  if (mat != 2u && mat != 4u) { col = mix(col, vec3(0.86, 0.90, 0.95), snow * bare * sm(0.30, 0.72, n.y + grain.r * 0.25 - 0.1 + hold)); }
  // Lamps shine from the side: they light walls more than roofs, but also what lies low, like the boards of a platform.
  var c = lit(col, n, in.pos, ao, 1.0 - 0.72 * sm(0.05, 0.75, n.y) * sm(0.15, 0.55, in.local.y), snow);
  let v = normalize(g.eye.xyz - in.pos);
  if (mat == 5u) { let h = normalize(v + g.sun.xyz); c += (g.sun_col.rgb * pow(max(dot(n, h), 0.0), 34.0) * 0.9 + g.sky.rgb * 0.25 * pw(1.0 - dot(n, v), 2.0)) * (0.5 + col); }
  if (mat == 3u || mat == 8u || mat == 15u) { c += col * g.sun_col.rgb * pow(max(dot(-v, g.sun.xyz), 0.0), 3.0) * 0.25; }
  if ((flags & 8u) != 0u) { glow += vec3(0.18, 0.50, 0.10) * (0.25 + 0.75 * g.right.w); }
  c += glow;
  let rim = pw(1.0 - max(dot(n, v), 0.0), 2.0);
  if ((flags & 16u) != 0u) { c += vec3(1.5, 1.05, 0.42) * (rim * 0.9 + 0.12); }
  return vec4(haze(c, in.pos), 1.0);
}

// Particles ---------------------------------------------------------------------------------------------------
struct Puff { @location(0) at: vec4<f32>, @location(1) col: vec4<f32>, @location(2) dir: vec4<f32>, @location(3) how: vec4<f32> };
struct PuffV { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) col: vec4<f32>, @location(2) @interpolate(flat) add: f32 };
@vertex fn puff_vs(@builtin(vertex_index) vi: u32, k: Puff) -> PuffV {
  let q = array<vec2<f32>, 6>(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0))[vi];
  let c = cos(k.how.x); let s = sin(k.how.x);
  let r = vec2(q.x * c - q.y * s, q.x * s + q.y * c) * k.at.w;
  var p = k.at.xyz;
  if (k.how.z < 0.5) { p += g.right.xyz * r.x + g.up.xyz * r.y; }
  else if (k.how.z < 1.5) { p += vec3(r.x, dot(r, k.dir.xz), r.y); }
  else { let d = k.dir.xyz; let side = normalize(cross(d, select(g.fwd.xyz, vec3(0.0, 1.0, 0.0), k.how.z > 2.5)) + vec3(1e-5, 0.0, 0.0)); p += side * q.x * k.at.w + d * q.y * k.at.w * k.dir.w; }
  let pic = u32(k.how.y);
  var o: PuffV;
  o.clip = g.vp * vec4(p, 1.0);
  // Upright puffs step towards the eye, so that the ground does not cut them in half.
  if (k.how.z < 0.5) { let q = g.vp * vec4(p - g.fwd.xyz * k.at.w * 0.75, 1.0); o.clip.z = max(q.z / q.w, 0.0) * o.clip.w; }
  o.uv = (vec2(f32(pic % 4u), f32(pic / 4u)) + vec2(q.x, -q.y) * 0.492 + 0.5) * 0.25;
  // A plain line has no picture: all of it is the middle of a glow.
  if (pic > 15u) { o.uv = vec2(0.125, 0.125); }
  o.col = k.col; o.add = k.how.w;
  return o;
}
@fragment fn puff_fs(in: PuffV) -> @location(0) vec4<f32> {
  let t = textureSample(t_sheet, s_lin, in.uv);
  let a = t.a * in.col.a;
  return vec4(in.col.rgb * t.rgb * a, a * (1.0 - in.add));
}

// The cabinet: cut sides of the world, its plinth and the table ----------------------------------------------
struct Solid { @location(0) pos: vec3<f32>, @location(1) n: vec3<f32>, @location(2) kind: vec4<f32> };
struct SolidV { @builtin(position) clip: vec4<f32>, @location(0) @interpolate(perspective, centroid) pos: vec3<f32>, @location(1) @interpolate(perspective, centroid) n: vec3<f32>, @location(2) @interpolate(perspective, centroid) kind: vec4<f32> };
@vertex fn solid_vs(v: Solid) -> SolidV { return SolidV(g.vp * vec4(v.pos, 1.0), v.pos, v.n, v.kind); }
@fragment fn solid_fs(in: SolidV) -> @location(0) vec4<f32> {
  let along = dot(in.pos, vec3(in.n.z, 0.0, in.n.x));
  var col: vec3<f32>; var ao = 1.0; var gloss = 0.0;
  let k = u32(in.kind.x + 0.5);
  let a = textureSample(t_noise, s_rep, vec2(along / 23.0, in.pos.y / 7.0));
  let b = textureSample(t_noise, s_rep, vec2(along / 90.0, in.pos.y / 60.0 + 0.3));
  if (k == 0u) {
    // Strata: turf, soil, clay, gravel, bedrock.
    let d = in.kind.y + (b.g - 0.5) * 2.4 + (a.r - 0.5) * 0.35;
    col = vec3(0.115, 0.075, 0.040);
    col = mix(col, vec3(0.235, 0.140, 0.070), sm(0.7, 1.2, d));
    col = mix(col, vec3(0.330, 0.245, 0.150), sm(2.6, 3.0, d));
    col = mix(col, vec3(0.180, 0.160, 0.145), sm(4.6, 5.0, d));
    col = mix(col, vec3(0.105, 0.100, 0.105), sm(7.2, 7.7, d));
    let band = sin(d * 7.0 + a.g * 3.0) * 0.10 + sm(0.72, 0.85, a.b) * 0.25;
    col *= 0.86 + a.r * 0.35 + band;
    if (in.kind.z > 0.5) { col *= 0.72; }
  } else if (k == 1u) {
    // Water behind glass.
    let d = in.kind.y;
    col = mix(g.pal[17].rgb * 0.85, g.pal[18].rgb * 0.75, sm(0.0, 5.5, d));
    col += vec3(0.20, 0.30, 0.30) * sm(0.14, 0.0, d) + vec3(0.02, 0.05, 0.05) * a.g;
    gloss = 0.5;
  } else if (k == 2u) {
    // Dark walnut.
    let u = in.kind.yz;
    let ring = textureSample(t_noise, s_rep, vec2(u.x / 160.0, u.y / 9.0));
    let fibre = textureSample(t_noise, s_rep, vec2(u.x / 60.0, u.y / 1.6));
    col = mix(vec3(0.060, 0.030, 0.016), vec3(0.150, 0.080, 0.042), ring.g * 0.75 + fibre.r * 0.35);
    gloss = 0.7;
  } else if (k == 3u) {
    col = vec3(0.52, 0.36, 0.13) * (0.8 + 0.3 * a.r); gloss = 2.2;
  } else {
    // Table top fading into the dark of the room.
    let c = in.pos.xz - g.map.xy * 0.5;
    let far = length(c / g.map.xy);
    let u = vec2(in.pos.x, in.pos.z);
    let ring = textureSample(t_noise, s_rep, vec2(u.x / 420.0, u.y / 46.0));
    let fibre = textureSample(t_noise, s_rep, vec2(u.x / 130.0, u.y / 7.0));
    col = mix(vec3(0.030, 0.019, 0.013), vec3(0.066, 0.040, 0.025), ring.g * 0.7 + fibre.r * 0.4);
    let e = abs(c) - g.map.xy * 0.5 - 14.0;
    ao = 0.30 + 0.70 * sm(0.0, 60.0, max(e.x, e.y));
    col *= ao * exp(-far * far * 1.15);
    gloss = 0.35;
  }
  // The room is lit by its own lamp, so the cabinet does not go black at night. It is turned down then, most of all over the
  // cut sides, or the sea would glow under a dark world.
  let dim = 1.0 - g.right.w * select(select(0.35, 0.62, k == 0u), 0.80, k == 1u);
  let lamp = normalize(vec3(-0.35, 0.80, 0.55));
  let v = normalize(g.eye.xyz - in.pos);
  let room = dim * vec3(1.0, 0.86, 0.68) * (0.30 + 0.95 * max(dot(in.n, lamp), 0.0));
  let day = (g.sun_col.rgb * max(dot(in.n, g.sun.xyz), 0.0) * 0.35 + g.sky.rgb * 0.6);
  var c = col * (room + day) + vec3(1.0, 0.85, 0.65) * pow(max(dot(in.n, normalize(v + lamp)), 0.0), 40.0) * gloss * 0.05;
  if (k == 1u) { c = c * 0.9 + col * 0.35 * dim; }
  return vec4(c, 1.0);
}
