use psp::syscon_state::SysconState;
use psp_core::{saved_state::Section, syscon::KeptState};
use std::{
    env, fs,
    path::PathBuf,
    time::{Duration, UNIX_EPOCH},
};

/// The end of the test removes the file.
struct TestFile(PathBuf);

impl TestFile {
    fn new(name: &str) -> Self {
        let name = format!("psp-syscon-{name}-{}", std::process::id());
        Self(env::temp_dir().join(name))
    }

    fn open(&self) -> Result<SysconState, String> {
        SysconState::open(self.0.to_str().unwrap()).map_err(|error| error.to_string())
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        fs::remove_file(&self.0).unwrap();
    }
}

fn state(byte: u8) -> KeptState {
    let mut state = KeptState::default();
    Section::load("test", &[byte; 44])
        .value(&mut state)
        .unwrap();
    state
}

#[test]
fn the_next_run_gets_the_state() {
    let file = TestFile::new("next");
    let kept = file.open().unwrap();
    assert!(kept.last_run().is_none(), "there is no file");
    for byte in [1, 2] {
        kept.save(&state(byte), UNIX_EPOCH).unwrap();
        let next = file.open().unwrap();
        assert_eq!(next.last_run().unwrap().state, state(byte));
    }
}

#[test]
fn the_file_has_the_time_of_the_host_at_the_end() {
    let file = TestFile::new("time");
    let end = UNIX_EPOCH + Duration::from_micros(1_800_000_000_000_001);
    file.open().unwrap().save(&state(1), end).unwrap();
    let kept = file.open().unwrap();
    let last = kept.last_run().unwrap();
    let second = Duration::from_secs(1);
    assert_eq!(last.closed_time(end), Ok(Duration::ZERO));
    assert_eq!(last.closed_time(end + second), Ok(second));
    assert_eq!(
        last.closed_time(end - second),
        Err(second),
        "the time went back"
    );
}

#[test]
fn a_time_before_1970_is_an_error() {
    let file = TestFile::new("1970");
    let kept = file.open().unwrap();
    kept.save(&state(1), UNIX_EPOCH).unwrap();
    let error = kept.save(&state(2), UNIX_EPOCH - Duration::from_secs(1));
    assert!(error.unwrap_err().to_string().contains("before 1970"));
    assert_eq!(file.open().unwrap().last_run().unwrap().state, state(1));
}

#[test]
fn a_damaged_file_is_an_error() {
    let file = TestFile::new("damage");
    file.open().unwrap().save(&state(1), UNIX_EPOCH).unwrap();
    let good = fs::read(&file.0).unwrap();
    for at in 0..good.len() {
        let mut bytes = good.clone();
        bytes[at] ^= 1;
        fs::write(&file.0, bytes).unwrap();
        let error = file.open().err().unwrap();
        assert!(error.contains("damaged"), "byte {at}: {error}");
        fs::write(&file.0, &good[..at]).unwrap();
        assert!(file.open().is_err(), "{at} bytes");
    }
}

#[test]
fn a_file_of_a_different_type_is_an_error() {
    let file = TestFile::new("type");
    fs::write(&file.0, [0; 100]).unwrap();
    let error = file.open().err().unwrap();
    assert!(error.contains("it has no syscon state"), "{error}");
}

/// Without this, a long run loses its clock at the end.
#[test]
fn an_absent_folder_is_an_error_at_the_start() {
    let error = SysconState::open("/no/such/folder/state").err().unwrap();
    assert!(error.to_string().contains("/no/such/folder"), "{error}");
}
