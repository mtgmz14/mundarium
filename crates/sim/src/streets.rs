//! Streets: where people tread side by side one way is enough, and the less used one goes back to grass. Slabs grow along
//! the streets from the middle of a town, not in patches here and there.
use crate::bridge::over_water;
use crate::map::*;

/// A way round of so many steps is no way round at all.
const ROUND: usize = 7;
/// Cells on a side of the window that such a way can reach, and its middle.
const SIDE: i32 = 9;
const MID: i32 = SIDE / 2;

/// Whether everything that this cell joins is joined without it, in a few steps over cells that are better in the eyes of `better`.
fn spare(map: &Map, c: usize, better: impl Fn(usize) -> bool) -> bool {
    let (x, y) = map.xy(c);
    // One bit for each cell of the window, so that a whole step in all directions takes a few shifts.
    let (mut near, mut good) = (0u128, 0u128);
    for j in 0..SIDE { for i in 0..SIDE {
        let (dx, dy) = (i - MID, j - MID);
        let Some(n) = map.idx(x + dx, y + dy) else { continue };
        if n == c || map.road[n] == 0 { continue; }
        let bit = 1u128 << (j * SIDE + i);
        if dx.abs() < 2 && dy.abs() < 2 { near |= bit; }
        if better(n) { good |= bit; }
    } }
    // The end of a street has a better cell on one side only, and it stays.
    let start = near & good;
    if start.count_ones() < 2 { return false; }
    let mut left = 0u128;
    for j in 0..SIDE { left |= 1 << (j * SIDE); }
    let right = left << (SIDE - 1);
    let step = |m: u128| { let m = m | (m & !right) << 1 | (m & !left) >> 1; m | m << SIDE | m >> SIDE };
    let mut reach = start.isolate_lowest_one();
    for _ in 0..ROUND { reach |= step(reach) & good; }
    near & !(reach | step(reach)) == 0
}

/// A path that joins nothing new next to the others: nobody needs to tread it.
pub(crate) fn beaten(map: &Map, c: usize) -> bool { spare(map, c, |_| true) }

/// A cell of a road that may go, because a better one is close by. Of two equal ones the same always stays, or a street
/// would wander from side to side.
pub(crate) fn needless(map: &Map, c: usize) -> bool {
    let worth = |n: usize| (over_water(map, n), map.road[n], map.wear[n] / 64, n);
    let own = worth(c);
    !own.0 && spare(map, c, |n| worth(n) > own)
}

/// Whether slabs of this kind lie next to a cell already.
pub(crate) fn paved_by(map: &Map, c: usize, level: u8) -> bool { map.neighbors8(c).any(|n| map.road[n] >= level) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Map;

    fn field(rows: &[&str]) -> Map {
        let mut m = Map::new(32, 32);
        for c in 0..m.len() { m.height[c] = 2.0; m.water[c] = 0.0; }
        for (y, r) in rows.iter().enumerate() { for (x, s) in r.bytes().enumerate() { let c = m.idx(x as i32 + 4, y as i32 + 4).unwrap(); if s != b'.' { m.road[c] = 1; m.wear[c] = (s - b'0') * 25; } } }
        m
    }
    fn thin(m: &mut Map) { for _ in 0..4 { for c in 0..m.len() { if m.road[c] != 0 && needless(m, c) { m.road[c] = 0; } } } }
    fn drawn(m: &Map, w: i32, h: i32) -> Vec<String> { (0..h).map(|y| (0..w).map(|x| if m.road[m.idx(x + 4, y + 4).unwrap()] != 0 { '#' } else { '.' }).collect()).collect() }

    #[test]
    fn a_street_stays_and_the_mud_beside_it_goes() {
        let mut m = field(&["3333333333", "9999999999", "3333333333"]);
        thin(&mut m);
        assert_eq!(drawn(&m, 10, 3), ["..........", "##########", ".........."]);
        // Two ways side by side, worn alike: one of them stays from end to end.
        let mut m = field(&["9999999999", "9999999999"]);
        thin(&mut m);
        assert_eq!(drawn(&m, 10, 2), ["..........", "##########"]);
    }
    #[test]
    fn a_net_becomes_blocks_and_nothing_is_cut_off() {
        let mut m = field(&["9.9.9.9.9.9", ".9.9.9.9.9.", "9.9.9.9.9.9", ".9.9.9.9.9.", "9.9.9.9.9.9"]);
        let before = m.road.iter().filter(|r| **r != 0).count();
        thin(&mut m);
        let after: Vec<usize> = (0..m.len()).filter(|&c| m.road[c] != 0).collect();
        assert!(after.len() * 3 < before * 2, "{before} cells became {}", after.len());
        let mut seen = vec![after[0]];
        let mut k = 0;
        while k < seen.len() { for n in m.neighbors8(seen[k]) { if m.road[n] != 0 && !seen.contains(&n) { seen.push(n); } } k += 1; }
        assert_eq!(seen.len(), after.len(), "the net fell apart: {:?}", drawn(&m, 11, 5));
    }
    #[test]
    fn the_way_round_a_block_of_houses_stays() {
        let rows = ["99999999", "9......9", "9......9", "9......9", "99999999"];
        let mut m = field(&rows);
        thin(&mut m);
        let left = drawn(&m, 8, 5).concat().matches('#').count();
        // Only the corners are cut.
        assert!(left >= 18, "{left} cells of the way round are left");
        // A path along a street is not trodden, one that opens a new way is.
        let m = field(&["9999999", ".......", "9999999"]);
        let at = |x: i32, y: i32| m.idx(x + 4, y + 4).unwrap();
        assert!(!beaten(&m, at(3, 1)), "a way across joins two streets");
        assert!(beaten(&m, at(3, 3)));
    }
}
