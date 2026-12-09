use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const DEFAULT_MIN_INTERVAL_MS: u64 = 350;

pub fn delay_for(prev: Option<Instant>, now: Instant, min: Duration) -> Duration {
    let Some(last) = prev else {
        return Duration::ZERO;
    };
    min.saturating_sub(now.saturating_duration_since(last))
}

pub struct Throttle {
    last: Mutex<Option<Instant>>,
    min: Duration,
}

impl Throttle {
    pub fn new(min: Duration) -> Self {
        Self {
            last: Mutex::new(None),
            min,
        }
    }

    pub fn wait(&self) {
        let mut guard = match self.last.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let delay = delay_for(*guard, Instant::now(), self.min);
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        *guard = Some(Instant::now());
    }
}

impl Default for Throttle {
    fn default() -> Self {
        Self::new(Duration::from_millis(DEFAULT_MIN_INTERVAL_MS))
    }
}
