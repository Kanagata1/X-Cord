#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub enum MouseWheelSource {
    Unknown,

    Wheel,

    Trackpad,

    Momentum,

    #[cfg(target_os = "linux")]
    WaylandFinger,

    #[cfg(target_os = "linux")]
    WaylandMomentum,
}
