
fn profile() -> (wreq_util::Profile, wreq_util::Platform) {
	use wreq_util::{Platform, Profile};
	let platform = match std::env::consts::OS {
		"macos" => Platform::MacOS,
		"windows" => Platform::Windows,
		_ => Platform::Linux,
	};
	let profile = Profile::Chrome152;
	(profile, platform)
}

pub fn emulation() -> wreq::Emulation {
	let (profile, platform) = profile();
	let mut emulation = wreq::IntoEmulation::into_emulation(
		wreq_util::Emulation::builder()
			.profile(profile)
			.platform(platform)
			// Its headers describe a page navigation; each transport sends its own.
			.headers(false)
			.build(),
	);
	if let Some(tls) = &mut emulation.tls_options {
		tls.trust_anchors = None;
	}
	emulation
}

const DISCORD_DOMAINS: [&str; 5] = [
	"discord.com",
	"discord.gg",
	"discord.media",
	"discordapp.com",
	"discordapp.net",
];

fn discord_host(host: &str) -> bool {
	DISCORD_DOMAINS.iter().any(|domain| {
		host.strip_suffix(domain)
			.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
	})
}

pub fn discord_request(request: wreq::RequestBuilder, url: &str) -> wreq::RequestBuilder {
	let discord = url
		.parse::<wreq::Uri>()
		.ok()
		.and_then(|uri| uri.host().map(discord_host))
		.unwrap_or(false);
	if !discord {
		return request;
	}
	request
		.emulation(emulation())
		.header(wreq::header::USER_AGENT, super::user_agent())
}

const WEBSOCKET_HEADER_ORDER: [&str; 12] = [
	"Host",
	"Connection",
	"Pragma",
	"Cache-Control",
	"User-Agent",
	"Upgrade",
	"Origin",
	"Sec-WebSocket-Version",
	"Accept-Encoding",
	"Accept-Language",
	"Sec-WebSocket-Key",
	"Sec-WebSocket-Extensions",
];

pub fn client_builder() -> wreq::ClientBuilder {
	crate::network_bypass::apply_to_builder(wreq::Client::builder())
}

pub async fn websocket(
	url: &str,
	config: tokio_tungstenite::tungstenite::protocol::WebSocketConfig,
) -> Result<tokio_tungstenite::WebSocketStream<wreq::Upgraded>, &'static str> {
	let mut casing = wreq::header::OrigHeaderMap::new();
	for name in WEBSOCKET_HEADER_ORDER {
		casing.insert(name);
	}
	let socket =
		crate::network_bypass::apply_to_builder(wreq::Client::builder().emulation(emulation()))
			.redirect(wreq::redirect::Policy::none())
			.retry(wreq::retry::Policy::never())
			.build()
			.map_err(|_| "WebSocket client unavailable")?
			.websocket(url)
			.header(wreq::header::USER_AGENT, super::user_agent())
			.header(wreq::header::ORIGIN, "https://discord.com")
			.header(wreq::header::ACCEPT_LANGUAGE, super::accept_language())
			.header(wreq::header::CACHE_CONTROL, "no-cache")
			.header(wreq::header::PRAGMA, "no-cache")
			.orig_headers(casing)
			.send()
			.await
			.map_err(|_| "WebSocket connection failed")?
			.into_websocket()
			.await
			.map_err(|_| "WebSocket handshake rejected")?;
	// Hand the upgraded stream to the caller's tungstenite with its own frame limits.
	Ok(tokio_tungstenite::WebSocketStream::from_raw_socket(
		socket.into_inner(),
		tokio_tungstenite::tungstenite::protocol::Role::Client,
		Some(config),
	)
	.await)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn only_discord_hosts_take_the_browser_identity() {
		for host in ["cdn.discordapp.com", "media.discordapp.net", "discord.com"] {
			assert!(discord_host(host), "{host}");
		}
		for host in [
			"evildiscord.com",
			"discord.com.example",
			"discordapp.net.evil",
			"tenor.com",
		] {
			assert!(!discord_host(host), "{host}");
		}
	}
}
