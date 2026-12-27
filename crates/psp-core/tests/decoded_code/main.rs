//! Compares a machine that keeps decoded instructions with one that reads each instruction
//! again. See docs/design.md#decoded-code

mod closed;
mod code_pages;
mod coprocessor_data;
mod coprocessors;
#[path = "../cpu/encode.rs"]
mod encode;
mod media_engine;
mod operations;
mod pair;
mod parts_and_bits;
mod places;
mod vector_unit;
mod writes;
