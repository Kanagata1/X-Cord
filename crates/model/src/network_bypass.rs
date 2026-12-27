use serde::{Deserialize, Serialize};

pub const DEFAULT_WARP_SOCKS_URL: &str = "socks5h://127.0.0.1:40000";
pub const DEFAULT_DOH_URL: &str = "https://1.1.1.1/dns-query";
pub const MAX_URL_LEN: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkBypassMode {
	#[default]
	Direct,
	System,
	Auto,
	DpiBypass,
	CloudflareWarp,
	CustomProxy,
}

impl NetworkBypassMode {
	pub const ALL: [Self; 6] = [
		Self::Direct,
		Self::System,
		Self::Auto,
		Self::DpiBypass,
		Self::CloudflareWarp,
		Self::CustomProxy,
	];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkBypass {
	pub mode: NetworkBypassMode,
	pub proxy_url: String,
	pub dpi_split_sni: bool,
	pub dpi_chunk_size: u8,
	pub doh_enabled: bool,
	pub doh_url: String,
}

impl Default for NetworkBypass {
	fn default() -> Self {
		Self {
			mode: NetworkBypassMode::Direct,
			proxy_url: String::new(),
			dpi_split_sni: true,
			dpi_chunk_size: 2,
			doh_enabled: true,
			doh_url: String::new(),
		}
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
	Checking,
	Direct,
	Dpi(NetworkBypass),
	Warp,
	Failed,
}
impl Probe {
	pub fn settings(&self) -> Option<NetworkBypass> {
		match self {
			Self::Checking => None,
			Self::Direct | Self::Failed => Some(NetworkBypass::default()),
			Self::Dpi(settings) => Some(settings.clone()),
			Self::Warp => Some(NetworkBypass {
				mode: NetworkBypassMode::CloudflareWarp,
				..NetworkBypass::default()
			}),
		}
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyEndpoint {
	pub scheme: ProxyScheme,
	pub host: String,
	pub port: u16,
	pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyScheme {
	Http,
	Https,
	Socks5,
	Socks5h,
}

impl NetworkBypass {
	pub fn effective_proxy_url(&self) -> Option<&str> {
		let trimmed = self.proxy_url.trim();
		match self.mode {
			NetworkBypassMode::CloudflareWarp if trimmed.is_empty() => Some(DEFAULT_WARP_SOCKS_URL),
			NetworkBypassMode::CloudflareWarp | NetworkBypassMode::CustomProxy => {
				(!trimmed.is_empty()).then_some(trimmed)
			}
			_ => None,
		}
	}

	pub fn effective_doh_url(&self) -> &str {
		let trimmed = self.doh_url.trim();
		if trimmed.is_empty() {
			DEFAULT_DOH_URL
		} else {
			trimmed
		}
	}

	pub fn proxy_endpoint(&self) -> Result<Option<ProxyEndpoint>, &'static str> {
		match self.mode {
			NetworkBypassMode::CloudflareWarp | NetworkBypassMode::CustomProxy => self
				.effective_proxy_url()
				.ok_or("network-error-proxy-missing")
				.and_then(parse_proxy_url)
				.map(Some),
			_ => Ok(None),
		}
	}

	pub fn validate(&self) -> Result<(), &'static str> {
		if self.proxy_url.len() > MAX_URL_LEN || self.doh_url.len() > MAX_URL_LEN {
			return Err("network-error-too-long");
		}
		// Even a hidden field is saved with the preferences, which never hold credentials.
		if self.proxy_url.contains('@') || self.doh_url.contains('@') {
			return Err("network-error-proxy-invalid");
		}
		match self.mode {
			NetworkBypassMode::Direct | NetworkBypassMode::System | NetworkBypassMode::Auto => {}
			NetworkBypassMode::DpiBypass => {
				if !(1..=64).contains(&self.dpi_chunk_size) {
					return Err("network-error-chunk");
				}
				if self.doh_enabled {
					validate_doh_url(self.effective_doh_url())?;
				}
			}
			NetworkBypassMode::CloudflareWarp | NetworkBypassMode::CustomProxy => {
				self.proxy_endpoint()?;
			}
		}
		Ok(())
	}

	pub fn is_valid(&self) -> bool {
		self.validate().is_ok()
	}

	pub fn scrubbed(&self) -> Self {
		let mut settings = self.clone();
		let uses_proxy = matches!(
			self.mode,
			NetworkBypassMode::CloudflareWarp | NetworkBypassMode::CustomProxy
		);
		if !uses_proxy && settings.proxy_url.contains('@') {
			settings.proxy_url.clear();
		}
		if self.mode != NetworkBypassMode::DpiBypass && settings.doh_url.contains('@') {
			settings.doh_url.clear();
		}
		settings
	}
}

fn clean(value: &str) -> Result<&str, &'static str> {
	if value.len() > MAX_URL_LEN
		|| value.contains('@')
		|| value
			.bytes()
			.any(|b| b.is_ascii_whitespace() || b.is_ascii_control() || b == b'\\')
	{
		return Err("network-error-proxy-invalid");
	}
	Ok(value)
}

pub fn parse_proxy_url(value: &str) -> Result<ProxyEndpoint, &'static str> {
	let value = clean(value)?;
	let (scheme, rest) = value
		.split_once("://")
		.ok_or("network-error-proxy-scheme")?;
	let scheme = match scheme.to_ascii_lowercase().as_str() {
		"http" => ProxyScheme::Http,
		"https" => ProxyScheme::Https,
		"socks5" => ProxyScheme::Socks5,
		"socks5h" => ProxyScheme::Socks5h,
		_ => return Err("network-error-proxy-scheme"),
	};
	let authority = rest.strip_suffix('/').unwrap_or(rest);
	if authority.contains(['/', '?', '#']) {
		return Err("network-error-proxy-invalid");
	}
	let default_port = match scheme {
		ProxyScheme::Http => 80,
		ProxyScheme::Https => 443,
		ProxyScheme::Socks5 | ProxyScheme::Socks5h => 1080,
	};
	let (host, port) = parse_authority(authority, default_port)?;
	let name = match scheme {
		ProxyScheme::Http => "http",
		ProxyScheme::Https => "https",
		ProxyScheme::Socks5 => "socks5",
		ProxyScheme::Socks5h => "socks5h",
	};
	Ok(ProxyEndpoint {
		url: format!("{name}://{host}:{port}"),
		scheme,
		host,
		port,
	})
}

fn parse_authority(authority: &str, default_port: u16) -> Result<(String, u16), &'static str> {
	let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
		let (ip, after) = bracketed
			.split_once(']')
			.ok_or("network-error-proxy-invalid")?;
		ip.parse::<std::net::Ipv6Addr>()
			.map_err(|_| "network-error-proxy-invalid")?;
		let port = match after {
			"" => None,
			_ => Some(
				after
					.strip_prefix(':')
					.ok_or("network-error-proxy-invalid")?,
			),
		};
		(format!("[{ip}]"), port)
	} else {
		match authority.rsplit_once(':') {
			Some((host, port)) => (host.to_owned(), Some(port)),
			None => (authority.to_owned(), None),
		}
	};
	if host.is_empty()
		|| host.len() > 253
		|| !host.starts_with('[')
			&& !host
				.bytes()
				.all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
	{
		return Err("network-error-proxy-invalid");
	}
	let port = match port {
		Some(port) => port
			.parse::<u16>()
			.ok()
			.filter(|port| *port != 0)
			.ok_or("network-error-proxy-port")?,
		None => default_port,
	};
	Ok((host.to_ascii_lowercase(), port))
}

fn validate_doh_url(value: &str) -> Result<(), &'static str> {
	let value = clean(value).map_err(|_| "network-error-doh")?;
	let rest = value.strip_prefix("https://").ok_or("network-error-doh")?;
	let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
	parse_authority(authority, 443).map_err(|_| "network-error-doh")?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn proxy_urls_are_bounded_and_normalized() {
		for bad in [
			"ftp://127.0.0.1:1080",
			"socks5://user:pass@127.0.0.1:1080",
			"socks5://127.0.0.1:1080/path",
			"http://127.0.0.1:8080?x=1",
			"http://:8080",
			"socks5h://localhost:99999",
			"http://proxy:0",
			"http://[::1",
			"http://[::1]typo",
			"socks5://proxy:1080@",
		] {
			assert!(parse_proxy_url(bad).is_err(), "{bad}");
		}
		assert_eq!(parse_proxy_url("http://proxy.example").unwrap().port, 80);
		assert_eq!(
			parse_proxy_url("HTTPS://Proxy.Example/").unwrap().url,
			"https://proxy.example:443"
		);
		assert_eq!(
			parse_proxy_url("socks5h://[::1]:9050").unwrap().url,
			"socks5h://[::1]:9050"
		);
	}

	#[test]
	fn hidden_fields_never_block_another_mode() {
		let broken = NetworkBypass {
			proxy_url: "socks5h://".into(),
			doh_url: "https://127.0.0.1:99999/dns-query".into(),
			..NetworkBypass::default()
		};
		for mode in [
			NetworkBypassMode::Direct,
			NetworkBypassMode::System,
			NetworkBypassMode::Auto,
		] {
			assert!(
				NetworkBypass {
					mode,
					..broken.clone()
				}
				.is_valid()
			);
		}
		let dpi = NetworkBypass {
			mode: NetworkBypassMode::DpiBypass,
			..broken.clone()
		};
		assert!(dpi.validate().is_err());
		assert!(
			NetworkBypass {
				doh_enabled: false,
				..dpi
			}
			.is_valid()
		);
		assert!(
			NetworkBypass {
				mode: NetworkBypassMode::CustomProxy,
				..broken
			}
			.validate()
			.is_err()
		);
	}
}
