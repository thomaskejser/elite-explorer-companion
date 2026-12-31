use std::collections::HashSet;

use crate::game_api::journal::iso_secs;

pub const GAP_S: i64 = 3_600;
const MIN_ELAPSED_S: i64 = 60;
const STAMP: &str = "\"timestamp\":\"";
const JUMP: &str = "\"event\":\"FSDJump\"";

#[derive(Clone, Debug, Default)]
pub struct Session {
    start: Option<i64>,
    last: Option<i64>,
    systems: HashSet<String>,
}

pub fn stamp(line: &str) -> Option<i64> {
    let at = line.find(STAMP)? + STAMP.len();
    iso_secs(line.get(at..)?)
}

pub fn is_jump(line: &str) -> bool {
    line.contains(JUMP)
}

impl Session {
    pub fn line(&mut self, line: &str) {
        let Some(at) = stamp(line) else { return };
        self.at(at);
        if is_jump(line)
            && let Some(system) = serde_json::from_str::<serde_json::Value>(line).ok().and_then(|e| e["StarSystem"].as_str().map(String::from))
        {
            self.systems.insert(system);
        }
    }

    pub fn extend<'a>(&mut self, first: Option<i64>, lines: impl Iterator<Item = &'a String>, last: Option<i64>) {
        first.into_iter().for_each(|at| self.at(at));
        lines.for_each(|l| self.line(l));
        last.into_iter().for_each(|at| self.at(at));
    }

    pub fn at(&mut self, at: i64) {
        if self.start.is_none() || self.last.is_some_and(|last| at - last > GAP_S) {
            self.start = Some(at);
            self.systems.clear();
        }
        self.last = Some(self.last.map_or(at, |last| last.max(at)));
    }

    pub fn view(&self, now: i64) -> (usize, f64) {
        match (self.start, self.last) {
            (Some(start), Some(last)) if now - last <= GAP_S => {
                let n = self.systems.len();
                (n, n as f64 * 60.0 / (now - start).max(MIN_ELAPSED_S) as f64)
            }
            _ => (0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jump(at: &str, system: &str) -> String {
        format!(r#"{{ "timestamp":"{at}", "event":"FSDJump", "StarSystem":"{system}", "StarPos":[0.0,0.0,0.0] }}"#)
    }

    fn other(at: &str) -> String {
        format!(r#"{{ "timestamp":"{at}", "event":"Music", "MusicTrack":"Exploration" }}"#)
    }

    #[test]
    fn counts_distinct_systems_per_minute_since_the_session_began() {
        let mut s = Session::default();
        for l in [other("2026-11-22T10:00:00Z"), jump("2026-11-22T10:01:00Z", "A"), jump("2026-11-22T10:02:00Z", "B"), jump("2026-11-22T10:03:00Z", "A")] {
            s.line(&l);
        }
        let now = iso_secs("2026-11-22T10:04:00Z").unwrap();
        assert_eq!(s.view(now), (2, 0.5));
    }

    #[test]
    fn a_gap_of_over_an_hour_starts_a_new_session() {
        let mut s = Session::default();
        for l in [jump("2026-11-22T08:00:00Z", "A"), jump("2026-11-22T08:30:00Z", "B"), other("2026-11-22T09:31:00Z"), jump("2026-11-22T09:32:00Z", "C")] {
            s.line(&l);
        }
        assert_eq!(s.view(iso_secs("2026-11-22T09:33:00Z").unwrap()), (1, 0.5));
        assert_eq!(s.view(iso_secs("2026-11-22T10:33:00Z").unwrap()), (0, 0.0));
    }

    #[test]
    fn the_first_minute_counts_as_a_minute() {
        let mut s = Session::default();
        s.line(&jump("2026-11-22T10:00:00Z", "A"));
        assert_eq!(s.view(iso_secs("2026-11-22T10:00:10Z").unwrap()), (1, 1.0));
        assert_eq!(Session::default().view(0), (0, 0.0));
    }
}
