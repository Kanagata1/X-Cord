
use crate::extensions::{account_key, read_bounded, write_device_file};
use eframe::egui;
use extensions::StartScreen;
use serde::{Deserialize, Serialize};
use std::{
	path::{Path, PathBuf},
	sync::{
		Arc,
		mpsc::{self, TryRecvError},
	},
	time::Instant,
};

const MAX_SAVE_ATTEMPTS: u32 = 3;
const RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(1);
const SAVE_ERROR: &str = "Start screen could not be saved";
const BUDGET_ERROR: &str = "Start screen exceeds its device storage budget";

const FILE: &str = "start-screen.json";
pub const MAX_FILE_BYTES: usize = extensions::MAX_START_FRAME_BYTES.div_ceil(3) * 4 + 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
	account: String,
	plugin: String,
	screen: StartScreen,
}

#[derive(Serialize)]
struct SavedRef<'a> {
	account: &'a str,
	plugin: &'a str,
	screen: &'a StartScreen,
}

#[derive(Clone)]
struct Owner {
	account: String,
	plugin: String,
	screen: Arc<ui::DecodedStartScreen>,
}

impl Owner {
	fn same(this: Option<&Self>, other: Option<&Self>) -> bool {
		match (this, other) {
			(None, None) => true,
			(Some(this), Some(other)) => {
				this.account == other.account
					&& this.plugin == other.plugin
					&& Arc::ptr_eq(&this.screen, &other.screen)
			}
			_ => false,
		}
	}
}
#[derive(Default)]
pub struct DeviceStartScreen {
	path: Option<PathBuf>,
	context: Option<egui::Context>,
	owner: Option<Owner>,
	unsaved: Option<Option<Owner>>,
	writing: Option<mpsc::Receiver<Result<(), String>>>,
	in_flight: Option<Option<Owner>>,
	attempts: u32,
	retry_at: Option<Instant>,
}

impl DeviceStartScreen {
	pub fn load(root: &Path, context: &egui::Context) -> Self {
		let path = root.join(FILE);
		let owner = path
			.is_file()
			.then(|| read_bounded(&path, MAX_FILE_BYTES).ok())
			.flatten()
			.and_then(|bytes| serde_json::from_slice::<Saved>(&bytes).ok())
			.filter(|saved| {
				saved.account.len() == 64
					&& saved.account.bytes().all(|byte| byte.is_ascii_hexdigit())
					&& extensions::valid_id(&saved.plugin)
			})
			.and_then(|saved| {
				Some(Owner {
					screen: Arc::new(ui::DecodedStartScreen::new(saved.screen)?),
					account: saved.account,
					plugin: saved.plugin,
				})
			});
		Self {
			path: Some(path),
			context: Some(context.clone()),
			owner,
			..Self::default()
		}
	}

	pub fn current(&self) -> Option<Arc<ui::DecodedStartScreen>> {
		self.owner.as_ref().map(|owner| owner.screen.clone())
	}

	pub fn reconcile<'a>(
		&mut self,
		account: &str,
		plugins: impl Iterator<Item = (&'a str, &'a Option<Option<StartScreen>>)> + Clone,
	) {
		let Ok(key) = account_key(account) else {
			return;
		};
		let mut next = self.owner.clone();
		if let Some(owner) = self.owner.as_ref().filter(|owner| owner.account == key) {
			match plugins.clone().find(|(id, _)| *id == owner.plugin) {
				None | Some((_, Some(None))) => next = None,
				Some((_, Some(Some(screen)))) if owner.screen.screen() != screen => {
					next = ui::DecodedStartScreen::new(screen.clone()).map(|screen| Owner {
						screen: Arc::new(screen),
						..owner.clone()
					});
				}
				Some(_) => {}
			}
		}
		let candidate = plugins
			.filter_map(|(id, screen)| Some((id, screen.as_ref()?.as_ref()?)))
			.min_by_key(|(id, _)| *id);
		// A current-account candidate always replaces an owner from another account; within
		// one account the lowest plugin id keeps the screen.
		if let Some((id, screen)) = candidate
			&& next
				.as_ref()
				.is_none_or(|owner| owner.account != key || id < owner.plugin.as_str())
			&& let Some(screen) = ui::DecodedStartScreen::new(screen.clone())
		{
			next = Some(Owner {
				account: key,
				plugin: id.to_owned(),
				screen: Arc::new(screen),
			});
		}
		if !Owner::same(next.as_ref(), self.owner.as_ref()) {
			self.owner = next;
			self.save();
		}
	}

	pub fn release_account(&mut self, account: &str) {
		if let Ok(key) = account_key(account)
			&& self
				.owner
				.as_ref()
				.is_some_and(|owner| owner.account == key)
		{
			self.owner = None;
			self.save();
		}
	}

	fn save(&mut self) {
		self.unsaved = Some(self.owner.clone());
		self.attempts = 0;
		self.retry_at = None;
	}

	fn flush(&mut self) -> Option<String> {
		if self.writing.is_some() {
			return None;
		}
		let path = self.path.clone()?;
		let owner = self.unsaved.take()?;
		let writing = owner.clone();
		let context = self.context.clone();
		let (sender, receiver) = mpsc::sync_channel(1);
		let spawned = std::thread::Builder::new()
			.name("serein-start-screen-save".into())
			.spawn(move || {
				let _ = sender.send(write(&path, writing.as_ref()));
				if let Some(context) = context {
					context.request_repaint();
				}
			});
		match spawned {
			Ok(_) => {
				self.writing = Some(receiver);
				self.in_flight = Some(owner);
				None
			}
			// The value stays queued; a later poll retries it behind the same bound.
			Err(_) => self.failed(owner, SAVE_ERROR),
		}
	}

	fn failed(&mut self, owner: Option<Owner>, error: &str) -> Option<String> {
		if self.unsaved.is_some() {
			return Some(error.to_owned());
		}
		if error == BUDGET_ERROR || self.attempts + 1 >= MAX_SAVE_ATTEMPTS {
			self.attempts = 0;
			self.retry_at = None;
		} else {
			self.attempts += 1;
			let delay = if self.attempts > 1 {
				RETRY_DELAY
			} else {
				std::time::Duration::ZERO
			};
			self.retry_at = (self.attempts > 1).then(|| Instant::now() + delay);
			self.unsaved = Some(owner);
			if let Some(context) = &self.context {
				context.request_repaint_after(delay);
			}
		}
		Some(error.to_owned())
	}

	pub fn poll(&mut self) -> Option<String> {
		let finished = match self.writing.as_ref().map(mpsc::Receiver::try_recv) {
			Some(Err(TryRecvError::Empty)) => return None,
			Some(Ok(result)) => result.err(),
			Some(Err(TryRecvError::Disconnected)) => Some(SAVE_ERROR.into()),
			None => None,
		};
		self.writing = None;
		if let Some(owner) = self.in_flight.take()
			&& let Some(error) = &finished
		{
			return self.failed(owner, error);
		}
		if let Some(at) = self.retry_at
			&& let Some(wait) = at.checked_duration_since(Instant::now())
		{
			if let Some(context) = &self.context {
				context.request_repaint_after(wait);
			}
			return None;
		}
		self.retry_at = None;
		self.flush().or(finished)
	}

	pub fn pending(&self) -> bool {
		self.writing.is_some() || self.unsaved.is_some()
	}

	#[cfg(test)]
	pub fn settle(&mut self) {
		loop {
			assert_eq!(self.flush(), None);
			self.attempts = 0;
			self.retry_at = None;
			let Some(receiver) = self.writing.take() else {
				return;
			};
			assert_eq!(receiver.recv(), Ok(Ok(())));
			self.in_flight = None;
		}
	}
}

fn write(path: &Path, owner: Option<&Owner>) -> Result<(), String> {
	let Some(owner) = owner else {
		return write_device_file(path, None);
	};
	let bytes = serde_json::to_vec(&SavedRef {
		account: &owner.account,
		plugin: &owner.plugin,
		screen: owner.screen.screen(),
	})
	.map_err(|_| "Cannot encode the start screen")?;
	if bytes.len() > MAX_FILE_BYTES {
		return Err(BUDGET_ERROR.into());
	}
	write_device_file(path, Some(&bytes))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn largest_valid_screen_fits_the_file_cap() {
		// 31×44 cells pack into 341 bytes: 480 frames hold 163,680 of the 163,840 allowed.
		let image = extensions::StartImage {
			width: 31,
			height: 44,
			palette: vec!["#00000000".into(); extensions::MAX_START_PALETTE],
			frames: vec![format!("{}=", "A".repeat(455)); extensions::MAX_START_FRAMES],
			fps: extensions::MAX_START_FPS,
			cell: extensions::MAX_START_CELL_PIXELS,
		};
		let screen = StartScreen {
			images: vec![image; extensions::MAX_START_IMAGES],
			title: Some("\"".repeat(extensions::MAX_START_TITLE_BYTES)),
			subtitle: Some("\\".repeat(extensions::MAX_START_SUBTITLE_BYTES)),
			window: Some(extensions::StartWindow {
				width: extensions::MAX_START_WINDOW_WIDTH,
				height: extensions::MAX_START_WINDOW_HEIGHT,
			}),
		};
		assert_eq!(screen.validate(), Ok(()));
		let bytes = serde_json::to_vec(&SavedRef {
			account: &"0".repeat(64),
			plugin: &"a".repeat(64),
			screen: &screen,
		})
		.unwrap();
		assert!(bytes.len() <= MAX_FILE_BYTES, "{} bytes", bytes.len());
	}

	#[test]
	fn failed_write_keeps_a_newer_queued_value() {
		let mut device = DeviceStartScreen {
			unsaved: Some(None),
			..Default::default()
		};
		let screen = StartScreen {
			title: Some("Old".into()),
			..Default::default()
		};
		let old = Owner {
			account: "a".into(),
			plugin: "p".into(),
			screen: Arc::new(ui::DecodedStartScreen::new(screen).expect("valid screen")),
		};
		assert!(device.failed(Some(old), SAVE_ERROR).is_some());
		assert!(
			matches!(device.unsaved, Some(None)),
			"the queued clear survives"
		);
		assert_eq!(device.attempts, 0);
	}
}
