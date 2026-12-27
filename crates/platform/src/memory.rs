
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const TRIM_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg(all(target_os = "linux", target_env = "gnu"))]
type TrimSignal = (std::sync::Mutex<bool>, std::sync::Condvar);

#[cfg(all(target_os = "linux", target_env = "gnu"))]
static TRIM_SIGNAL: std::sync::OnceLock<std::sync::Arc<TrimSignal>> = std::sync::OnceLock::new();

#[allow(unsafe_code)]
pub fn tune_allocator() {
	#[cfg(all(target_os = "linux", target_env = "gnu"))]
	{
		static INIT: std::sync::Once = std::sync::Once::new();
		INIT.call_once(|| {
			const M_MMAP_THRESHOLD: i32 = -3;
			const M_ARENA_MAX: i32 = -8;
			const PR_SET_THP_DISABLE: i32 = 41;
			unsafe extern "C" {
				fn mallopt(param: i32, value: i32) -> i32;
				fn prctl(option: i32, ...) -> i32;
			}
			// SAFETY: mallopt only changes allocator tuning and is called before other threads;
			// PR_SET_THP_DISABLE only sets a process flag and takes no pointers.
			unsafe {
				mallopt(M_MMAP_THRESHOLD, 256 * 1024);
				mallopt(M_ARENA_MAX, 4);
				prctl(PR_SET_THP_DISABLE, 1usize, 0usize, 0usize, 0usize);
			}
			let signal =
				std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
			let worker_signal = std::sync::Arc::clone(&signal);
			if std::thread::Builder::new()
				.name("serein-memory".into())
				.spawn(move || {
					let (lock, condvar) = &*worker_signal;
					loop {
						let requested = lock.lock().unwrap_or_else(|e| e.into_inner());
						let (mut requested, _) = condvar
							.wait_timeout_while(requested, TRIM_INTERVAL, |r| !*r)
							.unwrap_or_else(|e| e.into_inner());
						*requested = false;
						drop(requested);
						trim_now();
					}
				})
				.is_ok()
			{
				let _ = TRIM_SIGNAL.set(signal);
			}
		});
	}
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(unsafe_code)]
fn trim_now() {
	unsafe extern "C" {
		fn malloc_trim(pad: usize) -> i32;
	}
	// SAFETY: glibc's malloc_trim is thread-safe and only releases free pages.
	unsafe {
		malloc_trim(0);
	}
}

pub fn release_freed_memory() {
	#[cfg(all(target_os = "linux", target_env = "gnu"))]
	{
		if let Some(signal) = TRIM_SIGNAL.get() {
			let (lock, condvar) = &**signal;
			let mut requested = lock.lock().unwrap_or_else(|e| e.into_inner());
			*requested = true;
			condvar.notify_one();
		} else {
			trim_now();
		}
	}
}
