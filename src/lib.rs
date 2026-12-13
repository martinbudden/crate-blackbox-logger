#![doc = include_str!("../README.md")]
#![cfg_attr(all(not(test), not(feature = "std")), no_std)]
#![cfg_attr(not(feature = "std"), no_main)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::undocumented_unsafe_blocks)]
#![deny(missing_docs)]
#![deny(
    missing_copy_implementations,
    missing_debug_implementations,
    trivial_casts,
    trivial_numeric_casts,
    unused_must_use,
    unused_extern_crates,
    unused_import_braces,
    unused_qualifications,
    unused_results
)]
#![warn(unused_results)]
#![warn(clippy::pedantic)]
#![warn(clippy::doc_paragraphs_missing_punctuation)]

#[macro_use]
mod macros;

mod blackbox;
mod blackbox_config;
mod blackbox_data;
mod encoding;
mod field_definitions;
mod frame_definition;
mod frames;
mod headers;
mod huffman_decoder;
mod huffman_encoder;
mod huffman_generate;
mod huffman_table;
mod log_data;
mod logger_state;

pub use blackbox::Blackbox;
pub use blackbox_config::{BlackboxConfig, BlackboxDevice, BlackboxMode};
pub use blackbox_data::{
    BlackboxDateTime, BlackboxEvent, BlackboxGpsData, BlackboxGpsPosition, BlackboxMainData, BlackboxSlowData,
    BlackboxSysInfo,
};
pub use encoding::{BlackboxWriter, SliceEncoder};
pub use field_definitions::{FieldCondition, FieldEncoding, FieldPredictor, FieldSelect};
pub use frames::Frames;
pub use log_data::LogData;
pub use logger_state::LoggerState;
