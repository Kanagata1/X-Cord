use std::{
	sync::{Condvar, Mutex},
	time::{Duration, Instant},
};

static RUNNING: Mutex<usize> = Mutex::new(0);
static ENDED: Condvar = Condvar::new();

pub(crate) struct Thread(());

impl Thread {
	pub(crate) fn start() -> Self {
		if let Ok(mut running) = RUNNING.lock() {
			*running += 1;
		}
		Self(())
	}
}

impl Drop for Thread {
	fn drop(&mut self) {
		if let Ok(mut running) = RUNNING.lock() {
			*running -= 1;
		}
		ENDED.notify_all();
	}
}

pub fn wait_for_media_threads(timeout: Duration) -> bool {
	let deadline = Instant::now() + timeout;
	let Ok(mut running) = RUNNING.lock() else {
		return false;
	};
	while *running > 0 {
		let left = deadline.saturating_duration_since(Instant::now());
		if left.is_zero() {
			return false;
		}
		running = match ENDED.wait_timeout(running, left) {
			Ok((running, _)) => running,
			Err(_) => return false,
		};
	}
	true
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn waits_for_a_stopped_thread_counted_before_it_was_spawned() {
		let thread = Thread::start();
		let (release, released) = std::sync::mpsc::channel::<()>();
		let worker = std::thread::spawn(move || {
			let _thread = thread;
			let _ = released.recv();
		});
		assert!(!wait_for_media_threads(Duration::ZERO));
		drop(release);
		assert!(wait_for_media_threads(Duration::from_secs(10)));
		worker.join().unwrap();
	}
}
