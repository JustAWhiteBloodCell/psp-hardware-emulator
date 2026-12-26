//! Reads the values of a PARAM.SFO file. See docs/formats/invented-disc.md#paramsfo

const HEADER: usize = 20;
const ENTRY: usize = 16;
const TEXT: u16 = 0x204;

pub struct ParamSfo<'a> {
    bytes: &'a [u8],
}

impl<'a> ParamSfo<'a> {
    pub fn new(bytes: &'a [u8]) -> Option<Self> {
        bytes.starts_with(b"\0PSF").then_some(Self { bytes })
    }

    /// An absent or damaged value gives `None`.
    pub fn text(&self, name: &str) -> Option<String> {
        let count = self.number(16)?;
        let entries = self.bytes.get(HEADER..)?.as_chunks::<ENTRY>().0;
        let entry = entries
            .iter()
            .take(count)
            .position(|entry| self.name_of(entry) == Some(name.as_bytes()))?;
        self.value(HEADER + entry * ENTRY)
    }

    fn name_of(&self, entry: &[u8]) -> Option<&'a [u8]> {
        let offset = usize::from(u16::from_le_bytes(*entry.first_chunk()?));
        until_zero(self.bytes.get(self.number(8)?.checked_add(offset)?..)?)
    }

    fn value(&self, entry: usize) -> Option<String> {
        let kind = self.bytes.get(entry + 2..)?.first_chunk()?;
        if u16::from_le_bytes(*kind) != TEXT {
            return None;
        }
        let size = self.number(entry + 4)?;
        let start = self.number(12)?.checked_add(self.number(entry + 12)?)?;
        let value = self.bytes.get(start..start.checked_add(size)?)?;
        let text = std::str::from_utf8(until_zero(value).unwrap_or(value)).ok()?;
        Some(text.to_owned())
    }

    fn number(&self, at: usize) -> Option<usize> {
        let bytes = self.bytes.get(at..)?.first_chunk()?;
        usize::try_from(u32::from_le_bytes(*bytes)).ok()
    }
}

fn until_zero(bytes: &[u8]) -> Option<&[u8]> {
    let end = bytes.iter().position(|&byte| byte == 0)?;
    bytes.get(..end)
}
