#[cfg(feature = "serde")]
use ::serde::{Deserialize, Serialize};
#[cfg(feature = "postcard")]
use postcard::experimental::max_size::MaxSize;
#[cfg(feature = "sequential-storage")]
use sequential_storage::map::PostcardValue;

#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "postcard", derive(MaxSize))]
pub struct BlackboxConfig {
    pub fields_disabled_mask: u32,
    pub sample_rate: u8,
    pub device: BlackboxDevice,
    pub mode: BlackboxMode,
    pub high_resolution: u8,
    pub gps_use_3d_speed: bool,
    pub huffman_compress: bool,
}

#[cfg(feature = "sequential-storage")]
impl PostcardValue<'_> for BlackboxConfig {}

impl Default for BlackboxConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl BlackboxConfig {
    /// Constructor.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            fields_disabled_mask: 0,
            sample_rate: 0,
            device: BlackboxDevice::NoDevice,
            mode: BlackboxMode::Normal,
            high_resolution: 0,
            gps_use_3d_speed: false,
            huffman_compress: false,
        }
    }
}
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "postcard", derive(MaxSize))]
#[repr(u8)]
pub enum BlackboxDevice {
    #[default]
    NoDevice,
    Flash,
    SdCard,
    Serial,
}

#[cfg(feature = "sequential-storage")]
impl PostcardValue<'_> for BlackboxDevice {}

impl_try_from_u8!(BlackboxDevice);

impl BlackboxDevice {
    /// Forgiving conversion from u8 to `BlackboxDevice`, converts invalid values to default.
    #[must_use]
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::NoDevice,
            1 => Self::Flash,
            2 => Self::SdCard,
            3 => Self::Serial,
            _ => Self::default(),
        }
    }
}

#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "postcard", derive(MaxSize))]
#[repr(u8)]
pub enum BlackboxMode {
    #[default]
    Normal,
    MotorTest,
    AlwaysOn,
}

#[cfg(feature = "sequential-storage")]
impl PostcardValue<'_> for BlackboxMode {}

impl_try_from_u8!(BlackboxMode);

impl BlackboxMode {
    /// Forgiving conversion from u8 to `BlackboxMode`, converts invalid values to default.
    #[must_use]
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Normal,
            1 => Self::MotorTest,
            2 => Self::AlwaysOn,
            _ => Self::default(),
        }
    }
}

#[cfg(test)]
mod test_traits {
    use super::*;

    fn _is_normal<T: Sized + Send + Sync + Unpin>() {}
    fn is_full<T: Sized + Send + Sync + Unpin + Copy + Clone + Default + PartialEq>() {}
    fn is_full_eq<T: Sized + Send + Sync + Unpin + Copy + Clone + Default + Eq + PartialEq>() {}
    #[cfg(feature = "serde")]
    fn is_serde<T: Serialize + for<'a> Deserialize<'a>>() {}
    #[cfg(feature = "postcard")]
    fn is_postcard<T: MaxSize>() {}
    #[cfg(feature = "sequential-storage")]
    fn is_storage<T: for<'a> PostcardValue<'a>>() {}

    #[test]
    fn normal_types() {
        is_full::<BlackboxConfig>();
        is_full_eq::<BlackboxDevice>();
        is_full_eq::<BlackboxMode>();

        #[cfg(feature = "serde")]
        {
            is_serde::<BlackboxConfig>();
            is_serde::<BlackboxDevice>();
            is_serde::<BlackboxMode>();
        }
        #[cfg(feature = "postcard")]
        {
            is_postcard::<BlackboxConfig>();
            is_postcard::<BlackboxDevice>();
            is_postcard::<BlackboxMode>();
        }
        #[cfg(feature = "sequential-storage")]
        {
            is_storage::<BlackboxConfig>();
            is_storage::<BlackboxDevice>();
            is_storage::<BlackboxMode>();
        }
    }
}
