
use objc2_foundation::NSProcessInfo;

pub fn operating_system_version() -> (isize, isize, isize) {
	let process_info = NSProcessInfo::processInfo();
	let version = process_info.operatingSystemVersion();
	(
		version.majorVersion,
		version.minorVersion,
		version.patchVersion,
	)
}
