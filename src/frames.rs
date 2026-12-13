use simple_bitset::BitSet64;

use super::{BlackboxEvent, BlackboxSlowData, BlackboxWriter, FieldCondition, FieldSelect, LogData, SliceEncoder};

#[cfg(feature = "gps")]
use super::{BlackboxGpsData, BlackboxGpsPosition};

#[cfg(feature = "huffman")]
use super::{
    huffman_encoder::HuffmanEncoder,
    huffman_table::{HUFFMAN_MAX_ENCODED_BITS, HUFFMAN_TABLE},
};

#[cfg(feature = "servos")]
use super::BlackboxMainData;

macro_rules! assert_i_field_encoding {
    ($name:expr, $expected_predict:expr, $expected_encode:expr) => {
        #[cfg(test)]
        {
            use crate::field_definitions::{FieldEncoding, FieldPredictor, MainFieldDefinition};
            let field = MainFieldDefinition::find_main_field_by_name($name).expect(concat!("Field not found: ", $name));
            assert_eq!(field.i_predict, $expected_predict, "I PREDICT mismatch for field: \"{}\"", $name);
            assert_eq!(field.i_encode, $expected_encode, "I ENCODE mismatch for field: \"{}\"", $name);
        }
    };
}

macro_rules! assert_p_field_encoding {
    ($name:expr, $expected_predict:expr, $expected_encode:expr) => {
        #[cfg(test)]
        {
            use crate::field_definitions::{FieldEncoding, FieldPredictor, MainFieldDefinition};
            let field = MainFieldDefinition::find_main_field_by_name($name).expect(concat!("Field not found: ", $name));
            assert_eq!(field.p_predict, $expected_predict, "P PREDICT mismatch for field: \"{}\"", $name);
            assert_eq!(field.p_encode, $expected_encode, "P ENCODE mismatch for field: \"{}\"", $name);
        }
    };
}

macro_rules! assert_s_field_encoding {
    ($name:expr, $expected_predict:expr, $expected_encode:expr) => {
        #[cfg(test)]
        {
            use crate::field_definitions::{FieldEncoding, FieldPredictor, SimpleFieldDefinition};
            let field = SimpleFieldDefinition::find_s_field_by_name($name).expect(concat!("Field not found: ", $name));
            assert_eq!(field.predict, $expected_predict, "PREDICT mismatch for field: \"{}\"", $name);
            assert_eq!(field.encode, $expected_encode, "ENCODE mismatch for field: \"{}\"", $name);
        }
    };
}

#[cfg(feature = "gps")]
macro_rules! assert_h_field_encoding {
    ($name:expr, $expected_predict:expr, $expected_encode:expr) => {
        #[cfg(test)]
        {
            use crate::field_definitions::{FieldEncoding, FieldPredictor, SimpleFieldDefinition};
            let field = SimpleFieldDefinition::find_h_field_by_name($name).expect(concat!("Field not found: ", $name));
            assert_eq!(field.predict, $expected_predict, "PREDICT mismatch for field: \"{}\"", $name);
            assert_eq!(field.encode, $expected_encode, "ENCODE mismatch for field: \"{}\"", $name);
        }
    };
}

#[cfg(feature = "gps")]
macro_rules! assert_g_field_encoding {
    ($name:expr, $expected_predict:expr, $expected_encode:expr) => {
        #[cfg(test)]
        {
            use crate::field_definitions::{ConditionalFieldDefinition, FieldEncoding, FieldPredictor};
            let field =
                ConditionalFieldDefinition::find_g_field_by_name($name).expect(concat!("Field not found: ", $name));
            assert_eq!(field.predict, $expected_predict, "PREDICT mismatch for field: \"{}\"", $name);
            assert_eq!(field.encode, $expected_encode, "ENCODE mismatch for field: \"{}\"", $name);
        }
    };
}

/// Blackbox frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    pub(crate) conditions: BitSet64,
    pub(crate) enabled_fields: u32,
    pub(crate) iteration: u32,
    pub(crate) i_interval: u32,
    pub(crate) p_interval: u32,
    s_frame_index: u32,
    s_interval: u32,
    i_frame_index: u32,
    p_frame_index: u32,
    pub(crate) has_new_gps_home: bool,
    pub(crate) has_new_gps_data: bool,
    last_arming_beep_time_us: u64,
    last_flight_mode_flags: u32,
    pub(crate) huffman_compress: bool,
    #[cfg(feature = "huffman")]
    q_frame_buffer: [u8; Self::Q_FRAME_BUFFER_CAPACITY],
}

impl Default for Frames {
    fn default() -> Self {
        Self::new()
    }
}
impl Frames {
    /// Max input length for Huffman compression.
    #[cfg(feature = "huffman")]
    pub const Q_FRAME_MAX_INPUT_LENGTH: usize = 64;
    #[cfg(feature = "huffman")]
    const Q_FRAME_BUFFER_CAPACITY: usize = (Self::Q_FRAME_MAX_INPUT_LENGTH * HUFFMAN_MAX_ENCODED_BITS).div_ceil(8) + 2;

    /// Constructor.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            conditions: BitSet64::new(),
            enabled_fields: 0,
            iteration: 0,
            s_interval: 0, // set to 256*i_interval in init. 256*256ms = 65.536s, or approximately one a minute
            i_frame_index: 0,
            p_frame_index: 0,
            p_interval: 8,   // 8*125us = 1000us = 1kHz logging
            i_interval: 256, // 256*p_interval = 256ms
            s_frame_index: 0,
            has_new_gps_home: false,
            has_new_gps_data: false,
            last_arming_beep_time_us: 0,
            last_flight_mode_flags: 0,
            huffman_compress: false,
            #[cfg(feature = "huffman")]
            q_frame_buffer: [0u8; Self::Q_FRAME_BUFFER_CAPACITY],
        }
    }
}

impl Frames {
    /// Initialize frame.
    pub fn init(&mut self, sample_rate: u8, fields_disabled_mask: u32, huffman_compress: bool, log_data: &LogData) {
        self.huffman_compress = huffman_compress;
        self.enabled_fields = FieldSelect::DEBUG
            | FieldSelect::PID
            | FieldSelect::PID_DTERM_ROLL
            | FieldSelect::PID_DTERM_PITCH
            | FieldSelect::PID_STERM_ROLL
            | FieldSelect::PID_STERM_PITCH
            | FieldSelect::PID_STERM_YAW
            | FieldSelect::PID_KTERM
            | FieldSelect::SETPOINT
            | FieldSelect::RC_COMMANDS
            | FieldSelect::RSSI
            | FieldSelect::GYRO
            | FieldSelect::GYRO_UNFILTERED
            | FieldSelect::ATTITUDE
            | FieldSelect::MOTOR
            | FieldSelect::BATTERY_VOLTAGE
            | FieldSelect::BATTERY_CURRENT
            | FieldSelect::BAROMETER
            | FieldSelect::RANGEFINDER
            | FieldSelect::MAGNETOMETER
            | FieldSelect::ACCELEROMETER;

        #[cfg(feature = "dshot_telemetry")]
        {
            self.enabled_fields |= FieldSelect::MOTOR_RPM;
        }
        #[cfg(feature = "gps")]
        {
            self.enabled_fields |= FieldSelect::GPS;
        }
        self.enabled_fields &= !fields_disabled_mask;

        self.build_field_condition_cache(log_data);
        //self.conditions &= !BitSet64::from(config.fields_disabled_mask);
        // an i_frame is written every 32ms
        // update() is run in synchronization with the PID loop
        // target_pid_looptime_us is 1000 for 1kHz loop, 500 for 2kHz loop etc, target_pid_looptime_us is rounded for short looptimes
        // TODO: self.i_interval = 32 * 1000 / self.target_pid_looptime_us;

        self.p_interval = 1 << sample_rate;
        if self.p_interval > self.i_interval {
            self.p_interval = 0; // log only i_frames if logging frequency is too low
        }

        // s_frame is written every 256 i_frames, ie every 256*32 = 8192ms, approx every 8 seconds
        self.s_interval = self.i_interval * 256;

        /*if config.device == BlackboxDevice::NONE {
            self.set_data(STATE_DISABLED);
        } else if (config.mode == BlackboxMode::ALWAYS_ON) {
            self.start();
        } else {
            self.set_data(STATE_STOPPED);
        }*/
        self.reset_iteration_indices(); // should be done after s_interval is set
    }

    /// Build condition cache, called from `init()`.
    fn build_field_condition_cache(&mut self, log_data: &LogData) {
        self.conditions.reset_all();
        for condition in FieldCondition::FIRST..FieldCondition::LAST {
            if self.test_field_condition_uncached(condition, log_data) {
                self.conditions.set(condition);
            }
        }
    }

    /// Set indices to force logging of `i_frame` on next `log_iteration`.
    #[inline]
    pub(crate) fn force_log_i_frame(&mut self) {
        self.i_frame_index = 0;
        self.p_frame_index = 0;
    }

    #[inline]
    fn is_only_logging_i_frames(&self) -> bool {
        self.p_interval == 0
    }

    #[inline]
    fn should_log_i_frame(&self) -> bool {
        self.i_frame_index == 0 || self.is_only_logging_i_frames()
    }

    #[inline]
    fn should_log_p_frame(&self) -> bool {
        self.p_frame_index == 0 && !self.is_only_logging_i_frames()
    }

    /// If the data in the slow frame has changed, log a slow frame.
    ///
    /// The frame is also logged if it has been more than `s_interval` logging iterations
    /// since the field was last logged.
    /// Write the slow frame periodically so it can be recovered if we ever lose sync.
    #[inline]
    fn should_log_s_frame(&self) -> bool {
        self.s_frame_index >= self.s_interval
    }

    #[cfg(feature = "gps")]
    #[inline]
    fn should_log_h_frame(&self) -> bool {
        (self.enabled_fields & FieldSelect::GPS != 0) && self.has_new_gps_home
    }

    #[cfg(feature = "gps")]
    #[inline]
    fn should_log_g_frame(&self) -> bool {
        (self.enabled_fields & FieldSelect::GPS != 0) && self.has_new_gps_data
    }

    /// Helper function to check if a field is enabled.
    #[inline]
    pub(crate) fn field_enabled(enabled_mask: u32, field: u32) -> bool {
        enabled_mask & field != 0
    }

    /// Public method to check if a log field is enabled.
    #[inline]
    fn is_field_enabled(&self, field: u32) -> bool {
        Self::field_enabled(self.enabled_fields, field)
    }

    // Called from build_field_condition_cache(), which is called from start()
    /// Test condition without caching.
    fn test_field_condition_uncached(&self, condition: u8, log_data: &LogData) -> bool {
        match condition {
            FieldCondition::ALWAYS => true,

            FieldCondition::AT_LEAST_MOTORS_1
            | FieldCondition::AT_LEAST_MOTORS_2
            | FieldCondition::AT_LEAST_MOTORS_3
            | FieldCondition::AT_LEAST_MOTORS_4
            | FieldCondition::AT_LEAST_MOTORS_5
            | FieldCondition::AT_LEAST_MOTORS_6
            | FieldCondition::AT_LEAST_MOTORS_7
            | FieldCondition::AT_LEAST_MOTORS_8 => {
                self.is_field_enabled(FieldSelect::MOTOR)
                    && log_data.motor_count > (condition - FieldCondition::AT_LEAST_MOTORS_1) as usize
            }

            #[cfg(feature = "dshot_telemetry")]
            FieldCondition::MOTOR_1_HAS_RPM
            | FieldCondition::MOTOR_2_HAS_RPM
            | FieldCondition::MOTOR_3_HAS_RPM
            | FieldCondition::MOTOR_4_HAS_RPM
            | FieldCondition::MOTOR_5_HAS_RPM
            | FieldCondition::MOTOR_6_HAS_RPM
            | FieldCondition::MOTOR_7_HAS_RPM
            | FieldCondition::MOTOR_8_HAS_RPM => {
                self.is_field_enabled(FieldSelect::MOTOR_RPM)
                    && log_data.motor_count > (condition - FieldCondition::MOTOR_1_HAS_RPM) as usize
            }

            FieldCondition::SERVOS => self.is_field_enabled(FieldSelect::SERVO) && log_data.servo_count > 0,

            FieldCondition::PID => self.is_field_enabled(FieldSelect::PID),

            FieldCondition::PID_K => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_KTERM)
            }
            FieldCondition::PID_D_ROLL => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_DTERM_ROLL)
            }
            FieldCondition::PID_D_PITCH => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_DTERM_PITCH)
            }
            FieldCondition::PID_D_YAW => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_DTERM_YAW)
            }
            FieldCondition::PID_S_ROLL => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_STERM_ROLL)
            }
            FieldCondition::PID_S_PITCH => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_STERM_PITCH)
            }
            FieldCondition::PID_S_YAW => {
                self.is_field_enabled(FieldSelect::PID) && self.is_field_enabled(FieldSelect::PID_STERM_YAW)
            }

            FieldCondition::RC_COMMANDS => self.is_field_enabled(FieldSelect::RC_COMMANDS),
            FieldCondition::SETPOINT => self.is_field_enabled(FieldSelect::SETPOINT),
            FieldCondition::MAGNETOMETER => self.is_field_enabled(FieldSelect::MAGNETOMETER),
            FieldCondition::BAROMETER => self.is_field_enabled(FieldSelect::BAROMETER),
            FieldCondition::BATTERY_VOLTAGE => self.is_field_enabled(FieldSelect::BATTERY_VOLTAGE),
            FieldCondition::BATTERY_CURRENT => self.is_field_enabled(FieldSelect::BATTERY_CURRENT),
            FieldCondition::RANGEFINDER => self.is_field_enabled(FieldSelect::RANGEFINDER),
            FieldCondition::RSSI => self.is_field_enabled(FieldSelect::RSSI),

            FieldCondition::NOT_LOGGING_EVERY_FRAME => self.p_interval != self.i_interval,

            FieldCondition::GYRO => self.is_field_enabled(FieldSelect::GYRO),
            FieldCondition::GYRO_UNFILTERED => self.is_field_enabled(FieldSelect::GYRO_UNFILTERED),
            FieldCondition::ACC => self.is_field_enabled(FieldSelect::ACCELEROMETER),
            FieldCondition::ATTITUDE => self.is_field_enabled(FieldSelect::ATTITUDE),

            FieldCondition::DEBUG => self.is_field_enabled(FieldSelect::DEBUG) && log_data.debug_mode != 0,

            // Handle any unknown condition
            _ => false,
        }
    }

    /// If an arming beep has played since it was last logged, write the time of the arming beep to the log as a synchronization point.
    fn log_event_arming_beep_if_needed(&mut self, encoder: &mut SliceEncoder, arming_beep_time_us: u64) {
        if arming_beep_time_us != self.last_arming_beep_time_us {
            self.last_arming_beep_time_us = arming_beep_time_us;
            let event = BlackboxEvent::SyncBeep { time: arming_beep_time_us };
            Frames::log_e_frame(encoder, event);
        }
    }

    fn log_event_flight_mode_if_needed(&mut self, encoder: &mut SliceEncoder, slow_data: BlackboxSlowData) {
        if slow_data.flight_mode_flags != self.last_flight_mode_flags {
            let event = BlackboxEvent::FlightMode {
                flags: slow_data.flight_mode_flags,
                previous_flags: self.last_flight_mode_flags,
            };
            self.last_flight_mode_flags = slow_data.flight_mode_flags;
            Frames::log_e_frame(encoder, event);
        }
    }

    pub(crate) fn log_iteration(&mut self, encoder: &mut SliceEncoder, current_time_us: u64, log_data: &mut LogData) {
        _ = current_time_us;

        if self.should_log_i_frame() {
            self.log_i_frame(encoder, log_data);
            if self.is_only_logging_i_frames() {
                // s_frames are normally logged alongside p_frames, however if we are only logging i_frames then we need to log them here.
                if self.should_log_s_frame() {
                    self.log_s_frame(encoder, log_data.slow_data);
                }
            }
        } else {
            if self.should_log_p_frame() {
                // Log s_frame alongside p_frame.
                #[allow(unused_variables)]
                let p_frame_start_pos = self.log_p_frame(encoder, log_data);
                #[cfg(feature = "huffman")]
                {
                    if self.huffman_compress {
                        // Attempt to convert the p_frame to a q_frame. If it fails, then we just leave the p_frame intact.
                        _ = self.try_convert_p_frame_to_q_frame(encoder, p_frame_start_pos);
                    }
                }
            }
            if self.should_log_s_frame() {
                self.log_s_frame(encoder, log_data.slow_data);
            }
            #[cfg(feature = "gps")]
            if self.should_log_h_frame() {
                self.log_h_frame(encoder, &log_data.gps_home);
                self.log_g_frame(
                    encoder,
                    current_time_us - log_data.main_data.time_us(),
                    &log_data.gps_data,
                    &log_data.gps_home,
                );
            } else if self.should_log_g_frame() {
                self.log_g_frame(
                    encoder,
                    current_time_us - log_data.main_data.time_us(),
                    &log_data.gps_data,
                    &log_data.gps_home,
                );
            }
        }

        self.log_event_arming_beep_if_needed(encoder, 0);
        self.log_event_flight_mode_if_needed(encoder, log_data.slow_data);
    }

    /// Reset iteration timers so `s_frame` is written at next iteration.
    fn reset_iteration_indices(&mut self) {
        self.iteration = 0;
        self.i_frame_index = 0;
        self.p_frame_index = 0;
        self.s_frame_index = self.s_interval; // so s_frame written next iteration
    }

    /// Advance the `i_frame_index` after a forced write.
    #[inline]
    pub(crate) fn advance_i_frame_indices(&mut self) {
        self.iteration = self.iteration.wrapping_add(1);
        //self.i_frame_index = self.i_frame_index.wrapping_add(1); // this causes corruption, but without it, it means we get two i_frames.
        self.p_frame_index = 0;
    }

    /// Called once every FC loop in order to keep track of how many FC loop iterations have passed.
    #[inline]
    pub(crate) fn advance_iteration_indices(&mut self) {
        self.iteration = self.iteration.wrapping_add(1);

        self.i_frame_index = self.i_frame_index.wrapping_add(1);
        // force logging i_frame after s_frame
        if self.i_frame_index >= self.i_interval || self.s_frame_index == 0 {
            self.force_log_i_frame();
        } else {
            self.p_frame_index = self.p_frame_index.wrapping_add(1);
            if self.p_frame_index >= self.p_interval {
                self.p_frame_index = 0; // value of zero means p_frame will be written on next update, if i_frame not written
            }
        }
        self.s_frame_index = self.s_frame_index.wrapping_add(1);
    }
}

impl Frames {
    /// Log event: `e_frame`. Written immediately to log when event occurs.
    pub fn log_e_frame(encoder: &mut SliceEncoder, event: BlackboxEvent) {
        encoder.begin_frame(b'E');

        match event {
            BlackboxEvent::SyncBeep { time } => {
                encoder.write_byte(BlackboxEvent::SYNC_BEEP);
                encoder.write_unsigned_vb_u64_as_u32(time);
            }
            BlackboxEvent::InflightAdjustment { new_value, new_value_f32, adjustment, is_float } => {
                encoder.write_byte(BlackboxEvent::INFLIGHT_ADJUSTMENT);
                encoder.write_signed_vb(0);
                if is_float {
                    const IS_F32_FLAG: u8 = 128;
                    encoder.write_byte(adjustment + IS_F32_FLAG);
                    encoder.write_f32(new_value_f32);
                } else {
                    encoder.write_byte(adjustment);
                    encoder.write_signed_vb(new_value);
                }
            }
            BlackboxEvent::Disarm { reason } => {
                encoder.write_byte(BlackboxEvent::DISARM);
                encoder.write_unsigned_vb(reason);
            }
            BlackboxEvent::LoggingResume { iteration, time } => {
                encoder.write_byte(BlackboxEvent::LOGGING_RESUME);
                encoder.write_unsigned_vb(iteration);
                encoder.write_unsigned_vb_u64_as_u32(time);
            }
            BlackboxEvent::FlightMode { flags, previous_flags } => {
                encoder.write_byte(BlackboxEvent::FLIGHT_MODE);
                encoder.write_unsigned_vb(flags);
                encoder.write_unsigned_vb(previous_flags);
            }
            BlackboxEvent::LogEnd => {
                encoder.write_byte(BlackboxEvent::LOG_END);
                encoder.write_str("End of log");
                encoder.write_byte(0);
            }
            _ => {}
        }
    }

    /// Log slow frame: `s_frame`.
    pub fn log_s_frame(&mut self, encoder: &mut SliceEncoder, slow_data: BlackboxSlowData) {
        self.s_frame_index = 0;

        encoder.begin_frame(b'S');

        assert_s_field_encoding!("flight_mode_flags", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb(slow_data.flight_mode_flags);

        assert_s_field_encoding!("state_flags", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb(u32::from(slow_data.gps_state_flags));

        assert_s_field_encoding!("failsafe_phase", FieldPredictor::Zero, FieldEncoding::Tag2_3S32);
        assert_s_field_encoding!("rx_signal_received", FieldPredictor::Zero, FieldEncoding::Tag2_3S32);
        assert_s_field_encoding!("rx_flight_channel_is_valid", FieldPredictor::Zero, FieldEncoding::Tag2_3S32);
        // Most of the time these three values will be able to pack into one byte.
        let values = [
            i32::from(slow_data.failsafe_phase),
            i32::from(slow_data.rx_signal_received),
            i32::from(slow_data.rx_flight_channel_is_valid),
        ];
        encoder.write_tag2_3s32(values);
    }

    /// GPS home frame: `h_frame`.
    #[cfg(feature = "gps")]
    pub fn log_h_frame(&mut self, encoder: &mut SliceEncoder, gps_home: &BlackboxGpsPosition) {
        self.has_new_gps_home = false;

        encoder.begin_frame(b'H');

        assert_h_field_encoding!("GPS_home", FieldPredictor::Zero, FieldEncoding::SignedVb);
        encoder.write_signed_vb(gps_home.latitude_degrees_x1e7);
        encoder.write_signed_vb(gps_home.longitude_degrees_x1e7);
        // log altitude in increments of 0.1m
        encoder.write_signed_vb(gps_home.altitude_cm / 10);

        // TODO: convert gps time to unix time
        assert_h_field_encoding!("GPS_home_epoch", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb(0);
    }

    /// GPS frame: `g_frame`. Written at a frequency of about 10Hz.
    #[cfg(feature = "gps")]
    pub fn log_g_frame(
        &mut self,
        encoder: &mut SliceEncoder,
        delta_time_us: u64,
        gps_data: &BlackboxGpsData,
        gps_home: &BlackboxGpsPosition,
    ) {
        self.has_new_gps_data = false;

        encoder.begin_frame(b'G');

        // If we're logging every frame, then a GPS frame always appears just after a frame with the
        // current_time timestamp in the log, so the reader can just use that timestamp for the GPS frame.
        // If we're not logging every frame, we need to store the time of this GPS frame.
        assert_g_field_encoding!("time", FieldPredictor::LastMainFrameTime, FieldEncoding::UnsignedVb);
        if self.conditions.test(FieldCondition::NOT_LOGGING_EVERY_FRAME) {
            // Predict the time of the last frame in the main log
            encoder.write_unsigned_vb_u64_as_u32(delta_time_us);
        }

        assert_g_field_encoding!("GPS_numSat", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb(u32::from(gps_data.satellite_count));

        assert_g_field_encoding!("GPS_coord", FieldPredictor::HomeCoord, FieldEncoding::SignedVb);
        encoder.write_signed_vb(gps_data.latitude_degrees_x1e7 - gps_home.latitude_degrees_x1e7);
        encoder.write_signed_vb(gps_data.longitude_degrees_x1e7 - gps_home.longitude_degrees_x1e7);

        // log altitude in increments of 0.1m
        assert_g_field_encoding!("GPS_altitude", FieldPredictor::Zero, FieldEncoding::SignedVb);
        encoder.write_signed_vb(gps_data.altitude_cm / 10);

        //if self.config.gps_use_3d_speed {
        //    encoder.write_unsigned_vb(gps_data.speed3d_cmps as u32);
        //} else {
        assert_g_field_encoding!("GPS_speed", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        #[allow(clippy::cast_sign_loss)]
        encoder.write_unsigned_vb(gps_data.ground_speed_cmps as u32);
        //}

        assert_g_field_encoding!("GPS_ground_course", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        #[allow(clippy::cast_sign_loss)]
        encoder.write_unsigned_vb(gps_data.ground_course_degrees_x10 as u32);

        assert_g_field_encoding!("GPS_velned", FieldPredictor::Zero, FieldEncoding::SignedVb);
        encoder.write_signed_vb_16(gps_data.velocity_north_cmps);
        encoder.write_signed_vb_16(gps_data.velocity_east_cmps);
        encoder.write_signed_vb_16(gps_data.velocity_down_cmps);

        assert_g_field_encoding!("GPS_time", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb(gps_data.time_of_week_ms);
    }

    /// Write an Intra frame (`i_frame`).
    /// Also known as a key frame.
    #[allow(clippy::too_many_lines)]
    pub fn log_i_frame(&self, encoder: &mut SliceEncoder, log_data: &mut LogData) {
        log_data.main_data.reset_indices();

        let current = log_data.main_data.current();

        encoder.begin_frame(b'I');

        assert_i_field_encoding!("loopIteration", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb(self.iteration);

        assert_i_field_encoding!("time", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        encoder.write_unsigned_vb_u64_as_u32(current.time_us);

        assert_i_field_encoding!("axisP", FieldPredictor::Zero, FieldEncoding::SignedVb);
        assert_i_field_encoding!("axisI", FieldPredictor::Zero, FieldEncoding::SignedVb);
        assert_i_field_encoding!("axisD", FieldPredictor::Zero, FieldEncoding::SignedVb);
        assert_i_field_encoding!("axisF", FieldPredictor::Zero, FieldEncoding::SignedVb);
        assert_i_field_encoding!("axisS", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::PID) {
            encoder.write_signed_vb_array(&current.pid_p);
            assert_i_field_encoding!("axisI", FieldPredictor::Zero, FieldEncoding::SignedVb);
            encoder.write_signed_vb_array(&current.pid_i);

            if self.conditions.test(FieldCondition::PID_D_ROLL) {
                encoder.write_signed_vb(current.pid_d[0]);
            }
            if self.conditions.test(FieldCondition::PID_D_PITCH) {
                encoder.write_signed_vb(current.pid_d[1]);
            }
            if self.conditions.test(FieldCondition::PID_D_YAW) {
                encoder.write_signed_vb(current.pid_d[2]);
            }

            if self.conditions.test(FieldCondition::PID_K) {
                encoder.write_signed_vb_array(&current.pid_k);
            }

            if self.conditions.test(FieldCondition::PID_S_ROLL) {
                encoder.write_signed_vb(current.pid_s[0]);
            }
            if self.conditions.test(FieldCondition::PID_S_PITCH) {
                encoder.write_signed_vb(current.pid_s[1]);
            }
            if self.conditions.test(FieldCondition::PID_S_YAW) {
                encoder.write_signed_vb(current.pid_s[2]);
            }
        }
        assert_i_field_encoding!("rcCommand", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::RC_COMMANDS) {
            // Write roll, pitch and yaw first, these are signed values in the range [-500,500]
            let rc_commands = [
                current.rc_commands[0].cast_signed(),
                current.rc_commands[1].cast_signed(),
                current.rc_commands[2].cast_signed(),
            ];
            encoder.write_signed_vb_16_array(&rc_commands);

            // Write the throttle separately from the rest of the RC data as it's UNSIGNED.
            // Throttle lies in range [PWM_RANGE_MIN, PWM_RANGE_MAX], ie [1000, 2000]
            encoder.write_unsigned_vb(u32::from(current.rc_commands[3]));
        }

        assert_i_field_encoding!("setpoint", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::SETPOINT) {
            // Write setpoint roll, pitch, yaw, and throttle
            encoder.write_signed_vb_16_array(&current.setpoints);
        }

        assert_i_field_encoding!("vbatLatest", FieldPredictor::VBatRef, FieldEncoding::Neg14bit);
        if self.conditions.test(FieldCondition::BATTERY_VOLTAGE) {
            // Our voltage is expected to decrease over the course of the flight, so store our difference from the reference.
            // Write 14 bits even if the number is negative (which would otherwise result in 32 bits)
            encoder.write_unsigned_vb(u32::from(log_data.vbat_reference - current.battery_voltage) & 0x3FFF);
        }

        assert_i_field_encoding!("amperageLatest", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::BATTERY_CURRENT) {
            // 12bit value directly from ADC
            encoder.write_signed_vb_16(current.battery_current);
        }

        assert_i_field_encoding!("BaroAlt", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::BAROMETER) {
            encoder.write_signed_vb(current.barometer_altitude);
        }

        #[cfg(feature = "rangefinder")]
        assert_i_field_encoding!("surfaceRaw", FieldPredictor::Zero, FieldEncoding::SignedVb);
        #[cfg(feature = "rangefinder")]
        if self.conditions.test(FieldCondition::RANGEFINDER) {
            encoder.write_signed_vb(current.range_raw);
        }

        assert_i_field_encoding!("rssi", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        if self.conditions.test(FieldCondition::RSSI) {
            encoder.write_unsigned_vb_16(current.rssi);
        }

        #[cfg(feature = "magnetometer")]
        assert_i_field_encoding!("magADC", FieldPredictor::Zero, FieldEncoding::SignedVb);
        #[cfg(feature = "magnetometer")]
        if self.conditions.test(FieldCondition::MAGNETOMETER) {
            encoder.write_signed_vb_16_array(&current.mag);
        }

        assert_i_field_encoding!("gyroADC", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::GYRO) {
            encoder.write_signed_vb_16_array(&current.gyro);
        }

        assert_i_field_encoding!("gyroUnfilt", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::GYRO_UNFILTERED) {
            encoder.write_signed_vb_16_array(&current.gyro_unfiltered);
        }

        assert_i_field_encoding!("accSmooth", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::ACC) {
            encoder.write_signed_vb_16_array(&current.acc);
        }

        assert_i_field_encoding!("imuQuaternion", FieldPredictor::Zero, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::ATTITUDE) {
            encoder.write_signed_vb_16_array(&current.orientation);
        }

        #[cfg(feature = "debug")]
        assert_i_field_encoding!("debug", FieldPredictor::Zero, FieldEncoding::SignedVb);
        #[cfg(feature = "debug")]
        if self.conditions.test(FieldCondition::DEBUG) {
            encoder.write_signed_vb_16_array(&current.debug);
        }

        assert_i_field_encoding!("motor", FieldPredictor::MinMotor, FieldEncoding::SignedVb);
        if Frames::field_enabled(self.enabled_fields, FieldSelect::MOTOR) {
            // Motors can be below minimum output when disarmed, but that doesn't happen much
            encoder.write_signed_vb_16(current.motor[0].wrapping_sub(log_data.sys_info.motor_output_min.cast_signed()));

            // Motors tend to be similar to each other so use the first motor's value as a predicted of the others
            for ii in 1..log_data.motor_count {
                encoder.write_signed_vb_16(current.motor[ii].wrapping_sub(current.motor[0]));
            }
        }
        #[cfg(feature = "dshot_telemetry")]
        assert_i_field_encoding!("eRPM", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        #[cfg(feature = "dshot_telemetry")]
        if Frames::field_enabled(self.enabled_fields, FieldSelect::MOTOR_RPM) {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for erpm_d2 in current.erpm_d2 {
                encoder.write_unsigned_vb_16((erpm_d2 as u16) * 2);
            }
        }
        #[cfg(feature = "servos")]
        if self.conditions.test(FieldCondition::SERVOS) {
            let out: [i32; BlackboxMainData::MAX_SUPPORTED_SERVO_COUNT] =
                core::array::from_fn(|i| i32::from(current.servos[i]) - 1500);
            encoder.write_tag8_8svb(&out);
        }

        // This is an i_frame, so there is no other previous data, so we copy the current data into the pre_previous data.
        log_data.main_data.copy_previous_from_current();
    }

    /// Write a Predictor frame (`p_frame`).
    /// Also known as an inter frame.
    /// Note: the predictions are hard coded to match the values defined in `BLACKBOX_MAIN_FIELDS`:
    /// the code is made safe by asserting the `p_encoding` values.
    /// So this code and those definitions must be changed in tandem with each other.
    #[allow(clippy::too_many_lines)]
    pub fn log_p_frame(&mut self, encoder: &mut SliceEncoder, log_data: &mut LogData) -> usize {
        let current = log_data.main_data.current();
        let previous = log_data.main_data.previous();
        let pre_previous = &log_data.main_data.pre_previous();

        let p_frame_start_pos = encoder.pos;
        encoder.begin_frame(b'P');

        // Don't store store iteration when using FieldEncoding::NULL
        assert_p_field_encoding!("loopIteration", FieldPredictor::Inc, FieldEncoding::Null);

        // Since the difference between the difference between successive times will be nearly zero (due to consistent
        // loop time spacing), use second-order differences.
        assert_p_field_encoding!("time", FieldPredictor::StraightLine, FieldEncoding::SignedVb);

        // Cast time to i64 to calculate delta and then cast back to i32
        // This is fine, since time delta is in i32 range, and time is in i64 range.
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
        let time_delta: i32 =
            ((current.time_us as i64) - 2 * (previous.time_us as i64) + (pre_previous.time_us as i64)) as i32;
        encoder.write_signed_vb(time_delta);

        assert_p_field_encoding!("axisP", FieldPredictor::Previous, FieldEncoding::SignedVb);
        assert_p_field_encoding!("axisI", FieldPredictor::Previous, FieldEncoding::Tag2_3S32);
        assert_p_field_encoding!("axisD", FieldPredictor::Previous, FieldEncoding::SignedVb);
        assert_p_field_encoding!("axisF", FieldPredictor::Previous, FieldEncoding::SignedVb);
        assert_p_field_encoding!("axisS", FieldPredictor::Previous, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::PID) {
            let deltas = [
                current.pid_p[0].wrapping_sub(previous.pid_p[0]),
                current.pid_p[1].wrapping_sub(previous.pid_p[1]),
                current.pid_p[2].wrapping_sub(previous.pid_p[2]),
            ];
            encoder.write_signed_vb_array(&deltas);

            // The PID I field changes very slowly, most of the time +-2, so use an encoding
            // that can pack all three fields into one byte in that situation.
            let deltas = [
                current.pid_i[0].wrapping_sub(previous.pid_i[0]),
                current.pid_i[1].wrapping_sub(previous.pid_i[1]),
                current.pid_i[2].wrapping_sub(previous.pid_i[2]),
            ];
            encoder.write_tag2_3s32(deltas);

            // The PID D term is frequently set to zero for yaw, which makes the result from the calculation always zero.
            // So only record D values when explicitly asked to do so.
            if self.conditions.test(FieldCondition::PID_D_ROLL) {
                encoder.write_signed_vb(current.pid_d[0].wrapping_sub(previous.pid_d[0]));
            }
            if self.conditions.test(FieldCondition::PID_D_PITCH) {
                encoder.write_signed_vb(current.pid_d[1].wrapping_sub(previous.pid_d[1]));
            }
            if self.conditions.test(FieldCondition::PID_D_YAW) {
                encoder.write_signed_vb(current.pid_d[2].wrapping_sub(previous.pid_d[2]));
            }

            // K 'kick' terms, known as feedforward in Betaflight.
            if self.conditions.test(FieldCondition::PID_K) {
                let deltas = [
                    current.pid_k[0].wrapping_sub(previous.pid_k[0]),
                    current.pid_k[1].wrapping_sub(previous.pid_k[1]),
                    current.pid_k[2].wrapping_sub(previous.pid_k[2]),
                ];
                encoder.write_signed_vb_array(&deltas);
            }

            if self.conditions.test(FieldCondition::PID_S_ROLL) {
                encoder.write_signed_vb(current.pid_s[0].wrapping_sub(previous.pid_s[0]));
            }
            if self.conditions.test(FieldCondition::PID_S_PITCH) {
                encoder.write_signed_vb(current.pid_s[1].wrapping_sub(previous.pid_s[1]));
            }
            if self.conditions.test(FieldCondition::PID_S_YAW) {
                encoder.write_signed_vb(current.pid_s[2].wrapping_sub(previous.pid_s[2]));
            }
        }

        // RC tends to stay the same or fairly small for many frames at a time, so use an encoding that reflects that.
        assert_p_field_encoding!("rcCommand", FieldPredictor::Previous, FieldEncoding::Tag8_4S16);
        if self.conditions.test(FieldCondition::RC_COMMANDS) {
            let deltas = [
                current.rc_commands[0].wrapping_sub(previous.rc_commands[0]).cast_signed(),
                current.rc_commands[1].wrapping_sub(previous.rc_commands[1]).cast_signed(),
                current.rc_commands[2].wrapping_sub(previous.rc_commands[2]).cast_signed(),
                current.rc_commands[3].wrapping_sub(previous.rc_commands[3]).cast_signed(),
            ];
            encoder.write_tag8_4s16(deltas);
        }
        assert_p_field_encoding!("setpoint", FieldPredictor::Previous, FieldEncoding::Tag8_4S16);
        if self.conditions.test(FieldCondition::SETPOINT) {
            let deltas = [
                current.setpoints[0].wrapping_sub(previous.setpoints[0]),
                current.setpoints[1].wrapping_sub(previous.setpoints[1]),
                current.setpoints[2].wrapping_sub(previous.setpoints[2]),
                current.setpoints[3].wrapping_sub(previous.setpoints[3]),
            ];
            encoder.write_tag8_4s16(deltas);
        }

        // Check for sensors that are updated periodically (so deltas are normally zero)
        let mut deltas = [0i32; 8];
        let mut tag8_field_count = 0_usize;

        assert_p_field_encoding!("vbatLatest", FieldPredictor::Previous, FieldEncoding::Tag8_8SVb);
        if self.conditions.test(FieldCondition::BATTERY_VOLTAGE) {
            deltas[tag8_field_count] = i32::from(current.battery_voltage.wrapping_sub(previous.battery_voltage));
            tag8_field_count += 1;
        }
        assert_p_field_encoding!("amperageLatest", FieldPredictor::Previous, FieldEncoding::Tag8_8SVb);
        if self.conditions.test(FieldCondition::BATTERY_CURRENT) {
            deltas[tag8_field_count] = i32::from(current.battery_current.wrapping_sub(previous.battery_current));
            tag8_field_count += 1;
        }
        assert_p_field_encoding!("BaroAlt", FieldPredictor::Previous, FieldEncoding::Tag8_8SVb);
        if self.conditions.test(FieldCondition::BAROMETER) {
            deltas[tag8_field_count] = current.barometer_altitude.wrapping_sub(previous.barometer_altitude);
            tag8_field_count += 1;
        }
        #[cfg(feature = "rangefinder")]
        assert_p_field_encoding!("surfaceRaw", FieldPredictor::Previous, FieldEncoding::Tag8_8SVb);
        #[cfg(feature = "rangefinder")]
        if self.conditions.test(FieldCondition::RANGEFINDER) {
            deltas[tag8_field_count] = current.range_raw.wrapping_sub(previous.range_raw);
            tag8_field_count += 1;
        }
        assert_p_field_encoding!("rssi", FieldPredictor::Previous, FieldEncoding::Tag8_8SVb);
        if self.conditions.test(FieldCondition::RSSI) {
            deltas[tag8_field_count] = i32::from(current.rssi.wrapping_sub(previous.rssi));
            tag8_field_count += 1;
        }
        #[cfg(feature = "magnetometer")]
        assert_p_field_encoding!("magADC", FieldPredictor::Previous, FieldEncoding::Tag8_8SVb);
        #[cfg(feature = "magnetometer")]
        if self.conditions.test(FieldCondition::MAGNETOMETER) {
            for (&current_mag, &previous_mag) in current.mag.iter().zip(previous.mag.iter()) {
                deltas[tag8_field_count] = i32::from(current_mag.wrapping_sub(previous_mag));
                tag8_field_count += 1;
            }
        }

        if tag8_field_count > 0 {
            encoder.write_tag8_8svb(&deltas);
        }

        // Since gyros, accelerometers and motors are noisy, base their predictions on the average of the history:
        assert_p_field_encoding!("gyroADC", FieldPredictor::Previous, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::GYRO) {
            for (&current_gyro, &previous_gyro) in current.gyro.iter().zip(&previous.gyro) {
                encoder.write_signed_vb_16(current_gyro - previous_gyro);
            }
        }
        assert_p_field_encoding!("gyroUnfilt", FieldPredictor::Average2, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::GYRO_UNFILTERED) {
            for ((&current_gyro, &previous_gyro), &pre_previous_gyro) in
                current.gyro_unfiltered.iter().zip(&previous.gyro_unfiltered).zip(&pre_previous.gyro_unfiltered)
            {
                let predicted = i16::midpoint(previous_gyro, pre_previous_gyro);
                encoder.write_signed_vb_16(current_gyro.wrapping_sub(predicted));
            }
        }
        assert_p_field_encoding!("accSmooth", FieldPredictor::Average2, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::ACC) {
            for ((&current_acc, &previous_acc), &pre_previous_acc) in
                current.acc.iter().zip(&previous.acc).zip(&pre_previous.acc)
            {
                let predicted = i16::midpoint(previous_acc, pre_previous_acc);
                encoder.write_signed_vb_16(current_acc.wrapping_sub(predicted));
            }
        }
        assert_p_field_encoding!("imuQuaternion", FieldPredictor::Average2, FieldEncoding::SignedVb);
        if self.conditions.test(FieldCondition::ATTITUDE) {
            for ((&current_orientation, &previous_orientation), &pre_previous_orientation) in
                current.orientation.iter().zip(&previous.orientation).zip(&pre_previous.orientation)
            {
                let predicted = i16::midpoint(previous_orientation, pre_previous_orientation);
                encoder.write_signed_vb_16(current_orientation.wrapping_sub(predicted));
            }
        }

        #[cfg(feature = "debug")]
        assert_p_field_encoding!("debug", FieldPredictor::Average2, FieldEncoding::SignedVb);
        #[cfg(feature = "debug")]
        if self.conditions.test(FieldCondition::DEBUG) {
            for ((&current_debug, &previous_debug), &pre_previous_debug) in
                current.debug.iter().zip(&previous.debug).zip(&pre_previous.debug)
            {
                let predicted = i16::midpoint(previous_debug, pre_previous_debug);
                encoder.write_signed_vb_16(current_debug.wrapping_sub(predicted));
            }
        }
        assert_p_field_encoding!("motor", FieldPredictor::Average2, FieldEncoding::SignedVb);
        if Frames::field_enabled(self.enabled_fields, FieldSelect::MOTOR) {
            for ((&current_motor, &previous_motor), &pre_previous_motor) in current.motor[..log_data.motor_count]
                .iter()
                .zip(&previous.motor[..log_data.motor_count])
                .zip(&pre_previous.motor[..log_data.motor_count])
            {
                let predicted = i16::midpoint(previous_motor, pre_previous_motor);
                encoder.write_signed_vb_16(current_motor.wrapping_sub(predicted));
            }
        }
        #[cfg(feature = "dshot_telemetry")]
        assert_p_field_encoding!("eRPM", FieldPredictor::Previous, FieldEncoding::SignedVb);
        #[cfg(feature = "dshot_telemetry")]
        if Frames::field_enabled(self.enabled_fields, FieldSelect::MOTOR_RPM) {
            for (&current_erpm_d2, &previous_erpm_d2) in
                current.erpm_d2[..log_data.motor_count].iter().zip(&previous.erpm_d2[..log_data.motor_count])
            {
                encoder.write_signed_vb_16(current_erpm_d2.wrapping_sub(previous_erpm_d2) * 2);
            }
        }

        #[cfg(feature = "servos")]
        if self.conditions.test(FieldCondition::SERVOS) {
            let servos: [i32; BlackboxMainData::MAX_SUPPORTED_SERVO_COUNT] =
                core::array::from_fn(|ii| i32::from(current.servos[ii]) - 1500);
            encoder.write_tag8_8svb(&servos);
        }

        // Rotate the saved data.
        //self.main_log.main_data[2] = self.main_log.main_data[1];
        //self.main_log.main_data[1] = self.main_log.main_data[0];
        log_data.main_data.rotate_indices();

        p_frame_start_pos
    }

    /// Convert a `p_frame` to a Huffman encoded `q_frame`.
    /// If there are any errors in the conversion, then we just return false, and leave the `p_frame` intact.
    #[cfg(feature = "huffman")]
    pub fn try_convert_p_frame_to_q_frame(&mut self, encoder: &mut SliceEncoder, p_frame_start_pos: usize) -> bool {
        let p_frame_length = encoder.pos - p_frame_start_pos;
        let Ok(huffman_encoder) =
            HuffmanEncoder::<{ Self::Q_FRAME_MAX_INPUT_LENGTH }>::new(self.q_frame_buffer.as_mut_slice())
        else {
            // If we can't create the HuffmanEncoder, then we just return false, and leave the `p_frame` intact.
            return false;
        };

        // Skip over the initial 'P' character.
        if let Some(slice) = encoder.get_slice(p_frame_start_pos + 1, p_frame_length - 1)
            && let Ok(q_frame_length) = huffman_encoder.try_compress(slice)
            && q_frame_length < p_frame_length
        {
            // Set the frame type to Q.
            encoder.buffer[p_frame_start_pos] = b'Q';
            // Copy the q_frame_buffer into the encoder buffer.
            encoder.buffer[p_frame_start_pos + 1..p_frame_start_pos + 1 + q_frame_length]
                .copy_from_slice(&self.q_frame_buffer.as_slice()[..q_frame_length]);
            // Set the encoder position.
            encoder.pos = p_frame_start_pos + q_frame_length + 1;
            return true;
        }
        false
    }
}

/// `HuffmanTableState` state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum HuffmanTableState {
    #[default]
    Start = 0,
    S1,
    S2,
    S3,
    S4,
    End,
}

impl HuffmanTableState {
    /// Write the Huffman table `t_frame`.
    ///
    /// `T` followed by 768 bytes of the table:
    /// 256 3-byte triplets of len u8 and code u16.
    ///
    /// The state machine splits the table into chunks of 64 entries,
    /// writing one chunk each iteration so that the encoder buffer does not overflow.
    pub fn write_chunk(&mut self, encoder: &mut SliceEncoder) -> Self {
        *self = match *self {
            Self::Start => {
                encoder.begin_frame(b'T');
                Self::S1
            }
            Self::S1 => {
                Self::write_entries(encoder, 0..64);
                Self::S2
            }
            Self::S2 => {
                Self::write_entries(encoder, 64..128);
                Self::S3
            }
            Self::S3 => {
                Self::write_entries(encoder, 128..192);
                Self::S4
            }
            Self::S4 => {
                Self::write_entries(encoder, 192..256);
                Self::End
            }
            Self::End => Self::End,
        };
        *self
    }

    /// Write a range of Huffman table entries.
    fn write_entries(encoder: &mut SliceEncoder, range: core::ops::Range<usize>) {
        _ = encoder;
        _ = range;
        #[cfg(feature = "huffman")]
        for huffman_code in &HUFFMAN_TABLE[range] {
            #[allow(clippy::cast_possible_truncation)]
            encoder.write_byte(huffman_code.len as u8);
            for code in huffman_code.code.to_be_bytes() {
                encoder.write_byte(code);
            }
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[cfg(feature = "gps")]
    #[test]
    fn e_encodings() {
        let mut buffer = [0u8; 512];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };

        Frames::log_e_frame(&mut encoder, BlackboxEvent::LogEnd);
    }

    #[cfg(feature = "gps")]
    #[test]
    fn g_encodings() {
        let mut frames = Frames::new();

        let mut buffer = [0u8; 512];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let gps_data = BlackboxGpsData::new();
        let gps_home = BlackboxGpsPosition::new();

        // Ensures the assert_g_field_encoding macros are run.
        frames.log_g_frame(&mut encoder, 123_456_789, &gps_data, &gps_home);
    }

    #[cfg(feature = "gps")]
    #[test]
    fn h_encodings() {
        let mut frames = Frames::new();

        let mut buffer = [0u8; 512];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let gps_home = BlackboxGpsPosition::new();

        // Ensures the assert_s_field_encoding macros are run.
        frames.log_h_frame(&mut encoder, &gps_home);
    }

    #[test]
    fn s_encodings() {
        let mut frames = Frames::new();

        let mut buffer = [0u8; 512];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let slow_data = BlackboxSlowData::new();

        // Ensures the assert_s_field_encoding macros are run.
        frames.log_s_frame(&mut encoder, slow_data);
    }

    #[test]
    fn i_encodings() {
        assert_i_field_encoding!("loopIteration", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
        assert_i_field_encoding!("time", FieldPredictor::Zero, FieldEncoding::UnsignedVb);
    }
    #[test]
    fn p_encodings() {
        assert_p_field_encoding!("loopIteration", FieldPredictor::Inc, FieldEncoding::Null);
        assert_p_field_encoding!("time", FieldPredictor::StraightLine, FieldEncoding::SignedVb);
    }

    #[cfg(feature = "huffman")]
    #[test]
    fn q_encodings() {
        let mut frames = Frames::new();
        let mut buffer = [0u8; 32];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };

        // Simulate encoding a p_frame into the encoder buffer.
        let p_frame = [b'P', 0, 1, 2, 3, 4];
        let p_frame_start_pos = encoder.pos;
        encoder.buffer[0..6].copy_from_slice(&p_frame);
        encoder.pos += p_frame.len();
        assert_eq!(6, encoder.pos);

        let p_frame_length = encoder.pos - p_frame_start_pos;
        assert_eq!(b'P', encoder.buffer[p_frame_start_pos]);
        assert_eq!(0, encoder.buffer[p_frame_start_pos + p_frame_length]);
        assert_eq!(0, p_frame_start_pos);
        assert_eq!(6, p_frame_length);

        let result = frames.try_convert_p_frame_to_q_frame(&mut encoder, p_frame_start_pos);
        assert!(result);
        assert_eq!(5, encoder.pos); // compressed length is 5 bytes, which is less than the original p_frame length of 6 bytes.
        assert_eq!(b'Q', encoder.buffer[0]);
        assert_eq!(p_frame_length - 1, encoder.buffer[1] as usize); // uncompressed input length, does not include the 'P' character.
        assert_eq!(0xD9, encoder.buffer[2]);
        assert_eq!(0xB8, encoder.buffer[3]);
        assert_eq!(0x80, encoder.buffer[4]);
        assert_eq!(4, encoder.buffer[5]); // left over from the original p_frame
        assert_eq!(0, encoder.buffer[6]);
        assert_eq!(&[b'Q', 5, 0xD9, 0xB8, 0x80, 4, 0], &encoder.buffer[0..=6]);

        // Now simulate encoding another p_frame.
        let p_frame_start_pos = encoder.pos;
        encoder.buffer[5..11].copy_from_slice(&p_frame);
        encoder.pos += p_frame.len();
        assert_eq!(11, encoder.pos);

        let p_frame_length = encoder.pos - p_frame_start_pos;
        assert_eq!(b'P', encoder.buffer[5]);
        //assert_eq!(0, encoder.buffer[p_frame_start_pos + p_frame_length]);
        assert_eq!(5, p_frame_start_pos);
        assert_eq!(6, p_frame_length);

        let _result = frames.try_convert_p_frame_to_q_frame(&mut encoder, p_frame_start_pos);
        assert!(result);
        assert_eq!(10, encoder.pos); // compressed length is 5 bytes, which is less than the original p_frame length of 6 bytes.
        assert_eq!(b'Q', encoder.buffer[5]);
        assert_eq!(p_frame_length - 1, encoder.buffer[6] as usize); // uncompressed input length, does not include the 'P' character.
        assert_eq!(0xD9, encoder.buffer[7]);
        assert_eq!(0xB8, encoder.buffer[8]);
        assert_eq!(0x80, encoder.buffer[9]);
        assert_eq!(4, encoder.buffer[10]); // left over from the original p_frame
        assert_eq!(0, encoder.buffer[11]);
        assert_eq!(&[b'Q', 5, 0xD9, 0xB8, 0x80, 4, 0], &encoder.buffer[5..=11]);

        // Now simulate encoding a p_frame that is larger when compressed.
        let p_frame_larger_when_compressed = [b'P', 0x80, 0x81, 0x82, 0x83, 0x84];
        let p_frame_start_pos = encoder.pos;
        encoder.buffer[10..16].copy_from_slice(&p_frame_larger_when_compressed);
        encoder.pos += p_frame.len();
        assert_eq!(16, encoder.pos);

        let p_frame_length = encoder.pos - p_frame_start_pos;
        assert_eq!(b'P', encoder.buffer[10]);
        assert_eq!(0, encoder.buffer[p_frame_start_pos + p_frame_length]);
        assert_eq!(10, p_frame_start_pos);
        assert_eq!(6, p_frame_length);

        let result = frames.try_convert_p_frame_to_q_frame(&mut encoder, p_frame_start_pos);
        assert!(!result);
        assert_eq!(16, encoder.pos);
        assert_eq!(b'P', encoder.buffer[10]);
        assert_eq!(0x80, encoder.buffer[11]);
        assert_eq!(0x81, encoder.buffer[12]);
        assert_eq!(0x82, encoder.buffer[13]);
        assert_eq!(0x83, encoder.buffer[14]);
        assert_eq!(0x84, encoder.buffer[15]);
        assert_eq!(&p_frame_larger_when_compressed, &encoder.buffer[10..=15]);
    }
}
