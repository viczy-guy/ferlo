//! The link with the agents, served again when it stops (decision 51): its
//! file removed by a cleaner, or its endpoint failing. Ferlo tries again on
//! its own, sooner first, and tells the user only once it has been down a
//! while. Meanwhile agents carry on and their requests go to the terminal,
//! as with Ferlo closed.

/// How often the endpoint's file is looked at.
pub const LOOK_EVERY_MS: u64 = 30_000;

/// Down this long, the island says so.
pub const TELL_AFTER_MS: u64 = 60_000;

/// The waits before each new try, then the last one for good.
const WAITS_MS: [u64; 3] = [1_000, 5_000, 30_000];

/// How long to wait before the next try, after `failures` in a row (the first is 1).
pub fn retry_after_ms(failures: u32) -> u64 {
    let at = (failures.max(1) - 1) as usize;
    WAITS_MS[at.min(WAITS_MS.len() - 1)]
}

/// Down since `down_since_ms`: whether the island says so now.
pub fn tell(down_since_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(down_since_ms) >= TELL_AFTER_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tries_come_sooner_first_and_then_every_thirty_seconds() {
        assert_eq!(retry_after_ms(0), 1_000);
        assert_eq!(retry_after_ms(1), 1_000);
        assert_eq!(retry_after_ms(2), 5_000);
        assert_eq!(retry_after_ms(3), 30_000);
        assert_eq!(retry_after_ms(u32::MAX), 30_000);
    }

    #[test]
    fn the_island_says_so_only_after_a_minute_down() {
        assert!(!tell(10_000, 10_000));
        assert!(!tell(10_000, 69_999));
        assert!(tell(10_000, 70_000));
    }

    #[test]
    fn a_clock_set_back_never_tells() {
        assert!(!tell(70_000, 10_000));
    }
}
