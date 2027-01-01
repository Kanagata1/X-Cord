use std::sync::Mutex;
use std::time::{Duration, Instant};
struct Clip {
	channel: u64,
	data: Vec<f32>,
	gain: f32,
	offset: usize,
	last: Instant,
}
static CLIP: Mutex<Option<Clip>> = Mutex::new(None);
pub fn play(channel: u64, data: Vec<f32>) {
	play_at_volume(channel, data, 100)
}
pub fn progress(channel: u64) -> Option<u32> {
	let slot = CLIP.lock().unwrap();
	let clip = slot
		.as_ref()
		.filter(|c| c.channel == channel && c.last.elapsed() <= Duration::from_millis(300))?;
	Some((clip.offset / 48) as u32)
}
pub fn play_at_volume(channel: u64, data: Vec<f32>, volume: u8) {
	*CLIP.lock().unwrap() = Some(Clip {
		channel,
		data,
		gain: volume.min(100) as f32 / 100.,
		offset: 0,
		last: Instant::now(),
	});
}
pub fn stop() {
	*CLIP.lock().unwrap() = None;
}
pub(crate) fn mix(channel: u64, allowed: bool, frame: &mut Option<crate::Frame>) -> bool {
	let Ok(mut slot) = CLIP.try_lock() else {
		return false;
	};
	let Some(c) = slot.as_mut() else { return false };
	if !allowed || c.channel != channel || c.last.elapsed() > Duration::from_millis(300) {
		*slot = None;
		return false;
	}
	c.last = Instant::now();
	let out = frame.get_or_insert([0.; 960]);
	for (mic, s) in out.iter_mut().zip(&c.data[c.offset..]) {
		*mic = (*mic + *s * c.gain).clamp(-1., 1.);
	}
	c.offset += out.len();
	if c.offset >= c.data.len() {
		*slot = None
	}
	true
}
#[test]
fn soundpad_gates_and_tail() {
	let mut f = None;
	play(1, vec![0.4; 961]);
	assert!(!mix(1, false, &mut f));
	assert!(f.is_none());
	play(1, vec![0.4; 961]);
	assert!(!mix(2, true, &mut f));
	play(1, vec![0.4; 961]);
	assert!(mix(1, true, &mut f));
	f = None;
	assert!(mix(1, true, &mut f));
	assert_eq!(f.unwrap()[1], 0.);
	assert!(progress(1).is_none());
	play_at_volume(1, vec![0.4; 1920], 50);
	f = None;
	assert!(mix(1, true, &mut f));
	assert_eq!(progress(1), Some(20));
	assert_eq!(progress(2), None);
	assert_eq!(f.unwrap()[0], 0.2);
	stop();
	assert!(!mix(1, true, &mut f));
}
