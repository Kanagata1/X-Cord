#[derive(Debug, Clone)]
pub struct ProxyEndpoint {
	pub host: String,
	pub port: String,
}

#[derive(Debug, Clone)]
pub enum ProxyConfig {
	Http(ProxyEndpoint),
	Socks5(ProxyEndpoint),
}
