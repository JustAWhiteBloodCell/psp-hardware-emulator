use psp_core::saved_state::{Section, StateError, Value};
use std::collections::VecDeque;

const NAME: &str = "test";

#[derive(Clone, Debug, Default, PartialEq)]
struct Parts {
    byte: u8,
    half: u16,
    word: u32,
    double: u64,
    large: u128,
    flag: bool,
    array: [u16; 3],
    option: Option<u32>,
    empty: Option<u32>,
    list: Vec<u32>,
    queue: VecDeque<u8>,
}

const LIMIT: usize = 4;

impl Parts {
    fn state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            byte,
            half,
            word,
            double,
            large,
            flag,
            array,
            option,
            empty,
            list,
            queue,
        } = self;
        section.value(byte)?;
        section.value(half)?;
        section.value(word)?;
        section.value(double)?;
        section.value(large)?;
        section.value(flag)?;
        section.value(array)?;
        section.value(option)?;
        section.value(empty)?;
        section.list(list, LIMIT)?;
        section.queue(queue, LIMIT)
    }
}

fn parts() -> Parts {
    Parts {
        byte: 1,
        half: 0x0203,
        word: 0x0405_0607,
        double: 1 << 63,
        large: 1 << 127,
        flag: true,
        array: [7, 8, 9],
        option: Some(0),
        empty: None,
        list: vec![1, 2, 3, 4],
        queue: VecDeque::from([5, 6]),
    }
}

fn save(parts: &mut Parts) -> Vec<u8> {
    let mut section = Section::save(NAME);
    parts.state(&mut section).unwrap();
    section.into_bytes()
}

fn load(parts: &mut Parts, bytes: &[u8]) -> Result<(), StateError> {
    let mut section = Section::load(NAME, bytes);
    parts.state(&mut section)?;
    section.end()
}

#[test]
fn a_load_gives_the_saved_values() {
    let bytes = save(&mut parts());
    let mut loaded = Parts {
        empty: Some(5),
        list: vec![9; 2],
        queue: VecDeque::from([9]),
        ..Parts::default()
    };
    load(&mut loaded, &bytes).unwrap();
    assert_eq!(loaded, parts());
    assert_eq!(bytes[..7], [1, 3, 2, 7, 6, 5, 4], "little-endian");
}

#[test]
fn a_section_with_a_different_size_is_an_error() {
    let bytes = save(&mut parts());
    for size in 0..bytes.len() {
        let error = load(&mut Parts::default(), &bytes[..size]);
        assert_eq!(
            error,
            Err(StateError::TooShort(NAME.to_owned())),
            "{size} bytes"
        );
    }
    let long = [&bytes[..], &[0]].concat();
    let error = load(&mut Parts::default(), &long);
    assert_eq!(error, Err(StateError::TooLong(NAME.to_owned())));
}

fn load_one<T: Value>(value: &mut T, bytes: &[u8]) -> Result<(), StateError> {
    Section::load(NAME, bytes).value(value)
}

fn invalid(what: &'static str) -> Result<(), StateError> {
    Err(StateError::Invalid {
        section: NAME.to_owned(),
        what,
    })
}

#[test]
fn a_switch_can_only_be_0_or_1() {
    let error = invalid("a switch");
    assert_eq!(load_one(&mut false, &[2]), error);
    assert_eq!(load_one(&mut Some(0u8), &[2, 0]), error);
}

/// A damaged length must not reserve memory for a list that the structure cannot have.
#[test]
fn a_list_has_a_limit() {
    let error = invalid("the length of a list");
    let bytes = [5, 0, 0, 0, 1, 2, 3, 4, 5];
    let mut list = Vec::<u8>::new();
    assert_eq!(Section::load(NAME, &bytes).list(&mut list, 4), error);
    assert_eq!(Section::load(NAME, &bytes).list(&mut list, 5), Ok(()));
    let mut queue = VecDeque::<u8>::new();
    assert_eq!(Section::load(NAME, &bytes).queue(&mut queue, 4), error);
    // An incorrect limit in our code is visible at the save, not later at the load.
    let mut long = vec![0u8; 5];
    assert_eq!(Section::save(NAME).list(&mut long, 4), error);
}

#[test]
fn the_errors_name_the_section() {
    for error in [
        StateError::TooShort(NAME.to_owned()),
        StateError::TooLong(NAME.to_owned()),
        StateError::Absent(NAME.to_owned()),
        StateError::Invalid {
            section: NAME.to_owned(),
            what: "a switch",
        },
        StateError::Version {
            section: NAME.to_owned(),
            found: 1,
            known: 2,
        },
    ] {
        assert!(error.to_string().contains(NAME), "{error}");
    }
}
