use std::time::{Duration, Instant};

pub const DEFAULT_WAIT_SECS: u64 = 60;
pub const MIN_WAIT_SECS: u64 = 10;
pub const MAX_WAIT_SECS: u64 = 300;
pub const NOTICE_COOLDOWN_SECS: u64 = 5;

#[derive(Debug, Default, Clone)]
pub struct RateGate {
    until: Option<Instant>,
    strikes: u8,
}

impl RateGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn blocked(&self, now: Instant) -> bool {
        self.until.is_some_and(|u| now < u)
    }

    pub fn remaining_secs(&self, now: Instant) -> u64 {
        let Some(until) = self.until else {
            return 0;
        };
        if now >= until {
            return 0;
        }
        let rem = until.saturating_duration_since(now);
        if rem.subsec_nanos() > 0 {
            rem.as_secs().saturating_add(1)
        } else {
            rem.as_secs()
        }
    }

    pub fn on_rate_limited(&mut self, now: Instant, retry_after: Option<u64>) -> u64 {
        let base = retry_after
            .unwrap_or(DEFAULT_WAIT_SECS)
            .clamp(MIN_WAIT_SECS, MAX_WAIT_SECS);
        let shift = u32::from(self.strikes.min(2));
        let wait = base.saturating_mul(1u64 << shift).min(MAX_WAIT_SECS);
        self.strikes = self.strikes.saturating_add(1);
        self.until = Some(now + Duration::from_secs(wait));
        wait
    }

    pub fn on_success(&mut self) {
        self.until = None;
        self.strikes = 0;
    }
}
