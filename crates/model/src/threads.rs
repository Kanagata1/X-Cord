
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Member {
	pub joined: i64,
	pub muted: bool,
	pub mute_end: Option<i64>,
}
impl Member {
	pub fn muted_at(&self, now: i64) -> bool {
		self.muted && self.mute_end.is_none_or(|end| end > now)
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Meta {
	pub auto_archive_minutes: u32,
	pub activity: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
	pub id: crate::Id,
	pub member: crate::Patch<Member>,
	pub meta: Option<Meta>,
	pub pinned: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Info {
	pub member: Option<Member>,
	pub meta: Option<Meta>,
	pub pinned: bool,
}
impl Info {
	pub fn apply(&mut self, change: &Change) {
		match change.member {
			crate::Patch::Value(member) => self.member = Some(member),
			crate::Patch::Null => self.member = None,
			crate::Patch::Absent => {}
		}
		if change.meta.is_some() {
			self.meta = change.meta;
		}
		if let Some(pinned) = change.pinned {
			self.pinned = pinned;
		}
	}
}

pub fn pinned(flags: u64) -> bool {
	flags & (1 << 1) != 0
}

pub fn snowflake_ms(id: crate::Id) -> i64 {
	((id.0 >> 22) + 1_420_070_400_000) as i64
}
