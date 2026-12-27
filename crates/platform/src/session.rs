
use std::sync::{
	Arc,
	atomic::{AtomicU8, Ordering},
};

const QUERY_END: u8 = 2;
const ENDING: u8 = 3;

#[derive(Clone, Debug)]
pub struct Monitor {
	state: Arc<AtomicU8>,
}

impl Monitor {
	#[cfg(target_os = "linux")]
	pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
		let runtime = tokio::runtime::Handle::try_current().ok()?;
		let state = Arc::new(AtomicU8::new(1));
		let watched = state.clone();
		runtime.spawn(async move {
			if let Err(error) = watch(&watched, &wake).await {
				eprintln!("Session end monitor unavailable ({error}); logout may wait for X-Cord.");
			}
		});
		Some(Self { state })
	}

	#[cfg(not(target_os = "linux"))]
	pub fn start(_wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
		None
	}

	pub fn ending(&self) -> bool {
		self.state.load(Ordering::Acquire) >= QUERY_END
	}

	pub fn ended(&self) -> bool {
		self.state.load(Ordering::Acquire) == ENDING
	}
}

#[cfg(target_os = "linux")]
async fn watch(state: &AtomicU8, wake: &impl Fn()) -> ashpd::Result<()> {
	use ashpd::desktop::inhibit::{InhibitProxy, SessionState};
	use futures_util::StreamExt;
	let proxy = InhibitProxy::new().await?;
	// Subscribe first: the portal sends the current state right after creating the monitor.
	let mut changes = std::pin::pin!(proxy.receive_state_changed().await?);
	let session = proxy.create_monitor(None, Default::default()).await?;
	while let Some(change) = changes.next().await {
		let value = change.session_state();
		state.store(value as u8, Ordering::Release);
		wake();
		if value == SessionState::QueryEnd {
			// X-Cord never blocks logout, so answer at once instead of making the session wait.
			proxy.query_end_response(&session).await?;
		}
	}
	Ok(())
}
