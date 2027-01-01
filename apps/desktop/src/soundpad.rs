use eframe::egui;
use std::{
	io::Read,
	path::{Path, PathBuf},
	sync::{Arc, Mutex, mpsc},
	time::Instant,
};
use ui::soundpad::{Action, ClipInfo, Pad, Playback};
static CUE: Mutex<Option<Arc<Vec<f32>>>> = Mutex::new(None);
pub fn notification() -> Option<Arc<Vec<f32>>> {
	CUE.lock().unwrap().clone()
}
type Legacy = (Vec<PathBuf>, Option<PathBuf>, u8);
#[derive(serde::Serialize, serde::Deserialize)]
struct Track {
	file: PathBuf,
	title: String,
	tint: u8,
	favorite: bool,
	gain: u8,
	duration_ms: u32,
	peaks: Vec<u8>,
}
impl Track {
	fn new(file: PathBuf, info: &ClipInfo) -> Self {
		Self {
			file,
			title: info.title.clone(),
			favorite: info.favorite,
			tint: info.tint,
			gain: info.gain,
			duration_ms: info.duration_ms,
			peaks: info.peaks.clone(),
		}
	}
	fn info(&self) -> ClipInfo {
		ClipInfo {
			title: self.title.chars().take(64).collect(),
			favorite: self.favorite,
			tint: self.tint % 6,
			gain: self.gain.min(100),
			duration_ms: self.duration_ms.min(30000),
			peaks: self.peaks.iter().take(48).copied().collect(),
		}
	}
	fn measure(&mut self, metrics: &Metrics) -> bool {
		let changed = self.duration_ms != metrics.duration_ms || self.peaks != metrics.peaks;
		self.duration_ms = metrics.duration_ms;
		self.peaks.clone_from(&metrics.peaks);
		changed
	}
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Library {
	tracks: Vec<Track>,
	cue: Option<PathBuf>,
	volume: u8,
}
impl Default for Library {
	fn default() -> Self {
		Self {
			tracks: Vec::new(),
			cue: None,
			volume: 70,
		}
	}
}
impl Library {
	fn load(bytes: &[u8]) -> Option<Self> {
		let mut library = serde_json::from_slice::<Self>(bytes).ok().or_else(|| {
			let (paths, cue, volume) = serde_json::from_slice::<Legacy>(bytes).ok()?;
			let tracks = paths
				.into_iter()
				.enumerate()
				.map(|(i, f)| Track::new(f, &ClipInfo::new(i)))
				.collect();
			Some(Self {
				tracks,
				cue,
				volume,
			})
		})?;
		library.volume = library.volume.min(100);
		for track in &mut library.tracks {
			track.gain = track.gain.min(100);
		}
		Some(library)
	}
	fn gain(&self, i: usize, master: u8) -> u8 {
		let gain = self.tracks.get(i).map_or(100, |t| t.gain.min(100));
		((master.min(100) as u16 * gain as u16 + 50) / 100) as u8
	}
}
#[derive(Default)]
pub struct Runtime {
	library: Library,
	loaded: bool,
	preview: crate::notification_sounds::Sounds,
	preview_started: Option<Instant>,
	job: Option<(Action, mpsc::Receiver<ResultClip>)>,
	call: Option<(u64, u64, u64)>,
	ink: crate::ink::Link,
}

struct Metrics {
	duration_ms: u32,
	peaks: Vec<u8>,
}
impl Metrics {
	// All imported samples have already been downmixed and resampled to 48 kHz.
	fn from_pcm(data: &[f32]) -> Self {
		let bins = data.len().min(48);
		let peaks = (0..bins)
			.map(|i| {
				let chunk = &data[i * data.len() / bins..(i + 1) * data.len() / bins];
				let peak = chunk.iter().fold(0f32, |peak, x| peak.max(x.abs()));
				(peak.min(1.) * 255.).round() as u8
			})
			.collect();
		Self {
			duration_ms: data.len().div_ceil(48) as u32,
			peaks,
		}
	}
}
struct Sample {
	path: PathBuf,
	pcm: Vec<f32>,
	metrics: Metrics,
}
type ResultClip = Result<Vec<Sample>, &'static str>;

// Short one-shot effects, generated locally as mono PCM only on explicit request.
const EFFECTS: [(&str, u32); 6] = [
	("Импульс", 760),
	("Капля", 520),
	("Ветер", 1100),
	("Сканер", 820),
	("Искры", 910),
	("Взлёт", 1260),
];

fn effect(index: usize, millis: u32) -> Vec<u8> {
	use std::f32::consts::{PI, TAU};
	let count = millis * 48;
	let size = count * 2;
	let mut wav = Vec::with_capacity((44 + size) as usize);
	wav.extend_from_slice(b"RIFF");
	wav.extend_from_slice(&(36 + size).to_le_bytes());
	wav.extend_from_slice(b"WAVEfmt ");
	wav.extend_from_slice(&16u32.to_le_bytes());
	wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
	wav.extend_from_slice(&1u16.to_le_bytes()); // mono
	wav.extend_from_slice(&48000u32.to_le_bytes());
	wav.extend_from_slice(&96000u32.to_le_bytes());
	wav.extend_from_slice(&2u16.to_le_bytes());
	wav.extend_from_slice(&16u16.to_le_bytes());
	wav.extend_from_slice(b"data");
	wav.extend_from_slice(&size.to_le_bytes());
	let mut seed = 0x5e21ad03u32;
	let (mut air, mut phase, mut hiss) = (0f32, 0f32, 0f32);
	for n in 0..count {
		let t = n as f32 / 48000.;
		let x = n as f32 / count as f32;
		let swell = (x * PI).sin();
		seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
		let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
		air += (noise - air) * (0.03 + 0.16 * swell);
		hiss += (noise - hiss) * 0.46;
		let (hz, level) = match index {
			0 => (78. + 680. * (-26. * x).exp(), (-5. * x).exp()),
			1 => (420. + 1250. * x.sqrt(), (-6. * x).exp()),
			2 => (0., 0.),
			3 => (
				520. + 400. * (x * TAU).cos(),
				swell * (0.6 + 0.4 * (t * TAU * 13.).cos()),
			),
			4 => (0., 0.),
			_ => (120. + 1100. * x * x, x * x * (1. - x) * 4.),
		};
		phase = (phase + hz * TAU / 48000.) % TAU;
		let body = level * phase.sin();
		let sample = match index {
			0 => body + 0.35 * noise * (-70. * x).exp(),
			1 => body + 0.16 * (phase * 2.).sin() * (-14. * x).exp(),
			2 => air * swell * swell * 1.5,
			3 => body * 0.52,
			4 => (noise - hiss) * swell * (TAU * t * (9. + t * 13.)).cos().powi(10),
			_ => body * 0.75 + air * swell,
		};
		let fade = (t * 400.).min(1.) * ((1. - x) * 40.).min(1.);
		let pcm = (sample.clamp(-1., 1.) * fade * 18500.) as i16;
		wav.extend_from_slice(&pcm.to_le_bytes());
	}
	wav
}

fn starter() -> ResultClip {
	use std::io::Write;
	let folder = local_store::data_dir()
		.map_err(|_| "Папка данных недоступна")?
		.join("soundpad-v1");
	std::fs::create_dir_all(&folder).map_err(|_| "Не удалось создать папку звуков")?;
	let mut samples = Vec::with_capacity(EFFECTS.len());
	for (i, (name, duration)) in EFFECTS.iter().enumerate() {
		let path = folder.join(format!("{name}.wav"));
		match std::fs::File::create_new(&path) {
			Ok(mut file) => file
				.write_all(&effect(i, *duration))
				.map_err(|_| "Не удалось записать звук")?,
			Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
			Err(_) => return Err("Папка звуков недоступна для записи"),
		}
		samples.push(read(path, 6)?);
	}
	Ok(samples)
}

fn path() -> Option<PathBuf> {
	local_store::data_dir()
		.ok()
		.map(|p| p.join("soundpad.json"))
}
fn read(path: PathBuf, seconds: usize) -> Result<Sample, &'static str> {
	const LIMIT: u64 = 12 * 1024 * 1024;
	let mut bytes = Vec::new();
	let f = std::fs::File::open(&path).map_err(|_| "Файл недоступен. Выберите его заново.")?;
	if !f.metadata().is_ok_and(|m| m.is_file() && m.len() <= LIMIT) {
		return Err("Выберите аудиофайл до 12 МБ");
	}
	f.take(LIMIT + 1)
		.read_to_end(&mut bytes)
		.map_err(|_| "Ошибка чтения файла")?;
	if bytes.len() as u64 > LIMIT {
		return Err("Размер файла больше 12 МБ");
	}
	let pcm = crate::audio::clip(bytes, seconds).map_err(|_| {
		if seconds == 6 {
			"Для уведомления нужен звук длительностью до 6 секунд."
		} else {
			"Проверьте формат и длительность файла. Максимум 30 секунд."
		}
	})?;
	if pcm.is_empty() || pcm.iter().any(|s| !s.is_finite()) {
		return Err("Файл пуст или повреждён");
	}
	let metrics = Metrics::from_pcm(&pcm);
	Ok(Sample { path, pcm, metrics })
}
fn name(p: &Path) -> String {
	p.file_name()
		.unwrap_or_default()
		.to_string_lossy()
		.into_owned()
}

impl Runtime {
	fn sync(&self, p: &mut Pad) {
		p.files = self.library.tracks.iter().map(|t| name(&t.file)).collect();
		p.info = self.library.tracks.iter().map(Track::info).collect();
		p.cue = self.library.cue.as_deref().map(name);
		p.volume = self.library.volume;
	}
	fn save(&self, p: &mut Pad) {
		self.sync(p);
		if !path().is_some_and(|file| {
			let tmp = file.with_extension("json.tmp");
			serde_json::to_vec(&self.library).is_ok_and(|b| {
				std::fs::write(&tmp, b).is_ok() && std::fs::rename(tmp, file).is_ok()
			})
		}) {
			p.status = "Не удалось сохранить библиотеку".into();
		}
	}
	fn stop(&mut self, p: &mut Pad) {
		// Dropping the output worker stops it and releases the previous sample.
		self.preview = Default::default();
		self.preview_started = None;
		discord_voice::soundpad::stop();
		p.playing = None;
	}
	fn progress(&mut self, p: &mut Pad) {
		let Some(s) = p.playing.as_mut() else { return };
		if s.sent {
			match self
				.call
				.and_then(|key| discord_voice::soundpad::progress(key.1))
			{
				Some(elapsed) => s.elapsed_ms = elapsed,
				None => p.playing = None,
			}
		} else if !self.preview.error().is_empty() || self.preview.status().is_empty() {
			if !self.preview.error().is_empty() {
				p.status = "Не удалось воспроизвести звук. Проверьте устройство вывода.".into();
			}
			self.preview = Default::default();
			self.preview_started = None;
			p.playing = None;
		} else if let Some(start) = self.preview_started {
			s.elapsed_ms = start.elapsed().as_millis() as u32;
		}
	}
	fn ready(&mut self, ctx: &egui::Context, p: &mut Pad, action: Action, s: Sample, live: bool) {
		match action {
			Action::Import(true) | Action::UseCue(_) => {
				*CUE.lock().unwrap() = Some(Arc::new(s.pcm));
				if self.library.cue.as_ref() != Some(&s.path) {
					self.library.cue = Some(s.path);
					p.status = "Звук сообщений изменён".into();
					self.save(p);
				}
			}
			Action::Import(false) => {
				if let Some(track) = self.library.tracks.iter_mut().find(|t| t.file == s.path) {
					track.measure(&s.metrics);
					p.status = "Звук уже есть в коллекции. Данные обновлены.".into();
				} else {
					let mut track = Track::new(s.path, &ClipInfo::new(self.library.tracks.len()));
					track.measure(&s.metrics);
					self.library.tracks.push(track);
				}
				p.reveal_import();
				self.save(p);
			}
			Action::Send(i) | Action::Preview(i) => {
				let sent = matches!(action, Action::Send(_));
				if sent && (!live || self.call.is_none()) {
					return;
				}
				if let Some(track) = self.library.tracks.get_mut(i) {
					if track.file != s.path {
						return;
					}
					if track.measure(&s.metrics) {
						self.save(p);
					}
				} else if sent || i != usize::MAX {
					return;
				}
				let volume = self.library.gain(i, p.volume);
				if volume == 0 {
					p.status = "Увеличьте громкость звука".into();
					return;
				}
				self.stop(p);
				if sent {
					let Some((_, channel, _)) = self.call else {
						return;
					};
					discord_voice::soundpad::play_at_volume(channel, s.pcm, volume);
				} else {
					self.preview.preview = Some(Arc::new(s.pcm));
					self.preview
						.play(model::notification_preferences::Sound::Message, volume, ctx);
					self.preview_started = Some(Instant::now());
				}
				p.playing = Some(Playback {
					index: i,
					elapsed_ms: 0,
					sent,
				});
			}
			_ => {}
		}
	}
	pub fn update(
		&mut self,
		ctx: &egui::Context,
		view: &mut ui::MessagingUi,
		state: &client_core::State,
		rt: &tokio::runtime::Handle,
		window: &Arc<winit::window::Window>,
	) {
		let call = state.voice.active.as_ref();
		let key = call.map(|c| (state.generation, c.channel.0, c.request));
		let live = call.is_some_and(|c| {
			c.connected_at.is_some() && !crate::voice::microphone_muted(state, c, view)
		});
		let mut streams = call
			.into_iter()
			.flat_map(|c| c.watching.iter().flatten())
			.map(|id| id.0);
		let target = streams.next().filter(|_| streams.next().is_none());
		let sharing = view.screen.sharing && !view.screen.privacy_paused;
		let p = &mut view.pad;

		let mut startup = None;
		if !self.loaded {
			self.library = path()
				.and_then(|f| std::fs::read(f).ok())
				.and_then(|b| Library::load(&b))
				.unwrap_or_default();
			self.loaded = true;
			self.sync(p);
			if self.library.cue.is_some() {
				startup = Some(Action::Import(true));
			}
		}
		if p.files.len() != self.library.tracks.len()
			|| p.info.len() != p.files.len()
			|| p.cue.is_some() != self.library.cue.is_some()
		{
			self.sync(p);
		}
		let changed = self.call != key;
		if changed {
			self.ink.close(p.ink.get_mut());
			self.call = key;
		}
		// Do not start a pending transmission after closing the pad or switching calls.
		if changed || !live || !p.open {
			if matches!(self.job, Some((Action::Send(_), _))) {
				self.job = None;
			}
			if matches!(p.action, Some(Action::Send(_))) {
				p.action = None;
			}
			if changed || (!live && p.playing.is_some_and(|s| s.sent)) {
				discord_voice::soundpad::stop();
			}
		}
		if state.user.is_none() {
			p.open = false;
			p.action = None;
			if p.playing.is_some() {
				self.stop(p);
			}
			if self
				.job
				.as_ref()
				.is_some_and(|(a, _)| matches!(a, Action::Send(_) | Action::Preview(_)))
			{
				self.job = None;
			}
		}
		self.progress(p);
		if p.volume != self.library.volume && !ctx.input(|i| i.pointer.any_down()) {
			self.library.volume = p.volume.min(100);
			self.save(p);
		}
		// A stop or reset clicked while decoding wins even if a worker finished this frame.
		if matches!(
			p.action,
			Some(Action::Stop | Action::Reset | Action::Remove(_))
		) {
			self.job = None;
		}
		let result = self.job.as_ref().and_then(|(a, rx)| match rx.try_recv() {
			Ok(result) => Some((*a, result)),
			Err(mpsc::TryRecvError::Disconnected) => Some((*a, Err("Не удалось загрузить звук"))),
			Err(mpsc::TryRecvError::Empty) => None,
		});
		if let Some((action, result)) = result {
			self.job = None;
			match result {
				Err(e) => p.status = e.into(),
				Ok(samples) if matches!(action, Action::Starter) => {
					let before = self.library.tracks.len();
					for s in samples {
						if self.library.tracks.iter().any(|t| t.file == s.path) {
							continue;
						}
						let mut track =
							Track::new(s.path, &ClipInfo::new(self.library.tracks.len()));
						track.measure(&s.metrics);
						self.library.tracks.push(track);
					}
					p.reveal_import();
					p.status = if self.library.tracks.len() > before {
						"Набор X-Cord добавлен"
					} else {
						"Набор X-Cord уже в коллекции"
					}
					.into();
					self.save(p);
				}
				Ok(samples) => {
					if let Some(s) = samples.into_iter().next() {
						self.ready(ctx, p, action, s, live);
					}
				}
			}
		}
		if let Some(a) = startup.or_else(|| p.action.take()) {
			p.status.clear();
			match a {
				Action::Host | Action::Join | Action::Disconnect | Action::Clear => {
					self.ink.command(p.ink.get_mut(), a, sharing, target)
				}
				Action::Stop => self.stop(p),
				Action::Reset => {
					self.stop(p);
					self.library.cue = None;
					*CUE.lock().unwrap() = None;
					self.save(p);
				}
				Action::Save(i) => {
					if let (Some(t), Some(info)) = (self.library.tracks.get_mut(i), p.info.get(i)) {
						*t = Track::new(t.file.clone(), info);
						self.save(p);
					}
				}
				Action::Remove(i) => {
					if i < self.library.tracks.len() {
						self.stop(p);
						self.library.tracks.remove(i);
						self.save(p);
					}
				}
				_ if self.job.is_none() => {
					let file = match a {
						Action::Import(_) if startup.is_none() => None,
						Action::Import(true) | Action::Preview(usize::MAX) => {
							self.library.cue.clone()
						}
						Action::UseCue(i) | Action::Send(i) | Action::Preview(i) => {
							self.library.tracks.get(i).map(|t| t.file.clone())
						}
						_ => None,
					};
					let picker = (file.is_none() && matches!(a, Action::Import(_))).then(|| {
						platform::save::clip_source(
							window.clone(),
							"Выберите звук".into(),
							"Аудио".into(),
						)
					});
					let seconds = if matches!(
						a,
						Action::Import(true) | Action::Preview(usize::MAX) | Action::UseCue(_)
					) {
						6
					} else {
						30
					};
					let (tx, rx) = mpsc::channel();
					self.job = Some((a, rx));
					let ctx = ctx.clone();
					rt.spawn(async move {
						let file = if let Some(dialog) = picker {
							dialog.await
						} else {
							file
						};
						let result = if matches!(a, Action::Starter) {
							tokio::task::spawn_blocking(starter)
								.await
								.unwrap_or(Err("Не удалось создать набор"))
						} else if let Some(f) = file {
							tokio::task::spawn_blocking(move || read(f, seconds).map(|s| vec![s]))
								.await
								.unwrap_or(Err("Ошибка декодирования"))
						} else {
							Ok(Vec::new())
						};
						let _ = tx.send(result);
						ctx.request_repaint();
					});
				}
				_ => {}
			}
		}
		self.ink.tick(ctx, p.ink.get_mut(), sharing, target);
		p.busy = self.job.is_some();
		if state.user.is_some() {
			p.show(ctx, live, sharing, target.is_some());
		}
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn legacy_tracks_keep_order_volume_and_cue_when_edited() {
		let mut library = Library::load(br#"[["one.wav","two.wav"],"cue.ogg",74]"#).unwrap();
		assert_eq!(library.volume, 74);
		assert_eq!(library.tracks[0].file, Path::new("one.wav"));
		library.tracks[1].title = "Капля".into();
		library.tracks[1].favorite = true;
		library.tracks[1].gain = 50;
		assert_eq!(library.gain(1, 74), 37);
		let saved = Library::load(&serde_json::to_vec(&library).unwrap()).unwrap();
		assert_eq!(saved.cue.as_deref(), Some(Path::new("cue.ogg")));
		assert_eq!(saved.tracks[1].title, "Капля");
		assert!(saved.tracks[1].favorite);
		assert_eq!(saved.tracks[1].gain, 50);
	}
	#[test]
	fn starter_effects_decode_without_audio_devices() {
		for (index, (_, ms)) in EFFECTS.iter().enumerate() {
			let pcm = crate::audio::clip(effect(index, *ms), 6).unwrap();
			assert_eq!(pcm.len(), *ms as usize * 48);
			assert!(pcm.iter().any(|x| x.abs() > 0.05));
			assert!(pcm.iter().all(|x| x.abs() < 0.6));
		}
	}
	#[test]
	fn waveform_accounts_for_final_sample_and_both_polarities() {
		let mut pcm = [0.; 961];
		pcm[0] = -0.5;
		pcm[960] = 1.;
		let metrics = Metrics::from_pcm(&pcm);
		assert_eq!(metrics.peaks.len(), 48);
		assert_eq!(metrics.duration_ms, 21);
		assert_eq!(metrics.peaks[0], 128);
		assert_eq!(metrics.peaks[47], 255);
		assert_eq!(Metrics::from_pcm(&[0.1]).peaks.len(), 1);
	}
}
