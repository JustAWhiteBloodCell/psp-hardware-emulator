//! Runs frequent code of the main CPU as machine code of the host. See docs/jit.md

mod arena;
mod bits;
mod block;
mod calculation;
mod compiler;
mod context;
mod emitter;
mod floating;
mod host;
mod lanes;
mod links;
mod memory_access;
mod multiplier;
mod runner;
mod vector;

pub use host::Unavailable;
pub use runner::{Counts, Runner};
