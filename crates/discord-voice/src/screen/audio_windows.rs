use crate::screen::{AudioChunk, MAX_AUDIO_SAMPLES};
use std::sync::{
	Arc,
	atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
};
use tokio::sync::mpsc::Sender;

#[cfg(target_os = "windows")]
use std::borrow::Cow;

#[cfg(target_os = "windows")]
pub(super) struct Audio {
	thread: Option<std::thread::JoinHandle<()>>,
	stop: Arc<AtomicBool>,
	failed: Arc<AtomicBool>,
	code: Arc<AtomicI32>,
}

#[cfg(target_os = "windows")]
impl Audio {
	pub(super) fn start(
		send: Sender<AudioChunk>,
		stop: Arc<AtomicBool>,
		ready: Arc<AtomicBool>,
		active: Arc<AtomicBool>,
		audio_epoch: Arc<AtomicU64>,
		window_process: Option<u32>,
		filter: client_core::screen::AudioFilter,
	) -> Result<Self, Cow<'static, str>> {
		let failed = Arc::new(AtomicBool::new(false));
		let code = Arc::new(AtomicI32::new(0));
		let input = Samples {
			filter,
			send,
			stop: stop.clone(),
			ready,
			active,
			epoch: audio_epoch,
			failed: failed.clone(),
			code: code.clone(),
		};
		let (started, result) = std::sync::mpsc::sync_channel(1);
		let thread = std::thread::Builder::new()
			.name("screen-audio".into())
			.spawn(move || {
				if let Err(error) = native::run(&input, started, window_process) {
					native::abort(&input, error.code().0);
				}
			})
			.map_err(|_| Cow::Borrowed("System audio worker could not start"))?;
		let audio = Self {
			thread: Some(thread),
			stop,
			failed,
			code,
		};
		match result.recv_timeout(std::time::Duration::from_secs(4)) {
			Ok(()) => Ok(audio),
			// Still starting: the share goes ahead and the audio joins in when Windows is ready.
			// A start that never succeeds ends the share through `failed()` with its reason.
			Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(audio),
			Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
				// The worker gave up and is ending. Dropping `audio` joins it, which makes the
				// error code it recorded final before the code is read.
				let code = audio.code.clone();
				drop(audio);
				Err(native::describe(
					"System audio could not start",
					code.load(Ordering::Acquire),
				))
			}
		}
	}

	pub(super) fn failure(&self) -> Cow<'static, str> {
		native::describe(
			"System audio capture stopped",
			self.code.load(Ordering::Acquire),
		)
	}

	pub(super) fn failed(&self) -> bool {
		self.failed.load(Ordering::Acquire)
			|| self
				.thread
				.as_ref()
				.is_some_and(std::thread::JoinHandle::is_finished)
	}
}

#[cfg(target_os = "windows")]
impl Drop for Audio {
	fn drop(&mut self) {
		self.stop.store(true, Ordering::Release);
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
	}
}

// Two capture strategies keep X-Cord's own playback out of the shared audio:
//
// * Windows build 20348+ activates one process loopback that excludes X-Cord's process tree.
// * Older builds (Windows 10) cannot exclude a tree, so a supervisor lists the applications
//   that currently own audio sessions, skips X-Cord's tree and anything X-Cord descends from,
//   and runs one include-mode loopback per remaining application, activating them in
//   parallel and recycling a lane that goes quiet while its application plays. A mixer sums
//   their lanes into the same 48 kHz stereo stream. The whole output is never captured.
//
// WASAPI owns each packet until ReleaseBuffer. COM and capture objects stay on the worker
// that created them.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod native {
	use super::*;
	use crate::diagnostics::{Capture, Metrics, Scope, Stage};
	use client_core::screen::AudioFilter;
	use std::{
		collections::{HashMap, HashSet, VecDeque},
		mem::{ManuallyDrop, size_of},
		os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
		sync::{
			Mutex, PoisonError,
			mpsc::{SyncSender, sync_channel},
		},
		time::{Duration, Instant},
	};
	use windows::{
		Win32::{
			Foundation::{
				E_ACCESSDENIED, E_FAIL, ERROR_NO_MORE_FILES, FILETIME, HANDLE, WAIT_OBJECT_0,
				WAIT_TIMEOUT,
			},
			Media::Audio::*,
			System::{
				Com::{
					BLOB, CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
					CoUninitialize,
					StructuredStorage::{
						PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
					},
				},
				Diagnostics::ToolHelp::{
					CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
					TH32CS_SNAPPROCESS,
				},
				Threading::{
					CreateEventW, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
					PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
					WaitForSingleObject,
				},
				Variant::VT_BLOB,
			},
		},
		core::{HRESULT, Interface, PWSTR, Ref, Result, implement},
	};

	const EXCLUDE_MIN_BUILD: u32 = 20348;
	const MIX_TICK: Duration = Duration::from_millis(10);
	const TICK_SAMPLES: usize = 480 * 2;
	const LANE_CAP_SAMPLES: usize = 4800 * 2;
	const MAX_LANES: usize = 16;
	const SESSION_POLL: Duration = Duration::from_millis(250);
	const LANE_PRIME_SAMPLES: usize = TICK_SAMPLES * 2;
	const LANE_RETRY_MIN: Duration = Duration::from_millis(250);
	const LANE_RETRY_MAX: Duration = Duration::from_secs(2);
	const ACTIVATION_TIMEOUT: Duration = Duration::from_secs(20);
	const STARTUP_PATIENCE: Duration = Duration::from_secs(45);
	const ACTIVATION_GRACE: Duration = Duration::from_secs(8);
	const LANE_ACTIVATION_TIMEOUT: Duration = Duration::from_secs(10);
	const LANE_STALL: Duration = Duration::from_secs(4);

	#[repr(C)]
	struct OsVersionInfo {
		size: u32,
		major: u32,
		minor: u32,
		build: u32,
		platform: u32,
		csd: [u16; 128],
	}

	#[link(name = "ntdll")]
	unsafe extern "system" {
		fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
	}

	fn build_number() -> u32 {
		let mut info = OsVersionInfo {
			size: size_of::<OsVersionInfo>() as u32,
			major: 0,
			minor: 0,
			build: 0,
			platform: 0,
			csd: [0; 128],
		};
		// RtlGetVersion fills the structure and returns STATUS_SUCCESS (0).
		if unsafe { RtlGetVersion(&mut info) } == 0 {
			info.build
		} else {
			0
		}
	}

	pub(super) fn abort(input: &Samples, code: i32) {
		// Keep the first specific cause; an earlier failure may already have set one.
		let _ = input
			.code
			.compare_exchange(0, code, Ordering::AcqRel, Ordering::Acquire);
		input.failed.store(true, Ordering::Release);
		input.stop.store(true, Ordering::Release);
	}

	pub(super) fn describe(what: &str, code: i32) -> Cow<'static, str> {
		const ADVICE: &str = "check your output device or share without audio";
		// E_FAIL is this module's "no specific cause", so it says nothing worth showing.
		if code == 0 || code == E_FAIL.0 {
			Cow::Owned(format!("{what}; {ADVICE}"))
		} else {
			Cow::Owned(format!("{what} (error 0x{:08X}); {ADVICE}", code as u32))
		}
	}

	fn spawn_failure(error: &std::io::Error) -> windows::core::Error {
		error
			.raw_os_error()
			.map_or(E_FAIL, |code| HRESULT::from_win32(code as u32))
			.into()
	}

	fn process_image(pid: u32) -> Option<(OwnedHandle, String)> {
		let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
		else {
			return None;
		};
		// The owned handle closes the process handle on every path.
		let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
		let mut buffer = [0_u16; 260];
		let mut length = buffer.len() as u32;
		let read = unsafe {
			QueryFullProcessImageNameW(
				HANDLE(process.as_raw_handle()),
				PROCESS_NAME_WIN32,
				PWSTR(buffer.as_mut_ptr()),
				&mut length,
			)
		};
		if read.is_err() {
			return None;
		}
		let path = String::from_utf16_lossy(&buffer[..length as usize]);
		Some((process, path.rsplit('\\').next()?.to_owned()))
	}

	fn image_name(pid: u32) -> String {
		process_image(pid).map_or_else(|| "unknown".into(), |(_, name)| name)
	}

	fn is_audio_engine(pid: u32) -> bool {
		image_name(pid).eq_ignore_ascii_case("audiodg.exe")
	}

	trait Sink {
		fn authorized(&self) -> bool {
			true
		}
		fn stopped(&self) -> bool;
		fn epoch(&self) -> u64;
		fn push(&self, data: &[f32], epoch: u64) -> bool;
		fn running(&self) {}
		fn restarts_on_epoch(&self) -> bool {
			true
		}
		fn activation_timeout(&self) -> Duration {
			ACTIVATION_TIMEOUT
		}
		fn serial_activation(&self) -> bool {
			true
		}
	}

	struct Steady<'a> {
		inner: &'a Samples,
		timeout: Duration,
	}

	impl Sink for Steady<'_> {
		fn stopped(&self) -> bool {
			self.inner.stopped()
		}
		fn epoch(&self) -> u64 {
			self.inner.epoch()
		}
		fn push(&self, data: &[f32], epoch: u64) -> bool {
			self.inner.push_at(data, epoch)
		}
		fn restarts_on_epoch(&self) -> bool {
			false
		}
		fn activation_timeout(&self) -> Duration {
			self.timeout
		}
	}

	fn note_mode(mode: &str) {
		if std::env::var_os("SEREIN_VOICE_DIAGNOSTICS").is_some_and(|value| value == "1") {
			eprintln!("[X-Cord voice Screen] audio_mode={mode}");
		}
	}

	impl Sink for Samples {
		fn stopped(&self) -> bool {
			self.stop.load(Ordering::Acquire) || self.send.is_closed()
		}
		fn epoch(&self) -> u64 {
			self.epoch.load(Ordering::Acquire)
		}
		fn push(&self, data: &[f32], epoch: u64) -> bool {
			self.push_at(data, epoch)
		}
	}

	// pure-begin
	struct Buffer {
		epoch: u64,
		samples: VecDeque<f32>,
		primed: bool,
	}

	impl Buffer {
		fn new() -> Self {
			Self {
				epoch: 0,
				samples: VecDeque::new(),
				primed: false,
			}
		}

		fn append(&mut self, data: &[f32], epoch: u64, cap: usize) {
			if self.epoch != epoch {
				self.samples.clear();
				self.primed = false;
				self.epoch = epoch;
			}
			self.samples.extend(data.iter().copied());
			let excess = self.samples.len().saturating_sub(cap);
			if excess > 0 {
				self.samples.drain(..excess);
			}
		}

		fn mix_into(&mut self, frame: &mut [f32], epoch: u64, prime: usize) {
			if self.epoch != epoch {
				self.samples.clear();
				self.primed = false;
				return;
			}
			if !self.primed {
				if self.samples.len() < prime.max(1) {
					return;
				}
				self.primed = true;
			}
			let count = self.samples.len().min(frame.len());
			for (slot, sample) in frame.iter_mut().zip(self.samples.drain(..count)) {
				*slot += sample;
			}
			if count < frame.len() {
				self.primed = false;
			}
		}
	}

	fn lineage(pid: u32, parents: &HashMap<u32, u32>) -> Vec<u32> {
		let mut chain = vec![pid];
		let mut current = pid;
		while let Some(&parent) = parents.get(&current) {
			if parent == 0 || chain.contains(&parent) {
				break;
			}
			chain.push(parent);
			current = parent;
		}
		chain
	}

	fn within_tree(pid: u32, ancestor: u32, parents: &HashMap<u32, u32>) -> bool {
		lineage(pid, parents).contains(&ancestor)
	}

	fn eligible_sessions(sessions: &[u32], ours: u32, parents: &HashMap<u32, u32>) -> Vec<u32> {
		let ours_lineage = lineage(ours, parents);
		let mut eligible: Vec<_> = sessions
			.iter()
			.copied()
			.filter(|&pid| {
				pid != 0 && !ours_lineage.contains(&pid) && !within_tree(pid, ours, parents)
			})
			.collect();
		eligible.sort_unstable();
		eligible.dedup();
		eligible
	}

	fn app_candidates(
		sessions: &[u32],
		ours: u32,
		parents: &HashMap<u32, u32>,
		descendants: &HashSet<u32>,
		mut allowed: impl FnMut(u32) -> bool,
	) -> Vec<u32> {
		let mut candidates = HashSet::new();
		for pid in eligible_sessions(sessions, ours, parents) {
			if !descendants.contains(&pid) {
				candidates.extend(lineage(pid, parents));
			}
		}
		let pids: Vec<_> = candidates.into_iter().collect();
		let mut eligible = eligible_sessions(&pids, ours, parents);
		eligible.retain(|pid| !descendants.contains(pid) && allowed(*pid));
		eligible
	}

	fn select_roots(sessions: &[u32], ours: u32, parents: &HashMap<u32, u32>) -> Vec<u32> {
		let mut roots = eligible_sessions(sessions, ours, parents);
		let all = roots.clone();
		roots.retain(|&pid| {
			!all.iter().any(|&other| {
				other != pid
					&& within_tree(pid, other, parents)
					&& !within_tree(other, pid, parents)
			})
		});
		roots
	}

	fn track_descendants(ours: u32, parents: &HashMap<u32, u32>, known: &mut HashSet<u32>) {
		for &pid in parents.keys() {
			if pid != ours
				&& lineage(pid, parents)
					.iter()
					.skip(1)
					.any(|ancestor| *ancestor == ours || known.contains(ancestor))
			{
				known.insert(pid);
			}
		}
		known.retain(|pid| parents.contains_key(pid));
	}
	// pure-end

	struct Lane {
		input: Samples,
		pid: u32,
		name: String,
		peak: std::sync::atomic::AtomicU32,
		packets: AtomicU64,
		retired: AtomicBool,
		running: AtomicBool,
		error: AtomicI32,
		buffer: Mutex<Buffer>,
		born: Instant,
		seen: AtomicU64,
	}

	impl Sink for Lane {
		fn authorized(&self) -> bool {
			approved(self.input.filter, self.pid)
		}
		fn stopped(&self) -> bool {
			self.retired.load(Ordering::Acquire) || self.input.stopped()
		}
		fn epoch(&self) -> u64 {
			self.input.epoch()
		}
		fn push(&self, data: &[f32], epoch: u64) -> bool {
			// Any native packet proves the capture is alive, even one refused below because the
			// share is not ready yet, so the stall watchdog never retires a lane that is delivering.
			self.seen
				.store(self.born.elapsed().as_millis() as u64, Ordering::Relaxed);
			if self.stopped()
				|| !self.input.can_send()
				|| epoch != self.epoch()
				|| data.len() > MAX_AUDIO_SAMPLES
				|| !data.len().is_multiple_of(2)
			{
				return false;
			}
			self.packets.fetch_add(1, Ordering::Relaxed);
			let loudest = data
				.iter()
				.fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
			if loudest.is_finite() {
				self.peak.fetch_max(loudest.to_bits(), Ordering::Relaxed);
			}
			self.buffer
				.lock()
				.unwrap_or_else(PoisonError::into_inner)
				.append(data, epoch, LANE_CAP_SAMPLES);
			true
		}
		fn running(&self) {
			self.seen
				.store(self.born.elapsed().as_millis() as u64, Ordering::Relaxed);
			self.running.store(true, Ordering::Release);
		}
		fn restarts_on_epoch(&self) -> bool {
			false
		}
		fn activation_timeout(&self) -> Duration {
			LANE_ACTIVATION_TIMEOUT
		}
		fn serial_activation(&self) -> bool {
			false
		}
	}

	struct Running {
		lane: Arc<Lane>,
		thread: std::thread::JoinHandle<()>,
	}

	type Lanes = Mutex<Vec<Arc<Lane>>>;

	#[implement(IActivateAudioInterfaceCompletionHandler)]
	struct Completion {
		send: SyncSender<()>,
		// Keep the activation blob alive even if cancellation wins the completion race.
		_params: Arc<AUDIOCLIENT_ACTIVATION_PARAMS>,
	}

	impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
		fn ActivateCompleted(
			&self,
			_: Ref<'_, IActivateAudioInterfaceAsyncOperation>,
		) -> Result<()> {
			let _ = self.send.try_send(());
			Ok(())
		}
	}

	fn activation_params(pid: u32, mode: PROCESS_LOOPBACK_MODE) -> AUDIOCLIENT_ACTIVATION_PARAMS {
		AUDIOCLIENT_ACTIVATION_PARAMS {
			ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
			Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
				ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
					TargetProcessId: pid,
					ProcessLoopbackMode: mode,
				},
			},
		}
	}

	pub(super) fn run(
		input: &Samples,
		started: SyncSender<()>,
		window_process: Option<u32>,
	) -> Result<()> {
		// This dedicated thread initializes and releases all COM objects in one MTA.
		unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
		let result = if matches!(input.filter, AudioFilter::Apps(_)) {
			per_application(input, started)
		} else if let Some(pid) = window_process.filter(|_| input.filter == AudioFilter::Source) {
			if !shareable_window(pid) {
				Err(E_ACCESSDENIED.into())
			} else {
				// A window share carries that application's audio and nothing else.
				application_tree(input, started, pid)
			}
		} else if build_number() >= EXCLUDE_MIN_BUILD {
			note_mode("exclude");
			exclude_tree(input, started)
		} else {
			system_audio(input, started)
		};
		unsafe { CoUninitialize() };
		result
	}

	fn shareable_window(pid: u32) -> bool {
		if image_name(pid).eq_ignore_ascii_case("ApplicationFrameHost.exe") {
			return false;
		}
		let Ok(parents) = process_parents() else {
			return false;
		};
		let ours = std::process::id();
		pid != 0 && !lineage(ours, &parents).contains(&pid) && !within_tree(pid, ours, &parents)
	}

	fn application_tree(input: &Samples, started: SyncSender<()>, pid: u32) -> Result<()> {
		let mut started = Some(started);
		let begun = Instant::now();
		let steady = Steady {
			inner: input,
			timeout: ACTIVATION_TIMEOUT,
		};
		note_mode("application");
		while !input.stopped() {
			match capture(
				&steady,
				pid,
				PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
				&mut started,
			) {
				Ok(()) => {}
				// A specific refusal is final, but only while capture has never started: `started`
				// is read after the call, so a failure after a successful start is retried.
				// A slow or busy audio service is waited out, up to the patience, because
				// activation succeeds on a later try.
				Err(error)
					if started.is_some()
						&& (error.code() != E_FAIL || begun.elapsed() >= STARTUP_PATIENCE) =>
				{
					return Err(error);
				}
				// Later failures wait for the application to come back.
				Err(_) => std::thread::sleep(Duration::from_millis(250)),
			}
		}
		Ok(())
	}

	fn exclude_tree(input: &Samples, started: SyncSender<()>) -> Result<()> {
		let mut started = Some(started);
		while !input.stopped() {
			capture(
				input,
				std::process::id(),
				PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
				&mut started,
			)?;
		}
		Ok(())
	}

	fn system_audio(input: &Samples, started: SyncSender<()>) -> Result<()> {
		note_mode("per_application");
		per_application(input, started)
	}

	fn per_application(input: &Samples, started: SyncSender<()>) -> Result<()> {
		let lanes: Arc<Lanes> = Arc::new(Mutex::new(Vec::new()));
		let halt = Arc::new(AtomicBool::new(false));
		let (ready_send, ready) = sync_channel(1);
		let supervisor = {
			let (input, lanes, halt) = (input.clone(), lanes.clone(), halt.clone());
			std::thread::Builder::new()
				.name("screen-audio-sessions".into())
				.spawn(move || supervise_thread(&input, &lanes, &halt, ready_send))
				.map_err(|error| spawn_failure(&error))?
		};
		// The share is usable once audio sessions can be listed, even if nothing is playing yet.
		let listed = ready.recv_timeout(Duration::from_secs(10)).is_ok();
		if listed {
			let _ = started.try_send(());
			mix(input, &lanes, &supervisor);
		}
		halt.store(true, Ordering::Release);
		let supervised = supervisor.join().unwrap_or_else(|_| Err(E_FAIL.into()));
		match supervised {
			// The supervisor's own error names why it failed, so it outranks a generic one.
			Err(error) => Err(error),
			Ok(()) if listed => Ok(()),
			// Sessions could not be listed in time, and nothing says why.
			Ok(()) => Err(E_FAIL.into()),
		}
	}

	fn mix(input: &Samples, lanes: &Lanes, supervisor: &std::thread::JoinHandle<Result<()>>) {
		let mut metrics = Metrics::new(Scope::ScreenAudio);
		let mut frame = [0.0_f32; TICK_SAMPLES];
		let mut next = Instant::now() + MIX_TICK;
		let diagnostics =
			std::env::var_os("SEREIN_VOICE_DIAGNOSTICS").is_some_and(|value| value == "1");
		let mut ticks = 0_u32;
		while !input.stopped() && !supervisor.is_finished() {
			let now = Instant::now();
			if now < next {
				std::thread::sleep(next - now);
			} else if now - next > Duration::from_millis(100) {
				// Far behind (suspend or a stalled system): resume the clock instead of bursting.
				next = now;
			}
			next += MIX_TICK;
			let epoch = input.epoch();
			frame.fill(0.0);
			let active: Vec<Arc<Lane>> =
				lanes.lock().unwrap_or_else(PoisonError::into_inner).clone();
			for lane in &active {
				lane.buffer
					.lock()
					.unwrap_or_else(PoisonError::into_inner)
					.mix_into(&mut frame, epoch, LANE_PRIME_SAMPLES);
			}
			ticks = ticks.wrapping_add(1);
			if diagnostics && ticks.is_multiple_of(500) {
				// Which application carried sound in the last 5 s, to find where a voice comes from.
				for lane in &active {
					let peak = f32::from_bits(lane.peak.swap(0, Ordering::Relaxed));
					let packets = lane.packets.swap(0, Ordering::Relaxed);
					eprintln!(
						"[X-Cord voice Screen] lane pid={} exe={} peak={peak:.4} packets={packets}",
						lane.pid, lane.name
					);
				}
			}
			// Silence is sent too, so the stream keeps its cadence between sounds.
			let handed = input.push_at(&frame, epoch);
			if handed {
				metrics.capture(Capture::Chunks, 1);
			}
			// Before the share is ready the stream takes nothing, which is not a drop.
			metrics.poll(false, u64::from(!handed && input.can_send()), false, 0);
		}
	}

	fn supervise_thread(
		input: &Samples,
		lanes: &Lanes,
		halt: &AtomicBool,
		ready: SyncSender<()>,
	) -> Result<()> {
		let result = match unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
			Ok(()) => {
				let result = supervise(input, lanes, halt, ready);
				unsafe { CoUninitialize() };
				result
			}
			Err(error) => Err(error),
		};
		if let Err(error) = &result {
			abort(input, error.code().0);
		}
		result
	}

	fn nap(halt: &AtomicBool) {
		let slice = Duration::from_millis(25);
		for _ in 0..(SESSION_POLL.as_millis() / slice.as_millis()) {
			if halt.load(Ordering::Acquire) {
				return;
			}
			std::thread::sleep(slice);
		}
	}

	fn retire(entry: &Running, lanes: &Lanes) {
		entry.lane.retired.store(true, Ordering::Release);
		lanes
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.retain(|lane| !Arc::ptr_eq(lane, &entry.lane));
	}

	fn supervise(
		input: &Samples,
		lanes: &Lanes,
		halt: &AtomicBool,
		ready: SyncSender<()>,
	) -> Result<()> {
		let ours = std::process::id();
		let mut ready = Some(ready);
		let mut running: HashMap<u32, Running> = HashMap::new();
		let mut retiring: Vec<std::thread::JoinHandle<()>> = Vec::new();
		let mut cooldown: HashMap<u32, Instant> = HashMap::new();
		// Failures in a row per application, which set how long its restart waits.
		let mut failures: HashMap<u32, u32> = HashMap::new();
		let mut errors = 0_u32;
		// Playing applications whose capture failed for a reason other than access, with the
		// error, and since when nothing has worked while some of them were failing.
		let mut blamed: HashMap<u32, i32> = HashMap::new();
		let mut failing_since: Option<Instant> = None;
		// Whether any lane has delivered during this share. After that, a lane that fails is
		// retried for as long as the share lasts instead of closing the stream.
		let mut delivered = false;
		// Since when no lane thread could be created.
		let mut unstartable: Option<Instant> = None;
		// Applications already named in the opt-in report, so a restarting lane names itself once.
		let mut announced: HashSet<u32> = HashSet::new();
		// Processes that descend from X-Cord, kept across polls so orphans stay excluded.
		let mut descendants: HashSet<u32> = HashSet::new();
		// Playing applications that found every lane taken by another playing one.
		let mut over_capacity: HashSet<u32> = HashSet::new();
		let result = (|| -> Result<()> {
			while !halt.load(Ordering::Acquire) && !input.stopped() {
				let wanted = match applications(ours, &mut descendants, input.filter, false) {
					Ok(wanted) => {
						errors = 0;
						wanted
					}
					Err(error) => {
						errors += 1;
						// A failure before the first listing means audio cannot start at all. Later
						// ones may be momentary, so lanes that work keep running meanwhile.
						if ready.is_some() || errors >= 20 {
							return Err(error);
						}
						nap(halt);
						continue;
					}
				};
				if let Some(ready) = ready.take() {
					let _ = ready.try_send(());
				}
				let gone: Vec<u32> = running
					.keys()
					.copied()
					.filter(|pid| !wanted.contains_key(pid))
					.collect();
				for pid in gone {
					if let Some(entry) = running.remove(&pid) {
						retire(&entry, lanes);
						retiring.push(entry.thread);
					}
				}
				let ended: Vec<u32> = running
					.iter()
					.filter(|(_, entry)| entry.thread.is_finished())
					.map(|(pid, _)| *pid)
					.collect();
				for pid in ended {
					if let Some(entry) = running.remove(&pid) {
						retire(&entry, lanes);
						let _ = entry.thread.join();
						let code = entry.lane.error.load(Ordering::Acquire);
						// Elevated or protected processes refuse capture; that says nothing about support.
						if code != 0 && code != E_ACCESSDENIED.0 {
							blamed.entry(pid).or_insert(code);
						}
						let streak = if entry.lane.running.load(Ordering::Acquire) {
							// It delivered before ending: an application restart, not a failure.
							failures.remove(&pid);
							0
						} else {
							let count = failures.entry(pid).or_insert(0);
							*count += 1;
							*count - 1
						};
						let wait = (LANE_RETRY_MIN * 2_u32.saturating_pow(streak.min(8)))
							.min(LANE_RETRY_MAX);
						cooldown.insert(pid, Instant::now() + wait);
					}
				}
				// A playing application whose lane has gone quiet is captured afresh.
				let stalled: Vec<u32> = running
					.iter()
					.filter(|(pid, entry)| {
						wanted.get(*pid) == Some(&true)
							&& entry.lane.running.load(Ordering::Acquire)
							&& (entry.lane.born.elapsed().as_millis() as u64)
								.saturating_sub(entry.lane.seen.load(Ordering::Relaxed))
								>= LANE_STALL.as_millis() as u64
					})
					.map(|(pid, _)| *pid)
					.collect();
				for pid in stalled {
					if let Some(entry) = running.remove(&pid) {
						retire(&entry, lanes);
						retiring.push(entry.thread);
						cooldown.insert(pid, Instant::now() + LANE_RETRY_MIN);
					}
				}
				// Only a lane of a playing application counts as delivering: an idle one has
				// nothing to capture, so it says nothing about whether playing audio works.
				let healthy = running.iter().any(|(pid, entry)| {
					wanted.get(pid) == Some(&true) && entry.lane.running.load(Ordering::Acquire)
				});
				// A playing application whose lane is still activating is pending; idle lanes
				// are not, so they cannot postpone reporting a failure.
				let playing_pending = running.keys().any(|pid| wanted.get(pid) == Some(&true));
				// An idle application has nothing to capture, so its failure is not one.
				blamed.retain(|pid, _| wanted.get(pid) == Some(&true));
				delivered |= healthy;
				if healthy || blamed.is_empty() || delivered {
					// Something works, or nothing playing has failed: any later failure starts afresh.
					failing_since = None;
					if healthy || delivered {
						blamed.clear();
					}
				} else {
					let since = *failing_since.get_or_insert_with(Instant::now);
					// Failures return instantly while a working capture takes a moment to start,
					// so judge only after a grace period, with nothing still starting.
					// A generic failure is usually a slow or busy audio service, so it gets longer.
					let grace = if blamed.values().all(|&code| code == E_FAIL.0) {
						STARTUP_PATIENCE
					} else {
						ACTIVATION_GRACE
					};
					if !playing_pending && since.elapsed() >= grace {
						// Playing applications cannot be captured; report why instead of sharing silence.
						// Prefer a specific cause over the generic E_FAIL of a timed-out activation.
						let code = blamed
							.iter()
							.min_by_key(|(pid, code)| (**code == E_FAIL.0, **pid))
							.map_or(E_FAIL.0, |(_, &code)| code);
						return Err(HRESULT(code).into());
					}
				}
				let now = Instant::now();
				cooldown.retain(|_, until| *until > now);
				// Playing applications first, so idle sessions cannot hold every lane.
				let mut order: Vec<(u32, bool)> =
					wanted.iter().map(|(&pid, &active)| (pid, active)).collect();
				order.sort_by_key(|&(pid, active)| (!active, pid));
				let mut spawn_error = None;
				for (pid, active) in order {
					if running.contains_key(&pid) || cooldown.contains_key(&pid) {
						continue;
					}
					// Idle applications start only once playing ones are up, so activating them
					// cannot delay the audio that is actually playing.
					if !active
						&& running
							.values()
							.any(|entry| !entry.lane.running.load(Ordering::Acquire))
					{
						continue;
					}
					if running.len() >= MAX_LANES {
						// Only a playing application may take the lane of an idle one.
						if !active {
							break;
						}
						let Some(idle) = running
							.keys()
							.copied()
							.find(|other| wanted.get(other) != Some(&true))
						else {
							// Every lane carries a playing application. This one is not captured, so
							// say so in the opt-in report instead of leaving it silently out.
							if over_capacity.insert(pid)
								&& std::env::var_os("SEREIN_VOICE_DIAGNOSTICS")
									.is_some_and(|value| value == "1")
							{
								eprintln!(
									"[X-Cord voice Screen] lane_limit={MAX_LANES} not_captured pid={pid} exe={}",
									image_name(pid)
								);
							}
							continue;
						};
						if let Some(entry) = running.remove(&idle) {
							retire(&entry, lanes);
							retiring.push(entry.thread);
						}
					}
					let lane = Arc::new(Lane {
						input: input.clone(),
						pid,
						name: image_name(pid),
						peak: std::sync::atomic::AtomicU32::new(0),
						packets: AtomicU64::new(0),
						retired: AtomicBool::new(false),
						running: AtomicBool::new(false),
						error: AtomicI32::new(0),
						buffer: Mutex::new(Buffer::new()),
						born: Instant::now(),
						seen: AtomicU64::new(0),
					});
					let worker = lane.clone();
					let thread = match std::thread::Builder::new()
						.name("screen-audio-app".into())
						.spawn(move || lane_worker(&worker, pid))
					{
						Ok(thread) => thread,
						Err(error) => {
							// Another attempt would fail the same way; wait for the next poll.
							spawn_error = Some(spawn_failure(&error));
							break;
						}
					};
					lanes
						.lock()
						.unwrap_or_else(PoisonError::into_inner)
						.push(lane.clone());
					let name = lane.name.clone();
					over_capacity.remove(&pid);
					running.insert(pid, Running { lane, thread });
					if announced.insert(pid)
						&& std::env::var_os("SEREIN_VOICE_DIAGNOSTICS")
							.is_some_and(|value| value == "1")
					{
						eprintln!(
							"[X-Cord voice Screen] app_capture pid={pid} exe={} playing={active}",
							name
						);
					}
				}
				match spawn_error {
					// With no lane working, threads that can never be created are a failure.
					Some(error) if !healthy => {
						let since = *unstartable.get_or_insert_with(Instant::now);
						if since.elapsed() >= ACTIVATION_GRACE {
							return Err(error);
						}
					}
					// Another lane keeps the share's audio going; try again on the next poll.
					_ => unstartable = None,
				}
				let (done, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut retiring)
					.into_iter()
					.partition(std::thread::JoinHandle::is_finished);
				retiring = pending;
				for thread in done {
					let _ = thread.join();
				}
				nap(halt);
			}
			Ok(())
		})();
		for (_, entry) in running.drain() {
			retire(&entry, lanes);
			retiring.push(entry.thread);
		}
		for thread in retiring {
			let _ = thread.join();
		}
		result
	}

	fn lane_worker(lane: &Lane, pid: u32) {
		if let Err(error) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
			lane.error.store(error.code().0, Ordering::Release);
			return;
		}
		while !lane.stopped() {
			if let Err(error) = capture(
				lane,
				pid,
				PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
				&mut None,
			) {
				if !lane.stopped() {
					lane.error.store(error.code().0, Ordering::Release);
				}
				break;
			}
		}
		unsafe { CoUninitialize() };
	}

	fn applications(
		ours: u32,
		descendants: &mut HashSet<u32>,
		filter: AudioFilter,
		discovery: bool,
	) -> Result<HashMap<u32, bool>> {
		let mut sessions = render_sessions()?;
		let parents = process_parents()?;
		let mut engines: HashMap<u32, bool> = HashMap::new();
		sessions.retain(|&(pid, _)| !*engines.entry(pid).or_insert_with(|| is_audio_engine(pid)));
		// What X-Cord started stays excluded after its parent exits and orphans it.
		track_descendants(ours, &parents, descendants);
		sessions.retain(|&(pid, _)| !descendants.contains(&pid));
		let pids: Vec<u32> = sessions.iter().map(|&(pid, _)| pid).collect();
		let granted = if matches!(filter, AudioFilter::Apps(ids) if ids.iter().any(|&id| id != 0)) {
			app_candidates(&pids, ours, &parents, descendants, |pid| {
				!*engines.entry(pid).or_insert_with(|| is_audio_engine(pid))
					&& approved(filter, pid)
			})
		} else {
			Vec::new()
		};
		let selected = if discovery {
			// Keep children independently selectable, including previously granted roots.
			let mut choices = eligible_sessions(&pids, ours, &parents);
			choices.extend(granted);
			choices.sort_unstable();
			choices.dedup();
			choices
		} else if matches!(filter, AudioFilter::Apps(_)) {
			select_roots(&granted, ours, &parents)
		} else {
			select_roots(&pids, ours, &parents)
		};
		Ok(selected
			.into_iter()
			.map(|root| {
				// A tree is playing when any session inside it is.
				let playing = sessions
					.iter()
					.any(|&(pid, active)| active && within_tree(pid, root, &parents));
				(root, playing)
			})
			.collect())
	}

	fn approved(filter: AudioFilter, pid: u32) -> bool {
		!matches!(filter, AudioFilter::Apps(_))
			|| app(pid).is_some_and(|item| filter.allows(item.id))
	}

	fn app(pid: u32) -> Option<client_core::screen::AudioApp> {
		let (process, name) = process_image(pid)?;
		let mut created = FILETIME::default();
		// SAFETY: the owned process handle is live and each output has distinct storage.
		unsafe {
			GetProcessTimes(
				HANDLE(process.as_raw_handle()),
				&mut created,
				&mut FILETIME::default(),
				&mut FILETIME::default(),
				&mut FILETIME::default(),
			)
		}
		.ok()?;
		let start = (u128::from(created.dwHighDateTime) << 32) | u128::from(created.dwLowDateTime);
		client_core::screen::AudioApp::new(pid, start, name)
	}

	pub(super) fn audio_apps(
		filter: client_core::screen::AudioFilter,
	) -> Vec<client_core::screen::AudioApp> {
		// Called on the dedicated source discovery thread.
		if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
			return Vec::new();
		}
		let apps =
			applications(std::process::id(), &mut HashSet::new(), filter, true).unwrap_or_default();
		unsafe { CoUninitialize() };
		let mut apps: Vec<_> = apps.into_iter().collect();
		// A newly active parent must not evict a narrower grant at the picker limit.
		apps.sort_by_cached_key(|&(pid, active)| (!approved(filter, pid), !active, pid));
		apps.into_iter()
			.filter_map(|(pid, _)| app(pid))
			.take(client_core::screen::MAX_AUDIO_APPS)
			.collect()
	}

	fn render_sessions() -> Result<Vec<(u32, bool)>> {
		let enumerator: IMMDeviceEnumerator =
			unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
		let devices = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)? };
		let mut sessions = Vec::new();
		let (mut inspected, mut failure) = (0_u32, None);
		for index in 0..unsafe { devices.GetCount()? } {
			match endpoint_sessions(&devices, index) {
				Ok(found) => {
					inspected += 1;
					sessions.extend(found);
				}
				Err(error) => failure = Some(error),
			}
		}
		match failure {
			Some(error) if inspected == 0 => Err(error),
			_ => Ok(sessions),
		}
	}

	fn endpoint_sessions(devices: &IMMDeviceCollection, index: u32) -> Result<Vec<(u32, bool)>> {
		let device = unsafe { devices.Item(index)? };
		let manager = unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)? };
		let sessions = unsafe { manager.GetSessionEnumerator()? };
		let mut found = Vec::new();
		for session in 0..unsafe { sessions.GetCount()? } {
			// A session can end between the count and the read, so one that cannot be read is skipped.
			let Ok(control) = (unsafe { sessions.GetSession(session) }) else {
				continue;
			};
			let Ok(control) = control.cast::<IAudioSessionControl2>() else {
				continue;
			};
			// S_OK means the shared system-sounds session, which has no application.
			if unsafe { control.IsSystemSoundsSession() }.0 == 0 {
				continue;
			}
			let state = unsafe { control.GetState() }.ok();
			if state == Some(AudioSessionStateExpired) {
				continue;
			}
			if let Ok(pid) = unsafe { control.GetProcessId() } {
				found.push((pid, state == Some(AudioSessionStateActive)));
			}
		}
		Ok(found)
	}

	fn process_parents() -> Result<HashMap<u32, u32>> {
		let mut parents = HashMap::new();
		let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)? };
		// The owned handle closes the snapshot on every path.
		let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot.0) };
		let handle = HANDLE(snapshot.as_raw_handle());
		// PROCESSENTRY32W is plain data for which all-zero is valid; dwSize is the version tag.
		let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
		entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
		unsafe { Process32FirstW(handle, &mut entry)? };
		loop {
			parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
			match unsafe { Process32NextW(handle, &mut entry) } {
				Ok(()) => {}
				// The list ends with ERROR_NO_MORE_FILES; any other error is a truncated snapshot.
				Err(error) if error.code() == HRESULT::from_win32(ERROR_NO_MORE_FILES.0) => break,
				Err(error) => return Err(error),
			}
		}
		Ok(parents)
	}

	fn activate(sink: &dyn Sink, pid: u32, mode: PROCESS_LOOPBACK_MODE) -> Result<IAudioClient> {
		// The whole-share capture activates alone. Lanes do not wait for each other: a stuck
		// application would otherwise hold up the one that is actually playing.
		static ACTIVATING: Mutex<()> = Mutex::new(());
		let _turn = if sink.serial_activation() {
			Some(loop {
				match ACTIVATING.try_lock() {
					Ok(guard) => break guard,
					Err(std::sync::TryLockError::Poisoned(poisoned)) => {
						break poisoned.into_inner();
					}
					Err(std::sync::TryLockError::WouldBlock) => {
						if sink.stopped() {
							return Err(E_FAIL.into());
						}
						std::thread::sleep(Duration::from_millis(20));
					}
				}
			})
		} else {
			None
		};
		let params = Arc::new(activation_params(pid, mode));
		let (send, done) = sync_channel(1);
		let completion: IActivateAudioInterfaceCompletionHandler = Completion {
			send,
			_params: params.clone(),
		}
		.into();
		// The blob points into `params`; PROPVARIANT's Rust Drop would call
		// PropVariantClear and try to free that Arc allocation with CoTaskMemFree.
		// The completion handler owns `params` for the whole async activation.
		let variant = ManuallyDrop::new(PROPVARIANT {
			Anonymous: PROPVARIANT_0 {
				Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
					vt: VT_BLOB,
					Anonymous: PROPVARIANT_0_0_0 {
						blob: BLOB {
							cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
							pBlobData: Arc::as_ptr(&params).cast_mut().cast(),
						},
					},
					..Default::default()
				}),
			},
		});
		// The native operation retains the agile completion handler and its immutable blob.
		let operation = unsafe {
			ActivateAudioInterfaceAsync(
				VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
				&IAudioClient::IID,
				Some(&*variant),
				&completion,
			)?
		};
		let deadline = Instant::now() + sink.activation_timeout();
		loop {
			if sink.stopped() || Instant::now() >= deadline {
				return Err(E_FAIL.into());
			}
			if done.recv_timeout(Duration::from_millis(50)).is_ok() {
				break;
			}
		}
		let mut status = HRESULT(0);
		let mut activated = None;
		// Completion has fired; GetActivateResult returns an owned COM reference.
		unsafe { operation.GetActivateResult(&mut status, &mut activated)? };
		drop(operation);
		status.ok()?;
		activated.ok_or(E_FAIL)?.cast()
	}

	fn capture(
		sink: &dyn Sink,
		pid: u32,
		mode: PROCESS_LOOPBACK_MODE,
		started: &mut Option<SyncSender<()>>,
	) -> Result<()> {
		if sink.stopped() {
			return Err(E_FAIL.into());
		}
		let event = unsafe { CreateEventW(None, false, false, None)? };
		// Created before the client so it stays open until the client's COM references are released.
		let event = unsafe { OwnedHandle::from_raw_handle(event.0) };
		let client = activate(sink, pid, mode)?;
		// Revalidate after asynchronous activation, before accepting any samples.
		if !sink.authorized() {
			return Err(E_ACCESSDENIED.into());
		}
		if sink.stopped() {
			return Err(E_FAIL.into());
		}
		let format = WAVEFORMATEX {
			wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
			nChannels: 2,
			nSamplesPerSec: 48_000,
			nAvgBytesPerSec: 48_000 * 8,
			nBlockAlign: 8,
			wBitsPerSample: 32,
			cbSize: 0,
		};
		// Native conversion gives stereo 48 kHz independently of physical output formats.
		unsafe {
			client.Initialize(
				AUDCLNT_SHAREMODE_SHARED,
				AUDCLNT_STREAMFLAGS_LOOPBACK
					| AUDCLNT_STREAMFLAGS_EVENTCALLBACK
					| AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
				0,
				0,
				&format,
				None,
			)?;
		}
		// Endpoint capacity can exceed the size of an individual loopback packet.
		// packets() bounds each GetBuffer result before constructing a slice.
		let capture: IAudioCaptureClient = unsafe { client.GetService()? };
		unsafe { client.SetEventHandle(HANDLE(event.as_raw_handle()))? };
		if sink.stopped() {
			return Err(E_FAIL.into());
		}
		let epoch = sink.epoch();
		let mut metrics = Metrics::new(Scope::ScreenAudio);
		metrics.checkpoint();
		let start = metrics.start();
		unsafe { client.Start()? };
		metrics.finish(Stage::CaptureRestart, start);
		metrics.checkpoint();
		sink.running();
		if let Some(started) = started.take() {
			let _ = started.try_send(());
		}
		let result = packets(sink, &capture, &event, epoch, &mut metrics);
		// Always stop before releasing the capture client and event, including packet errors.
		let stopped = unsafe { client.Stop() };
		result.and(stopped)
	}

	fn packets(
		sink: &dyn Sink,
		capture: &IAudioCaptureClient,
		event: &OwnedHandle,
		epoch: u64,
		metrics: &mut Metrics,
	) -> Result<()> {
		while !sink.stopped() {
			if sink.restarts_on_epoch() && sink.epoch() != epoch {
				// Stop/Reset/Start can leave process loopback permanently empty on Windows.
				// Recreate it instead; the old client's immutable epoch prevents buffered
				// audio from being relabeled across the encryption transition.
				metrics.poll(true, 0, false, 0);
				metrics.checkpoint();
				return Ok(());
			}
			match unsafe { WaitForSingleObject(HANDLE(event.as_raw_handle()), 50) } {
				WAIT_TIMEOUT => {
					metrics.poll(false, 0, true, 0);
					continue;
				}
				WAIT_OBJECT_0 => {}
				_ => return Err(E_FAIL.into()),
			}
			let mut dropped = 0;
			// Bound work per wakeup as well as the bytes in each packet.
			for _ in 0..32 {
				if sink.stopped() || unsafe { capture.GetNextPacketSize()? } == 0 {
					break;
				}
				let start = metrics.start();
				let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
				unsafe { capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)? };
				metrics.finish(Stage::CaptureRead, start);
				let count = (frames as usize).saturating_mul(2);
				let valid = count <= MAX_AUDIO_SAMPLES
					&& (flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0
						|| (!data.is_null() && data.align_offset(align_of::<f32>()) == 0));
				// A lane that never restarts labels each packet with the generation current now.
				let epoch = if sink.restarts_on_epoch() {
					epoch
				} else {
					sink.epoch()
				};
				if valid && count != 0 {
					let start = metrics.start();
					let queued = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
						sink.push(&[0.0; MAX_AUDIO_SAMPLES][..count], epoch)
					} else {
						// WASAPI guarantees frames of the initialized format until ReleaseBuffer.
						sink.push(
							unsafe { std::slice::from_raw_parts(data.cast::<f32>(), count) },
							epoch,
						)
					};
					if queued {
						metrics.finish(Stage::CaptureQueue, start);
					} else {
						dropped += 1;
					}
				}
				unsafe { capture.ReleaseBuffer(frames)? };
				if !valid {
					return Err(E_FAIL.into());
				}
			}
			metrics.poll(false, dropped, false, 0);
		}
		Ok(())
	}

	#[cfg(test)]
	mod tests {
		use super::*;

		#[tokio::test]
		#[ignore = "requires Windows build 20348+ and a process-loopback device"]
		async fn display_loopback_delivers_packets_across_restarts() {
			// The legacy per-application mixer can emit silence without any native packets.
			assert!(
				build_number() >= EXCLUDE_MIN_BUILD,
				"this test requires exclude-tree loopback on Windows build {EXCLUDE_MIN_BUILD}+"
			);

			let mut successes = 0;
			for _ in 0..20 {
				let (send, mut receive) = tokio::sync::mpsc::channel(4);
				let epoch = Arc::new(AtomicU64::new(1));
				let Ok(_audio) = Audio::start(
					send,
					Arc::new(AtomicBool::new(false)),
					Arc::new(AtomicBool::new(true)),
					Arc::new(AtomicBool::new(true)),
					epoch.clone(),
					None,
					AudioFilter::System,
				) else {
					continue;
				};
				let delivered = async {
					for generation in [1, 2] {
						epoch.store(generation, Ordering::Release);
						loop {
							let chunk = receive.recv().await?;
							if chunk.epoch == generation && !chunk.samples.is_empty() {
								break;
							}
						}
					}
					Some(())
				};
				if matches!(
					tokio::time::timeout(Duration::from_secs(5), delivered).await,
					Ok(Some(()))
				) {
					successes += 1;
				}
			}
			assert_eq!(successes, 20, "expected audio before and after each rekey");
		}

		fn parents(links: &[(u32, u32)]) -> HashMap<u32, u32> {
			links.iter().copied().collect()
		}

		#[test]
		fn activation_selects_the_requested_loopback_mode() {
			let params = activation_params(42, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE);
			assert_eq!(
				params.ActivationType,
				AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK
			);
			let process = unsafe { params.Anonymous.ProcessLoopbackParams };
			assert_eq!(process.TargetProcessId, 42);
			assert_eq!(
				process.ProcessLoopbackMode,
				PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE
			);
			let include = activation_params(7, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE);
			let process = unsafe { include.Anonymous.ProcessLoopbackParams };
			assert_eq!(
				process.ProcessLoopbackMode,
				PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE
			);
		}

		#[test]
		fn application_capture_never_includes_serein_or_its_ancestors() {
			// 1 launcher -> 10 X-Cord -> 11 webview; 2 browser -> 3 browser helper; 4 game.
			let tree = parents(&[(10, 1), (11, 10), (3, 2), (2, 0), (4, 0), (1, 0)]);
			// X-Cord, its child, and the launcher X-Cord descends from are all skipped.
			assert_eq!(select_roots(&[10, 11, 1, 4, 0], 10, &tree), vec![4]);
			// Refreshing the picker still offers the helper after the browser starts playing.
			assert_eq!(eligible_sessions(&[3, 2, 3, 1, 11], 10, &tree), vec![2, 3]);
			// A helper inside an already selected browser tree is not captured twice.
			assert_eq!(select_roots(&[3, 2, 4], 10, &tree), vec![2, 4]);
			// Without its parent selected, the helper is its own root.
			assert_eq!(select_roots(&[3], 10, &tree), vec![3]);

			// Only the helper still owns a session. Keep the granted browser lane active.
			let excluded = HashSet::from([11]);
			let granted = app_candidates(&[3], 10, &tree, &excluded, |pid| pid == 2);
			assert_eq!(granted, vec![2]);
			assert!(within_tree(3, granted[0], &tree));
			assert_eq!(
				app_candidates(&[2, 3, 11, 1], 10, &tree, &excluded, |pid| pid != 2),
				vec![3]
			);
			assert!(
				app_candidates(&[3], 10, &tree, &HashSet::from([2]), |pid| pid == 2).is_empty()
			);
		}

		#[test]
		fn stale_parent_cycles_neither_hang_nor_hide_applications() {
			let tree = parents(&[(5, 6), (6, 5)]);
			assert_eq!(select_roots(&[5, 6], 10, &tree), vec![5, 6]);
			// X-Cord 10 descends from 1, which sits in a loop with 2: both are ancestors.
			let tree = parents(&[(10, 1), (1, 2), (2, 1), (4, 0)]);
			assert_eq!(select_roots(&[1, 2, 4], 10, &tree), vec![4]);
		}

		#[test]
		fn orphaned_descendants_stay_excluded() {
			let mut known = HashSet::new();
			// 10 is X-Cord; 11 its helper; 12 started by the helper; 4 is unrelated.
			track_descendants(
				10,
				&parents(&[(10, 1), (11, 10), (12, 11), (4, 0)]),
				&mut known,
			);
			assert_eq!(known, HashSet::from([11, 12]));
			// The helper exits: 12 keeps its stale link to 11, and 13 starts under 12.
			track_descendants(
				10,
				&parents(&[(10, 1), (12, 11), (13, 12), (4, 0)]),
				&mut known,
			);
			assert_eq!(known, HashSet::from([12, 13]));
			// An unrelated process never joins.
			assert!(!known.contains(&4));
			// A recorded process that has exited is forgotten.
			track_descendants(10, &parents(&[(10, 1), (4, 0)]), &mut known);
			assert!(known.is_empty());
		}

		#[test]
		fn mixed_lanes_sum_and_discard_other_epochs() {
			let mut first = Buffer::new();
			let mut second = Buffer::new();
			first.append(&[0.25, -0.25, 0.5, 0.5], 3, 8);
			second.append(&[0.25, 0.25], 3, 8);
			let mut frame = [0.0; 4];
			first.mix_into(&mut frame, 3, 0);
			second.mix_into(&mut frame, 3, 0);
			assert_eq!(frame, [0.5, 0.0, 0.5, 0.5]);
			// Audio captured before an encryption transition never leaves under the new epoch.
			let mut stale = Buffer::new();
			stale.append(&[1.0, 1.0], 3, 8);
			let mut frame = [0.0; 2];
			stale.mix_into(&mut frame, 4, 0);
			assert_eq!(frame, [0.0, 0.0]);
			assert!(stale.samples.is_empty());
			// A lane waits for its fill before playing, and again after running dry.
			let mut lane = Buffer::new();
			let mut frame = [0.0; 2];
			lane.append(&[1.0, 1.0], 3, 16);
			lane.mix_into(&mut frame, 3, 4);
			assert_eq!(frame, [0.0, 0.0]);
			lane.append(&[2.0, 2.0], 3, 16);
			lane.mix_into(&mut frame, 3, 4);
			assert_eq!(frame, [1.0, 1.0]);
			let mut frame = [0.0; 2];
			lane.mix_into(&mut frame, 3, 4);
			assert_eq!(frame, [2.0, 2.0]);
			let mut frame = [0.0; 2];
			lane.mix_into(&mut frame, 3, 4);
			assert_eq!(frame, [0.0, 0.0]);
			assert!(!lane.primed);
			// A lane that falls behind keeps only the newest samples.
			let mut behind = Buffer::new();
			behind.append(&[1.0, 1.0, 2.0, 2.0, 3.0, 3.0], 3, 4);
			assert_eq!(behind.samples, [2.0, 2.0, 3.0, 3.0]);
		}
	}
}

#[derive(Clone)]
struct Samples {
	#[cfg(target_os = "windows")]
	filter: client_core::screen::AudioFilter,
	send: Sender<AudioChunk>,
	stop: Arc<AtomicBool>,
	ready: Arc<AtomicBool>,
	active: Arc<AtomicBool>,
	epoch: Arc<AtomicU64>,
	failed: Arc<AtomicBool>,
	#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
	code: Arc<AtomicI32>,
}

impl Samples {
	fn can_send(&self) -> bool {
		self.ready.load(Ordering::Acquire) && self.active.load(Ordering::Acquire)
	}

	#[cfg(test)]
	fn push(&self, data: &[f32]) {
		let epoch = self.epoch.load(Ordering::Acquire);
		self.push_at(data, epoch);
	}

	fn push_at(&self, data: &[f32], epoch: u64) -> bool {
		if self.stop.load(Ordering::Acquire)
			|| !self.can_send()
			|| epoch != self.epoch.load(Ordering::Acquire)
		{
			return false;
		}
		if data.len() > MAX_AUDIO_SAMPLES || !data.len().is_multiple_of(2) {
			self.failed.store(true, Ordering::Release);
			self.stop.store(true, Ordering::Release);
			return false;
		}
		if data.is_empty() {
			return false;
		}
		// Reserve first: a stalled transport must not allocate for dropped packets.
		if let Ok(permit) = self.send.try_reserve() {
			let samples = data
				.iter()
				.map(|&sample| {
					if sample.is_finite() {
						sample.clamp(-1.0, 1.0)
					} else {
						0.0
					}
				})
				.collect();
			if !self.stop.load(Ordering::Acquire)
				&& self.can_send()
				&& epoch == self.epoch.load(Ordering::Acquire)
			{
				permit.send(AudioChunk { samples, epoch });
				return true;
			}
		}
		false
	}
}

#[cfg(target_os = "windows")]
pub(super) fn audio_apps(
	filter: client_core::screen::AudioFilter,
) -> Vec<client_core::screen::AudioApp> {
	native::audio_apps(filter)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn loopback_samples_are_gated_sanitized_and_bounded() {
		let (send, mut receive) = tokio::sync::mpsc::channel(1);
		let samples = Samples {
			#[cfg(target_os = "windows")]
			filter: Default::default(),
			send,
			stop: Arc::new(AtomicBool::new(false)),
			ready: Arc::new(AtomicBool::new(false)),
			active: Arc::new(AtomicBool::new(true)),
			epoch: Arc::new(AtomicU64::new(7)),
			failed: Arc::new(AtomicBool::new(false)),
			code: Arc::new(AtomicI32::new(0)),
		};
		assert!(!samples.push_at(&[0.25, -0.25], 7));
		assert!(receive.try_recv().is_err());
		samples.ready.store(true, Ordering::Release);
		assert!(samples.push_at(&[f32::NAN, f32::INFINITY, -2.0, 2.0], 7));
		assert!(!samples.push_at(&[0.5, -0.5], 7)); // Full queue drops the new chunk.
		samples.epoch.store(8, Ordering::Release);
		let chunk = receive.try_recv().unwrap();
		assert_eq!(chunk.samples, vec![0.0, 0.0, -1.0, 1.0]);
		assert_eq!(chunk.epoch, 7); // Queued samples retain their capture generation.
		assert!(receive.try_recv().is_err());
		assert!(!samples.push_at(&[0.25, -0.25], 7)); // A native wakeup across rekey is stale.
		assert!(receive.try_recv().is_err());
		samples.push(&vec![0.0; MAX_AUDIO_SAMPLES]);
		let chunk = receive.try_recv().unwrap();
		assert_eq!(chunk.samples.len(), MAX_AUDIO_SAMPLES);
		assert_eq!(chunk.epoch, 8);
		samples.stop.store(true, Ordering::Release);
		samples.push(&[0.25, -0.25]);
		assert!(receive.try_recv().is_err());
		samples.stop.store(false, Ordering::Release);
		samples.push(&vec![0.0; MAX_AUDIO_SAMPLES + 2]);
		assert!(samples.failed.load(Ordering::Acquire));
		assert!(samples.stop.load(Ordering::Acquire));
		assert!(receive.try_recv().is_err());
	}
}
