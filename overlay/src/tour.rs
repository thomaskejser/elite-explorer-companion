use crate::route::dist;

pub const RADIUS_LY: f64 = 1000.0;
pub const MAX_STOPS: usize = 400;
const MAX_PASSES: usize = 60;

fn nearest_neighbour(start: &[f64; 3], stops: &[[f64; 3]]) -> Vec<usize> {
    let mut left: Vec<usize> = (0..stops.len()).collect();
    let mut order = Vec::with_capacity(stops.len());
    let mut at = *start;
    while !left.is_empty() {
        let (k, _) = left
            .iter()
            .enumerate()
            .map(|(k, &i)| (k, dist(&at, &stops[i])))
            .fold((0, f64::INFINITY), |best, c| if c.1 < best.1 { c } else { best });
        let i = left.swap_remove(k);
        at = stops[i];
        order.push(i);
    }
    order
}

fn two_opt(path: &mut [[f64; 3]]) -> bool {
    let n = path.len();
    let mut improved = false;
    for i in 1..n.saturating_sub(1) {
        for j in i + 1..n {
            let before = dist(&path[i - 1], &path[i]) + path.get(j + 1).map_or(0.0, |q| dist(&path[j], q));
            let after = dist(&path[i - 1], &path[j]) + path.get(j + 1).map_or(0.0, |q| dist(&path[i], q));
            if after < before - 1e-9 {
                path[i..=j].reverse();
                improved = true;
            }
        }
    }
    improved
}

fn or_opt(path: &mut Vec<[f64; 3]>) -> bool {
    let n = path.len();
    let mut improved = false;
    for len in 1..=3 {
        let mut i = 1;
        while i + len <= n {
            let seg_end = i + len - 1;
            let prev = path[i - 1];
            let next = path.get(seg_end + 1).copied();
            let removed = dist(&prev, &path[i]) + next.map_or(0.0, |q| dist(&path[seg_end], &q)) - next.map_or(0.0, |q| dist(&prev, &q));
            let seg: Vec<[f64; 3]> = path[i..=seg_end].to_vec();
            let rest: Vec<[f64; 3]> = path[..i].iter().chain(&path[seg_end + 1..]).copied().collect();
            let mut best: Option<(usize, bool, f64)> = None;
            for k in 0..rest.len() {
                let a = rest[k];
                let b = rest.get(k + 1).copied();
                let base = b.map_or(0.0, |b| dist(&a, &b));
                for flip in [false, true] {
                    let (first, last) = if flip { (seg[len - 1], seg[0]) } else { (seg[0], seg[len - 1]) };
                    let added = dist(&a, &first) + b.map_or(0.0, |b| dist(&last, &b)) - base;
                    if added < removed - 1e-9 && best.is_none_or(|(_, _, g)| added < g) {
                        best = Some((k, flip, added));
                    }
                }
            }
            if let Some((k, flip, _)) = best {
                let mut seg = seg;
                if flip {
                    seg.reverse();
                }
                let mut next_path = rest[..=k].to_vec();
                next_path.extend(seg);
                next_path.extend(&rest[k + 1..]);
                *path = next_path;
                improved = true;
            }
            i += 1;
        }
    }
    improved
}

pub fn solve(start: &[f64; 3], stops: &[[f64; 3]]) -> Vec<usize> {
    let order = nearest_neighbour(start, stops);
    let mut path: Vec<[f64; 3]> = std::iter::once(*start).chain(order.iter().map(|&i| stops[i])).collect();
    let mut index: Vec<usize> = order;
    for _ in 0..MAX_PASSES {
        let a = two_opt(&mut path);
        let b = or_opt(&mut path);
        if !a && !b {
            break;
        }
    }
    let mut taken = vec![false; stops.len()];
    index.clear();
    for p in &path[1..] {
        let i = (0..stops.len()).find(|&i| !taken[i] && stops[i] == *p).expect("every point of the path is a stop");
        taken[i] = true;
        index.push(i);
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length(start: &[f64; 3], stops: &[[f64; 3]], order: &[usize]) -> f64 {
        let mut at = start;
        let mut total = 0.0;
        for &i in order {
            total += dist(at, &stops[i]);
            at = &stops[i];
        }
        total
    }

    #[test]
    fn points_on_a_line_clear_the_shorter_side_first() {
        let stops = [[50.0, 0.0, 0.0], [-10.0, 0.0, 0.0], [20.0, 0.0, 0.0], [-30.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
        let order = solve(&[0.0; 3], &stops);
        assert!(stops[order[4]][0] == 50.0, "{order:?}");
        assert!((length(&[0.0; 3], &stops, &order) - 110.0).abs() < 1e-6);
    }

    #[test]
    fn every_stop_appears_once() {
        let stops: Vec<[f64; 3]> = (0..60).map(|i| {
            let t = i as f64;
            [(t * 37.0) % 500.0, (t * 91.0) % 300.0, (t * 13.0) % 200.0]
        }).collect();
        let mut order = solve(&[0.0; 3], &stops);
        order.sort();
        assert_eq!(order, (0..60).collect::<Vec<_>>());
    }

    #[test]
    fn the_improved_tour_is_never_longer_than_nearest_neighbour() {
        let stops: Vec<[f64; 3]> = (0..80).map(|i| {
            let t = i as f64;
            [((t * 7919.0) % 1000.0) - 500.0, ((t * 104729.0) % 1000.0) - 500.0, ((t * 1299709.0) % 200.0) - 100.0]
        }).collect();
        let start = [0.0; 3];
        let greedy = length(&start, &stops, &nearest_neighbour(&start, &stops));
        let best = length(&start, &stops, &solve(&start, &stops));
        assert!(best <= greedy + 1e-6, "{best} > {greedy}");
    }

    #[test]
    fn a_crossing_is_uncrossed() {
        let stops = [[10.0, 10.0, 0.0], [10.0, 0.0, 0.0], [20.0, 10.0, 0.0], [20.0, 0.0, 0.0]];
        let order = solve(&[0.0, 0.0, 0.0], &stops);
        let total = length(&[0.0; 3], &stops, &order);
        assert!((total - (10.0 + 10.0 + 10.0 + 10.0)).abs() < 1e-6, "{order:?} {total}");
    }

    #[test]
    fn no_stops_is_an_empty_tour() {
        assert!(solve(&[0.0; 3], &[]).is_empty());
    }
}
