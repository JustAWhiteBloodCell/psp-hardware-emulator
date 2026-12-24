use super::{Section, StateError};
use crate::address::{PhysAddr, VirtAddr};

/// A value that always has the same structure in a section.
pub trait Value {
    /// Saves the value, or replaces it with the loaded one.
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError>;
}

/// The bytes of a number, with the low byte first.
fn number<const N: usize>(
    mut bytes: [u8; N],
    section: &mut Section<'_>,
) -> Result<[u8; N], StateError> {
    section.bytes(&mut bytes)?;
    Ok(bytes)
}

impl Value for u8 {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        *self = Self::from_le_bytes(number(self.to_le_bytes(), section)?);
        Ok(())
    }
}

impl Value for u16 {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        *self = Self::from_le_bytes(number(self.to_le_bytes(), section)?);
        Ok(())
    }
}

impl Value for u32 {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        *self = Self::from_le_bytes(number(self.to_le_bytes(), section)?);
        Ok(())
    }
}

impl Value for u64 {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        *self = Self::from_le_bytes(number(self.to_le_bytes(), section)?);
        Ok(())
    }
}

impl Value for u128 {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        *self = Self::from_le_bytes(number(self.to_le_bytes(), section)?);
        Ok(())
    }
}

impl Value for bool {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let mut number = u8::from(*self);
        section.value(&mut number)?;
        section.check(number <= 1, "a switch")?;
        *self = number == 1;
        Ok(())
    }
}

impl Value for PhysAddr {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        section.value(&mut self.0)
    }
}

impl Value for VirtAddr {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        section.value(&mut self.0)
    }
}

impl<T: Value, const N: usize> Value for [T; N] {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        self.iter_mut().try_for_each(|value| section.value(value))
    }
}

/// A switch, and then the value if there is one.
impl<T: Value + Default> Value for Option<T> {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let mut has_value = self.is_some();
        section.value(&mut has_value)?;
        if has_value {
            section.value(self.get_or_insert_default())
        } else {
            *self = None;
            Ok(())
        }
    }
}
