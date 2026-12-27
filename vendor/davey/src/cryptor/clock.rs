use std::time::Duration;
#[cfg(not(test))]
use std::time::Instant;

pub struct Clock {
  #[cfg(not(test))]
  start: Instant,
  #[cfg(test)]
  now: std::sync::Mutex<Duration>,
}

impl Clock {
  pub fn new() -> Self {
    Self {
      #[cfg(not(test))]
      start: Instant::now(),
      #[cfg(test)]
      now: std::sync::Mutex::new(Duration::ZERO),
    }
  }

  pub fn elapsed(&self) -> Duration {
    #[cfg(not(test))]
    return self.start.elapsed();

    #[cfg(test)]
    *self.now.lock().unwrap()
  }

  #[cfg(test)]
  pub fn advance(&self, duration: Duration) {
    *self.now.lock().unwrap() += duration;
  }
}
