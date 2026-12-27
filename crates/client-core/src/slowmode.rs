use crate::State;
use model::{Id, permissions as p};
use std::time::{Duration, Instant};

const MAX_COOLDOWNS: usize = 64;
const LONGEST: Duration = Duration::from_secs(21600);

#[derive(Default)]
pub struct Cooldowns(Vec<(Id, Instant)>);

impl State {
	pub fn slowmode(&self, channel: Id) -> Option<u16> {
		let seconds = self.channel(channel)?.slowmode;
		(seconds > 0 && self.permission(channel, p::BYPASS_SLOWMODE) != Some(true))
			.then_some(seconds)
	}
	pub fn slowmode_remaining(&self, channel: Id, now: Instant) -> Option<Duration> {
		let seconds = self.slowmode(channel)?;
		let (_, sent) = self
			.slowmode_cooldowns
			.0
			.iter()
			.find(|(id, _)| *id == channel)?;
		(*sent + Duration::from_secs(seconds.into()))
			.checked_duration_since(now)
			.filter(|left| !left.is_zero())
	}
	pub(crate) fn start_slowmode(&mut self, channel: Id) {
		if self.slowmode(channel).is_none() {
			return;
		}
		let now = Instant::now();
		let sends = &mut self.slowmode_cooldowns.0;
		sends.retain(|(id, sent)| *id != channel && now.duration_since(*sent) < LONGEST);
		if sends.len() >= MAX_COOLDOWNS
			&& let Some(oldest) = (0..sends.len()).min_by_key(|index| sends[*index].1)
		{
			sends.swap_remove(oldest);
		}
		sends.push((channel, now));
	}
}
