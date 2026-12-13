use simple_bitset::BitSet64;

use super::{BlackboxWriter, Frames, LogData, SliceEncoder};

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum FieldHeaderIndex {
    IName(usize),
    ISigned,
    IPredictor,
    IEncoding,
    PPredictor,
    PEncoding,
    End,
}

impl Default for FieldHeaderIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl FieldHeaderIndex {
    #[must_use]
    pub const fn new() -> Self {
        Self::IName(0)
    }
}

impl FieldHeaderIndex {
    /// Write the file fields header.
    /// The `FieldHeaderIndex` state machine is used to split the header into chunks,
    /// writing one chunk each iteration so that the encoder buffer does not overflow.
    pub fn write_chunk(&mut self, encoder: &mut SliceEncoder, conditions: BitSet64) -> Self {
        use super::field_definitions::MainFieldDefinition;
        const MAIN_FIELDS: &[MainFieldDefinition] = super::frame_definition::BLACKBOX_MAIN_FIELDS;

        *self = match *self {
            Self::IName(mut name_index) => {
                // write the line header on the first iteration
                if name_index == 0 {
                    Headers::write_field_line_header(encoder, 'I', "name");
                }
                // write one field definition each iteration.
                if let Some(f) = MAIN_FIELDS.get(name_index) {
                    name_index += 1; // Move past this item for future evaluations
                    if conditions.test(f.condition) {
                        // Process this single field
                        if name_index > 1 {
                            // don't need the comma before the first item.
                            encoder.write_char(',');
                        }
                        encoder.write_str(f.name);
                        if f.name_index >= 0 {
                            encoder.write_char('[');
                            encoder.write_u8_ascii(f.name_index.cast_unsigned());
                            encoder.write_char(']');
                        }
                    }
                    // Return the updated index state to stay in IName
                    return Self::IName(name_index);
                }
                encoder.write_char('\n');
                Self::ISigned
            }
            Self::ISigned => {
                // I Signed line
                let filter = |f: &MainFieldDefinition| conditions.test(f.condition);
                let filtered = MAIN_FIELDS.iter().filter(|&f| filter(f));
                Headers::write_field_line(encoder, 'I', "signed", filtered, |w, f| {
                    w.write_u8_ascii(f.is_signed as u8);
                });
                Self::IPredictor
            }
            Self::IPredictor => {
                // I Predictor line
                let filter = |f: &MainFieldDefinition| conditions.test(f.condition);
                let filtered = MAIN_FIELDS.iter().filter(|&f| filter(f));
                Headers::write_field_line(encoder, 'I', "predictor", filtered, |w, f| {
                    w.write_u8_ascii(f.i_predict as u8);
                });
                Self::IEncoding
            }
            Self::IEncoding => {
                // I Encoding line
                let filter = |f: &MainFieldDefinition| conditions.test(f.condition);
                let filtered = MAIN_FIELDS.iter().filter(|&f| filter(f));
                Headers::write_field_line(encoder, 'I', "encoding", filtered, |w, f| {
                    w.write_u8_ascii(f.i_encode as u8);
                });
                Self::PPredictor
            }
            Self::PPredictor => {
                // P Predictor line
                let filter = |f: &MainFieldDefinition| conditions.test(f.condition);
                let filtered = MAIN_FIELDS.iter().filter(|&f| filter(f));
                Headers::write_field_line(encoder, 'P', "predictor", filtered, |w, f| {
                    w.write_u8_ascii(f.p_predict as u8);
                });
                Self::PEncoding
            }
            Self::PEncoding => {
                // P Encoding line
                let filter = |f: &MainFieldDefinition| conditions.test(f.condition);
                let filtered = MAIN_FIELDS.iter().filter(|&f| filter(f));
                Headers::write_field_line(encoder, 'P', "encoding", filtered, |w, f| {
                    w.write_u8_ascii(f.p_encode as u8);
                });
                Self::End
            }
            Self::End => FieldHeaderIndex::End,
        };
        *self
    }
}

/// `SysInfo` state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SysInfoState {
    #[default]
    Start = 0,
    S1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    End,
}

impl SysInfoState {
    /// Write the system info.
    /// The `SysInfoState` state machine is used to split it into chunks,
    /// writing one chunk each iteration so that the encoder buffer does not overflow.
    pub fn write_chunk(&mut self, encoder: &mut SliceEncoder, log_data: &LogData, frames: &Frames) -> Self {
        let sys_info = log_data.sys_info;
        // possibly consider adding the following: rcRate, yawRate, motor_poles
        *self = match *self {
            Self::Start => {
                encoder.write_h_str("Firmware type:Betaflight\n");
                // encoder.write_h_str("Firmware revision:Betaflight 4.2.11\n");
                // encoder.write_h_str("Firmware date:Mar 9 2021 00:00:00\n");
                Self::S1
            }
            Self::S1 => {
                // Time in ISO 8601 format: 0000-01-01T00:00:00.000+00:00
                encoder.write_h_str("Log start datetime:");
                encoder.write_u16_ascii(sys_info.date_time.year);
                encoder.write_char('-');
                encoder.write_u8_02_ascii(sys_info.date_time.month);
                encoder.write_char('-');
                encoder.write_u8_02_ascii(sys_info.date_time.day);
                encoder.write_char('T');
                encoder.write_u8_02_ascii(sys_info.date_time.hours);
                encoder.write_char(':');
                encoder.write_u8_02_ascii(sys_info.date_time.minutes);
                encoder.write_char(':');
                encoder.write_u8_02_ascii(sys_info.date_time.seconds);
                encoder.write_str(".000+00:00\n");
                Self::S2
            }
            Self::S2 => {
                encoder.write_h_str_u32_ascii("I interval:", frames.i_interval);
                encoder.write_h_str_u32_ascii("P interval:1/", frames.p_interval);
                Self::S3
            }
            Self::S3 => {
                encoder.write_h_str_u32_ascii("looptime:", sys_info.looptime_us);
                encoder.write_h_str_u16_ascii("gyro_sync_denom:", sys_info.gyro_sync_denom);
                encoder.write_h_str_u16_ascii("pid_process_denom:", sys_info.pid_process_denom);
                // "P denom" ignored by blackbox-log-view
                // encoder.write_h_str("P denom:32\n");
                Self::S4
            }
            Self::S4 => {
                encoder.write_h_str_u16_ascii("debug_mode:", log_data.debug_mode);
                encoder.write_h_str_u32_ascii("features:", sys_info.features);
                Self::S5
            }
            Self::S5 => {
                encoder.write_h_str_u32_ascii_hex("gyro_scale:", sys_info.gyro_scale);
                encoder.write_h_str_u16_ascii("acc_1G:", sys_info.acc_1g);
                Self::S6
            }
            Self::S6 => {
                encoder.write_h_str("motorOutput:");
                encoder.write_u32_ascii(u32::from(sys_info.motor_output_min));
                encoder.write_byte(b',');
                encoder.write_u32_ascii(u32::from(sys_info.motor_output_max));
                encoder.write_char('\n');

                encoder.write_h_str_u16_ascii("motor_poles:", u16::from(sys_info.motor_pole_count));
                Self::S7
            }
            Self::S7 => {
                encoder.write_h_str_u16_ascii("vbatscale:", sys_info.vbat_scale);
                encoder.write_h_str("vbatcellvoltage:");
                encoder.write_u16_ascii(sys_info.vbat_min_cell_voltage);
                encoder.write_char(',');
                encoder.write_u16_ascii(sys_info.vbat_warning_cell_voltage);
                encoder.write_char(',');
                encoder.write_u16_ascii(sys_info.vbat_max_cell_voltage);
                encoder.write_char('\n');

                encoder.write_h_str_u16_ascii("vbatref:", log_data.vbat_reference);
                encoder.write_h_str("currentSensor:");
                encoder.write_i16_ascii(sys_info.current_sensor_offset);
                encoder.write_char(',');
                encoder.write_i16_ascii(sys_info.current_sensor_scale);
                encoder.write_char('\n');
                Self::End
            }
            Self::End => Self::End,
        };
        *self
    }
}

/// The log file has the following structure:
/// 1. file header
/// 2. main fields header
/// 3. slow fields header
/// 4. system info
/// 5. After the headers we have the logging data.
pub struct Headers {}

impl Headers {
    /// Write the file header.
    pub fn write_file_header(encoder: &mut SliceEncoder) {
        encoder.write_h_str("Product:Blackbox flight data recorder by Nicholas Sherlock\n");
        encoder.write_h_str("Data version:2\n");
    }

    fn write_field_line_header(writer: &mut dyn BlackboxWriter, frame_type: char, label: &str) {
        writer.write_str("H Field ");
        writer.write_char(frame_type);
        writer.write_char(' ');
        writer.write_str(label);
        writer.write_char(':');
    }

    // Helper to handle the "H Field X type: val,val" formatting
    // Notice the closure now takes (&mut dyn BlackboxWriter, &T)
    fn write_field_line<'a, T, I, F>(
        writer: &mut dyn BlackboxWriter,
        frame_type: char,
        label: &str,
        fields: I,
        mut op: F,
    ) where
        T: 'a,
        I: Iterator<Item = &'a T>,
        F: FnMut(&mut dyn BlackboxWriter, &T),
    {
        Self::write_field_line_header(writer, frame_type, label);
        for (i, field) in fields.enumerate() {
            if i > 0 {
                writer.write_char(',');
            }
            op(writer, field);
        }
        writer.write_char('\n');
    }

    /// Write the slow fields header.
    /// It is small enough to be written in one go.
    pub fn write_slow_fields_header(encoder: &mut SliceEncoder) {
        use super::field_definitions::SimpleFieldDefinition;
        const SLOW_FIELDS: &[SimpleFieldDefinition; SimpleFieldDefinition::SLOW_FIELD_COUNT] =
            &super::frame_definition::BLACKBOX_SLOW_FIELDS;
        let filter = |_: &SimpleFieldDefinition| true;

        // Name line.
        Self::write_field_line(encoder, 'S', "name", SLOW_FIELDS.iter().filter(|&f| filter(f)), |w, f| {
            w.write_str(f.name);
            let index = f.name_index;
            if index >= 0 {
                w.write_char('[');
                w.write_u8_ascii(index.cast_unsigned());
                w.write_char(']');
            }
        });
        // Signed line
        let filtered = SLOW_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'S', "signed", filtered, |w, f| {
            w.write_u8_ascii(f.is_signed as u8);
        });
        // Predictor line
        let filtered = SLOW_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'S', "predictor", filtered, |w, f| {
            w.write_u8_ascii(f.predict as u8);
        });
        // Encoding line
        let filtered = SLOW_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'S', "encoding", filtered, |w, f| {
            w.write_u8_ascii(f.encode as u8);
        });
    }

    #[cfg(feature = "gps")]
    /// Write the gps h fields header.
    /// It is small enough to be written in one go.
    pub fn write_gps_h_fields_header(encoder: &mut SliceEncoder) {
        use super::field_definitions::SimpleFieldDefinition;
        const GPS_H_FIELDS: &[SimpleFieldDefinition; SimpleFieldDefinition::GPS_H_FIELD_COUNT] =
            &super::frame_definition::BLACKBOX_GPS_H_FIELDS;
        let filter = |_: &SimpleFieldDefinition| true;

        // Name line.
        Self::write_field_line(encoder, 'H', "name", GPS_H_FIELDS.iter().filter(|&f| filter(f)), |w, f| {
            w.write_str(f.name);
            let index = f.name_index;
            if index >= 0 {
                w.write_char('[');
                w.write_u8_ascii(index.cast_unsigned());
                w.write_char(']');
            }
        });
        // Signed line
        let filtered = GPS_H_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'H', "signed", filtered, |w, f| {
            w.write_u8_ascii(f.is_signed as u8);
        });
        // Predictor line
        let filtered = GPS_H_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'H', "predictor", filtered, |w, f| {
            w.write_u8_ascii(f.predict as u8);
        });
        // Encoding line
        let filtered = GPS_H_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'H', "encoding", filtered, |w, f| {
            w.write_u8_ascii(f.encode as u8);
        });
    }

    #[cfg(feature = "gps")]
    /// Write the gps g fields header.
    /// It is small enough to be written in one go.
    pub fn write_gps_g_fields_header(encoder: &mut SliceEncoder) {
        use super::field_definitions::ConditionalFieldDefinition;
        const GPS_G_FIELDS: &[ConditionalFieldDefinition; ConditionalFieldDefinition::GPS_G_FIELD_COUNT] =
            &super::frame_definition::BLACKBOX_GPS_G_FIELDS;
        let filter = |_: &ConditionalFieldDefinition| true;

        // Name line.
        Self::write_field_line(encoder, 'G', "name", GPS_G_FIELDS.iter().filter(|&f| filter(f)), |w, f| {
            w.write_str(f.name);
            let index = f.name_index;
            if index >= 0 {
                w.write_char('[');
                w.write_u8_ascii(index.cast_unsigned());
                w.write_char(']');
            }
        });
        // Signed line
        let filtered = GPS_G_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'G', "signed", filtered, |w, f| {
            w.write_u8_ascii(f.is_signed as u8);
        });
        // Predictor line
        let filtered = GPS_G_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'G', "predictor", filtered, |w, f| {
            w.write_u8_ascii(f.predict as u8);
        });
        // Encoding line
        let filtered = GPS_G_FIELDS.iter().filter(|&f| filter(f));
        Self::write_field_line(encoder, 'G', "encoding", filtered, |w, f| {
            w.write_u8_ascii(f.encode as u8);
        });
    }
}

#[cfg(test)]
mod tests_traits {
    use super::*;

    fn is_full<T: Sized + Send + Sync + Unpin + Copy + Clone + Default + PartialEq>() {}

    #[test]
    fn normal_types() {
        is_full::<SysInfoState>();
        is_full::<FieldHeaderIndex>();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic)]
    use super::*;
    use super::{
        super::blackbox_data::{BlackboxMainData, BlackboxSysInfo},
        super::logger_state::LoggerState,
        LogData,
    };

    #[test]
    fn test_new() {
        let field_header_index = FieldHeaderIndex::new();
        assert_eq!(FieldHeaderIndex::IName(0), field_header_index);
        let sys_info_index = SysInfoState::default();
        assert_eq!(SysInfoState::Start, sys_info_index);
    }

    #[test]
    fn write_file_header() {
        let mut buffer = [0u8; 2048];
        //let mut sd_card = MockSdCard::new("state_machine_log.bbl");
        let pos = {
            let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };

            Headers::write_file_header(&mut encoder);

            // Convert the written portion to a string for validation
            let Ok(result) = core::str::from_utf8(&encoder.buffer[..encoder.pos]) else {
                panic!("from_utf8 failed");
            };
            // Print for manual inspection (if running with `cargo test -- --nocapture`)
            println!("\nHEADER\n{result}\n");
            assert!(result.contains("H Product:Blackbox"));
            encoder.pos
        };
        let Ok(result) = core::str::from_utf8(&buffer[..pos]) else {
            panic!("from_utf8 failed");
        };
        println!("\nBUFFER\n{result}\n");

        //sd_card.write_all(&buffer[..pos]);
    }
    #[test]
    fn write_main_fields_header() {
        let mut buffer = [0u8; 2048];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let mut frames = Frames::new();
        let log_data = LogData::default();
        frames.init(0, 0, false, &log_data);

        let mut field_header: FieldHeaderIndex = FieldHeaderIndex::IName(0);
        loop {
            field_header = field_header.write_chunk(&mut encoder, frames.conditions);
            if field_header == FieldHeaderIndex::End {
                break;
            }
        }

        // Convert the written portion to a string for validation
        let Ok(result) = core::str::from_utf8(&encoder.buffer[..encoder.pos]) else {
            panic!("from_utf8 failed");
        };
        // Print for manual inspection (if running with `cargo test -- --nocapture`)
        println!("\nMAIN FIELDS HEADER\n{result}\n");
    }
    #[test]
    fn write_slow_fields_header() {
        let mut buffer = [0u8; 2048];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let mut frames = Frames::new();
        let log_data = LogData::default();
        frames.init(0, 0, false, &log_data);

        Headers::write_slow_fields_header(&mut encoder);

        // Convert the written portion to a string for validation
        let Ok(result) = core::str::from_utf8(&encoder.buffer[..encoder.pos]) else {
            panic!("from_utf8 failed");
        };
        // Print for manual inspection (if running with `cargo test -- --nocapture`)
        println!("\nSLOW FIELDS HEADER\n{result}\n");
    }
    #[test]
    fn write_sys_info() {
        let mut buffer = [0u8; 2048];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let sys_info = BlackboxSysInfo::new();
        let log_data = LogData::new(sys_info);
        let mut frames = Frames::new();
        frames.init(0, 0, false, &log_data);

        let mut sys_info_index = SysInfoState::Start;
        loop {
            sys_info_index = sys_info_index.write_chunk(&mut encoder, &log_data, &frames);
            if sys_info_index == SysInfoState::End {
                break;
            }
        }

        // Convert the written portion to a string for validation
        let Ok(result) = core::str::from_utf8(&encoder.buffer[..encoder.pos]) else {
            panic!("from_utf8 failed");
        };
        // Print for manual inspection (if running with `cargo test -- --nocapture`)
        println!("\nSYS INFO\n{result}\n");
    }
    #[test]
    fn state_machine_headers() {
        let mut buffer = [0u8; 4096];
        let mut encoder = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let sys_info = BlackboxSysInfo::new();
        let mut log_data = LogData::new(sys_info);
        //let mut _sd_card = MockSdCard::new("state_machine_log.bbl");
        let mut frames = Frames::new();
        frames.init(0, 0, false, &log_data);

        let mut state = LoggerState::default();
        assert_eq!(LoggerState::Disabled, state);

        let mut current_time_us: u64 = 0;
        let main_data = BlackboxMainData::new();
        log_data.main_data.set_current_data(&main_data);

        println!("\nSTATE MACHINE HEADERS\n");
        state.start(0);
        assert_eq!(LoggerState::Start(0), state);

        current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        _ = state.update(&mut log_data, &mut frames, &mut encoder, current_time_us);
        assert_eq!(LoggerState::WriteFileHeader, state);

        current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        _ = state.update(&mut log_data, &mut frames, &mut encoder, current_time_us);
        assert_eq!(LoggerState::WriteMainFieldsHeader(FieldHeaderIndex::IName(0)), state);

        /*current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        _ = state.update(&mut logger, &mut encoder, current_time_us, true);
        assert_eq!(StateMachine::LogSlowFieldsHeader, state);

        current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        _ = state.update(&mut logger, &mut encoder, current_time_us, true);
        assert_eq!(StateMachine::LogSysinfo(0), state);

        current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        _ = state.update(&mut logger, &mut encoder, current_time_us, true);
        assert_eq!(StateMachine::Start, state);*/

        loop {
            log_data.main_data.set_current_data(&main_data);
            _ = state.update(&mut log_data, &mut frames, &mut encoder, current_time_us);
            if state == LoggerState::HeaderWritten {
                if encoder.pos != 0 {
                    let Ok(result) = core::str::from_utf8(&encoder.buffer[..encoder.pos]) else {
                        panic!("from_utf8 failed");
                    };
                    println!("{result}");
                }
                break;
            }
            current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        }
    }
    /*#[test]
    fn full_run() {
        let mut buffer = [0u8; 4096];
        let mut writer = SliceEncoder { buffer: &mut buffer, pos: 0 };
        let mut logger = Logger::new(0);
        logger.init(0, 0, false);

        let mut state = StateMachine::default();
        let mut current_time_us: u64 = 0;
        let gyro_pid_msg = GyroPidMessage::new();
        let setpoint_msg = SetpointMessage::new();
        state.start(start);
        let mut run_count = 0;
        loop {
            logger.load_telemetry(current_time_us, gyro_pid_msg, setpoint_msg);
            _ = state.update(&mut logger, &mut writer, current_time_us);
            //let state_i:u32 = state.into();
            //println!("state={state_i}");
            if state == StateMachine::Running {
                if encoder.pos != 0 {
                    let Ok(result) = core::str::from_utf8(&encoder.buffer[..encoder.pos]) else {
                        panic!("from_utf8 failed");
                    };
                    println!("RR__{result}__RR");
                    run_count += 1;
                }
                break;
                if run_count > 10 {
                    break;
                }
            }
            current_time_us = current_time_us.wrapping_add(1000); // use wrapping_add to handle when time rolls over at max u32.
        }
    }*/
}
