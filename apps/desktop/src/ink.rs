use chacha20poly1305::{ChaCha20Poly1305, KeyInit, aead::Aead};
use eframe::egui;
use std::{
	net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
	time::{Duration, Instant},
};
use ui::soundpad::{Action, Ink};
#[derive(Default)]
pub struct Link(Option<Session>);
struct Session {
	socket: UdpSocket,
	peer: Option<SocketAddr>,
	cipher: ChaCha20Poly1305,
	host: bool,
	sent: u64,
	received: u64,
	last: Instant,
	ping: Instant,
}
fn private(ip: Ipv4Addr) -> bool {
	ip.is_private()
		|| ip.is_loopback()
		|| ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])
}
impl Session {
	fn packet(&mut self, kind: u8, line: [u16; 5]) {
		let Some(peer) = self.peer else { return };
		self.sent += 1;
		let mut nonce = [0u8; 12];
		nonce[0] = self.host as u8;
		nonce[4..].copy_from_slice(&self.sent.to_be_bytes());
		let mut body = [kind; 11];
		for (dst, n) in body[1..].chunks_exact_mut(2).zip(line) {
			dst.copy_from_slice(&n.to_be_bytes())
		}
		if let Ok(data) = self.cipher.encrypt((&nonce).into(), body.as_slice()) {
			let _ = self
				.socket
				.send_to(&[nonce.as_slice(), &data].concat(), peer);
		}
	}
	fn receive(&mut self, i: &mut Ink) -> bool {
		let mut b = [0u8; 64];
		for _ in 0..128 {
			let Ok((n, from)) = self.socket.recv_from(&mut b) else {
				break;
			};
			if n != 39 || self.peer.is_some_and(|p| p != from) || b[0] != (!self.host) as u8 {
				continue;
			}
			if !matches!(from,SocketAddr::V4(a) if private(*a.ip())) {
				continue;
			}
			let seq = u64::from_be_bytes(b[4..12].try_into().unwrap());
			if seq <= self.received {
				continue;
			}
			let Ok(body) = self.cipher.decrypt((&b[..12]).into(), &b[12..n]) else {
				continue;
			};
			if self.peer.is_none() && body[0] != 0 {
				continue;
			}
			self.peer = Some(from);
			self.received = seq;
			self.last = Instant::now();
			i.status = "На связи · закройте панель и рисуйте по видео".into();
			match body[0] {
				1 if i.lines.len() < 4096 => i.lines.push(std::array::from_fn(|j| {
					u16::from_be_bytes([body[1 + j * 2], body[2 + j * 2]])
				})),
				2 => i.lines.clear(),
				3 => return false,
				_ => {}
			}
		}
		true
	}
}
impl Link {
	pub fn close(&mut self, i: &mut Ink) {
		if let Some(mut s) = self.0.take() {
			s.packet(3, [0; 5]);
		}
		*i = Ink::default();
	}
	fn start(&mut self, i: &mut Ink, host: bool, target: u64) -> Option<()> {
		let mut key = [0u8; 32];
		let (socket, peer) = if host {
			let probe = UdpSocket::bind("0.0.0.0:0").ok()?;
			probe.connect("192.168.1.1:9").ok()?;
			let SocketAddr::V4(addr) = probe.local_addr().ok()? else {
				return None;
			};
			if !private(*addr.ip()) {
				return None;
			}
			let sock = UdpSocket::bind((*addr.ip(), 0)).ok()?;
			getrandom::fill(&mut key).ok()?;
			let hex: String = key.iter().map(|n| format!("{n:02x}")).collect();
			i.invitation = format!("{}#{hex}", sock.local_addr().ok()?);
			(sock, None)
		} else {
			let (addr, hex) = i.code.trim().split_once('#')?;
			let a: SocketAddrV4 = addr.parse().ok()?;
			if !private(*a.ip()) || a.port() < 1024 || hex.len() != 64 || !hex.is_ascii() {
				return None;
			}
			for (j, v) in key.iter_mut().enumerate() {
				*v = u8::from_str_radix(&hex[2 * j..2 * j + 2], 16).ok()?
			}
			(UdpSocket::bind("0.0.0.0:0").ok()?, Some(SocketAddr::V4(a)))
		};
		socket.set_nonblocking(true).ok()?;
		let mut s = Session {
			socket,
			peer,
			cipher: ChaCha20Poly1305::new((&key).into()),
			host,
			sent: 0,
			received: 0,
			last: Instant::now(),
			ping: Instant::now(),
		};
		// A fresh random starting sequence prevents nonce reuse on a second join.
		s.sent = u64::from_be_bytes({
			let mut b = [0; 8];
			getrandom::fill(&mut b).ok()?;
			b
		}) >> 1;
		s.packet(0, [0; 5]);
		self.0 = Some(s);
		i.target = Some(target);
		i.pen = true;
		i.status = "Ожидание соединения · код только для одного друга".into();
		Some(())
	}
	pub fn command(&mut self, i: &mut Ink, a: Action, sharing: bool, target: Option<u64>) {
		match a {
			Action::Disconnect => self.close(i),
			Action::Clear => {
				i.lines.clear();
				i.pending.clear();
				if let Some(s) = &mut self.0 {
					s.packet(2, [0; 5]);
				}
			}
			Action::Host if sharing => {
				if self.start(i, true, 0).is_none() {
					i.status = "Нет доступного адреса локальной сети".into()
				}
			}
			Action::Join if target.is_some() => {
				if self.start(i, false, target.unwrap()).is_none() {
					i.status = "Проверьте код и сеть".into()
				}
			}
			_ => {}
		}
	}
	pub fn tick(&mut self, ctx: &egui::Context, i: &mut Ink, sharing: bool, target: Option<u64>) {
		let Some(s) = &mut self.0 else { return };
		if (if s.host { !sharing } else { i.target != target })
			|| s.last.elapsed() > Duration::from_secs(if s.received == 0 { 120 } else { 10 })
			|| !s.receive(i)
		{
			self.close(i);
			i.status = "Сеанс завершён".into();
			return;
		}
		if s.ping.elapsed() >= Duration::from_millis(500) {
			s.packet(0, [0; 5]);
			s.ping = Instant::now()
		}
		for line in i.pending.drain(..) {
			s.packet(1, line)
		}
		ctx.request_repaint_after(Duration::from_millis(16));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn soundpad_ink_loopback() {
		let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
		sock.set_nonblocking(true).unwrap();
		let mut guest = Link::default();
		let mut g = Ink::default();
		g.code = format!("{}#{}", sock.local_addr().unwrap(), "01".repeat(32));
		guest.start(&mut g, false, 12).unwrap();
		let mut host = Session {
			socket: sock,
			peer: None,
			cipher: ChaCha20Poly1305::new((&[1u8; 32]).into()),
			host: true,
			sent: 0,
			received: 0,
			last: Instant::now(),
			ping: Instant::now(),
		};
		let mut i = Ink::default();
		let guest = guest.0.as_mut().unwrap();
		for _ in 0..50 {
			host.receive(&mut i);
			if host.peer.is_some() {
				break;
			}
			std::thread::sleep(Duration::from_millis(2))
		}
		assert!(host.peer.is_some());
		for (sender, receiver) in [(&mut host, &mut *guest)] {
			sender.packet(1, [1, 2, 3, 4, 0]);
			for _ in 0..50 {
				receiver.receive(&mut g);
				if !g.lines.is_empty() {
					break;
				}
				std::thread::sleep(Duration::from_millis(2))
			}
			assert_eq!(g.lines, vec![[1, 2, 3, 4, 0]]);
		}
		guest.packet(1, [5, 6, 7, 8, 1]);
		for _ in 0..50 {
			host.receive(&mut i);
			if !i.lines.is_empty() {
				break;
			}
			std::thread::sleep(Duration::from_millis(2))
		}
		assert_eq!(i.lines, vec![[5, 6, 7, 8, 1]]);
	}
	#[test]
	fn soundpad_clip_decode() {
		let clip = crate::audio::clip(
			include_bytes!("../../../assets/sounds/discord/message.mp3").to_vec(),
			6,
		)
		.unwrap();
		assert!(!clip.is_empty() && clip.len() <= 288000);
		assert!(crate::audio::clip(vec![0; 30], 6).is_err());
	}
}
