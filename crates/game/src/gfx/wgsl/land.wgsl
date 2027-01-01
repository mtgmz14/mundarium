struct Patch { @location(0) at: vec4<u32> };  // first fine sample x, y, step, squares per side
struct LandV { @builtin(position) clip: vec4<f32>, @location(0) pos: vec3<f32> };

fn grid(vi: u32, k: Patch, wet: bool) -> vec3<f32> {
  let row = k.at.w + 3u;
  let i = i32(vi % row) - 1; let j = i32(vi / row) - 1;
  let n = i32(k.at.w);
  let last = vec2<i32>(textureDimensions(t_height)) - 1;
  let c = min(vec2<i32>(i32(k.at.x), i32(k.at.y)) + clamp(vec2(i, j), vec2(0), vec2(n)) * i32(k.at.z), last);
  // The outermost ring hangs down and hides cracks between levels of detail.
  let hem = !wet && ((i < 0 && c.x > 0) || (j < 0 && c.y > 0) || (i > n && c.x < last.x) || (j > n && c.y < last.y));
  let y = select(textureLoad(t_height, c, 0).r, textureLoad(t_wet, c, 0).r, wet);
  return vec3(f32(c.x) * 0.5, y - select(0.0, 0.35 + f32(k.at.z) * 0.5, hem), f32(c.y) * 0.5);
}
@vertex fn land_vs(@builtin(vertex_index) vi: u32, k: Patch) -> LandV { let p = grid(vi, k, false); return LandV(g.vp * vec4(p, 1.0), p); }
@vertex fn land_shadow(@builtin(vertex_index) vi: u32, k: Patch) -> @builtin(position) vec4<f32> { return g.lvp * vec4(grid(vi, k, false), 1.0); }
@vertex fn water_vs(@builtin(vertex_index) vi: u32, k: Patch) -> LandV { let p = grid(vi, k, true); return LandV(g.vp * vec4(p, 1.0), p); }

struct Soil { col: vec3<f32>, n: vec3<f32>, glow: vec3<f32>, gloss: f32, white: f32 };

fn soil(p: vec2<f32>, y: f32, n0: vec3<f32>, ao: f32) -> Soil {
  let big = textureSample(t_noise, s_rep, p / 83.0);
  let mid = textureSample(t_noise, s_rep, p / 13.0 + 0.37);
  let fin = textureSample(t_noise, s_rep, p / 2.9 + 0.71);
  let warp = (vec2(mid.g, mid.a) - 0.5) * 1.5 + (vec2(fin.g, fin.a) - 0.5) * 0.35;
  let uv = (p + warp) * g.map.zw;
  let a = textureSample(t_m0, s_lin, uv);
  let b = textureSample(t_m1, s_lin, uv);
  let c = textureSample(t_m2, s_lin, uv);
  let depth = textureSample(t_wet, s_lin, fine_uv(p)).g;
  let grain = fin.r - 0.5; let clump = mid.a - 0.5; let broad = big.g - 0.5;
  // Blades of grass, and grains of earth with little stones among them.
  let turf = textureSample(t_wave, s_rep, p / 1.9).ba - 0.5; let blade = turf.x; let speck = turf.y;

  var damp = sat(b.g + sm(-0.32, 0.05, depth) * 0.9);
  var col = mix(g.pal[0].rgb, g.pal[1].rgb, damp) * (1.0 + grain * 0.35 + speck * 0.75);
  // Sand lies in ripples, darker where the sea wets it.
  let sand = sm(0.30, 0.62, a.b + clump * 0.35);
  let ripple = sin((p.x * 0.6 + p.y + mid.g * 7.0) * 9.0) * 0.035 * sm(0.09, 0.02, g.low.w);
  col = mix(col, g.pal[5].rgb * (1.0 + grain * 0.16 + speck * 0.45 + broad * 0.22 + ripple) * (1.0 - 0.42 * sm(-0.22, 0.10, depth)), sand);
  // Grass, from parched to juicy, in patches.
  let grass = sm(0.16, 0.52, a.r + clump * 0.45 + grain * 0.22 + blade * 0.40);
  let green = mix(g.pal[3].rgb, g.pal[2].rgb, sat(a.g * 1.15 - 0.05 + broad * 0.50 + clump * 0.24));
  // Under water, whatever grew there has long since turned to dark silt.
  let drowned = sm(-0.02, 0.04, depth); let silt = vec3(0.082, 0.098, 0.060);
  col = mix(col, mix(green * (1.0 + grain * 0.36 + blade * 1.15 + clump * 0.30 + broad * 0.15), silt, drowned), grass * (1.0 - sand * 0.55));
  // Woods: litter below the trees, a closed canopy when seen from far away.
  let wood = sm(0.18, 0.75, b.r + clump * 0.35);
  let crown = 0.62 + 0.75 * fin.b * mid.r + (mid.b - 0.5) * 0.3;
  col = mix(col, mix(mix(g.pal[4].rgb * (1.0 + grain * 0.4 + (blade + speck) * 0.60), g.pal[10].rgb * crown, g.opts.w), silt, drowned), wood * mix(0.80, 0.92, g.opts.w));
  col *= 1.0 - 0.2 * drowned;
  // Rock shows its layers on slopes. The grain of a steep face is seen from the side it looks to, not from above.
  let rock = sm(0.34, 0.66, a.a + clump * 0.35 + grain * 0.2);
  let steep = sm(0.95, 0.80, n0.y);
  let turn = sm(0.40, 0.60, abs(n0.x) / (abs(n0.x) + abs(n0.z) + 0.001));
  let face_x = textureSample(t_noise, s_rep, vec2(p.y, y * 1.3) / 8.6 + 0.71); let face_z = textureSample(t_noise, s_rep, vec2(p.x, y * 1.3) / 8.6 + 0.71);
  let face = mix(fin, mix(face_z, face_x, turn), steep);
  let layer = sin(y * 2.4 + mid.b * 3.0 + broad * 9.0) * 0.5 + 0.5;
  let stone = mix(g.pal[7].rgb, g.pal[6].rgb, sat(0.34 + layer * 0.30 * steep + (face.g - 0.5) * 0.5 + broad * 0.6 + (mid.r - 0.5) * 0.6));
  col = mix(col, stone * (0.84 + 0.30 * face.a + speck * 0.45 * (1.0 - steep)) * (1.0 - 0.34 * sm(0.86, 0.99, face.b)), rock);
  col = mix(col, vec3(0.115, 0.108, 0.105) * (0.75 + fin.b * 0.6), sm(0.2, 0.7, c.a) * 0.85);

  // Fields: furrows follow the strip, every strip has its own crop.
  // Of the four nearest cells the strip with the greatest weight wins, which rounds the corners.
  let fp = p + warp * 0.10 - 0.5; let fi = vec2<i32>(floor(fp)); let ff = fract(fp);
  var ids = array<i32, 4>(); var crops = array<f32, 4>(); var ws = array<f32, 4>((1.0 - ff.x) * (1.0 - ff.y), ff.x * (1.0 - ff.y), (1.0 - ff.x) * ff.y, ff.x * ff.y);
  for (var i = 0; i < 4; i++) { let q = clamp(fi + vec2(i & 1, i >> 1u), vec2(0), vec2<i32>(g.map.xy) - 1); crops[i] = textureLoad(t_m2, q, 0).g; ids[i] = select(-1, i32(textureLoad(t_cell, q, 0).r * 255.0 + 0.5), crops[i] > 0.0); }
  var best = 0.0; var second = 0.0; var who = 0;
  for (var i = 0; i < 4; i++) { var sum = 0.0; for (var j = 0; j < 4; j++) { if (ids[j] == ids[i]) { sum += ws[j]; } } if (sum > best + 1e-4) { if (ids[i] != ids[who]) { second = best; } best = sum; who = i; } else if (ids[i] != ids[who]) { second = max(second, sum); } }
  let crop = crops[who];
  if (crop > 0.0) {
    let plot = u32(ids[who]);
    let ang = f32(plot & 7u) * 0.3927;
    let u = dot(p, vec2(cos(ang), sin(ang))) * 3.4 + mid.g * 0.6;
    let w = fwidth(u);
    let row = mix(0.5, abs(fract(u) - 0.5) * 2.0, sm(0.75, 0.25, w));
    let kind = (plot >> 3u) & 3u;
    var ripe = g.pal[14].rgb; var young = g.pal[13].rgb;
    if (kind == 2u) { ripe = vec3(0.50, 0.40, 0.13); young = young * vec3(0.75, 1.0, 0.95); }
    if (kind == 3u) { ripe = vec3(0.24, 0.27, 0.06); young = young * vec3(0.62, 0.86, 0.60); }
    // Pale straw, beaten down by the first frost.
    let pale = crop > 0.998;
    if (pale) { ripe = vec3(0.27, 0.215, 0.125); }
    let leaf = mix(young, ripe, sm(0.52, 0.92, crop + grain * 0.10));
    let cover = select(1.0, 0.62, pale) * sm(0.02, 0.45, crop) * (0.25 + 0.75 * sm(0.95 - crop * 0.95, 0.75 - crop * 0.7, row));
    var f = mix(g.pal[15].rgb * (0.80 + 0.30 * row + grain * 0.3 + speck * 0.90), leaf * (0.86 + 0.20 * (1.0 - row) + grain * 0.25 + clump * 0.12 + blade * 0.80), cover);
    // Balks between strips.
    f = mix(f, green * 0.78, sm(0.34, 0.12, best - second) * 0.80);
    // Nobody ploughs the water: along a bank the strip and its balk end where the ground gets wet.
    col = mix(col, f, 1.0 - sm(-0.10, 0.03, depth));
  }
  // Trodden earth and roads.
  let worn = sm(0.32, 0.72, c.r + clump * 0.55 + grain * 0.25);
  // Bare rock does not turn into mud, however many feet pass over it.
  col = mix(col, g.pal[11].rgb * (0.80 + grain * 0.35 + speck * 0.80 + clump * 0.2), worn * 0.88 * step(crop, 0.0) * (1.0 - rock * 0.75));
  let rd = textureSample(t_road, s_lin, (p + (vec2(fin.g, fin.a) - 0.5) * 0.10) * g.map.zw);
  // Under water nobody sees whether the ground was paved.
  // Broken stone under rails has 0, trodden earth 90, paving 190 or 255.
  let stones = sm(0.28, 0.08, rd.g); let paved = clamp((rd.g - 0.353) * 1.9, 0.0, 1.0);
  let way = sm(0.30, 0.62, rd.r + (grain * 0.5 + clump * 0.25) * (1.0 - paved * 0.7)) * (1.0 - sm(0.02, 0.16, depth));
  if (way > 0.0) {
    let ruts = 1.0 - 0.16 * sm(0.55, 0.75, rd.r) * sm(0.98, 0.80, rd.r);
    let dirt = g.pal[11].rgb * (0.92 + grain * 0.35 + speck * 0.80) * ruts;
    // Setts: rows of stones, each a little different, with dark joints.
    let cp = p * vec2(3.1, 3.9) + (vec2(mid.g, mid.a) - 0.5) * 1.2; let cr = floor(cp.y); let cu = cp.x + hash(vec2(cr, 3.7)) * 4.0;
    let cc = vec2(floor(cu), cr); let cd = abs(vec2(fract(cu), fract(cp.y)) - 0.5) * 2.0; let joint = sm(0.98, mix(0.86, 0.72, sm(0.006, 0.020, g.low.w)), max(cd.x, cd.y));
    let near = sm(0.075, 0.022, g.low.w);
    // Setts would slide down a steep slope. Steps are cut there instead, each at one height.
    let stairs = sm(0.85, 0.72, n0.y); let tread = y * 4.6 + (mid.g - 0.5) * 0.7;
    let stone = mix((0.72 + 0.42 * hash(cc)) * (0.42 + 0.58 * joint), (0.80 + 0.26 * hash(vec2(floor(tread), 5.3))) * (0.40 + 0.60 * sm(0.0, 0.30, fract(tread))), stairs);
    let sett = g.pal[12].rgb * mix(0.86, stone, near) * (0.96 + grain * 0.22 + speck * 0.45) * mix(vec3(1.0), vec3(1.05, 1.0, 0.90), hash(cc + 7.0));
    let kerb = 1.0 - 0.28 * sm(0.62, 0.42, rd.r) * paved;
    let one = mix(0.5, hash(floor(p * 12.0 + vec2(mid.g, mid.a))), near);
    // Oil and rust between the rails.
    let gravel = vec3(0.235, 0.208, 0.170) * (0.62 + 0.42 * one + grain * 0.55 + speck * 0.60) * (1.0 - 0.22 * sm(0.80, 1.0, rd.r));
    col = mix(col, mix(mix(dirt, sett * kerb, sm(0.35, 0.65, paved)), gravel, stones), way);
  }
  // Scars: burnt ground, poisoned ground.
  let burn = sm(0.10, 0.75, b.a + clump * 0.4 + grain * 0.25);
  col = mix(col, g.pal[9].rgb * (0.55 + 0.6 * fin.a), burn * 0.90);
  // Poison bleaches what grows and lies in pale streaks on what has burnt.
  let rad = sm(0.04, 0.55, c.b + clump * 0.2 * step(0.02, c.b));
  let streak = sm(0.10, 0.42, clump + grain * 0.5);
  col = mix(col, vec3(0.255, 0.235, 0.150) * (0.75 + 0.5 * fin.a + clump * 0.4), rad * mix(0.62, 0.10 + 0.30 * streak, burn));
  var glow = vec3(0.32, 0.62, 0.12) * rad * pow(fin.b, 3.0) * (0.03 + 0.30 * g.right.w);

  // Snow lies on what is flat and undisturbed.
  let cold = sm(1.2, -3.2, (b.b * 80.0 - 40.0) + g.up.w + clump * 4.5 + grain * 2.0);
  let snow = cold * sm(0.40, 0.80, n0.y + grain * 0.20 + clump * 0.12) * (1.0 - 0.55 * way) * (1.0 - 0.45 * worn) * (1.0 - 0.35 * wood * (1.0 - g.opts.w)) * sm(0.03, -0.12, depth);
  col = mix(col, g.pal[8].rgb * (0.94 + 0.10 * fin.a), snow);

  var out: Soil;
  // Small relief that only light can show.
  let bump = (1.0 - snow * 0.75) * sm(0.10, 0.015, g.low.w);
  let e = vec2(0.035, 0.0);
  let hx = textureSample(t_noise, s_rep, (p + e.xy) / 2.9 + 0.71).r - fin.r;
  let hz = textureSample(t_noise, s_rep, (p + e.yx) / 2.9 + 0.71).r - fin.r;
  let k = bump * (0.16 + rock * 0.26 * (1.0 - steep) + worn * 0.10 - way * paved * 0.06 + way * stones * 0.10);
  // The same for steep rock, along the face, mixed from the two sides it may be seen from.
  let dx = dpdx(vec3(p.x, y * 1.3, p.y)) / 8.6; let dy = dpdy(vec3(p.x, y * 1.3, p.y)) / 8.6;
  let rough = bump * rock * steep * 1.3;
  var tilt = vec2(0.0);
  if (rough > 0.01) {
    let low = (vec2(y) - n0.xz / n0.y * 0.12) * 1.3;
    if (turn < 0.99) { tilt += (1.0 - turn) * (vec2(textureSampleGrad(t_noise, s_rep, vec2(p.x + 0.12, low.x) / 8.6 + 0.71, dx.xy, dy.xy).a, textureSampleGrad(t_noise, s_rep, vec2(p.x, low.y) / 8.6 + 0.71, dx.xy, dy.xy).a) - face_z.a); }
    if (turn > 0.01) { tilt += turn * (vec2(textureSampleGrad(t_noise, s_rep, vec2(p.y, low.x) / 8.6 + 0.71, dx.zy, dy.zy).a, textureSampleGrad(t_noise, s_rep, vec2(p.y + 0.12, low.y) / 8.6 + 0.71, dx.zy, dy.zy).a) - face_x.a); }
  }
  out.n = normalize(n0 + vec3(-hx, 0.0, -hz) * k * 3.0 - vec3(tilt.x, 0.0, tilt.y) * rough);
  out.col = col * mix(1.0, 0.86 + 0.28 * fin.a, bump * 0.6);
  out.gloss = damp * 0.4 + snow * 0.15;
  out.white = cold;

  // Molten rock under a cracking crust.
  let lava = textureLoad(t_cell, clamp(vec2<i32>(p + warp * 0.8), vec2(0), vec2<i32>(g.map.xy) - 1), 0).a;
  if (lava > 0.0) {
    let flow = textureSample(t_noise, s_rep, p / 6.5 + vec2(g.eye.w * 0.012, g.eye.w * 0.007));
    let hot = sat(lava * 1.5 + (flow.b - 0.62) * 1.7);
    out.col = mix(out.col, vec3(0.030, 0.024, 0.022), sm(0.0, 0.10, lava));
    glow += vec3(5.2, 1.05, 0.10) * pow(hot, 2.2) * sm(0.0, 0.12, lava);
  }
  out.glow = glow;
  return out;
}
/// The map laid over the land. Countries have a line along their borders, dark in a light colour and light in a dark one, and dusk
/// lies on what belongs to nobody.
fn overlay(c: vec3<f32>, p: vec2<f32>, water: bool) -> vec3<f32> {
  let k = g.veil.x * select(1.0, 0.6, water);
  if (k <= 0.0) { return c; }
  let o = textureSampleLevel(t_over, s_lin, p * g.map.zw, 0.0);
  let lit = 0.25 + g.sky.rgb * 0.9 + g.sun_col.rgb * 0.22;
  let col = o.rgb * o.rgb;
  if (g.over.x < 0.5) { return mix(c, col * lit, o.a * k); }
  let inside = sm(0.46, 0.54, o.a);
  let line = min(inside * sm(0.67, 0.57, o.a) * 1.30 * k, 1.0);
  let ink = mix(col * 0.10, col * 0.5 + 0.28, sm(0.34, 0.24, dot(o.rgb, vec3(0.30, 0.59, 0.11))));
  let dusk = select((1.0 - inside) * 0.46 * k, 0.0, water);
  return mix(mix(c * (1.0 - dusk), col * lit, inside * 0.86 * k), ink * lit, line);
}
@fragment fn land_fs(in: LandV) -> @location(0) vec4<f32> {
  let p = in.pos.xz;
  let t = textureSample(t_norm, s_lin, fine_uv(p));
  let nx = t.r * 2.0 - 1.0; let nz = t.g * 2.0 - 1.0;
  let n0 = normalize(vec3(nx, sqrt(max(1.0 - nx * nx - nz * nz, 0.02)), nz));
  let s = soil(p, in.pos.y, n0, t.b);
  var c = lit(s.col, s.n, in.pos, t.b, 1.0, s.white) + s.glow;
  let v = normalize(g.eye.xyz - in.pos);
  let h = normalize(v + g.sun.xyz);
  c += g.sun_col.rgb * pow(max(dot(s.n, h), 0.0), 26.0) * s.gloss * 0.10;
  c = overlay(c, p, false);
  return vec4(haze(c, in.pos), 1.0);
}

/// Foam drawn out along the current and carried down with it: broad strands and thin threads in them. The pattern lies along
/// the nearest two of four directions: if it turned with every point, it would be torn wherever the river bends.
fn threads(p: vec2<f32>, v: vec2<f32>, t: f32) -> f32 {
  let l = max(dot(v, v), 1e-6);
  var sum = 0.0; var all = 1e-4;
  for (var i = 0; i < 4; i++) {
    let a = f32(i) * 0.7853982; let d = vec2(cos(a), sin(a));
    let along = dot(v, d);
    let w = max(along * along / l - 0.5, 0.0);
    let q = vec2((dot(p, d) - sign(along) * t * 1.1) * 0.18, dot(p, vec2(-d.y, d.x)));
    let k = textureSample(t_noise, s_rep, q / 5.65 + vec2(0.23, 0.37) * f32(i)) * 0.45 + textureSample(t_noise, s_rep, q / 1.9 + vec2(0.23, 0.37) * f32(i)) * 0.55;
    sum += w * (k.g * 0.6 + k.a * 0.4); all += w;
  }
  return sum / all;
}
@fragment fn water_fs(in: LandV) -> @location(0) vec4<f32> {
  let p = in.pos.xz;
  let w = textureSample(t_wet, s_lin, fine_uv(p));
  let t = g.eye.w;
  let mid = textureSample(t_noise, s_rep, p / 11.0 + 0.2);
  let run = length(w.ba);
  // The rim of a puddle follows every dent in the ground. A brook keeps to its bed, and what is shallow everywhere stays in
  // one piece.
  let deepest = textureSample(t_norm, s_lin, fine_uv(p)).a * 3.0;
  let pool = sm(0.70, 0.45, deepest) * sm(0.07, 0.02, run);
  let dents = sm(0.06, 0.36, max(deepest, w.g)) * 0.80 + 0.20;
  let d = w.g + (mid.r - 0.5) * 0.05 + ((mid.r - 0.5) * 0.22 * dents + (textureSample(t_noise, s_rep, p / 2.9).r - 0.5) * 0.07 * dents * dents - 0.03) * pool * sm(0.30, 0.05, w.g);
  if (d <= 0.0) { discard; }
  // Ripples travel with the current in rivers and with the wind on open water.
  let a0 = fract(t * 0.22); let a1 = fract(t * 0.22 + 0.5); let mixer = abs(a0 * 2.0 - 1.0);
  let dir = w.ba * 1.9;
  let r0 = textureSample(t_wave, s_rep, (p - dir * a0) / 4.2).rg; let r1 = textureSample(t_wave, s_rep, (p - dir * a1) / 4.2 + 0.43).rg;
  let sea0 = textureSample(t_wave, s_rep, p / 9.0 + vec2(t * 0.011, t * 0.016)).rg; let sea1 = textureSample(t_wave, s_rep, p / 5.3 + vec2(-t * 0.017, t * 0.009)).rg; let sea2 = textureSample(t_wave, s_rep, p / 37.0 + vec2(t * 0.004, -t * 0.003)).rg;
  let flat_ = mix(r0, r1, mixer) * 2.0 - 1.0;
  let open = (sea0 + sea1 + sea2 * 0.8) * 1.0 - 1.4;
  // A lake among the hills lies stiller than the sea.
  let inland = sm(0.03, 0.15, w.r);
  let calm = (0.35 + 0.65 * sm(0.1, 1.6, d)) * mix(1.0, 0.55, inland);
  let q = mix(open * 0.30 * calm, flat_ * 0.20, sm(0.04, 0.22, run));
  let n = normalize(vec3(-q.x, 1.0, -q.y));
  let v = normalize(g.eye.xyz - in.pos);
  let shade = shadow(in.pos, vec3(0.0, 1.0, 0.0)) * overcast(in.pos);

  let deep = sm(0.15, 5.5, d + (mid.g - 0.5) * 0.9);
  // The bed of a river shows only along the banks.
  let thick = 1.0 - exp(-(d + sm(0.02, 0.24, run) * sm(0.05, 0.40, d) * 1.6) * 1.35);
  // Beyond the shelf the floor drops away: darker water with slow, wide patches in it.
  let wide = textureSample(t_noise, s_rep, p / 83.0).g - 0.5;
  let abyss = sm(4.6, 12.5, d + wide * 8.0 + (mid.g - 0.5) * 1.6);
  var body = mix(mix(g.pal[17].rgb, g.pal[18].rgb, sqrt(deep)), vec3(0.0012, 0.0145, 0.052), abyss * 0.82) * (0.90 + dot(q, vec2(0.75, 0.45)) * 1.15);
  // Even there no two miles are alike: currents and clearer water run through it.
  let stream = textureSample(t_noise, s_rep, vec2(p.x + p.y * 0.35, p.y - p.x * 0.35) / 197.0 + 0.53);
  body *= 1.0 + ((stream.g - 0.5) * 1.05 + (stream.b - 0.5) * 0.40) * abyss;
  body = mix(body, vec3(0.040, 0.115, 0.120), sm(0.02, 0.24, run) * 0.60);
  body = mix(body, vec3(0.16, 0.20, 0.13), textureSample(t_m1, s_lin, p * g.map.zw).g * 0.30 * sm(0.03, 0.2, run + 0.03));
  let light = g.sun_col.rgb * max(g.sun.y, 0.0) * shade * 0.85 + g.sky.rgb * 0.95 + lamps(p) * 0.8;
  var col = body * light;
  let f = 0.03 + 0.97 * pw(1.0 - max(dot(n, v), 0.0), 5.0);
  col = mix(col, g.fog.rgb * 1.15 + g.sky.rgb * 0.5, sat(f * 1.35));
  let hv = normalize(v + g.sun.xyz);
  // The sun on the water: a soft sheen around the place where a mirror would show it, and in it small glints on the flanks of
  // the waves. From afar the glints are too small to be seen one by one and only the sheen is left. Lakes and rivers have less.
  let sheen = normalize(vec3(-q.x * 0.35, 1.0, -q.y * 0.35));
  let fleck = textureSample(t_noise, s_rep, p / 1.5 + vec2(-t * 0.031, t * 0.043)).g;
  let near = sm(0.16, 0.03, g.low.w);
  let mirror = pow(max(dot(sheen, hv), 0.0), 90.0) * 0.075 + pow(max(dot(n, hv), 0.0), 300.0) * mix(0.09, sm(0.52, 0.80, fleck) * 0.90, near);
  col += g.sun_col.rgb * shade * mirror * mix(mix(1.0, 0.55, inland), 0.40, sm(0.02, 0.15, run));
  // Glitter where small waves catch the light: around the place where a calm sea would show the sun.
  let sp = textureSample(t_noise, s_rep, p / 3.1 + vec2(t * 0.05, -t * 0.03)).r * textureSample(t_noise, s_rep, p / 2.3 - vec2(t * 0.04, t * 0.05)).r;
  col += (g.sun_col.rgb * shade * pw(hv.y, 14.0) + lamps(p) * 0.3) * sm(0.62, 0.86, sp) * 0.55 * sm(0.09, 0.02, g.low.w) * sm(0.3, 1.2, d);

  // Surf: lines of foam roll towards the shore.
  let lace = textureSample(t_noise, s_rep, p / 4.6 + vec2(t * 0.012, t * 0.010));
  let roll = fract(d * 1.05 + t * 0.085 + mid.g * 1.1);
  let line = sm(0.30, 0.02, roll) * sm(1.45, 0.25, d) * sm(0.02, 0.10, roll);
  let still = sm(0.02, 0.15, run);
  var foam = line * sm(0.30, 0.62, lace.b + lace.a * 0.45 - 0.15) * (1.0 - still);
  foam = max(foam, sm(0.13, 0.02, d + (lace.r - 0.5) * 0.14) * mix(0.80, 0.22, still));
  // It needs deeper water to come from. Near most shores of a sea there is some, a flooded meadow has none.
  foam *= sm(0.5, 0.7, deepest) * sm(1.2, 1.6, deepest / max(d, 0.05));
  // White water: thin threads carried by the current, long streaks where the river falls steeply.
  let w0 = textureSample(t_noise, s_rep, (p - dir * a0) / 2.7).b; let w1 = textureSample(t_noise, s_rep, (p - dir * a1) / 2.7 + 0.31).b;
  let thread = mix(w0, w1, mixer);
  foam = max(foam, sm(0.90 - 0.45 * sm(0.42, 1.1, run), 1.0, thread) * sm(0.18, 0.3, run) * 0.30 * sm(0.14, 0.04, g.low.w) * sm(1.0, 0.6, run));
  let rush = sm(0.44, 1.12, run) * sm(0.0, 0.10, d); let top = 0.80 - 0.32 * rush;
  foam = max(foam, sm(top - 0.10, top + 0.12, threads(p, w.ba, t)) * sqrt(rush) * 0.85);
  // White horses: thin crests across the wind. They come in patches, where a gust runs over the open sea.
  let blow = length(g.wind.xy); let ahead = g.wind.xy / max(blow, 0.001); let sea = vec2(dot(p, ahead), dot(p, vec2(-ahead.y, ahead.x)));
  let gust = sm(0.50, 0.78, textureSample(t_noise, s_rep, sea / vec2(31.0, 57.0) - vec2(t * 0.010, 0.0)).g);
  let crest = textureSample(t_noise, s_rep, sea / vec2(3.3, 8.9) - vec2(t * 0.030, 0.0)).b; let torn = textureSample(t_noise, s_rep, sea / vec2(5.9, 7.7) + vec2(0.31 - t * 0.022, 0.57)).a;
  foam = max(foam, sm(0.86, 0.99, crest) * sm(0.52, 0.80, torn) * gust * 0.34 * sm(2.0, 4.0, d) * sm(0.02, 0.10, blow) * sm(0.12, 0.03, g.low.w));
  var alpha = max(sat(thick * 1.12), f);
  let white = g.pal[19].rgb * (g.sun_col.rgb * max(g.sun.y, 0.15) * shade * 0.80 + g.sky.rgb + lamps(p));
  // Winter closes still water with ice.
  let temp = textureSample(t_m1, s_lin, p * g.map.zw).b * 80.0 - 40.0 + g.up.w;
  let floe = textureSample(t_noise, s_rep, p.yx / 67.0 + 0.4);
  // It grows from the banks, keeps a sharp rim and leaves the current open until the frost is hard.
  let frost = temp + floe.a * 2.6 + lace.a * 0.9 + min(d, 2.0) * 2.4 + run * 9.0 + sm(2.0, 7.0, d) * 5.0;
  let ice = sm(-1.2, -1.7, frost);
  let crack = sm(0.80, 0.97, mid.b) * 0.4 + sm(0.86, 0.98, lace.b) * 0.25 - sm(-2.6, -1.4, frost) * 0.35;
  col = mix(col, white * vec3(0.72, 0.84, 0.92) * (0.80 + 0.2 * lace.g - crack * 0.5), ice * 0.92);
  alpha = max(alpha, ice * 0.95);
  foam *= 1.0 - ice;
  col = mix(col, white, foam);
  alpha = max(alpha, foam) * sm(0.0, 0.045, d);
  col = overlay(col, p, true);
  return vec4(haze(col, in.pos), alpha);
}
