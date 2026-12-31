use std::f64::consts::TAU;
use std::time::{Duration, Instant};

use crate::theme::{NOTICE_BLINKS, NOTICE_BLINK_MS, NOTICE_DIM, NOTICE_FADE_MS, NOTICE_LINGER_MS};
use crate::voice::Line;

pub struct Notice {
    pub words: &'static str,
    since: Instant,
    spoken: Duration,
}

impl Notice {
    pub fn of(line: Line) -> Notice {
        Notice { words: line.words, since: Instant::now(), spoken: line.length() }
    }

    pub fn glow(&self) -> Option<f64> {
        glow(self.since.elapsed().as_secs_f64() * 1000.0, self.spoken.as_secs_f64() * 1000.0)
    }
}

fn glow(ms: f64, spoken_ms: f64) -> Option<f64> {
    let fades = (spoken_ms + NOTICE_LINGER_MS).max(NOTICE_BLINKS * NOTICE_BLINK_MS);
    if ms >= fades + NOTICE_FADE_MS {
        None
    } else if ms >= fades {
        Some(1.0 - (ms - fades) / NOTICE_FADE_MS)
    } else if ms < NOTICE_BLINKS * NOTICE_BLINK_MS {
        Some(1.0 - (1.0 - NOTICE_DIM) * (1.0 - (ms / NOTICE_BLINK_MS * TAU).cos()) / 2.0)
    } else {
        Some(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_blinks_then_stands_while_it_is_spoken_then_fades_away() {
        let blinking = NOTICE_BLINKS * NOTICE_BLINK_MS;
        assert_eq!(glow(0.0, 2000.0), Some(1.0));
        assert!((glow(NOTICE_BLINK_MS / 2.0, 2000.0).unwrap() - NOTICE_DIM).abs() < 1e-9);
        assert_eq!(glow(blinking, 2000.0), Some(1.0));
        assert_eq!(glow(2000.0 + NOTICE_LINGER_MS - 1.0, 2000.0), Some(1.0));
        assert_eq!(glow(2000.0 + NOTICE_LINGER_MS + NOTICE_FADE_MS / 2.0, 2000.0), Some(0.5));
        assert_eq!(glow(2000.0 + NOTICE_LINGER_MS + NOTICE_FADE_MS, 2000.0), None);
    }

    #[test]
    fn a_notice_blinks_at_most_three_times_a_second() {
        assert!(1000.0 / NOTICE_BLINK_MS <= 3.0);
    }
}
