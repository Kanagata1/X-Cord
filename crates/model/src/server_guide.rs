use crate::{GuildTagProfile, Id, ReactionEmoji, User};

pub const STARTED_HOME_ACTIONS: u64 = 1 << 5;
pub const COMPLETED_HOME_ACTIONS: u64 = 1 << 6;
pub const NEW_MEMBER_SECONDS: i64 = 7 * 24 * 60 * 60;
pub const MAX_TASKS: usize = 25;
pub const MAX_RESOURCES: usize = 25;
pub const MAX_TITLE: usize = 100;
pub const MAX_MESSAGE: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
	View,
	Chat,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
	pub channel: Id,
	pub kind: TaskKind,
	pub title: String,
	pub emoji: Option<ReactionEmoji>,
	pub icon: Option<ImageHash>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
	pub channel: Id,
	pub title: String,
	pub description: Option<String>,
	pub emoji: Option<ReactionEmoji>,
	pub icon: Option<ImageHash>,
}
#[derive(Clone, Default)]
pub struct Guide {
	pub author: Option<User>,
	pub author_id: Option<Id>,
	pub profile: Option<GuildTagProfile>,
	pub message: Option<String>,
	pub tasks: Vec<Task>,
	pub resources: Vec<Resource>,
	pub completed: Vec<Id>,
}
impl Guide {
	pub fn valid(&self) -> bool {
		self.tasks.len() <= MAX_TASKS
			&& self.resources.len() <= MAX_RESOURCES
			&& self.completed.len() <= MAX_TASKS
			&& self.profile.as_ref().is_none_or(GuildTagProfile::valid)
	}
	pub fn done(&self, channel: Id) -> bool {
		self.completed.contains(&channel)
	}
	pub fn progress(&self) -> (usize, usize) {
		let done = self.tasks.iter().filter(|t| self.done(t.channel)).count();
		(done, self.tasks.len())
	}
	pub fn bytes(&self) -> usize {
		let emoji = |e: &Option<ReactionEmoji>| {
			e.as_ref()
				.and_then(|e| e.name.as_ref())
				.map_or(0, String::capacity)
		};
		size_of::<Self>()
			+ self.author.as_ref().map_or(0, User::heap_bytes)
			+ self.profile.as_ref().map_or(0, GuildTagProfile::bytes)
			+ self.message.as_ref().map_or(0, String::capacity)
			+ self.completed.capacity() * size_of::<Id>()
			+ self
				.tasks
				.iter()
				.map(|t| size_of::<Task>() + t.title.capacity() + emoji(&t.emoji))
				.sum::<usize>()
			+ self
				.resources
				.iter()
				.map(|r| {
					size_of::<Resource>()
						+ r.title.capacity()
						+ r.description.as_ref().map_or(0, String::capacity)
						+ emoji(&r.emoji)
				})
				.sum::<usize>()
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ImageHash {
	animated: bool,
	value: u128,
}
impl ImageHash {
	pub fn parse(hash: &str) -> Option<Self> {
		crate::valid_avatar_hash(hash).then_some(())?;
		let hex = hash.strip_prefix("a_");
		Some(Self {
			animated: hex.is_some(),
			value: u128::from_str_radix(hex.unwrap_or(hash), 16).ok()?,
		})
	}
}
impl std::fmt::Display for ImageHash {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		let prefix = if self.animated { "a_" } else { "" };
		write!(f, "{prefix}{:032x}", self.value)
	}
}
impl From<ImageHash> for String {
	fn from(hash: ImageHash) -> Self {
		hash.to_string()
	}
}
impl TryFrom<String> for ImageHash {
	type Error = &'static str;
	fn try_from(hash: String) -> Result<Self, Self::Error> {
		Self::parse(&hash).ok_or("invalid image hash")
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Look {
	pub home_header: Option<ImageHash>,
	pub discovery_splash: Option<ImageHash>,
	pub splash: Option<ImageHash>,
	pub rules_channel: Option<Id>,
}
