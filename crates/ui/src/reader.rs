//! Explicit local readout. Queue IDs instead of message text so a deleted or
//! hidden message can never be read from a stale copy after navigation.
use super::{
	MessagingUi, State, design,
	icons::{self, Icon},
};
use model::{Id, Message};
use std::{collections::VecDeque, time::Duration};

pub(super) fn is_dm(state: &State) -> bool {
	state
		.selected
		.and_then(|id| state.channel(id))
		.is_some_and(|c| {
			c.kind == 1
				&& c.guild.is_none()
				&& c.recipients.len() == 1
				&& !crate::message_requests::waiting(state, c.id)
		})
}
fn scope(state: &State) -> Option<(Id, Id)> {
	if !is_dm(state) {
		return None;
	}
	Some((state.user.as_ref()?.id, state.selected?))
}
pub(super) fn eligible(state: &State, m: &Message) -> bool {
	let Some((me, channel)) = scope(state) else {
		return false;
	};
	m.channel == channel
		&& (m.author.id == me
			|| state
				.channel(channel)
				.is_some_and(|c| c.recipients.first().is_some_and(|u| u.id == m.author.id)))
		&& !state.timeline.is_deleted(m.id)
		&& !m.ephemeral
		&& !m.forwarded
		&& matches!(m.kind, 0 | 19)
		&& !m.content.trim().is_empty()
		&& state.user_blocked(m.author.id) != Some(true)
		&& state.user_ignored(m.author.id) != Some(true)
}
pub(super) fn spoken(raw: &str) -> String {
	// Do not voice spoilers, code fences, long paths or raw mention IDs.
	let mut plain = String::new();
	let text = crate::markdown::Formatted::parse(raw).speech_text();
	for word in text.split_whitespace() {
		if plain.len() > 1700 {
			break;
		}
		let clean = word.trim_matches(['*', '_', '~', '`', '<', '>']);
		if clean.contains("://") || clean.starts_with("www.") {
			plain.push_str("ссылка")
		} else if clean.starts_with(['@', '#']) && clean.chars().any(|c| c.is_ascii_digit()) {
			plain.push_str("упоминание")
		} else {
			plain.extend(clean.chars().take(128))
		}
		plain.push(' ');
	}
	plain.trim().chars().take(700).collect()
}
#[derive(Default)]
pub(super) struct Reader {
	auto: Option<(Id, Id)>,
	playing: Option<((Id, Id), Id)>,
	queue: VecDeque<Id>,
}
impl Reader {
	pub(super) fn active(&self) -> bool {
		self.playing.is_some()
	}
	pub(super) fn clear(&mut self) {
		self.playing = None;
		self.queue.clear();
	}
}
impl MessagingUi {
	/// Also called from logic when the window is minimized and there is no UI pass.
	pub fn suspend_readout(&mut self) {
		self.speech_requested = None;
		self.stop_reading();
	}
	pub fn platform_speech(&mut self, state: &State) -> Option<String> {
		let id = self.speech_requested.take()?;
		let m = state.timeline.get(id).filter(|m| eligible(state, m))?;
		self.reader.playing = Some((scope(state)?, id));
		Some(spoken(&m.content))
	}
	pub fn reading_in(&self, state: &State) -> bool {
		self.reader.playing.is_some_and(|(key, id)| {
			Some(key) == scope(state) && state.timeline.get(id).is_some_and(|m| eligible(state, m))
		})
	}
	fn stop_reading(&mut self) {
		if self.reader.active() {
			self.mio_voice().stop()
		}
		self.reader.clear();
	}
	fn reader_notice(&mut self, text: &str) {
		self.toasts.push(design::Level::Info, text.to_owned());
	}
	pub(super) fn read_id(&mut self, ctx: &egui::Context, state: &State, id: Id, manual: bool) {
		let Some(key) = scope(state) else { return };
		let Some(m) = state.timeline.get(id).filter(|m| eligible(state, m)) else {
			if manual {
				self.reader_notice("Это сообщение недоступно для чтения.");
			}
			return;
		};
		let text = spoken(&m.content);
		if text.is_empty() {
			return;
		}
		let v = self.mio_config();
		if v[1] == 0 {
			if manual {
				self.reader_notice("Включи громкость во вкладке «Образ и голос».");
			}
			return;
		}
		if manual {
			self.stop_reading()
		}
		let soft = !self.mio_neutral;
		self.mio_voice()
			.speak_tuned(&text, v[1], v[2] as i8 - 4, soft);
		self.reader.playing = Some((key, id));
		ctx.request_repaint();
	}
	pub(super) fn read_last_message(&mut self, ctx: &egui::Context, state: &State) {
		if !is_dm(state) {
			return;
		}
		if let Some(m) = state.timeline.iter().rev().find(|m| eligible(state, m)) {
			self.read_id(ctx, state, m.id, true)
		} else {
			self.reader_notice("В этом диалоге пока нет текста для чтения.")
		}
	}
	pub(super) fn reader_options(&mut self, ui: &mut egui::Ui, state: &State) {
		let Some(key) = scope(state) else { return };
		let mut on = self.reader.auto == Some(key);
		design::switch(
			ui,
			"Читать новые сообщения",
			Some("Только в этом личном диалоге, пока окно активно. При смене чата отключится."),
			&mut on,
		);
		if on != (self.reader.auto == Some(key)) {
			self.stop_reading();
			self.reader.auto = on.then_some(key);
		}
	}

	/// Enqueue only an admitted, live message event; never a history page or edit.
	pub fn incoming_readout(&mut self, ctx: &egui::Context, state: &State, id: Id) {
		let Some(key) = scope(state) else { return };
		if self.reader.auto != Some(key) || !ctx.input(|i| i.focused) || self.settings.open {
			return;
		}
		if let Some(m) = state.timeline.get(id)
			&& m.author.id != key.0
			&& eligible(state, m)
			&& !m.suppress_notifications
			&& !self.reader.queue.contains(&id)
			&& self.reader.playing != Some((key, id))
		{
			if self.reader.queue.len() == 5 {
				self.reader.queue.pop_front();
			}
			self.reader.queue.push_back(id);
			ctx.request_repaint();
		}
	}
	pub(super) fn update_readout(&mut self, ctx: &egui::Context, state: &State) {
		if self.reader.auto.is_none() && !self.reader.active() && self.reader.queue.is_empty() {
			return;
		}
		let key = scope(state);
		if key != self.reader.auto {
			self.reader.auto = None;
			self.reader.queue.clear();
		}
		if key.is_none()
			|| !ctx.input(|i| i.focused)
			|| self.settings.open
			|| self.conversation_shown != state.selected
			|| ctx.memory(|m| m.top_modal_layer().is_some())
			|| self.profile_image.is_some()
			|| self.server_settings.is_open()
			|| self.is_voice_fullscreen()
			|| self.timeline.video.is_fullscreen()
			|| self.pad.open
			|| self.switcher.is_open()
			|| self.attachment_view_open.is_some()
			|| self.timeline.viewing.is_some()
			|| self.timeline.embed_viewing.is_some()
		{
			self.stop_reading();
			return;
		}
		if let Some((source, id)) = self.reader.playing {
			if Some(source) != key || !state.timeline.get(id).is_some_and(|m| eligible(state, m)) {
				self.stop_reading();
				return;
			}
			if cfg!(windows) && !self.mio_voice().speaking() {
				self.reader.playing = None;
				if let Some(e) = self.mio_voice().error() {
					self.reader.clear();
					self.reader.auto = None;
					self.reader_notice(&e);
					return;
				}
			}
		}
		if !self.reader.queue.is_empty()
			&& !self.mio_voice().speaking()
			&& let Some(id) = self.reader.queue.pop_front()
		{
			self.read_id(ctx, state, id, false);
		}
		if cfg!(windows) && (self.reader.active() || !self.reader.queue.is_empty()) {
			ctx.request_repaint_after(Duration::from_millis(80));
		}
	}
	pub(super) fn read_button(&mut self, ui: &mut egui::Ui, state: &State, size: f32) {
		if !cfg!(windows) || !is_dm(state) {
			return;
		}
		let active = self.reader.active();
		let label = if active {
			"Остановить чтение"
		} else {
			"Мио · прочитать последнее сообщение"
		};
		let hit = icons::button(
			ui,
			if active { Icon::Close } else { Icon::Speaker },
			size,
			label,
		);
		if active || self.reader.auto.is_some() {
			ui.painter().circle_filled(
				hit.rect.right_top() + egui::vec2(-4., 5.),
				4.,
				design::palette(ui).accent,
			);
		}
		if hit.clicked() {
			if active {
				self.stop_reading()
			} else {
				self.read_last_message(ui.ctx(), state)
			}
		}
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn deny_servers_group_dms_and_foreign_messages() {
		let mut state = test_support::demo_state();
		let _ = state.select(Id(22));
		assert!(is_dm(&state));
		let m = test_support::message(1, Id(22));
		assert!(eligible(&state, &m));
		let mut alien = m.clone();
		alien.channel = Id(3);
		assert!(!eligible(&state, &alien));
		let i = state.channel_index(Id(22)).unwrap();
		state.channels[i].kind = 3;
		assert!(!is_dm(&state) && !eligible(&state, &m));
		state.channels[i].kind = 1;
		state.channels[i].guild = Some(Id(90));
		assert!(!is_dm(&state) && !eligible(&state, &m));
		state.selected = None;
		assert!(!is_dm(&state));
	}
	#[test]
	fn live_readout_requires_opt_in_and_drops_hidden_queues() {
		let mut state = test_support::demo_state();
		let _ = state.select(Id(22));
		for id in [501, 502] {
			state.apply(client_core::Envelope {
				generation: state.generation,
				event: client_core::Event::Message(test_support::message(id, Id(22))),
			});
		}
		let mut m = MessagingUi::default();
		m.conversation_shown = state.selected;
		let ctx = egui::Context::default();
		let _ = ctx.run_ui(
			egui::RawInput {
				focused: true,
				..Default::default()
			},
			|ui| {
				m.incoming_readout(ui.ctx(), &state, Id(501));
				assert!(m.reader.queue.is_empty());
				m.reader.auto = scope(&state);
				for id in [501, 501, 502] {
					m.incoming_readout(ui.ctx(), &state, Id(id));
				}
				assert_eq!(m.reader.queue, VecDeque::from([Id(501)]));
				m.conversation_shown = None;
				m.update_readout(ui.ctx(), &state);
				assert!(m.reader.queue.is_empty() && !m.reader.active());
			},
		);
	}
	#[test]
	fn navigation_cancels_pending_readout() {
		let mut state = test_support::demo_state();
		let _ = state.select(Id(22));
		let mut m = MessagingUi::default();
		m.reader.auto = scope(&state);
		m.reader.queue.push_back(Id(1));
		m.reader.playing = Some((scope(&state).unwrap(), Id(2)));
		state.selected = Some(Id(20));
		m.update_readout(&egui::Context::default(), &state);
		assert!(m.reader.queue.is_empty() && !m.reader.active() && m.reader.auto.is_none());
	}
	#[test]
	fn speech_does_not_unmask_spoilers() {
		assert_eq!(
			spoken("Привет ||скрытый текст|| https://example.test"),
			"Привет спойлер ссылка"
		);
		assert!(!spoken("`||` ||тайна||").contains("тайна"));
		assert!(!spoken("```fn secret() {}```").contains("secret"));
	}
}
