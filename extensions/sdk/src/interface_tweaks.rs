use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceTweak {
	StaticTypingIndicator,
	PlainProfiles,
	ExpandedRoles,
	HiddenRequestCounts,
	OnePingPerDirectMessage,
	HiddenBlockedMessages,
	HiddenProfileNotes,
	LargeStreamPreview,
	DoubleClickReplyEdit,
	SingleOpenFolder,
	ForumListView,
	ForumGalleryView,
	ForumSortByActivity,
	ForumSortByCreation,
	SilentTyping,
	TypingRoleColors,
	UserMentionRoleColors,
	GifFavoritesFirst,
	DirectUploadButton,
	CleanOutgoingLinks,
	AnonymousUploadNames,
	CopyEmojiMarkup,
	ReverseImageSearch,
	ThinDarkText,
	LightText,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceTweaksOutput {
	#[serde(flatten)]
	pub output: crate::Output,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub interface_tweaks: Option<Vec<InterfaceTweak>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundEffectsOutput {
	#[serde(flatten)]
	pub output: crate::Output,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub background_effects: Vec<crate::HostEffect>,
}
