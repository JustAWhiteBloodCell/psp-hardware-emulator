//! Compares the machine code with single steps of the interpreter. Most programs are those of the
//! decoded code. See docs/jit.md

#![allow(
    dead_code,
    reason = "the shared files have functions that these tests do not use"
)]

mod alignment;
#[path = "../../../psp-core/tests/sleep/board.rs"]
mod board;
#[path = "../../../psp-core/tests/decoded_code/code_pages.rs"]
mod code_pages;
#[path = "../../../psp-core/tests/decoded_code/coprocessor_data.rs"]
mod coprocessor_data;
#[path = "../../../psp-core/tests/decoded_code/coprocessors.rs"]
mod coprocessors;
#[path = "../../../psp-core/tests/cpu/encode.rs"]
mod encode;
mod frequent;
mod links;
mod modes;
mod numbers;
#[path = "../../../psp-core/tests/decoded_code/operations.rs"]
mod operations;
mod pair;
#[path = "../../../psp-core/tests/decoded_code/parts_and_bits.rs"]
mod parts_and_bits;
#[path = "../../../psp-core/tests/decoded_code/places.rs"]
mod places;
mod power;
mod prefixes;
mod programs;
mod random;
mod second_cpu;
mod slots;
#[path = "../../../psp-core/tests/decoded_code/vector_unit.rs"]
mod vector_unit;
mod vectors;
#[path = "../../../psp-core/tests/decoded_code/writes.rs"]
mod writes;
