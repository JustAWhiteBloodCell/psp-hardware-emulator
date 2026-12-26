//! Reads one file of an ISO 9660 disc. See docs/formats/invented-disc.md

use std::io::{self, Read, Seek, SeekFrom};

const SECTOR: u64 = 2048;
const DESCRIPTOR: u64 = 16;
const ROOT: usize = 156;
/// A folder or a file of the app is much smaller. A damaged size thus uses little memory.
const LARGEST: u32 = 1 << 20;
const FOLDER: u8 = 2;

#[derive(Clone, Copy)]
struct Place {
    sector: u32,
    size: u32,
}

/// Gives `None` if this is no disc, or if the file is absent.
pub fn read_file(disc: &mut (impl Read + Seek), path: &[&str]) -> io::Result<Option<Vec<u8>>> {
    let Some(descriptor) = read_sector(disc, DESCRIPTOR)? else {
        return Ok(None);
    };
    if !descriptor.starts_with(b"\x01CD001") {
        return Ok(None);
    }
    let mut place = place_of(&descriptor[ROOT..]);
    for (depth, name) in path.iter().enumerate() {
        let Some(folder) = read_place(disc, place)? else {
            return Ok(None);
        };
        place = find(&folder, name, depth + 1 < path.len());
    }
    read_place(disc, place)
}

fn read_sector(disc: &mut (impl Read + Seek), sector: u64) -> io::Result<Option<Vec<u8>>> {
    read(disc, sector * SECTOR, SECTOR)
}

fn read_place(disc: &mut (impl Read + Seek), place: Option<Place>) -> io::Result<Option<Vec<u8>>> {
    match place {
        Some(place) if place.size <= LARGEST => {
            read(disc, u64::from(place.sector) * SECTOR, place.size.into())
        }
        Some(_) | None => Ok(None),
    }
}

/// Gives `None` if the disc ends too early.
fn read(disc: &mut (impl Read + Seek), at: u64, size: u64) -> io::Result<Option<Vec<u8>>> {
    disc.seek(SeekFrom::Start(at))?;
    let mut bytes = Vec::new();
    disc.take(size).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 == size).then_some(bytes))
}

/// No entry goes over the end of a sector. The free bytes there are 0.
fn find(folder: &[u8], name: &str, is_folder: bool) -> Option<Place> {
    folder.chunks(SECTOR as usize).find_map(|sector| {
        let mut rest = sector;
        while let Some(&length) = rest.first().filter(|&&length| length > 0) {
            let entry = rest.get(..usize::from(length))?;
            if is_named(entry, name, is_folder) {
                return place_of(entry);
            }
            rest = &rest[usize::from(length)..];
        }
        None
    })
}

fn is_named(entry: &[u8], name: &str, is_folder: bool) -> bool {
    let size = entry.get(32).map_or(0, |&size| usize::from(size));
    let Some(found) = entry.get(33..33 + size) else {
        return false;
    };
    // A name can have a version at its end: PARAM.SFO;1
    let found = found.split(|&byte| byte == b';').next().unwrap_or(found);
    found.eq_ignore_ascii_case(name.as_bytes()) && (entry[25] & FOLDER != 0) == is_folder
}

fn place_of(entry: &[u8]) -> Option<Place> {
    let number = |at: usize| {
        entry
            .get(at..)?
            .first_chunk()
            .copied()
            .map(u32::from_le_bytes)
    };
    Some(Place {
        sector: number(2)?,
        size: number(10)?,
    })
}
