use psp_core::{
    crypto::sha1::sha1,
    saved_state::{SectionId, StateError, StateFile},
};

const CLOCK: SectionId = SectionId {
    name: "clock",
    version: 3,
};
const TIMER: SectionId = SectionId {
    name: "timer",
    version: 1,
};

fn state(file: &mut StateFile<'_>, values: &mut [u32; 2]) -> Result<(), StateError> {
    let [clock, timer] = values;
    file.section(CLOCK, |section| section.value(clock))?;
    file.section(TIMER, |section| section.value(timer))
}

fn saved() -> Vec<u8> {
    let mut file = StateFile::save();
    state(&mut file, &mut [5, 6]).unwrap();
    file.into_bytes().unwrap()
}

fn load(bytes: &[u8]) -> Result<[u32; 2], StateError> {
    let mut values = [0; 2];
    let mut file = StateFile::load(bytes)?;
    state(&mut file, &mut values)?;
    file.end()?;
    Ok(values)
}

/// Writes a correct hash at the end, so that a test gets to the check after it.
fn with_hash(mut data: Vec<u8>) -> Vec<u8> {
    let hash = sha1(&data);
    data.extend(hash);
    data
}

fn data() -> Vec<u8> {
    let mut data = saved();
    data.truncate(data.len() - 20);
    data
}

#[test]
fn a_file_has_its_sections() {
    let bytes = saved();
    assert_eq!(load(&bytes), Ok([5, 6]));
    // The magic value, the version, and for each section: 12 bytes, a name of 5 bytes, a value.
    assert_eq!(bytes.len(), 12 + 2 * (12 + 5 + 4) + 20);
}

/// The hash is the only difference, and a load needs it.
#[test]
fn the_bytes_without_the_hash_are_not_a_file() {
    let mut file = StateFile::save();
    state(&mut file, &mut [5, 6]).unwrap();
    let bytes = file.bytes_without_hash().unwrap();
    assert_eq!(load(&bytes), Err(StateError::Damaged));
    assert_eq!(with_hash(bytes), saved());
}

#[test]
fn a_loaded_file_gives_no_bytes() {
    let bytes = saved();
    let load = || StateFile::load(&bytes).unwrap();
    assert_eq!(load().into_bytes(), Ok(Vec::new()));
    assert_eq!(load().bytes_without_hash(), Ok(Vec::new()));
}

#[test]
fn the_sequence_of_the_sections_is_not_important() {
    let mut file = StateFile::save();
    file.section(TIMER, |section| section.value(&mut 6u32))
        .unwrap();
    file.section(CLOCK, |section| section.value(&mut 5u32))
        .unwrap();
    assert_eq!(load(&file.into_bytes().unwrap()), Ok([5, 6]));
}

#[test]
fn a_damaged_file_is_an_error() {
    let good = saved();
    for size in 0..good.len() {
        assert!(load(&good[..size]).is_err(), "{size} bytes");
    }
    for at in 0..good.len() {
        let mut bytes = good.clone();
        bytes[at] ^= 1;
        assert!(load(&bytes).is_err(), "byte {at}");
    }
}

/// The hash is correct here, but the structure is not.
#[test]
fn an_incorrect_structure_is_an_error() {
    let good = data();
    for size in 13..good.len() {
        let result = load(&with_hash(good[..size].to_vec()));
        assert!(result.is_err(), "{size} bytes");
    }
    for at in 12..good.len() {
        let mut bytes = good.clone();
        bytes[at] = 0xFF;
        // A value can be different, but there is no panic and no different structure.
        if let Ok([clock, timer]) = load(&with_hash(bytes)) {
            assert!((clock, timer) != (5, 6), "byte {at}");
        }
    }
}

#[test]
fn a_different_format_is_an_error() {
    let mut bytes = data();
    bytes[8] = 9;
    assert_eq!(load(&with_hash(bytes)), Err(StateError::Format(9)));
}

#[test]
fn an_absent_section_is_an_error() {
    let mut file = StateFile::save();
    file.section(CLOCK, |section| section.value(&mut 5u32))
        .unwrap();
    let error = load(&file.into_bytes().unwrap());
    assert_eq!(error, Err(StateError::Absent("timer".to_owned())));
}

#[test]
fn an_old_section_is_an_error() {
    let old = SectionId {
        version: 2,
        ..CLOCK
    };
    let mut file = StateFile::save();
    file.section(old, |section| section.value(&mut 5u32))
        .unwrap();
    let error = StateError::Version {
        section: "clock".to_owned(),
        found: 2,
        known: 3,
    };
    assert_eq!(load(&file.into_bytes().unwrap()), Err(error));
}

#[test]
fn a_part_can_ask_for_its_old_version() {
    let old = SectionId {
        name: "clock",
        version: 2,
    };
    let bytes = saved();
    let mut file = StateFile::load(&bytes).unwrap();
    assert!(file.has_version(CLOCK));
    assert!(!file.has_version(old));
    file.section(CLOCK, |section| section.value(&mut 0u32))
        .unwrap();
    assert!(!file.has_version(CLOCK), "the part read it");
    assert!(!StateFile::save().has_version(CLOCK));
}

#[test]
fn a_part_can_ask_if_the_file_is_older_than_the_part() {
    let new = SectionId {
        name: "new device",
        version: 1,
    };
    let bytes = saved();
    let file = StateFile::load(&bytes).unwrap();
    assert!(file.is_without(new));
    assert!(!file.is_without(CLOCK));
    assert!(!StateFile::save().is_without(new));
}

#[test]
fn a_section_that_nobody_reads_is_an_error() {
    let mut file = StateFile::save();
    state(&mut file, &mut [5, 6]).unwrap();
    let new = SectionId {
        name: "new device",
        version: 1,
    };
    file.section(new, |section| section.value(&mut 7u32))
        .unwrap();
    let error = StateError::Unknown("new device".to_owned());
    assert_eq!(load(&file.into_bytes().unwrap()), Err(error));
}

/// Two devices with one name is an error in our code.
#[test]
fn each_name_occurs_one_time() {
    let mut file = StateFile::save();
    file.section(CLOCK, |section| section.value(&mut 5u32))
        .unwrap();
    let error = file.section(CLOCK, |section| section.value(&mut 5u32));
    assert_eq!(error, Err(StateError::Repeated("clock".to_owned())));
    let mut data = data();
    let first = data[12..12 + 21].to_vec();
    data.extend(first);
    let error = load(&with_hash(data));
    assert_eq!(error, Err(StateError::Repeated("clock".to_owned())));
}

/// The two CPUs have devices of the same type.
#[test]
fn a_scope_makes_the_names_different() {
    let state = |file: &mut StateFile<'_>, values: &mut [u32; 2]| {
        let [first, second] = values;
        file.section(CLOCK, |section| section.value(first))?;
        file.scope("second ", |file| {
            file.section(CLOCK, |section| section.value(second))
        })?;
        file.section(TIMER, |section| section.value(&mut 0u32))
    };
    let mut file = StateFile::save();
    state(&mut file, &mut [5, 6]).unwrap();
    let bytes = file.into_bytes().unwrap();
    let mut values = [0; 2];
    let mut file = StateFile::load(&bytes).unwrap();
    state(&mut file, &mut values).unwrap();
    assert_eq!((values, file.end()), ([5, 6], Ok(())));
    let error = StateError::Unknown("second clock".to_owned());
    assert_eq!(load(&bytes), Err(error));
}

/// A handle to a part that nobody saves is lost state.
#[test]
fn a_handle_needs_the_section_of_its_owner() {
    let mut file = StateFile::save();
    file.saved_by("clock");
    file.section(TIMER, |section| section.value(&mut 5u32))
        .unwrap();
    let absent = Err(StateError::Absent("clock".to_owned()));
    assert_eq!(file.into_bytes(), absent);
    let mut file = StateFile::save();
    file.saved_by("clock");
    file.section(CLOCK, |section| section.value(&mut 5u32))
        .unwrap();
    assert!(file.into_bytes().is_ok());
}
