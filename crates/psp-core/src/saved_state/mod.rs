//! The state of the machine as bytes. See docs/formats/saved-state.md

mod error;
mod file;
mod origin;
mod section;
mod value;

pub use error::StateError;
pub use file::{MAGIC, SectionId, StateFile};
pub use origin::Origin;
pub use section::Section;
pub use value::Value;
