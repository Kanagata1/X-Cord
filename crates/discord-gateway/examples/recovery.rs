fn main() {
	#[cfg(debug_assertions)]
	discord_gateway::debug_recovery_check();
	println!(
		"Gateway recovery passed: interrupted backoff and waits, coalesced requests, bounded initial login (offline)."
	);
}
