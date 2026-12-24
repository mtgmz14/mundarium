//! The page of charts: how the peoples fared through the years, and what they died of.
use crate::stage::Stage;
use crate::story::{self, number, say, t};
use crate::ui::*;
use glam::vec2;
use mundarium_sim::culture::Culture;
use mundarium_sim::view::Records;

/// Upper end of an axis: a round number just above the largest value.
fn roof(v: f32) -> f32 { let v = v.max(4.0); let p = 10f32.powf(v.log10().floor()); [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0].iter().map(|k| k * p).find(|k| *k >= v).unwrap_or(10.0 * p) }

/// Frame of a chart with quiet lines and a scale. Returns the area for data.
fn frame(u: &mut Ui, q: Rect, title: &str, top: f32, span: (u32, u32), years: bool) -> Rect {
    u.write(rect(q.x, q.y, q.w, u.u(20.0)), Face::Bold, 14.0, IVORY, Align::Left, title);
    let r = rect(q.x + u.u(38.0), q.y + u.u(28.0), q.w - u.u(42.0), q.h - u.u(28.0) - if years { u.u(20.0) } else { u.u(6.0) });
    let hair = 1.0f32.max((u.k * 0.8).round());
    for i in 0..=2 {
        let y = (r.bottom() - r.h * i as f32 / 2.0).round();
        u.p.fill(rect(r.x, y, r.w, hair), 0.0, if i == 0 { rgb(0x55524a) } else { rgb(0x2e3038) });
        u.write(rect(q.x, y - u.u(8.0), u.u(32.0), u.u(16.0)), Face::Text, 11.0, MUTED, Align::Right, &number((top * i as f32 / 2.0).round() as u64));
    }
    if years {
        let y = rect(r.x, r.bottom() + u.u(4.0), r.w, u.u(16.0));
        u.write(y, Face::Text, 11.0, MUTED, Align::Left, &story::year(span.0 + 1));
        u.write(y, Face::Text, 11.0, MUTED, Align::Right, &story::year(span.1 + 1));
    }
    r
}

pub fn draw(u: &mut Ui, s: &Stage, rec: &Records, mut q: Rect) {
    let y = &rec.years;
    if y.len() < 3 { u.para(q, Face::Slant, 14.0, FAINT, t("Wykresy pojawią się po trzech latach.", "Charts will appear after three years.")); return; }
    let list = id("charts", 0);
    let y0 = u.begin_scroll(list, q);
    let whole = q;
    q = rect(q.x, y0, q.w - u.u(8.0), 1e5);
    let span = (y[0].year, y[y.len() - 1].year);
    // One point for every few pixels; many years share a point through their mean.
    let n = y.len().min((q.w / u.u(2.5)) as usize).max(2);
    let mean = |f: &dyn Fn(&mundarium_sim::world::YearStat) -> f32| -> Vec<f32> { (0..n).map(|i| { let (a, b) = (i * y.len() / n, ((i + 1) * y.len() / n).max(i * y.len() / n + 1)); y[a..b].iter().map(f).sum::<f32>() / (b - a) as f32 }).collect() };

    // Peoples
    let lines: Vec<Vec<f32>> = (0..4).map(|c| mean(&|s| s.people[c] as f32)).collect();
    let top = roof(lines.iter().flatten().copied().fold(0.0, f32::max));
    let r = frame(u, q.top(u.u(210.0)), t("Ludność", "Population"), top, span, true);
    let at = |i: usize, v: f32| vec2(r.x + r.w * i as f32 / (n - 1) as f32, r.bottom() - r.h * (v / top).clamp(0.0, 1.0));
    for (c, l) in lines.iter().enumerate() {
        if l.iter().all(|v| *v < 0.5) { continue; }
        let col = story::culture_col(Culture::from_u8(c as u8));
        for i in 1..n { let (a, b) = (at(i - 1, l[i - 1]), at(i, l[i])); if l[i - 1] < 0.5 && l[i] < 0.5 { continue; } u.p.line(a, b, u.u(2.0), col); }
        let e = at(n - 1, l[n - 1]);
        u.p.disc(e, u.u(6.0), rgb(0x1a1c22));
        u.p.disc(e, u.u(4.0), col);
    }
    // Legend with the sign of each people and its present number
    let now = &y[y.len() - 1].people;
    for row in 0..2 {
        let line = q.top(u.u(24.0));
        for c in 0..2 {
            let k = Culture::from_u8((row * 2 + c) as u8);
            let b = rect(line.x + c as f32 * line.w * 0.5, line.y, line.w * 0.5 - u.u(10.0), line.h);
            let col = story::culture_col(k);
            u.p.icon(story::culture_icon(k), rect(b.x, b.y + u.u(3.0), u.u(18.0), u.u(18.0)), col, col);
            u.write(rect(b.x + u.u(25.0), b.y, b.w, b.h), Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, story::culture(k));
            u.write(b, Face::Bold, 13.0, IVORY, Align::Right, &number(now[k as usize] as u64));
        }
    }
    q.top(u.u(16.0));
    // Towns and wars
    let towns = mean(&|s| s.towns as f32);
    let ttop = roof(towns.iter().copied().fold(0.0, f32::max));
    let r2 = frame(u, q.top(u.u(118.0)), t("Osady", "Towns"), ttop, span, false);
    let at2 = |i: usize, v: f32| vec2(r2.x + r2.w * i as f32 / (n - 1) as f32, r2.bottom() - r2.h * (v / ttop).clamp(0.0, 1.0));
    for i in 1..n { u.p.line(at2(i - 1, towns[i - 1]), at2(i, towns[i]), u.u(2.0), BRASS); }
    q.top(u.u(10.0));
    let wars = mean(&|s| s.wars as f32);
    let wtop = roof(wars.iter().copied().fold(0.0, f32::max));
    let r3 = frame(u, q.top(u.u(118.0)), t("Trwające wojny", "Wars going on"), wtop, span, true);
    let step = r3.w / n as f32;
    for (i, v) in wars.iter().enumerate() { if *v > 0.0 { let h = r3.h * v / wtop; u.p.fill(rect(r3.x + i as f32 * step, r3.bottom() - h, (step - 1.0).max(1.0), h), 0.0, rgb(0xc8492f)); } }
    // One line through all charts shows the year under the pointer.
    let m = u.input.mouse;
    let over = [r, r2, r3].iter().any(|k| k.grow(u.u(4.0)).has(m) && whole.has(m)) && u.input.inside;
    if over {
        let i = (((m.x - r.x) / r.w * (n - 1) as f32).round().max(0.0) as usize).min(n - 1);
        let x = at(i, 0.0).x.round();
        for k in [r, r2, r3] { u.p.fill(rect(x, k.y, u.k.max(1.0), k.h), 0.0, alpha(IVORY, 0.35)); }
        for (c, l) in lines.iter().enumerate() { if l[i] >= 0.5 { let p = at(i, l[i]); u.p.disc(p, u.u(5.0), rgb(0x1a1c22)); u.p.disc(p, u.u(3.5), story::culture_col(Culture::from_u8(c as u8))); } }
        let yr = &y[(i * y.len() / n).min(y.len() - 1)];
        let mut text = vec![];
        for c in 0..4 { if yr.people[c] > 0 { text.push(format!("{}: {}", story::culture(Culture::from_u8(c as u8)), number(yr.people[c] as u64))); } }
        let (a, b, c) = (yr.towns, yr.states, yr.wars);
        text.push(say!("Osady: {a}, państwa: {b}, wojny: {c}", "Towns: {a}, states: {b}, wars: {c}"));
        u.tip(id("year", i as u64), rect(x - u.u(1.0), r.y, u.u(2.0), u.u(4.0)), &format!("{}, {}", story::year(yr.year + 1), story::epoch(yr.epoch)), &text.join("\n"), false);
    }
    q.top(u.u(16.0));
    // What people died of
    let k = &rec.tally;
    let line = q.top(u.u(22.0));
    u.write(line, Face::Bold, 14.0, IVORY, Align::Left, t("Od początku świata", "Since the world began"));
    let mut pairs = vec![(t("Narodziny", "Births"), k.births), (t("Zgony", "Deaths"), k.deaths), (t("Założone osady", "Towns founded"), k.founded), (t("Utracone osady", "Towns lost"), k.lost), (t("Wojny", "Wars"), k.wars), (t("Bitwy", "Battles"), k.battles), (t("Bunty", "Revolts"), k.revolts), (t("Upadłe państwa", "Fallen states"), k.fallen)].into_iter();
    while let Some(a) = pairs.next() {
        let line = q.top(u.u(21.0));
        for (i, p) in [Some(a), pairs.next()].into_iter().enumerate() { let Some(p) = p else { continue }; let b = rect(line.x + i as f32 * line.w * 0.5, line.y, line.w * 0.5 - u.u(14.0), line.h); u.write(b, Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, p.0); u.write(b, Face::Bold, 13.0, IVORY, Align::Right, &number(p.1 as u64)); }
    }
    q.top(u.u(14.0));
    let line = q.top(u.u(22.0));
    u.write(line, Face::Bold, 14.0, IVORY, Align::Left, t("Przyczyny zgonów", "Causes of death"));
    let mut why = [(t("Starość", "Old age"), k.by_age), (t("Głód", "Hunger"), k.by_hunger), (t("Choroby", "Illness"), k.by_illness), (t("Walka", "Battle"), k.by_battle), (t("Klęski", "Calamities"), k.by_peril), (t("Zwierzęta", "Beasts"), k.by_beast)];
    why.sort_by_key(|w| std::cmp::Reverse(w.1));
    let most = why[0].1.max(1) as f32;
    for (name, v) in why {
        let line = q.top(u.u(21.0));
        u.write(line, Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, name);
        let x = line.x + u.u(92.0);
        let room = line.right() - x - u.u(52.0);
        if v > 0 { u.p.fill(rect(x, line.y + u.u(6.0), (room * v as f32 / most).max(1.0), u.u(9.0)), u.u(2.5), BRASS); }
        u.write(rect(x + room * v as f32 / most + u.u(7.0), line.y, u.u(60.0), line.h), Face::Bold, 12.5, IVORY, Align::Left, &number(v as u64));
    }
    let _ = s;
    u.end_scroll(list, whole, q.y + u.u(8.0));
}
#[cfg(test)]
mod tests { #[test] fn axis_ends_on_round_numbers() { for (v, w) in [(0.0, 4.0), (7.0, 8.0), (93.0, 100.0), (101.0, 200.0), (2310.0, 3000.0)] { assert_eq!(super::roof(v), w); } } }
