mod common;

use common::Folder;
use launcher_core::copies::copy_file;
use std::{fs, ops::ControlFlow, os::unix::fs::MetadataExt};

/// A new stick has 1 GB, and almost all of it is empty.
#[test]
fn a_copy_does_not_use_space_for_empty_parts() {
    const SIZE: usize = 32 << 20;
    let folder = Folder::new();
    let mut bytes = vec![0; SIZE];
    bytes[5 << 20] = 7;
    bytes[SIZE / 2 + 1] = 9;
    let (from, to) = (folder.write("a", &bytes), folder.path().join("b"));
    let mut sum = 0;
    copy_file(&from, &to, |size| {
        sum += size;
        ControlFlow::Continue(())
    })
    .unwrap();
    assert_eq!(sum, SIZE as u64);
    assert!(fs::read(&to).unwrap() == bytes);
    // The unit of this number is 512 bytes.
    assert!(fs::metadata(&to).unwrap().blocks() < 8 << 11);
}

#[test]
fn a_copy_does_not_replace_a_file() {
    let folder = Folder::new();
    let (from, to) = (folder.write("a", b"new"), folder.write("b", b"old"));
    assert!(copy_file(&from, &to, |_| ControlFlow::Continue(())).is_err());
    assert_eq!(fs::read(to).unwrap(), b"old");
}
