use super::{BlackboxMainData, BlackboxSlowData, BlackboxSysInfo};

#[cfg(feature = "gps")]
use super::{BlackboxGpsData, BlackboxGpsPosition, Frames};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainData {
    /// Three copies of main data, for `p_frame` prediction.
    data: [BlackboxMainData; 3],
    current_idx: usize,
    previous_idx: usize,
    pre_previous_idx: usize,
}

impl Default for MainData {
    fn default() -> Self {
        Self::new()
    }
}

impl MainData {
    /// Constructor.
    #[must_use]
    pub const fn new() -> Self {
        Self { data: [BlackboxMainData::new(); 3], current_idx: 0, previous_idx: 1, pre_previous_idx: 2 }
    }
}

impl MainData {
    pub fn reset_indices(&mut self) {
        self.current_idx = 0;
        self.previous_idx = 1;
        self.pre_previous_idx = 2;
    }

    pub fn rotate_indices(&mut self) {
        let pre_previous_idx = self.pre_previous_idx;
        self.pre_previous_idx = self.previous_idx;
        self.previous_idx = self.current_idx;
        self.current_idx = pre_previous_idx;
    }

    pub fn copy_previous_from_current(&mut self) {
        self.data[2] = self.data[0];
        self.data[1] = self.data[0];
    }

    pub fn current(&self) -> &BlackboxMainData {
        &self.data[self.current_idx]
    }

    pub fn set_current_data(&mut self, data: &BlackboxMainData) {
        self.data[self.current_idx] = *data;
    }

    pub fn previous(&self) -> &BlackboxMainData {
        &self.data[self.previous_idx]
    }

    pub fn pre_previous(&self) -> &BlackboxMainData {
        &self.data[self.pre_previous_idx]
    }
    pub fn set_time_us(&mut self, current_time_us: u64) {
        self.data[self.current_idx].time_us = current_time_us;
    }

    #[cfg(feature = "gps")]
    pub fn time_us(&self) -> u64 {
        self.data[0].time_us
    }
}

/// Blackbox log data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogData {
    pub(crate) sys_info: BlackboxSysInfo,

    pub(crate) slow_data: BlackboxSlowData,
    #[cfg(feature = "gps")]
    pub(crate) gps_data: BlackboxGpsData,
    #[cfg(feature = "gps")]
    pub(crate) gps_home: BlackboxGpsPosition,

    pub(crate) main_data: MainData,
    pub(crate) motor_count: usize,
    pub(crate) servo_count: usize,
    pub(crate) debug_mode: u16,
    pub(crate) vbat_reference: u16,
}

impl Default for LogData {
    fn default() -> Self {
        Self::new(BlackboxSysInfo::new())
    }
}

impl LogData {
    /// Constructor.
    #[must_use]
    pub const fn new(sys_info: BlackboxSysInfo) -> Self {
        Self {
            slow_data: BlackboxSlowData::new(),
            #[cfg(feature = "gps")]
            gps_data: BlackboxGpsData::new(),
            #[cfg(feature = "gps")]
            gps_home: BlackboxGpsPosition::new(),
            sys_info,
            main_data: MainData::new(),
            motor_count: 4,
            servo_count: 0,
            debug_mode: 0,
            vbat_reference: 2466,
        }
    }
}

#[allow(missing_docs)]
impl LogData {
    /// Returns true if `a` is after `b`, taking account of wrapping at `u32::MAX`.
    /// ```
    /// # use blackbox_logger::LogData;
    /// assert!(LogData::is_after(10, 9));
    /// assert!(LogData::is_after(0, u32::MAX));
    /// assert!(LogData::is_after(1, u32::MAX));
    /// ```
    #[must_use]
    pub fn is_after(a: u32, b: u32) -> bool {
        // This calculates (a - b) mod 2^32
        a.wrapping_sub(b) < (u32::MAX / 2)
    }

    #[inline]
    pub(crate) fn set_main_data(&mut self, main_data: &BlackboxMainData) {
        self.main_data.set_current_data(main_data);
    }

    #[inline]
    pub fn set_slow_data(&mut self, slow_data: BlackboxSlowData) {
        // TODO: need to check slow data time
        self.slow_data = slow_data;
    }

    /// Returns true if blackbox is active.
    #[must_use]
    pub fn is_blackbox_active(&self) -> bool {
        self.slow_data.is_blackbox_active()
    }

    #[cfg(feature = "gps")]
    #[inline]
    pub(crate) fn set_gps_data(&mut self, gps_data: BlackboxGpsData, frames: &mut Frames) {
        frames.has_new_gps_data |= self.gps_data.state_changed(gps_data);
        self.gps_data = gps_data;
    }

    #[cfg(feature = "gps")]
    pub(crate) fn set_gps_home(&mut self, gps_home: BlackboxGpsPosition, frames: &mut Frames) {
        frames.has_new_gps_home = true;
        self.gps_home = gps_home;
    }
}

#[cfg(test)]
mod test_traits {
    use super::*;

    fn _is_normal<T: Sized + Send + Sync + Unpin>() {}
    fn is_full<T: Sized + Send + Sync + Unpin + Copy + Clone + Default + PartialEq>() {}

    #[test]
    fn normal_types() {
        is_full::<LogData>();
        is_full::<BlackboxSysInfo>();
    }
    #[test]
    fn new() {
        let sys_info = BlackboxSysInfo::new();
        let logger = LogData::new(sys_info);
        assert!(!logger.slow_data.rx_signal_received);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Frames, SliceEncoder};
    use super::*;

    #[test]
    fn i_encodings() {
        let mut log_data = LogData::default();
        let frames = Frames::new();
        log_data.main_data.data[0].time_us = 3;
        log_data.main_data.data[1].time_us = 2;
        log_data.main_data.data[2].time_us = 1;

        let mut buffer = [0u8; 512];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };

        // Ensures the assert_i_field_encoding macros are run.
        frames.log_i_frame(&mut encoder, &mut log_data);

        assert_eq!(3, log_data.main_data.data[0].time_us);
        assert_eq!(3, log_data.main_data.data[1].time_us);
        assert_eq!(3, log_data.main_data.data[2].time_us);

        log_data.main_data.data[0].time_us = 4;
        frames.log_i_frame(&mut encoder, &mut log_data);
        assert_eq!(4, log_data.main_data.data[0].time_us);
        assert_eq!(4, log_data.main_data.data[1].time_us);
        assert_eq!(4, log_data.main_data.data[2].time_us);
    }

    #[test]
    fn p_encodings() {
        let mut log_data = LogData::default();
        let mut frames = Frames::new();
        log_data.main_data.data[0].time_us = 3;
        log_data.main_data.data[1].time_us = 2;
        log_data.main_data.data[2].time_us = 1;
        log_data.main_data.data[0].gyro[0] = 1000;

        let mut buffer = [0u8; 512];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };

        // Ensures the assert_p_field_encoding macros are run.
        let p_frame_start_pos = frames.log_p_frame(&mut encoder, &mut log_data);
        assert_eq!(0, p_frame_start_pos);
        assert_eq!(b'P', encoder.buffer[p_frame_start_pos]);
        assert_eq!(0, encoder.buffer[p_frame_start_pos + 1]);

        assert_eq!(1, log_data.main_data.current().time_us);
        assert_eq!(3, log_data.main_data.previous().time_us);
        assert_eq!(2, log_data.main_data.pre_previous().time_us);
        assert_eq!(1000, log_data.main_data.previous().gyro[0]);
        assert_eq!(0, log_data.main_data.pre_previous().gyro[0]);

        log_data.main_data.data[0].time_us = 4;
        let p_frame_start_pos = frames.log_p_frame(&mut encoder, &mut log_data);
        assert_eq!(2, p_frame_start_pos);
        assert_eq!(b'P', encoder.buffer[p_frame_start_pos]);
        assert_eq!(9, encoder.buffer[p_frame_start_pos + 1]);

        assert_eq!(2, log_data.main_data.current().time_us);
        assert_eq!(1, log_data.main_data.previous().time_us);
        assert_eq!(4, log_data.main_data.pre_previous().time_us);
        assert_eq!(1000, log_data.main_data.pre_previous().gyro[0]);

        log_data.main_data.data[0].time_us = 5;
        let p_frame_start_pos = frames.log_p_frame(&mut encoder, &mut log_data);
        assert_eq!(4, p_frame_start_pos);
        assert_eq!(b'P', encoder.buffer[p_frame_start_pos]);
        assert_eq!(10, encoder.buffer[p_frame_start_pos + 1]);

        assert_eq!(5, log_data.main_data.current().time_us);
        assert_eq!(2, log_data.main_data.previous().time_us);
        assert_eq!(1, log_data.main_data.pre_previous().time_us);
    }
}
