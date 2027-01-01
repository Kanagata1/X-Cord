//! Local speech for replies and the open private dialog. No microphone or call routing.
use std::sync::{Arc, Mutex};

#[derive(Debug, Default)]
pub(super) struct Voice {
	state: Arc<Mutex<Playback>>,
}

#[derive(Debug, Default)]
enum Playback {
	#[default]
	Idle,
	#[cfg(windows)]
	Starting,
	#[cfg(windows)]
	Playing(std::process::Child),
	Failed(&'static str),
}

#[cfg(windows)]
const FAILED: &str =
	"Не удалось воспроизвести речь. Проверьте голос и устройство вывода в Windows.";
#[cfg(windows)]
const NO_RUSSIAN: &str =
	"В Windows нет русского голоса SAPI. Добавьте русский голос в параметрах речи.";

impl Voice {
	#[cfg(test)]
	pub(super) fn speak(&mut self, text: &str, volume: u8, rate: i8) {
		self.speak_tuned(text, volume, rate, true);
	}

	pub(super) fn speak_tuned(&mut self, text: &str, volume: u8, rate: i8, soft: bool) {
		self.stop();
		let text = text.trim();
		if text.is_empty() || volume == 0 {
			return;
		}
		#[cfg(windows)]
		{
			// A fresh handle prevents a late startup from replacing the next phrase.
			self.state = Arc::new(Mutex::new(Playback::Starting));
			let state = self.state.clone();
			let input = request(text, volume, rate, soft);
			if std::thread::Builder::new()
				.name("xcord-assistant-voice".into())
				.spawn(move || launch(state, input))
				.is_err()
			{
				*self.state.lock().unwrap() = Playback::Failed(FAILED);
			}
		}
		#[cfg(not(windows))]
		{
			let _ = (rate, soft);
			*self.state.lock().unwrap() = Playback::Failed("Озвучка помощника доступна в Windows.");
		}
	}

	pub(super) fn stop(&mut self) {
		let old = std::mem::take(&mut *self.state.lock().unwrap());
		#[cfg(windows)]
		if let Playback::Playing(mut child) = old {
			// Terminate only our own player. Dropping its Windows handle is nonblocking.
			let _ = child.kill();
		}
		#[cfg(not(windows))]
		drop(old);
	}

	pub(super) fn speaking(&self) -> bool {
		#[cfg(windows)]
		{
			let mut state = self.state.lock().unwrap();
			if let Playback::Playing(child) = &mut *state {
				*state = match child.try_wait() {
					Ok(None) => return true,
					Ok(Some(exit)) if exit.success() => Playback::Idle,
					Ok(Some(exit)) if exit.code() == Some(11) => Playback::Failed(NO_RUSSIAN),
					_ => Playback::Failed(FAILED),
				};
			}
			matches!(*state, Playback::Starting)
		}
		#[cfg(not(windows))]
		false
	}

	pub(super) fn error(&self) -> Option<String> {
		if self.speaking() {
			return None;
		}
		match *self.state.lock().unwrap() {
			Playback::Failed(reason) => Some(reason.to_owned()),
			_ => None,
		}
	}
}

impl Drop for Voice {
	fn drop(&mut self) {
		self.stop();
	}
}

// Keep input bounded for the pipe and preserve complete UTF-8 characters.
#[cfg(any(windows, test))]
fn request(text: &str, volume: u8, rate: i8, soft: bool) -> String {
	let text = &text[..text.floor_char_boundary(2048)];
	format!(
		"{}\n{}\n{}\n{text}",
		volume.min(100),
		rate.clamp(-4, 4),
		u8::from(soft)
	)
}

// The only markup is a fixed pitch setting in a separate call to SpVoice
// (SVSFIsXML | SVSFPersistXML). The actual phrase travels only through stdin
// and is always rendered as plain text with SVSFIsNotXML, even if it starts
// with an XML tag. A fresh SpVoice prevents settings leaking across requests.
#[cfg(windows)]
const PLAYER: &str = r#"
$ErrorActionPreference = 'Stop'
try {
    $stream = [IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)
    $volume = [int]$stream.ReadLine()
    $rate = [int]$stream.ReadLine()
    $soft = $stream.ReadLine() -eq '1'
    $phrase = $stream.ReadToEnd()
    if (!$phrase) { exit 0 }
    $speaker = New-Object -ComObject SAPI.SpVoice
    $voices = $speaker.GetVoices('Language=419')
    if ($voices.Count -eq 0) { exit 11 }
    $voice = $voices.Item(0)
    for ($i = 0; $i -lt $voices.Count; $i++) {
        if ($voices.Item($i).GetDescription() -like '*Irina*') {
            $voice = $voices.Item($i)
            break
        }
    }
    $speaker.Voice = $voice
    $speaker.Volume = $volume
    $speaker.Rate = $rate
    if ($soft) {
        try { [void]$speaker.Speak('<pitch absmiddle="2"/>', 40) }
        catch { }
    }
    [void]$speaker.Speak($phrase, 16)
    exit 0
} catch { exit 12 }
"#;

#[cfg(windows)]
fn launch(state: Arc<Mutex<Playback>>, input: String) {
	use std::{
		io::Write,
		os::windows::process::CommandExt,
		process::{Command, Stdio},
	};
	const CREATE_NO_WINDOW: u32 = 0x0800_0000;
	if !matches!(*state.lock().unwrap(), Playback::Starting) {
		return;
	}
	let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
	let exe =
		std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
	let child = Command::new(exe)
		.creation_flags(CREATE_NO_WINDOW)
		.args([
			"-NoLogo",
			"-NoProfile",
			"-NonInteractive",
			"-Command",
			PLAYER,
		])
		.stdin(Stdio::piped())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.spawn();
	let mut status = state.lock().unwrap();
	let Ok(mut child) = child else {
		if matches!(*status, Playback::Starting) {
			*status = Playback::Failed(FAILED);
		}
		return;
	};
	if !matches!(*status, Playback::Starting) {
		let _ = child.kill();
		return;
	}
	let mut pipe = child.stdin.take().expect("piped speech input");
	*status = Playback::Playing(child);
	drop(status);
	if pipe.write_all(input.as_bytes()).is_err() {
		let mut status = state.lock().unwrap();
		if let Playback::Playing(child) = &mut *status {
			let _ = child.kill();
			*status = Playback::Failed(FAILED);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn voice_is_idle_without_requested_sound() {
		fn require_send_sync<T: Send + Sync>() {}
		require_send_sync::<Voice>();
		let mut voice = Voice::default();
		voice.speak("   ", 100, 1);
		voice.speak("Привет", 0, 0);
		assert!(!voice.speaking());
		assert!(voice.error().is_none());
		voice.stop();
	}

	#[test]
	fn bounded_plain_text_and_controls() {
		assert_eq!(
			request("Привет\n<текст>", 200, -8, true),
			"100\n-4\n1\nПривет\n<текст>"
		);
		let value = request(&"☆".repeat(900), 75, 12, false);
		assert!(value.starts_with("75\n4\n0\n"));
		assert_eq!(value.len(), 7 + 2046);
	}

	#[test]
	fn voice_settings_are_separate_from_private_text() {
		let message = "<pitch absmiddle='-9'/> Мио 👋\n0\n0\n$(текст) & &lt;";
		for soft in [true, false] {
			let input = request(message, 78, -1, soft);
			let mut parts = input.splitn(4, '\n');
			assert_eq!(parts.next(), Some("78"));
			assert_eq!(parts.next(), Some("-1"));
			assert_eq!(parts.next(), Some(if soft { "1" } else { "0" }));
			assert_eq!(parts.next(), Some(message));
		}
	}
}
