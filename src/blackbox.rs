use super::{
    BlackboxConfig, BlackboxMainData, BlackboxSlowData, BlackboxSysInfo, Frames, LogData, LoggerState, SliceEncoder,
};

#[cfg(feature = "gps")]
use super::{BlackboxGpsData, BlackboxGpsPosition};

/// Blackbox struct containing the logger, the log data, state machine, and config.
#[derive(Clone, Copy, Debug)]
pub struct Blackbox {
    state: LoggerState,
    log_data: LogData,
    frames: Frames,
    config: BlackboxConfig,
}

impl Default for Blackbox {
    fn default() -> Self {
        Self::new(BlackboxConfig::new(), BlackboxSysInfo::new())
    }
}

impl Blackbox {
    /// Buffer returned by `update` is guaranteed not to exceed this size.
    /// If the buffer needs to be bigger it is split into chunks, each not exceeding this size.
    pub const MAX_UPDATE_SIZE: usize = 256;
    /// Constructor.
    #[must_use]
    pub const fn new(config: BlackboxConfig, sys_info: BlackboxSysInfo) -> Self {
        Self { state: LoggerState::new(), log_data: LogData::new(sys_info), frames: Frames::new(), config }
    }
}

#[allow(missing_docs)]
impl Blackbox {
    pub fn init(&mut self) {
        self.frames.init(
            self.config.sample_rate,
            self.config.fields_disabled_mask,
            self.config.huffman_compress,
            &self.log_data,
        );
    }

    #[inline]
    pub fn set_main_data(&mut self, main_data: &BlackboxMainData) {
        self.log_data.set_main_data(main_data);
    }

    #[inline]
    pub fn set_slow_data(&mut self, slow_data: BlackboxSlowData) {
        self.log_data.set_slow_data(slow_data);
    }

    #[inline]
    #[cfg(feature = "gps")]
    pub fn set_gps_data(&mut self, gps_data: BlackboxGpsData) {
        self.log_data.set_gps_data(gps_data, &mut self.frames);
    }

    #[cfg(feature = "gps")]
    pub fn set_gps_home(&mut self, gps_home: BlackboxGpsPosition) {
        self.log_data.set_gps_home(gps_home, &mut self.frames);
    }

    /// Run one iteration of the Blackbox state machine.
    /// Uses previously set data, eg from `set_main_data`, `set_slow_data`, etc.
    #[inline]
    pub fn update(&mut self, encoder: &mut SliceEncoder, current_time_us: u64) -> usize {
        self.state.update(&mut self.log_data, &mut self.frames, encoder, current_time_us)
    }

    /// Force the next frame to be an `i_frame`.
    /// Used to resynchronize when we know we have dropped `p_frames`.
    #[inline]
    pub fn force_log_i_frame(&mut self) {
        self.frames.force_log_i_frame();
    }

    /// Start logging using the Blackbox state machine.
    #[inline]
    pub fn start_logging(&mut self, debug_mode: u16) {
        self.state.start(debug_mode);
    }

    /// Allow state to be set directly. Used for debug and test.
    #[inline]
    pub fn set_state(&mut self, state: LoggerState) {
        self.state.set_state(state);
    }

    #[inline]
    #[must_use]
    pub fn state(&self) -> LoggerState {
        self.state
    }
    #[inline]
    #[must_use]
    pub fn i_interval(&self) -> u32 {
        self.frames.i_interval
    }

    #[inline]
    #[must_use]
    pub fn p_interval(&self) -> u32 {
        self.frames.p_interval
    }

    #[inline]
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.log_data.is_blackbox_active()
    }
}

#[cfg(test)]
mod test_traits {
    use super::*;

    fn is_normal<T: Sized + Send + Sync + Unpin>() {}

    #[test]
    fn normal_types() {
        is_normal::<Blackbox>();
    }
}

mod tests {
    #[allow(unused)]
    use super::*;

    #[test]
    fn test_new() {
        let blackbox = Blackbox::default();
        assert_eq!(0, blackbox.frames.iteration);
    }
}
