#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PermissionKind {
	Microphone,
	Camera,
	Geolocation,
	Notifications,
	ClipboardRead,
	DisplayCapture,
	Midi,
	Sensors,
	MediaKeySystemAccess,
	LocalFonts,
	WindowManagement,
	PointerLock,
	AutomaticDownloads,
	FileSystemAccess,
	Autoplay,
	Other,
}

impl std::fmt::Display for PermissionKind {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::Microphone => write!(f, "microphone"),
			Self::Camera => write!(f, "camera"),
			Self::Geolocation => write!(f, "geolocation"),
			Self::Notifications => write!(f, "notifications"),
			Self::ClipboardRead => write!(f, "clipboard-read"),
			Self::DisplayCapture => write!(f, "display-capture"),
			Self::Midi => write!(f, "midi"),
			Self::Sensors => write!(f, "sensors"),
			Self::MediaKeySystemAccess => write!(f, "media-key-system-access"),
			Self::LocalFonts => write!(f, "local-fonts"),
			Self::WindowManagement => write!(f, "window-management"),
			Self::PointerLock => write!(f, "pointer-lock"),
			Self::AutomaticDownloads => write!(f, "automatic-downloads"),
			Self::FileSystemAccess => write!(f, "file-system-access"),
			Self::Autoplay => write!(f, "autoplay"),
			Self::Other => write!(f, "other"),
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PermissionResponse {
	Allow,
	Deny,
	#[default]
	Default,
}

impl std::fmt::Display for PermissionResponse {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::Allow => write!(f, "allow"),
			Self::Deny => write!(f, "deny"),
			Self::Default => write!(f, "default"),
		}
	}
}
