use psp::syscon_state::SysconState;
use psp_core::syscon::KeptState;
use std::{env, fs, path::PathBuf};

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
    KeptState::from_bytes(&[byte; KeptState::SIZE]).unwrap()
}

#[test]
fn the_next_run_gets_the_state() {
    let file = TestFile::new("next");
    let kept = file.open().unwrap();
    assert_eq!(kept.state(), None, "there is no file");
    for byte in [1, 2] {
        kept.save(&state(byte)).unwrap();
        assert_eq!(file.open().unwrap().state(), Some(&state(byte)));
    }
}

#[test]
fn a_damaged_file_is_an_error() {
    let file = TestFile::new("damage");
    file.open().unwrap().save(&state(1)).unwrap();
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
