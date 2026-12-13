use super::{
    BlackboxEvent, Frames, LogData, SliceEncoder,
    frames::HuffmanTableState,
    headers::{FieldHeaderIndex, Headers, SysInfoState},
};

#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(u8)]
pub enum LoggerState {
    #[default]
    Disabled = 0,
    Stopped,
    Start(u16),
    WriteFileHeader,
    WriteMainFieldsHeader(FieldHeaderIndex),
    WriteGpsHFieldsHeader,
    WriteGpsGFieldsHeader,
    WriteSlowFieldsHeader,
    WriteSysinfo(SysInfoState),
    WriteHuffmanTable(HuffmanTableState),
    HeaderWritten,
    Paused,
    Running,
    ShuttingDown,
}

impl LoggerState {
    /// Constructor.
    #[must_use]
    pub const fn new() -> Self {
        Self::Disabled
    }
}

impl LoggerState {
    const DISABLED: u8 = 0;
    const STOPPED: u8 = 1;
    const START: u8 = 2;
    const WRITE_FILE_HEADER: u8 = 3;
    const WRITE_MAIN_FIELDS_HEADER: u8 = 4;
    const WRITE_GPS_H_FIELDS_HEADER: u8 = 5;
    const WRITE_GPS_G_FIELDS_HEADER: u8 = 6;
    const WRITE_SLOW_FIELDS_HEADER: u8 = 7;
    const WRITE_SYSINFO: u8 = 8;
    const WRITE_HUFFMAN_TABLE: u8 = 9;
    const HEADER_WRITTEN: u8 = 10;
    const PAUSED: u8 = 11;
    const RUNNING: u8 = 12;
    const SHUTTING_DOWN: u8 = 13;

    /// Returns the discriminant value of the enum variant, for use in comparisons.
    #[must_use]
    pub fn discriminant(&self) -> u8 {
        match self {
            Self::Disabled => Self::DISABLED,
            Self::Stopped => Self::STOPPED,
            Self::Start(_) => Self::START,
            Self::WriteFileHeader => Self::WRITE_FILE_HEADER,
            Self::WriteMainFieldsHeader(_) => Self::WRITE_MAIN_FIELDS_HEADER,
            Self::WriteGpsHFieldsHeader => Self::WRITE_GPS_H_FIELDS_HEADER,
            Self::WriteGpsGFieldsHeader => Self::WRITE_GPS_G_FIELDS_HEADER,
            Self::WriteSlowFieldsHeader => Self::WRITE_SLOW_FIELDS_HEADER,
            Self::WriteSysinfo(_) => Self::WRITE_SYSINFO,
            Self::WriteHuffmanTable(_) => Self::WRITE_HUFFMAN_TABLE,
            Self::HeaderWritten => Self::HEADER_WRITTEN,
            Self::Paused => Self::PAUSED,
            Self::Running => Self::RUNNING,
            Self::ShuttingDown => Self::SHUTTING_DOWN,
        }
    }
}

impl LoggerState {
    /// Start logging.
    pub(crate) fn start(&mut self, debug_mode: u16) {
        *self = Self::Start(debug_mode);
    }

    /*/// Finish logging.
    pub(crate) fn finish(&mut self) {
        *self = Self::ShuttingDown;
    }*/

    /// Allow state to be set directly. Used for debug and test.
    pub(crate) fn set_state(&mut self, state: Self) {
        *self = state;
    }

    /// Called each flight loop iteration to perform blackbox logging.
    pub(crate) fn update(
        &mut self,
        log_data: &mut LogData,
        frames: &mut Frames,
        encoder: &mut SliceEncoder,
        current_time_us: u64,
    ) -> usize {
        *self = match *self {
            // If we are disabled, we stay disabled until start() is called
            // Explicitly setting state = State::Disabled defends against a change in the default.
            Self::Disabled => Self::Disabled,
            Self::Stopped | Self::ShuttingDown => Self::Stopped,
            Self::Start(debug_mode) => {
                log_data.debug_mode = debug_mode;
                Self::WriteFileHeader
            }
            Self::WriteFileHeader => {
                Headers::write_file_header(encoder);
                Self::WriteMainFieldsHeader(FieldHeaderIndex::IName(0))
            }
            Self::WriteMainFieldsHeader(mut field_header_index) => {
                let field_header = field_header_index.write_chunk(encoder, frames.conditions);
                if field_header == FieldHeaderIndex::End {
                    #[cfg(feature = "gps")]
                    if frames.enabled_fields & crate::field_definitions::FieldSelect::GPS != 0 {
                        Self::WriteGpsHFieldsHeader
                    } else {
                        Self::WriteSlowFieldsHeader
                    }
                    #[cfg(not(feature = "gps"))]
                    Self::WriteSlowFieldsHeader
                } else {
                    Self::WriteMainFieldsHeader(field_header)
                }
            }
            Self::WriteGpsHFieldsHeader => {
                #[cfg(feature = "gps")]
                Headers::write_gps_g_fields_header(encoder);
                Self::WriteGpsGFieldsHeader
            }
            Self::WriteGpsGFieldsHeader => {
                #[cfg(feature = "gps")]
                Headers::write_gps_h_fields_header(encoder);
                Self::WriteSlowFieldsHeader
            }
            Self::WriteSlowFieldsHeader => {
                Headers::write_slow_fields_header(encoder);
                Self::WriteSysinfo(SysInfoState::Start)
            }
            Self::WriteSysinfo(mut sys_info_state) => {
                let sys_info_state = sys_info_state.write_chunk(encoder, log_data, frames);
                if sys_info_state == SysInfoState::End {
                    Self::WriteHuffmanTable(HuffmanTableState::Start)
                } else {
                    Self::WriteSysinfo(sys_info_state)
                }
            }
            #[allow(unused)]
            Self::WriteHuffmanTable(mut huffman_table_state) => {
                #[cfg(feature = "huffman")]
                if frames.huffman_compress {
                    // Write the Huffman table t_frame in chunks.
                    let huffman_table_state = huffman_table_state.write_chunk(encoder);
                    if huffman_table_state == HuffmanTableState::End {
                        Self::HeaderWritten
                    } else {
                        Self::WriteHuffmanTable(huffman_table_state)
                    }
                } else {
                    Self::HeaderWritten
                }
                #[cfg(not(feature = "huffman"))]
                Self::HeaderWritten
            }
            Self::HeaderWritten => Self::Paused,
            Self::Paused => {
                if log_data.is_blackbox_active() {
                    // Always write an i_frame when we resume from paused.
                    frames.force_log_i_frame();
                    log_data.main_data.set_time_us(current_time_us);
                    frames.log_iteration(encoder, current_time_us, log_data);
                    // log a Resume event, must be after log_iteration
                    Frames::log_e_frame(
                        encoder,
                        BlackboxEvent::LoggingResume { iteration: frames.iteration, time: current_time_us },
                    );
                    frames.advance_i_frame_indices();
                    Self::Running
                } else {
                    frames.advance_iteration_indices();
                    Self::Paused
                }
            }
            Self::Running => {
                if log_data.is_blackbox_active() {
                    log_data.main_data.set_time_us(current_time_us);
                    frames.log_iteration(encoder, current_time_us, log_data);
                    frames.advance_iteration_indices();
                    Self::Running
                } else {
                    //logger.advance_iteration_timers();
                    Frames::log_e_frame(encoder, BlackboxEvent::Disarm { reason: 0 });
                    Self::Paused
                }
            }
        };
        // Return the number of bytes in the encoder buffer.
        encoder.pos
    }
}

#[cfg(test)]
mod test_traits {
    use super::*;

    fn is_full<T: Sized + Send + Sync + Unpin + Copy + Clone + Default + PartialEq>() {}

    #[test]
    fn normal_types() {
        is_full::<LoggerState>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_new() {
        let logger_state = LoggerState::new();
        assert_eq!(LoggerState::Disabled, logger_state);
    }
}
