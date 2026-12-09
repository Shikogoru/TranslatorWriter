use std::sync::Mutex;
use std::time::{Duration, Instant};

use tw_core::{CandidateSet, TranslateError, TranslationRequest, Translator};

pub const DEFAULT_FAILURE_THRESHOLD: u32 = 3;
pub const DEFAULT_OPEN_DURATION: Duration = Duration::from_secs(300);

pub fn should_fallback(err: &TranslateError) -> bool {
    matches!(
        err,
        TranslateError::Quota
            | TranslateError::RateLimited { .. }
            | TranslateError::Network
            | TranslateError::Timeout
    )
}

#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    threshold: u32,
    open_for: Duration,
    consecutive_failures: u32,
    open_until: Option<Instant>,
}

impl CircuitBreaker {
    pub fn new(threshold: u32, open_for: Duration) -> Self {
        Self {
            threshold: threshold.max(1),
            open_for,
            consecutive_failures: 0,
            open_until: None,
        }
    }

    pub fn should_use_secondary(&self, now: Instant) -> bool {
        self.open_until.is_some_and(|until| now < until)
    }

    pub fn record_primary_ok(&mut self) {
        self.consecutive_failures = 0;
        self.open_until = None;
    }

    pub fn record_primary_err(&mut self, now: Instant) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        if self.consecutive_failures >= self.threshold {
            self.open_until = Some(now + self.open_for);
        }
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }
}

impl Default for CircuitBreaker {
    fn default() -> Self {
        Self::new(DEFAULT_FAILURE_THRESHOLD, DEFAULT_OPEN_DURATION)
    }
}

pub struct FallbackTranslator<P, S> {
    primary: P,
    secondary: S,
    breaker: Mutex<CircuitBreaker>,
}

impl<P, S> FallbackTranslator<P, S> {
    pub fn new(primary: P, secondary: S) -> Self {
        Self::with_breaker(primary, secondary, CircuitBreaker::default())
    }

    pub fn with_breaker(primary: P, secondary: S, breaker: CircuitBreaker) -> Self {
        Self {
            primary,
            secondary,
            breaker: Mutex::new(breaker),
        }
    }
}

impl<P: Translator, S: Translator> Translator for FallbackTranslator<P, S> {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        let now = Instant::now();
        let use_secondary = {
            let guard = match self.breaker.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            guard.should_use_secondary(now)
        };
        if use_secondary {
            return self.secondary.translate(req);
        }

        match self.primary.translate(req) {
            Ok(set) => {
                let mut guard = match self.breaker.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                guard.record_primary_ok();
                Ok(set)
            }
            Err(primary_err) => {
                if !should_fallback(&primary_err) {
                    return Err(primary_err);
                }
                {
                    let mut guard = match self.breaker.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    guard.record_primary_err(Instant::now());
                }
                match self.secondary.translate(req) {
                    Ok(set) => Ok(set),
                    Err(_) => Err(primary_err),
                }
            }
        }
    }
}
