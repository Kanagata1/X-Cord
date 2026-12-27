
use serde::{Deserialize, Serialize};

pub const MAX_TEXT_REPLACE_RULES: usize = 32;
pub const MAX_TEXT_REPLACE_FIND_CHARS: usize = 256;
pub const MAX_TEXT_REPLACE_REPLACEMENT_CHARS: usize = 1024;
pub const MAX_TEXT_REPLACE_TOTAL_BYTES: usize = 2048;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextReplaceRule {
	pub find: String,
	#[serde(default)]
	pub replace: String,
	#[serde(default)]
	pub whole_word: bool,
}

impl TextReplaceRule {
	pub fn new(find: String, replace: String) -> Self {
		Self {
			find,
			replace,
			whole_word: false,
		}
	}

	pub fn valid(&self) -> bool {
		!self.find.is_empty()
			&& self.find.len() <= MAX_TEXT_REPLACE_FIND_CHARS * 4
			&& self.replace.len() <= MAX_TEXT_REPLACE_REPLACEMENT_CHARS * 4
			&& self.find.chars().count() <= MAX_TEXT_REPLACE_FIND_CHARS
			&& self.replace.chars().count() <= MAX_TEXT_REPLACE_REPLACEMENT_CHARS
			&& !self.find.chars().any(char::is_control)
			&& !self.replace.chars().any(char::is_control)
	}

	pub fn bytes(&self) -> usize {
		self.find.len() + self.replace.len()
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsernameDisplay {
	#[default]
	Off,
	Beside,
	Replace,
}

impl UsernameDisplay {
	pub const ALL: [Self; 3] = [Self::Off, Self::Beside, Self::Replace];

	pub fn index(self) -> usize {
		match self {
			Self::Off => 0,
			Self::Beside => 1,
			Self::Replace => 2,
		}
	}

	pub fn from_index(index: usize) -> Option<Self> {
		Self::ALL.get(index).copied()
	}
}
