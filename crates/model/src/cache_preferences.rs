use std::time::Duration;

const MIB: u64 = 1024 * 1024;
pub const MEDIA_CACHE_MIB: [u32; 5] = [256, 512, 1024, 2048, 4096];
pub const ARTWORK_CACHE_MIB: [u32; 4] = [64, 128, 256, 512];
pub const CACHE_RETENTION_DAYS: [u16; 5] = [7, 30, 90, 180, 365];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachePartition {
	Media = 0,
	Artwork = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheUsage {
	pub bytes: u64,
	pub files: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskLimit {
	pub bytes: u64,
	pub files: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CachePreferences {
	pub media_mib: u32,
	pub artwork_mib: u32,
	pub retention_days: u16,
}
impl Default for CachePreferences {
	fn default() -> Self {
		Self {
			media_mib: 1024,
			artwork_mib: 128,
			retention_days: 90,
		}
	}
}
impl CachePreferences {
	pub fn is_valid(&self) -> bool {
		MEDIA_CACHE_MIB.contains(&self.media_mib)
			&& ARTWORK_CACHE_MIB.contains(&self.artwork_mib)
			&& CACHE_RETENTION_DAYS.contains(&self.retention_days)
	}
	pub fn media_limit(&self) -> DiskLimit {
		let bytes = u64::from(self.media_mib) * MIB;
		DiskLimit {
			bytes,
			files: (bytes / (256 * 1024)) as usize,
		}
	}
	pub fn artwork_limit(&self) -> DiskLimit {
		let bytes = u64::from(self.artwork_mib) * MIB;
		DiskLimit {
			bytes,
			files: (bytes / (32 * 1024)) as usize,
		}
	}
	pub fn retention(&self) -> Duration {
		Duration::from_secs(u64::from(self.retention_days) * 24 * 60 * 60)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn presets_bound_bytes_files_and_age() {
		let defaults = CachePreferences::default();
		assert!(defaults.is_valid());
		assert_eq!(
			defaults.media_limit(),
			DiskLimit {
				bytes: 1 << 30,
				files: 4096
			}
		);
		assert_eq!(defaults.artwork_limit().files, 4096);
		assert_eq!(defaults.retention(), Duration::from_secs(90 * 86_400));
		let largest = CachePreferences {
			media_mib: 4096,
			artwork_mib: 512,
			retention_days: 365,
		};
		assert!(largest.is_valid());
		assert_eq!(largest.media_limit().files, 16_384);
		assert_eq!(largest.artwork_limit().files, 16_384);
		for invalid in [
			CachePreferences {
				media_mib: 0,
				..defaults
			},
			CachePreferences {
				artwork_mib: 100_000,
				..defaults
			},
			CachePreferences {
				retention_days: 0,
				..defaults
			},
		] {
			assert!(!invalid.is_valid(), "{invalid:?}");
		}
	}
}
