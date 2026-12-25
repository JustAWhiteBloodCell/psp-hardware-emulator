//! Which parts of the console have power. See docs/design.md#sleep

use crate::saved_state::{Section, StateError, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Power {
    #[default]
    On,
    /// Only syscon and the main RAM have power.
    Asleep,
}

impl Value for Power {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        const STATES: [Power; 2] = [Power::On, Power::Asleep];
        let mut number = *self as u8;
        section.value(&mut number)?;
        let state = STATES.get(usize::from(number));
        section.check(state.is_some(), "a state of the power")?;
        *self = state.copied().unwrap_or_default();
        Ok(())
    }
}
